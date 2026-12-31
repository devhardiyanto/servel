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
pub mod linked;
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
pub mod ws_status;
pub mod wsettings;

mod window_id;
use window_id::{canonical_dir, encode_query, label_for_folders};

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

impl Workspace {
    pub fn same_folders(&self, other: &[PathBuf]) -> bool {
        self.folders.len() == other.len() && other.iter().all(|f| self.folders.contains(f))
    }
}

impl EditorRoots {
    pub fn folders(&self, label: &str) -> Result<Vec<PathBuf>, String> {
        self.0.lock().unwrap().get(label).map(|w| w.folders.clone()).filter(|f| !f.is_empty()).ok_or_else(|| "this window has no folder".to_string())
    }
    /// Folder workspace lain yang berada di dalam `root` (dibaca sebagai folder sendiri).
    pub fn nested(folders: &[PathBuf], root: &Path) -> Vec<PathBuf> {
        folders.iter().filter(|f| f.as_path() != root && f.starts_with(root)).cloned().collect()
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
        // Folder terdalam menang: workspace bisa memuat folder induk dan anaknya.
        let mut folders = folders;
        folders.sort_by_key(|f| std::cmp::Reverse(f.components().count()));
        folders
            .into_iter()
            .find(|f| fs::resolve(f, path).is_ok() || ops::resolve_entry(f, path).is_ok())
            .ok_or_else(|| "path is outside this folder".to_string())
    }
}

pub fn is_editor(label: &str) -> bool {
    label.starts_with(LABEL_PREFIX)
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

/// Buka folder di Kova Editor atau fokuskan jendelanya. `async` karena membuat
/// jendela dari command sinkron bisa macet di Windows.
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
    let folders = vec![root];
    let source = linked(&app, &folders);
    open_window(app, Workspace { name, folders, single: true, source }, at, false).await
}

/// Buka beberapa folder sebagai satu workspace (grup project Kova atau
/// `.code-workspace`). Folder yang tidak ada dilewati; minimal satu harus ada.
/// `source`: file asal yang sudah diketahui pemanggil, `""` bila memang tidak ada.
/// Tanpa `source`, file asal dicari dari foldernya.
#[tauri::command]
pub async fn editor_open_workspace(app: AppHandle, name: String, folders: Vec<String>, source: Option<String>) -> Result<String, String> {
    let list = window_id::existing_dirs(&folders);
    if list.is_empty() {
        return Err("none of the folders exist on this PC".to_string());
    }
    let name = if name.trim().is_empty() { "Workspace".to_string() } else { name.trim().to_string() };
    let known = source.is_some();
    let source = match source {
        Some(s) => Some(PathBuf::from(s)).filter(|p| p.is_file()),
        None => linked(&app, &list),
    };
    open_window(app, Workspace { name, single: list.len() == 1, folders: list, source }, None, known).await
}

fn linked(app: &AppHandle, folders: &[PathBuf]) -> Option<PathBuf> {
    linked::linked_source(&crate::commands::config::load_config(app).ok()?, folders)
}

fn title_of(ws: &Workspace) -> String {
    if ws.single { format!("{} · Kova Editor", ws.name) } else { format!("{} (Workspace) · Kova Editor", ws.name) }
}

/// `true` bila file asal jendela `label` berubah. Jendela dengan folder lain dibiarkan.
fn switch_source(app: &AppHandle, label: &str, ws: &Workspace) -> bool {
    let roots = app.state::<EditorRoots>();
    let mut map = roots.0.lock().unwrap();
    match map.get_mut(label) {
        Some(w) if w.same_folders(&ws.folders) && w.source != ws.source => {
            w.source = ws.source.clone();
            w.name = ws.name.clone();
            true
        }
        _ => false,
    }
}

/// `switch`: jendela yang sudah terbuka untuk folder yang sama pindah ke file asal `ws`.
async fn open_window(app: AppHandle, ws: Workspace, at: Option<OpenAt>, switch: bool) -> Result<String, String> {
    recent::record(&app, &ws);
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
        if switch && switch_source(&app, &label, &ws) {
            let _ = w.set_title(&title_of(&ws));
            let _ = app.emit_to(label.as_str(), "kova-editor-source", ());
        }
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
        if let Some(at) = at {
            let _ = app.emit_to(label.as_str(), "kova-editor-open", at);
        }
        return Ok(label);
    }
    let display = fs::display_path(&ws.folders[0]);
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
        .title(title_of(&ws))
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
                    // File asal bisa berganti sejak jendela dibuka.
                    let ws = app.state::<EditorRoots>().0.lock().unwrap().get(&label).cloned().unwrap_or(ws);
                    if let Some(w) = app.get_webview_window(&label) {
                        let _ = w.destroy();
                    }
                    tokio::time::sleep(std::time::Duration::from_millis(500)).await;
                    let _ = open_window(app, ws, None, false).await;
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
mod tests;
