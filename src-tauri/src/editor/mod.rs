//! Kova Editor: jendela editor terpisah per folder atau workspace.
//!
//! Satu folder = satu jendela (label `editor-<hash>`). Workspace (MVP 4: grup
//! project Kova atau `.code-workspace`) = beberapa folder dalam satu jendela.
//! Membuka folder/workspace yang sama memfokuskan jendela yang ada. Perintah
//! file hanya boleh menyentuh path di dalam folder milik jendela pemanggil
//! (lihat `EditorRoots::root_for` dan `fs::resolve`).
//!
//! Status spike: belum dirilis. Dibuka hanya bila "Kova Editor (spike)"
//! dinyalakan di Settings › About.

pub mod backup;
pub mod encoding;
pub mod kova;
pub mod format;
pub mod git;
pub mod fs;
pub mod lsp;
pub mod ops;
pub mod recent;
pub mod search;
pub mod term;
pub mod tinker;
pub mod watch;
pub mod wsettings;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use tauri::{AppHandle, Emitter, Manager, Runtime, WebviewUrl, WebviewWindowBuilder};

pub const LABEL_PREFIX: &str = "editor-";

/// Folder milik satu jendela editor (kanonik). Jendela folder tunggal punya
/// satu folder; workspace punya beberapa, folder pertama jadi folder utama.
#[derive(Clone, Debug)]
pub struct Workspace {
    pub name: String,
    pub folders: Vec<PathBuf>,
    pub single: bool,
    /// `.code-workspace` asal jendela ini (setting dibaca dari sini, W1/W10).
    pub source: Option<PathBuf>,
}

/// Workspace per jendela editor (label → folder).
#[derive(Default)]
pub struct EditorRoots(pub Mutex<HashMap<String, Workspace>>);

impl EditorRoots {
    pub fn folders(&self, label: &str) -> Result<Vec<PathBuf>, String> {
        self.0.lock().unwrap().get(label).map(|w| w.folders.clone()).filter(|f| !f.is_empty()).ok_or_else(|| "this window has no folder".to_string())
    }
    pub fn primary(&self, label: &str) -> Result<PathBuf, String> {
        Ok(self.folders(label)?.remove(0))
    }
    /// Folder yang memuat `path`. Path relatif dihitung dari folder utama.
    pub fn root_for(&self, label: &str, path: &str) -> Result<PathBuf, String> {
        let folders = self.folders(label)?;
        if !Path::new(path).is_absolute() {
            return Ok(folders[0].clone());
        }
        folders
            .into_iter()
            .find(|f| fs::resolve(f, path).is_ok() || ops::resolve_entry(f, path).is_ok())
            .ok_or_else(|| "path is outside this folder".to_string())
    }
}

pub fn is_editor(label: &str) -> bool {
    label.starts_with(LABEL_PREFIX)
}

/// Label stabil untuk satu folder: membuka folder yang sama memakai jendela yang sama.
fn label_for(root: &std::path::Path) -> String {
    label_for_key(&root.to_string_lossy())
}

/// Label workspace: dari daftar folder (urutan tidak berpengaruh).
fn label_for_folders(folders: &[PathBuf]) -> String {
    if folders.len() == 1 {
        return label_for(&folders[0]);
    }
    let mut keys: Vec<String> = folders.iter().map(|f| f.to_string_lossy().to_lowercase()).collect();
    keys.sort();
    label_for_key(&format!("workspace|{}", keys.join("|")))
}

fn label_for_key(key: &str) -> String {
    use sha2::{Digest, Sha256};
    let key = key.to_lowercase();
    let h = Sha256::digest(key.as_bytes());
    format!("{}{}", LABEL_PREFIX, h.iter().take(6).map(|b| format!("{:02x}", b)).collect::<String>())
}

fn encode_query(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            _ => out.push_str(&format!("%{:02X}", b)),
        }
    }
    out
}

fn canonical_dir(folder: &str) -> Result<PathBuf, String> {
    let root = std::fs::canonicalize(folder).map_err(|e| format!("{}: {}", folder, e))?;
    if !root.is_dir() {
        return Err(format!("{} is not a folder", folder));
    }
    Ok(root)
}

