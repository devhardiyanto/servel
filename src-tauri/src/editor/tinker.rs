//! Tinker di Kova Editor (KE1 K6): `php artisan tinker` milik project,
//! dijalankan hanya saat pengguna menekan Run (Ctrl Enter) di tab Tinker.
//!
//! Satu proses per (jendela, folder). Proses memakai PHP versi project (env
//! `mise env` di folder itu) dan environment project Kova yang foldernya sama,
//! seperti dev server di `sites::process`. Proses dihentikan saat jendela
//! ditutup (`stop_window`), saat Stop ditekan, atau saat run melewati batas waktu.
//!
//! Protokol: baris pertama yang dikirim ke tinker adalah satu pernyataan PHP
//! (`BOOTSTRAP`) yang membaca permintaan JSON per baris dari stdin, menjalankan
//! tiap pernyataan dengan `eval` di scope yang sama (variabel bertahan antar
//! run), lalu menulis penanda `\x1eKOVA:<nonce>:...` ke stdout. Dengan begitu
//! Kova tidak bergantung pada prompt atau format keluaran PsySH.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::Manager;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::sync::mpsc;

use super::fs::display_path;
use super::EditorRoots;

mod statements;
mod output;
mod launch;

use launch::start;
use statements::{select_code, split_statements, Stmt};
use output::{Collector, Event, parse_line, StmtResult};

/// Batas waktu satu run. Lewat dari ini proses dihentikan (variabel hilang).
pub const RUN_TIMEOUT: Duration = Duration::from_secs(30);
/// Batas waktu Laravel menyala (composer autoload + boot) sebelum siap.
pub const BOOT_TIMEOUT: Duration = Duration::from_secs(60);
/// Batas keluaran satu run yang dikirim ke halaman (semua pernyataan).
pub const MAX_OUTPUT: usize = 256 * 1024;
/// Batas keluaran dan nilai per pernyataan di sisi PHP.
const PHP_CAP: usize = 64 * 1024;
/// Pernyataan per run.
pub const MAX_STATEMENTS: usize = 200;
/// Panjang satu baris stdout yang dibaca sekaligus.
const MAX_LINE: u64 = 256 * 1024;

/// Pernyataan PHP pembuka (satu baris). `NONCE` dan `CAP` diganti saat start.
const BOOTSTRAP: &str = r#"$__kova_present = function ($v) { if (class_exists('Symfony\Component\VarDumper\Cloner\VarCloner')) { $c = new \Symfony\Component\VarDumper\Cloner\VarCloner(); $c->setMaxItems(500); $c->setMaxString(10000); if (class_exists('Laravel\Tinker\TinkerCaster')) { $c->addCasters(['Illuminate\Support\Collection' => 'Laravel\Tinker\TinkerCaster::castCollection', 'Illuminate\Database\Eloquent\Model' => 'Laravel\Tinker\TinkerCaster::castModel']); } $d = new \Symfony\Component\VarDumper\Dumper\CliDumper(); $d->setColors(false); return rtrim((string) $d->dump($c->cloneVar($v), true)); } return var_export($v, true); }; fwrite(STDOUT, "\n\x1eKOVA:NONCE:ready:" . PHP_VERSION . "\n"); while (($__kova_l = fgets(STDIN)) !== false) { $__kova_q = json_decode($__kova_l, true); if (!is_array($__kova_q) || !isset($__kova_q['id'], $__kova_q['code'])) { continue; } foreach ($__kova_q['code'] as $__kova_i => $__kova_s) { fwrite(STDOUT, "\n\x1eKOVA:NONCE:begin:" . $__kova_i . "\n"); ob_start(); $__kova_e = rtrim($__kova_s); if (substr($__kova_e, -1) === ';') { $__kova_e = substr($__kova_e, 0, -1); } try { $__kova_x = true; try { eval('if (false) { return ' . $__kova_e . "\n; }"); } catch (\ParseError $__kova_p) { $__kova_x = false; } if ($__kova_x) { $__kova_v = eval('return ' . $__kova_e . "\n;"); $__kova_r = ['kind' => 'value', 'text' => $__kova_present($__kova_v)]; } else { eval($__kova_s . "\n;"); $__kova_r = ['kind' => 'none']; } } catch (\Throwable $__kova_t) { $__kova_f = $__kova_t->getFile(); $__kova_ev = strpos($__kova_f, "eval()'d code") !== false; $__kova_r = ['kind' => 'error', 'class' => get_class($__kova_t), 'text' => $__kova_t->getMessage(), 'line' => $__kova_ev ? $__kova_t->getLine() : 0, 'file' => $__kova_ev ? '' : $__kova_f, 'fline' => $__kova_ev ? 0 : $__kova_t->getLine()]; } $__kova_o = (string) ob_get_clean(); $__kova_r['cut'] = strlen($__kova_o) > CAP || strlen($__kova_r['text'] ?? '') > CAP; $__kova_r['out'] = substr($__kova_o, 0, CAP); if (isset($__kova_r['text'])) { $__kova_r['text'] = substr($__kova_r['text'], 0, CAP); } fwrite(STDOUT, "\n\x1eKOVA:NONCE:result:" . $__kova_i . ":" . json_encode($__kova_r, JSON_INVALID_UTF8_SUBSTITUTE | JSON_PARTIAL_OUTPUT_ON_ERROR) . "\n"); if ($__kova_r['kind'] === 'error') { break; } } fwrite(STDOUT, "\n\x1eKOVA:NONCE:done:" . $__kova_q['id'] . "\n"); }"#;

