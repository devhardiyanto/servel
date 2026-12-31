//! Jembatan language server untuk Kova Editor (spike 2, MVP 3).
//!
//! Halaman editor memakai `@codemirror/lsp-client`; Rust menjalankan server
//! (stdio), membingkai pesan JSON-RPC, dan mengirim pesan dari server ke
//! halaman lewat `ipc::Channel`. Dua hal sengaja dikerjakan di sini:
//!
//! - Request dari server yang ditolak `lsp-client` (`workspace/configuration`,
//!   `client/registerCapability`, `window/workDoneProgress/create`,
//!   `workspace/workspaceFolders`) dijawab langsung, supaya server tidak macet.
//! - File Vue dilayani dua server: `vue-language-server` (utama) dan `vtsls`
//!   (TypeScript dengan `@vue/typescript-plugin`). Sinkronisasi dokumen
//!   dikirim ke keduanya, `tsserver/request` dari server Vue diteruskan ke
//!   vtsls, diagnostics digabung, dan completion/hover/definition diminta ke
//!   keduanya lalu digabung. CodeMirror hanya melihat satu server.
//!
//! PHP: Phpactor bila ada di PATH, selain itu Intelephense (`intelephense
//! --stdio`, fitur gratis saja; Kova tidak pernah mengirim licence key).
//! Baris stderr server dikirim ke Logs Kova dan ke halaman (`kova/log`, panel
//! Output). Saat server keluar, halaman menerima `kova/exit` dan memulai ulang
//! dengan jeda (supervisor di `src/editor/lsp.ts`).
//!
//! Diagnosis: `KOVA_LSPDEBUG=1` (env saat Kova dijalankan) menulis tiap request
//! dari server ke Logs. Sengaja dipertahankan untuk uji Windows (lihat
//! docs/testing/kova-editor-spike.md).

use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tauri::ipc::Channel;
use tauri::{AppHandle, Manager};
#[cfg(test)]
use tauri::ipc::InvokeResponseBody;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::sync::mpsc;

use super::EditorRoots;

mod protocol;
mod servers;
mod session;

use protocol::{frame, merge_results, path_uri, read_message, section};
use servers::{specs, Spec, ServerSpec};
pub use servers::which;

/// Request dari editor yang di file Vue diminta ke kedua server.
const MERGED: [&str; 3] = ["textDocument/completion", "textDocument/hover", "textDocument/definition"];
/// Notifikasi sinkronisasi dokumen yang dikirim ke kedua server.
const MIRRORED: [&str; 5] = [
    "textDocument/didOpen",
    "textDocument/didChange",
    "textDocument/didClose",
    "textDocument/didSave",
    "workspace/didChangeConfiguration",
];

#[derive(Clone, Copy, PartialEq, Debug)]
enum Side {
    Primary,
    Secondary,
}

/// Request ke server kedua yang menunggu balasan.
enum SecWait {
    Init,
    /// `tsserver/request` dari server Vue: id-nya dikirim balik di `tsserver/response`.
    TsRelay(Value),
    /// Bagian dari request editor yang digabung (id request editor).
    Merge(String),
}

#[derive(Default)]
struct MergeWait {
    id: Value,
    method: String,
    primary: Option<Value>,
    secondary: Option<Value>,
    got_primary: bool,
    got_secondary: bool,
}

struct Proc {
    tx: mpsc::UnboundedSender<Vec<u8>>,
    pid: Option<u32>,
}

struct State {
    primary: Proc,
    secondary: Option<Proc>,
    /// Pengaturan per section untuk `workspace/configuration`.
    settings: Value,
    /// `initializationOptions` untuk server utama (mis. folder cache Intelephense).
    init_options: Value,
    /// Semua folder workspace (MVP 4); kosong = hanya `root`.
    folders: Vec<PathBuf>,
    /// Diagnostics terakhir per URI dari tiap server, untuk digabung.
    diags: HashMap<String, (Vec<Value>, Vec<Value>)>,
    sec_wait: HashMap<String, SecWait>,
    merges: HashMap<String, MergeWait>,
    /// Pesan untuk server kedua sebelum ia selesai `initialize`.
    sec_ready: bool,
    sec_queue: Vec<Value>,
}