/// File yang dibuka di baris tertentu (mis. dari path:line di Logs).
#[derive(serde::Serialize, Clone)]
pub struct OpenAt {
    pub path: String,
    pub line: Option<u32>,
    /// Asal pembukaan untuk baris info di atas editor (canvas NC3):
    /// `link` (kova://) atau `laravel-log` (frame di Laravel log).
    pub origin: Option<String>,
    /// Ringkasan error, mis. `ErrorException: Attempt to read property ...`.
    pub note: Option<String>,
}

/// Buka folder di Kova Editor, atau fokuskan jendela yang sudah membukanya.
/// `file` dan `line` (opsional) membuka file itu di baris tersebut; `origin`
/// dan `note` (opsional) mengisi baris "Opened from ..." dengan tombol Show in
/// Laravel log. `async` karena membuat jendela dari command sinkron bisa macet
/// di Windows.
#[tauri::command]
pub async fn editor_open(
    app: AppHandle,
    folder: String,
    file: Option<String>,
    line: Option<u32>,
    origin: Option<String>,
    note: Option<String>,
) -> Result<String, String> {
    let root = canonical_dir(&folder)?;
    let name = root.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| fs::display_path(&root));
    let origin = origin.filter(|o| o == "link" || o == "laravel-log");
    let at = file.map(|path| OpenAt { path, line, origin, note: note.map(|n| n.chars().take(300).collect()) });
    open_window(app, Workspace { name, folders: vec![root], single: true, source: None }, at).await
}

/// Buka beberapa folder sebagai satu workspace (grup project Kova atau
/// `.code-workspace`). Folder yang tidak ada dilewati; minimal satu harus ada.
#[tauri::command]
pub async fn editor_open_workspace(app: AppHandle, name: String, folders: Vec<String>, source: Option<String>) -> Result<String, String> {
    let mut list: Vec<PathBuf> = Vec::new();
    for f in &folders {
        if let Ok(p) = canonical_dir(f) {
            if !list.contains(&p) {
                list.push(p);
            }
        }
    }
    if list.is_empty() {
        return Err("none of the folders exist on this PC".to_string());
    }
    let name = if name.trim().is_empty() { "Workspace".to_string() } else { name.trim().to_string() };
    open_window(app, Workspace { name, single: list.len() == 1, folders: list, source: source.map(PathBuf::from).filter(|p| p.is_file()) }, None).await
}

async fn open_window(app: AppHandle, ws: Workspace, at: Option<OpenAt>) -> Result<String, String> {
    recent::record(&app, &ws.name, &ws.folders, !ws.single);
    let mut label = label_for_folders(&ws.folders);
    // S5: satu folder satu jendela. Folder yang sudah jadi anggota jendela
    // workspace dibuka lewat jendela itu, bukan jendela kedua.
    if ws.single && app.get_webview_window(&label).is_none() {
        let owner = app
            .state::<EditorRoots>()
            .0
            .lock()
            .unwrap()
            .iter()
            .find(|(_, w)| w.folders.contains(&ws.folders[0]))
            .map(|(l, _)| l.clone());
        if let Some(l) = owner {
            label = l;
        }
    }
    if let Some(w) = app.get_webview_window(&label) {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
        if let Some(at) = at {
            let _ = app.emit_to(label.as_str(), "kova-editor-open", at);
        }
        return Ok(label);
    }
    let display = fs::display_path(&ws.folders[0]);
    let title = if ws.single { format!("{} · Kova Editor", ws.name) } else { format!("{} (Workspace) · Kova Editor", ws.name) };
    app.state::<EditorRoots>().0.lock().unwrap().insert(label.clone(), ws.clone());

    let mut url = format!("index.html?view=editor&root={}", encode_query(&display));
    if let Some(at) = &at {
        url.push_str(&format!("&file={}", encode_query(&at.path)));
        if let Some(l) = at.line {
            url.push_str(&format!("&line={}", l));
        }
        if let Some(o) = &at.origin {
            url.push_str(&format!("&from={}", encode_query(o)));
        }
        if let Some(n) = &at.note {
            url.push_str(&format!("&note={}", encode_query(n)));
        }
    }
    let built = WebviewWindowBuilder::new(&app, &label, WebviewUrl::App(url.into()))
        .title(title)
        .inner_size(1200.0, 780.0)
        .min_inner_size(640.0, 400.0)
        .background_color(tauri::window::Color(0x15, 0x17, 0x1b, 0xff))
        .build();
    let win = match built {
        Ok(w) => w,
        Err(e) => {
            app.state::<EditorRoots>().0.lock().unwrap().remove(&label);
            return Err(format!("could not open the editor window: {}", e));
        }
    };
    disable_browser_keys(&win);
    watch_crashes(&win, ws);
    Ok(label)
}