pub fn bootstrap(nonce: &str) -> String {
    format!("{}\n", BOOTSTRAP.replace("NONCE", nonce).replace("CAP", &PHP_CAP.to_string()))
}

// ---------- proses

struct Session {
    window: String,
    php: String,
    child: Mutex<Option<tokio::process::Child>>,
    stdin: tokio::sync::Mutex<tokio::process::ChildStdin>,
    events: tokio::sync::Mutex<mpsc::UnboundedReceiver<Event>>,
    next: AtomicU64,
    boot_ms: u64,
}

impl Session {
    fn kill(&self) {
        let child = self.child.lock().unwrap().take();
        if let Some(mut c) = child {
            let pid = c.id();
            let _ = c.start_kill();
            if let Some(pid) = pid {
                tauri::async_runtime::spawn(crate::sites::process::kill_tree(pid));
            }
        }
    }
    fn exit_code(&self) -> Option<i32> {
        self.child.lock().unwrap().as_mut().and_then(|c| c.try_wait().ok().flatten()).and_then(|s| s.code())
    }
}

#[derive(Default)]
pub struct Tinkers {
    map: Mutex<HashMap<String, Arc<Session>>>,
    starting: tokio::sync::Mutex<()>,
}

fn key(label: &str, folder: &Path) -> String {
    format!("{}|{}", label, display_path(folder))
}

/// Folder harus salah satu folder jendela ini (bukan subfolder, bukan folder lain).
fn window_folder(roots: &EditorRoots, label: &str, folder: &str) -> Result<PathBuf, String> {
    let want = std::fs::canonicalize(folder).map_err(|e| format!("{}: {}", folder, e))?;
    roots.folders(label)?.into_iter().find(|f| *f == want).ok_or_else(|| "this folder is not open in this window".to_string())
}

/// Alasan folder tidak bisa menjalankan Tinker, atau `None` bila bisa.
pub fn not_ready_reason(dir: &Path) -> Option<String> {
    let shown = display_path(dir);
    if shown.starts_with("\\\\") {
        return Some("Tinker does not run in WSL or network folders yet.".into());
    }
    if !dir.join("artisan").is_file() {
        return Some("This folder is not a Laravel project (there is no artisan file).".into());
    }
    if !dir.join("vendor").join("autoload.php").is_file() {
        return Some("vendor is missing. Run composer install in this project first.".into());
    }
    if !dir.join("vendor").join("laravel").join("tinker").is_dir() {
        return Some("laravel/tinker is not installed in this project. Add it with composer require laravel/tinker --dev.".into());
    }
    None
}