pub struct Session {
    window: String,
    root: PathBuf,
    out: Channel<String>,
    /// Baris stderr server (ke Logs Kova di aplikasi).
    log: Arc<dyn Fn(String) + Send + Sync>,
    state: Mutex<State>,
}

#[derive(Default)]
pub struct LspSessions {
    next: AtomicU64,
    map: Mutex<HashMap<u64, Arc<Session>>>,
}

// Menjalankan proses

fn spawn(sess: &Arc<Session>, spec: &Spec, side: Side) -> Result<Proc, String> {
    let mut cmd = crate::commands::util::silent_command(&spec.program.to_string_lossy());
    cmd.args(&spec.args).current_dir(&sess.root).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).kill_on_drop(true);
    #[cfg(unix)]
    cmd.process_group(0);
    let mut child = cmd.spawn().map_err(|e| format!("{}: {}", spec.program.display(), e))?;
    let pid = child.id();
    #[cfg(windows)]
    if let Some(p) = pid {
        // Ikut mati bila Kova dimatikan paksa.
        let _ = crate::sites::process::job::assign(p);
    }
    let mut stdin = child.stdin.take().ok_or("no stdin")?;
    let stdout = child.stdout.take().ok_or("no stdout")?;
    let stderr = child.stderr.take().ok_or("no stderr")?;
    let (tx, mut rx) = mpsc::unbounded_channel::<Vec<u8>>();
    tokio::spawn(async move {
        while let Some(m) = rx.recv().await {
            if stdin.write_all(&frame(&m)).await.is_err() || stdin.flush().await.is_err() {
                break;
            }
        }
    });
    let s = sess.clone();
    tokio::spawn(async move {
        let mut r = BufReader::new(stdout);
        while let Some(body) = read_message(&mut r).await {
            if let Ok(v) = serde_json::from_slice::<Value>(&body) {
                s.from_server(side, v);
            }
        }
        let code = tokio::time::timeout(Duration::from_secs(2), child.wait()).await.ok().and_then(|r| r.ok()).and_then(|st| st.code());
        if side == Side::Primary {
            let _ = s.out.send(json!({ "jsonrpc": "2.0", "method": "kova/exit", "params": { "code": code } }).to_string());
        }
    });
    let log = sess.log.clone();
    let out = sess.out.clone();
    let name = spec.program.file_stem().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    tokio::spawn(async move {
        let mut lines = BufReader::new(stderr).lines();
        while let Ok(Some(l)) = lines.next_line().await {
            // Panel Output di editor juga menampilkannya.
            let _ = out.send(json!({ "jsonrpc": "2.0", "method": "kova/log", "params": { "line": format!("[{}] {}", name, l) } }).to_string());
            log(l);
        }
    });
    Ok(Proc { tx, pid })
}

// Perintah

#[derive(serde::Serialize)]
pub struct Started {
    id: u64,
    label: String,
}

/// Mulai server untuk jendela ini. Pesan dari server dikirim ke `on_message`.
#[tauri::command]
pub async fn lsp_start(
    app: AppHandle,
    window: tauri::WebviewWindow,
    roots: tauri::State<'_, EditorRoots>,
    sessions: tauri::State<'_, LspSessions>,
    server: String,
    on_message: Channel<String>,
) -> Result<Started, String> {
    let folders = roots.folders(window.label())?;
    let root = folders[0].clone();
    let tag = format!("LSP {}", server);
    let log_app = app.clone();
    let log: Arc<dyn Fn(String) + Send + Sync> = Arc::new(move |l: String| crate::commands::util::emit_log_line(&log_app, &tag, &l));
    let storage = app.path().app_data_dir().ok().map(|d| d.join("language-servers"));
    let (sess, label) = start_session(window.label(), &server, root, on_message, log, storage.as_deref()).await?;
    sess.state.lock().unwrap().folders = folders;
    crate::commands::util::emit_log_line(&app, &format!("LSP {}", server), &format!("{} started for {}", label, super::fs::display_path(&sess.root)));
    let id = sessions.next.fetch_add(1, Ordering::Relaxed) + 1;
    sessions.map.lock().unwrap().insert(id, sess);
    Ok(Started { id, label })
}