/// Folder utama jendela ini (dipakai halaman editor saat dimuat).
#[tauri::command]
pub fn editor_root(window: tauri::WebviewWindow, roots: tauri::State<'_, EditorRoots>) -> Result<String, String> {
    roots.primary(window.label()).map(|p| fs::display_path(&p))
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceInfo {
    name: String,
    folders: Vec<String>,
    single: bool,
}

/// Nama dan semua folder jendela ini.
#[tauri::command]
pub fn editor_workspace(window: tauri::WebviewWindow, roots: tauri::State<'_, EditorRoots>) -> Result<WorkspaceInfo, String> {
    let ws = roots.0.lock().unwrap().get(window.label()).cloned().ok_or("this window has no folder")?;
    Ok(WorkspaceInfo { name: ws.name, folders: ws.folders.iter().map(|p| fs::display_path(p)).collect(), single: ws.single })
}

/// Bawa jendela utama Kova ke depan dari editor.
#[tauri::command]
pub fn editor_show_main(app: AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
    }
}

#[derive(serde::Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct ShowLaravelLog {
    project_id: String,
}

/// "Show in Laravel log" (canvas NC3): bawa jendela utama ke depan di
/// Logs › Laravel log project yang memuat `file`.
#[tauri::command]
pub fn editor_show_laravel_log(app: AppHandle, file: String) -> Result<(), String> {
    let cfg = crate::commands::config::load_config(&app)?;
    let roots: Vec<String> = cfg.projects.iter().map(|p| p.path.clone()).collect();
    let root = crate::deeplink::owning_project(std::path::Path::new(&file), &roots)
        .ok_or("This file is not inside a project in Kova.")?;
    let project = cfg
        .projects
        .iter()
        .filter(|p| !p.path.is_empty())
        .find(|p| std::fs::canonicalize(&p.path).ok().as_deref() == Some(root.as_path()))
        .ok_or("This file is not inside a project in Kova.")?;
    editor_show_main(app.clone());
    app.emit("kova-show-laravel-log", ShowLaravelLog { project_id: project.id.clone() })
        .map_err(|e| e.to_string())
}

/// Jendela editor ditutup biasa (bukan disembunyikan seperti jendela utama).
pub fn on_window_event(window: &tauri::Window, event: &tauri::WindowEvent) {
    if let tauri::WindowEvent::Destroyed = event {
        if let Some(roots) = window.app_handle().try_state::<EditorRoots>() {
            roots.0.lock().unwrap().remove(window.label());
        }
        lsp::stop_window(window.app_handle(), window.label());
        term::stop_window(window.app_handle(), window.label());
        tinker::stop_window(window.app_handle(), window.label());
        watch::stop_window(window.app_handle(), window.label());
    }
}

/// Matikan pintasan browser WebView2 (cetak, cari di halaman, muat ulang,
/// devtools, riwayat) di level webview, supaya Ctrl F, Ctrl G, F5, F12, Alt ←
/// sampai ke editor tanpa perlu `preventDefault` dari JS. Spike S1 menguji ini.
#[cfg(windows)]
pub(crate) fn disable_browser_keys<R: Runtime>(win: &tauri::WebviewWindow<R>) {
    use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Settings3;
    use windows_core::Interface;
    let _ = win.with_webview(|wv| unsafe {
        let Ok(core) = wv.controller().CoreWebView2() else { return };
        let Ok(settings) = core.Settings() else { return };
        if let Ok(s3) = settings.cast::<ICoreWebView2Settings3>() {
            let _ = s3.SetAreBrowserAcceleratorKeysEnabled(false);
        }
    });
}

#[cfg(not(windows))]
pub(crate) fn disable_browser_keys<R: Runtime>(_win: &tauri::WebviewWindow<R>) {}

/// Versi WebView2 yang dipakai (S7), dibaca dari environment jendela editor.
static WEBVIEW_VERSION: std::sync::OnceLock<String> = std::sync::OnceLock::new();

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EditorInfo {
    webview: String,
    os: String,
}

#[tauri::command]
pub fn editor_info() -> EditorInfo {
    EditorInfo {
        webview: WEBVIEW_VERSION.get().cloned().unwrap_or_else(|| "unknown".into()),
        os: format!("{} {}", std::env::consts::OS, std::env::consts::ARCH),
    }
}