/// Cari program di PATH tertentu (PATH hasil `mise env`), dengan PATHEXT di Windows.
pub fn find_in_path(name: &str, path: &std::ffi::OsStr) -> Option<PathBuf> {
    let exts: Vec<String> = if cfg!(windows) {
        std::env::var("PATHEXT").unwrap_or_else(|_| ".COM;.EXE;.BAT;.CMD".into()).split(';').map(|e| e.to_lowercase()).collect()
    } else {
        vec![String::new()]
    };
    for dir in std::env::split_paths(path) {
        for ext in &exts {
            let p = dir.join(format!("{}{}", name, ext));
            if p.is_file() {
                return Some(p);
            }
        }
    }
    None
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TinkerInfo {
    /// Alasan tidak bisa dijalankan; `None` = bisa.
    pub reason: Option<String>,
    pub running: bool,
    pub php: Option<String>,
}

/// Bisa tidaknya Tinker di folder ini (tanpa menjalankan apa pun).
#[tauri::command]
pub fn tinker_check(window: tauri::WebviewWindow, roots: tauri::State<'_, EditorRoots>, tinkers: tauri::State<'_, Tinkers>, folder: String) -> Result<TinkerInfo, String> {
    let dir = window_folder(&roots, window.label(), &folder)?;
    let s = tinkers.map.lock().unwrap().get(&key(window.label(), &dir)).cloned();
    Ok(TinkerInfo { reason: not_ready_reason(&dir), running: s.is_some(), php: s.map(|s| s.php.clone()) })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RunResult {
    pub statements: Vec<StmtResult>,
    /// Lama run dalam ms (tanpa waktu boot).
    pub ms: u64,
    /// Waktu boot bila run ini menyalakan Tinker.
    pub booted_ms: Option<u64>,
    pub php: String,
    pub timed_out: bool,
    /// Proses berhenti di tengah run (mis. `exit` atau fatal error).
    pub ended: Option<String>,
    pub truncated: bool,
}

/// Jalankan pilihan (atau seluruh isi tab) di Tinker folder ini. Hanya
/// dipanggil dari aksi Run pengguna. Tinker dinyalakan bila belum berjalan.
#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn tinker_run(
    app: tauri::AppHandle,
    window: tauri::WebviewWindow,
    roots: tauri::State<'_, EditorRoots>,
    tinkers: tauri::State<'_, Tinkers>,
    folder: String,
    text: String,
    from: usize,
    to: usize,
) -> Result<RunResult, String> {
    let label = window.label().to_string();
    let dir = window_folder(&roots, &label, &folder)?;
    let (code, first) = select_code(&text, from, to);
    let stmts = split_statements(&code, first)?;
    if stmts.is_empty() {
        return Err("There is no PHP code to run. Write a statement such as User::count(); first.".into());
    }
    if stmts.len() > MAX_STATEMENTS {
        return Err(format!("This run has {} statements. Run at most {} at a time.", stmts.len(), MAX_STATEMENTS));
    }
    let k = key(&label, &dir);
    let mut booted = None;
    let sess = {
        let _guard = tinkers.starting.lock().await;
        let existing = tinkers.map.lock().unwrap().get(&k).cloned();
        match existing {
            Some(s) => s,
            None => {
                let s = start(&app, &label, &dir).await?;
                booted = Some(s.boot_ms);
                tinkers.map.lock().unwrap().insert(k.clone(), s.clone());
                s
            }
        }
    };
    let Ok(mut rx) = sess.events.try_lock() else {
        return Err("busy: Tinker is still running the previous code.".into());
    };
    // Sisa event dari run yang dibatalkan sebelumnya dibuang.
    while let Ok(ev) = rx.try_recv() {
        if ev == Event::Exit {
            drop(rx);
            forget(&tinkers, &k, &sess);
            return Err("Tinker stopped. Run again to start a new session.".into());
        }
    }
    let id = sess.next.fetch_add(1, Ordering::Relaxed) + 1;
    let req = serde_json::json!({ "id": id, "code": stmts.iter().map(|s| s.code.as_str()).collect::<Vec<_>>() });
    let began = Instant::now();
    {
        let mut stdin = sess.stdin.lock().await;
        let line = format!("{}\n", req);
        if stdin.write_all(line.as_bytes()).await.is_err() || stdin.flush().await.is_err() {
            drop(rx);
            forget(&tinkers, &k, &sess);
            return Err("Tinker stopped. Run again to start a new session.".into());
        }
    }
    let mut col = Collector::new(id, &stmts);
    let deadline = tokio::time::Instant::now() + RUN_TIMEOUT;
    let mut timed_out = false;
    let mut ended = None;
    loop {
        match tokio::time::timeout_at(deadline, rx.recv()).await {
            Ok(Some(Event::Exit)) | Ok(None) => {
                // Sisa stderr bisa datang setelah stdout tertutup.
                tokio::time::sleep(Duration::from_millis(100)).await;
                while let Ok(ev) = rx.try_recv() {
                    col.apply(ev);
                }
                let code = sess.exit_code();
                ended = Some(match code {
                    Some(c) => format!("Tinker stopped with exit code {}.", c),
                    None => "Tinker stopped.".to_string(),
                });
                col.finish();
                break;
            }
            Ok(Some(ev)) => {
                if col.apply(ev) {
                    break;
                }
            }
            Err(_) => {
                timed_out = true;
                col.finish();
                break;
            }
        }
    }
    drop(rx);
    if timed_out || ended.is_some() {
        forget(&tinkers, &k, &sess);
    }
    Ok(RunResult {
        statements: col.stmts,
        ms: began.elapsed().as_millis() as u64,
        booted_ms: booted,
        php: sess.php.clone(),
        timed_out,
        ended,
        truncated: col.truncated,
    })
}

fn forget(tinkers: &Tinkers, k: &str, sess: &Arc<Session>) {
    let mut map = tinkers.map.lock().unwrap();
    if map.get(k).is_some_and(|s| Arc::ptr_eq(s, sess)) {
        map.remove(k);
    }
    drop(map);
    sess.kill();
}

/// Hentikan Tinker folder ini (variabel hilang). Run berikutnya menyalakan ulang.
#[tauri::command]
pub fn tinker_stop(window: tauri::WebviewWindow, roots: tauri::State<'_, EditorRoots>, tinkers: tauri::State<'_, Tinkers>, folder: String) -> Result<(), String> {
    let dir = window_folder(&roots, window.label(), &folder)?;
    let k = key(window.label(), &dir);
    let s = tinkers.map.lock().unwrap().remove(&k);
    if let Some(s) = s {
        s.kill();
    }
    Ok(())
}

/// Hentikan semua Tinker milik jendela yang ditutup.
pub fn stop_window(app: &tauri::AppHandle, label: &str) {
    let Some(t) = app.try_state::<Tinkers>() else { return };
    let gone: Vec<Arc<Session>> = {
        let mut map = t.map.lock().unwrap();
        let keys: Vec<String> = map.iter().filter(|(_, s)| s.window == label).map(|(k, _)| k.clone()).collect();
        keys.into_iter().filter_map(|k| map.remove(&k)).collect()
    };
    for s in gone {
        s.kill();
    }
}

#[cfg(test)]
mod tests;