async fn start_session(
    window: &str,
    server: &str,
    root: PathBuf,
    out: Channel<String>,
    log: Arc<dyn Fn(String) + Send + Sync>,
    storage: Option<&Path>,
) -> Result<(Arc<Session>, String), String> {
    let ServerSpec { primary, secondary, settings, init_options, label } = specs(server, storage)?;
    let (dummy, _) = mpsc::unbounded_channel();
    let sess = Arc::new(Session {
        window: window.to_string(),
        root,
        out,
        log,
        state: Mutex::new(State {
            primary: Proc { tx: dummy, pid: None },
            secondary: None,
            settings,
            init_options,
            folders: Vec::new(),
            diags: HashMap::new(),
            sec_wait: HashMap::new(),
            merges: HashMap::new(),
            sec_ready: false,
            sec_queue: Vec::new(),
        }),
    });
    let p = spawn(&sess, &primary, Side::Primary)?;
    sess.state.lock().unwrap().primary = p;
    if let Some(sec) = secondary {
        match spawn(&sess, &sec, Side::Secondary) {
            Ok(p) => sess.state.lock().unwrap().secondary = Some(p),
            Err(e) => {
                sess.kill().await;
                return Err(e);
            }
        }
    }
    Ok((sess, label))
}

/// Pesan JSON dari `lsp-client` ke server.
#[tauri::command]
pub fn lsp_send(window: tauri::WebviewWindow, sessions: tauri::State<'_, LspSessions>, id: u64, message: String) -> Result<(), String> {
    let sess = sessions.map.lock().unwrap().get(&id).cloned().ok_or("language server is not running")?;
    if sess.window != window.label() {
        return Err("not your language server".into());
    }
    let v: Value = serde_json::from_str(&message).map_err(|e| e.to_string())?;
    sess.from_editor(v);
    Ok(())
}

#[tauri::command]
pub async fn lsp_stop(window: tauri::WebviewWindow, sessions: tauri::State<'_, LspSessions>, id: u64) -> Result<(), String> {
    let sess = {
        let mut map = sessions.map.lock().unwrap();
        match map.get(&id) {
            Some(s) if s.window == window.label() => map.remove(&id),
            _ => None,
        }
    };
    if let Some(s) = sess {
        s.kill().await;
    }
    Ok(())
}

/// PID language server yang berjalan (utama dan kedua), untuk rincian RAM.
pub fn running_pids(app: &AppHandle) -> Vec<u32> {
    let Some(sessions) = app.try_state::<LspSessions>() else { return Vec::new() };
    let list: Vec<Arc<Session>> = sessions.map.lock().unwrap().values().cloned().collect();
    list.iter()
        .flat_map(|s| {
            let st = s.state.lock().unwrap();
            [Some(&st.primary), st.secondary.as_ref()].into_iter().flatten().filter_map(|p| p.pid).collect::<Vec<_>>()
        })
        .collect()
}

/// Pid tiap language server milik satu jendela, satu daftar per server.
pub fn window_pids(app: &AppHandle, label: &str) -> Vec<Vec<u32>> {
    let Some(sessions) = app.try_state::<LspSessions>() else { return Vec::new() };
    let list: Vec<Arc<Session>> = sessions.map.lock().unwrap().values().filter(|s| s.window == label).cloned().collect();
    list.iter()
        .map(|s| {
            let st = s.state.lock().unwrap();
            [Some(&st.primary), st.secondary.as_ref()].into_iter().flatten().filter_map(|p| p.pid).collect()
        })
        .collect()
}

/// Hentikan semua server milik jendela yang ditutup.
pub fn stop_window(app: &AppHandle, label: &str) {
    let Some(sessions) = app.try_state::<LspSessions>() else { return };
    let gone: Vec<Arc<Session>> = {
        let mut map = sessions.map.lock().unwrap();
        let ids: Vec<u64> = map.iter().filter(|(_, s)| s.window == label).map(|(k, _)| *k).collect();
        ids.into_iter().filter_map(|k| map.remove(&k)).collect()
    };
    if gone.is_empty() {
        return;
    }
    tauri::async_runtime::spawn(async move {
        for s in gone {
            s.kill().await;
        }
    });
}

#[cfg(test)]
mod tests;