/// Pemulihan saat proses WebView2 mati (S2). Renderer keluar atau macet →
/// halaman dimuat ulang; file yang belum disimpan kembali dari cadangan
/// (`backup`). Browser process keluar → jendela dibuka ulang untuk folder yang sama.
#[cfg(windows)]
fn watch_crashes(win: &tauri::WebviewWindow, ws: Workspace) {
    use webview2_com::Microsoft::Web::WebView2::Win32::*;
    use webview2_com::ProcessFailedEventHandler;
    let app = win.app_handle().clone();
    let label = win.label().to_string();
    let _ = win.with_webview(move |wv| unsafe {
        let env: ICoreWebView2Environment = wv.environment();
        let mut v = windows_core::PWSTR::null();
        if env.BrowserVersionString(&mut v).is_ok() {
            let _ = WEBVIEW_VERSION.set(webview2_com::take_pwstr(v));
        }
        let Ok(core) = wv.controller().CoreWebView2() else { return };
        let handler = ProcessFailedEventHandler::create(Box::new(move |sender, args| {
            let mut kind = COREWEBVIEW2_PROCESS_FAILED_KIND::default();
            if let Some(a) = args {
                let _ = a.ProcessFailedKind(&mut kind);
            }
            crate::commands::util::emit_log_line(&app, "EDITOR", &format!("WebView2 process failed ({:?}) in {}", kind.0, label));
            if kind == COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED
                || kind == COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_UNRESPONSIVE
                || kind == COREWEBVIEW2_PROCESS_FAILED_KIND_FRAME_RENDER_PROCESS_EXITED
            {
                if let Some(s) = sender {
                    let _ = s.Reload();
                }
            } else if kind == COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED {
                let (app, label, ws) = (app.clone(), label.clone(), ws.clone());
                tauri::async_runtime::spawn(async move {
                    if let Some(w) = app.get_webview_window(&label) {
                        let _ = w.destroy();
                    }
                    tokio::time::sleep(std::time::Duration::from_millis(500)).await;
                    let _ = open_window(app, ws, None).await;
                });
            }
            Ok(())
        }));
        let mut token = 0i64;
        let _ = core.add_ProcessFailed(&handler, &mut token);
    });
}

#[cfg(not(windows))]
fn watch_crashes(_win: &tauri::WebviewWindow, _ws: Workspace) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_folder_same_label() {
        let a = label_for(std::path::Path::new("C:\\dev\\Shop-API"));
        let b = label_for(std::path::Path::new("c:\\dev\\shop-api"));
        assert_eq!(a, b);
        assert!(is_editor(&a));
        assert_ne!(a, label_for(std::path::Path::new("C:\\dev\\other")));
    }

    #[test]
    fn workspace_label_ignores_order_and_differs_from_folder() {
        let a = PathBuf::from("C:\\dev\\shop-api");
        let b = PathBuf::from("C:\\dev\\docs-site");
        let ab = label_for_folders(&[a.clone(), b.clone()]);
        assert_eq!(ab, label_for_folders(&[b, a.clone()]));
        assert_ne!(ab, label_for(&a));
        assert_eq!(label_for_folders(std::slice::from_ref(&a)), label_for(&a));
    }

    #[test]
    fn root_for_picks_the_folder_that_holds_the_path() {
        let base = std::env::temp_dir().join(format!("kova-roots-{}", std::process::id()));
        std::fs::create_dir_all(base.join("a/src")).unwrap();
        std::fs::create_dir_all(base.join("b")).unwrap();
        let a = std::fs::canonicalize(base.join("a")).unwrap();
        let b = std::fs::canonicalize(base.join("b")).unwrap();
        let roots = EditorRoots::default();
        roots.0.lock().unwrap().insert("w".into(), Workspace { name: "x".into(), folders: vec![a.clone(), b.clone()], single: false, source: None });
        assert_eq!(roots.root_for("w", &b.join("new.txt").to_string_lossy()).unwrap(), b);
        assert_eq!(roots.root_for("w", &a.join("src").to_string_lossy()).unwrap(), a);
        assert_eq!(roots.root_for("w", "src").unwrap(), a);
        assert!(roots.root_for("w", &base.join("c.txt").to_string_lossy()).is_err());
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn query_is_encoded() {
        assert_eq!(encode_query("C:\\dev\\a b"), "C%3A%5Cdev%5Ca%20b");
    }
}
