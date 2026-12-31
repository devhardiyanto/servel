//! Recent di menu Open… (canvas S1, S3) dan jendela editor yang terbuka
//! (S5: tombol Open menjadi Show window).
//!
//! Recent disimpan di `<folder data Kova>/editor-recent.json`: folder dan
//! workspace yang pernah dibuka di Kova Editor, terbaru dulu. Item yang
//! foldernya hilang tetap tampil (ditandai) supaya bisa dihapus.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Manager};

use super::{fs, EditorRoots};

const FILE: &str = "editor-recent.json";
pub const MAX: usize = 15;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    pub name: String,
    pub folders: Vec<String>,
    /// `true` = workspace (beberapa folder atau dari grup/`.code-workspace`).
    pub workspace: bool,
    /// Detik sejak epoch.
    pub opened_at: u64,
    /// `.code-workspace` asalnya, supaya setting di file itu tetap dipakai.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
}

impl Entry {
    /// Kunci unik: folder, huruf kecil, terurut.
    pub fn key(&self) -> String {
        key_of(&self.folders)
    }
}

pub fn key_of(folders: &[String]) -> String {
    let mut k: Vec<String> = folders.iter().map(|f| f.replace('\\', "/").trim_end_matches('/').to_lowercase()).collect();
    k.sort();
    k.join("|")
}

/// Tambahkan di depan; entri dengan folder yang sama diganti; dibatasi [`MAX`].
pub fn push(list: &mut Vec<Entry>, e: Entry) {
    let key = e.key();
    list.retain(|x| x.key() != key);
    list.insert(0, e);
    list.truncate(MAX);
}

fn path(app: &AppHandle) -> Option<PathBuf> {
    app.path().app_data_dir().ok().map(|d| d.join(FILE))
}

pub fn load(app: &AppHandle) -> Vec<Entry> {
    path(app)
        .and_then(|p| std::fs::read_to_string(p).ok())
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

fn save(app: &AppHandle, list: &[Entry]) {
    let Some(p) = path(app) else { return };
    if let Some(dir) = p.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Ok(text) = serde_json::to_string_pretty(list) {
        let tmp = p.with_extension("json.tmp");
        if std::fs::write(&tmp, text).is_ok() {
            let _ = std::fs::rename(&tmp, &p);
        }
    }
}

/// Dicatat setiap jendela editor dibuka.
pub fn record(app: &AppHandle, ws: &super::Workspace) {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let mut list = load(app);
    push(
        &mut list,
        Entry {
            name: ws.name.clone(),
            folders: ws.folders.iter().map(|f| fs::display_path(f)).collect(),
            workspace: !ws.single,
            opened_at: now,
            source: ws.source.as_deref().map(fs::display_path),
        },
    );
    save(app, &list);
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecentView {
    pub key: String,
    pub name: String,
    pub folders: Vec<String>,
    pub workspace: bool,
    /// Semua folder masih ada.
    pub exists: bool,
    /// Folder (bukan workspace) yang bukan project Kova.
    pub in_kova: bool,
    /// Jendela editor untuk item ini sedang terbuka.
    pub open: bool,
    pub source: Option<String>,
}

fn same_path(a: &str, b: &str) -> bool {
    let n = |s: &str| s.replace('\\', "/").trim_end_matches('/').to_lowercase();
    n(a) == n(b)
}

#[tauri::command]
pub fn editor_recent(app: AppHandle) -> Vec<RecentView> {
    let projects: Vec<String> = crate::commands::config::load_config(&app)
        .map(|c| c.projects.into_iter().map(|p| p.path).filter(|p| !p.is_empty()).collect())
        .unwrap_or_default();
    let open = open_keys(&app);
    load(&app)
        .into_iter()
        .map(|e| RecentView {
            key: e.key(),
            exists: e.folders.iter().all(|f| Path::new(f).is_dir()),
            in_kova: e.workspace || e.folders.iter().all(|f| projects.iter().any(|p| same_path(p, f))),
            open: open.contains(&e.key()),
            name: e.name,
            folders: e.folders,
            workspace: e.workspace,
            // File yang sudah dihapus: file asalnya dicari lagi dari folder saat dibuka.
            source: e.source.filter(|s| Path::new(s).is_file()),
        })
        .collect()
}

#[tauri::command]
pub fn editor_recent_remove(app: AppHandle, key: String) {
    let mut list = load(&app);
    list.retain(|e| e.key() != key);
    save(&app, &list);
}

/// Kunci folder tiap jendela editor yang terbuka.
fn open_keys(app: &AppHandle) -> Vec<String> {
    app.try_state::<EditorRoots>()
        .map(|r| {
            r.0.lock()
                .unwrap()
                .values()
                .map(|ws| key_of(&ws.folders.iter().map(|f| fs::display_path(f)).collect::<Vec<_>>()))
                .collect()
        })
        .unwrap_or_default()
}

/// Jendela editor yang terbuka: folder-foldernya. Untuk tombol Show window
/// di Projects (S5): folder yang menjadi anggota jendela mana pun dianggap terbuka.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OpenWindow {
    pub name: String,
    pub folders: Vec<String>,
    pub single: bool,
}

#[tauri::command]
pub fn editor_open_windows(app: AppHandle) -> Vec<OpenWindow> {
    app.try_state::<EditorRoots>()
        .map(|r| {
            r.0.lock()
                .unwrap()
                .values()
                .map(|ws| OpenWindow {
                    name: ws.name.clone(),
                    folders: ws.folders.iter().map(|f| fs::display_path(f)).collect(),
                    single: ws.single,
                })
                .collect()
        })
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn e(name: &str, folders: &[&str]) -> Entry {
        Entry { name: name.into(), folders: folders.iter().map(|s| s.to_string()).collect(), workspace: folders.len() > 1, opened_at: 0, source: None }
    }

    #[test]
    fn newest_first_without_duplicates() {
        let mut l = Vec::new();
        push(&mut l, e("shop-api", &[r"C:\dev\shop-api"]));
        push(&mut l, e("acme", &["/dev/a", "/dev/b"]));
        push(&mut l, e("shop-api", &["c:/dev/shop-api/"]));
        assert_eq!(l.len(), 2);
        assert_eq!(l[0].name, "shop-api");
        // Urutan folder workspace tidak membuat entri baru.
        push(&mut l, e("acme", &["/dev/b", "/dev/a"]));
        assert_eq!(l.len(), 2);
        assert_eq!(l[0].name, "acme");
    }

    #[test]
    fn older_entries_without_a_source_are_read() {
        let old: Entry = serde_json::from_str(r#"{"name":"acme","folders":["/dev/a"],"workspace":false,"openedAt":1}"#).unwrap();
        assert_eq!(old.source, None);
        assert!(!serde_json::to_string(&old).unwrap().contains("source"));
    }

    #[test]
    fn capped() {
        let mut l = Vec::new();
        for i in 0..(MAX + 5) {
            push(&mut l, e(&format!("p{i}"), &[&format!("/dev/p{i}")]));
        }
        assert_eq!(l.len(), MAX);
        assert_eq!(l[0].name, format!("p{}", MAX + 4));
    }
}

// S3, S4: perubahan config dikerjakan jendela utama; editor hanya meneruskan.

/// Folder jendela ini yang bukan project Kova (untuk banner S3).
#[tauri::command]
pub fn editor_not_in_kova(app: AppHandle, window: tauri::WebviewWindow) -> Vec<String> {
    let projects: Vec<String> = crate::commands::config::load_config(&app)
        .map(|c| c.projects.into_iter().map(|p| p.path).filter(|p| !p.is_empty()).collect())
        .unwrap_or_default();
    let folders = app
        .state::<EditorRoots>()
        .0
        .lock()
        .unwrap()
        .get(window.label())
        .map(|w| w.folders.iter().map(|f| fs::display_path(f)).collect::<Vec<_>>())
        .unwrap_or_default();
    folders.into_iter().filter(|f| !projects.iter().any(|p| same_path(p, f))).collect()
}

fn show_main(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
    }
}

/// Add to Kova: jendela utama membuka Add project dengan folder ini.
#[tauri::command]
pub fn editor_add_to_kova(app: AppHandle, path: String) {
    use tauri::Emitter;
    show_main(&app);
    let _ = app.emit_to("main", "kova-add-project", serde_json::json!({ "path": path }));
}

/// Make a workspace (S4): jendela utama membuat grup `name` dari `folders`
/// (folder yang belum jadi project ditambahkan dengan hasil deteksi), lalu
/// membuka workspace dan menutup jendela satu folder ini.
#[tauri::command]
pub fn editor_make_workspace(app: AppHandle, name: String, folders: Vec<String>) -> Result<(), String> {
    use tauri::Emitter;
    let name = name.trim().to_string();
    if name.is_empty() {
        return Err("Enter a workspace name.".into());
    }
    if folders.len() < 2 {
        return Err("Pick a second folder.".into());
    }
    app.emit_to("main", "kova-make-workspace", serde_json::json!({ "name": name, "folders": folders }))
        .map_err(|e| e.to_string())
}

/// Tutup jendela editor satu folder untuk `folder` (setelah folder itu
/// pindah ke jendela workspace).
#[tauri::command]
pub fn editor_close_folder(app: AppHandle, folder: String) {
    let label = app
        .state::<EditorRoots>()
        .0
        .lock()
        .unwrap()
        .iter()
        .find(|(_, w)| w.single && w.folders.iter().any(|f| same_path(&fs::display_path(f), &folder)))
        .map(|(l, _)| l.clone());
    if let Some(w) = label.and_then(|l| app.get_webview_window(&l)) {
        let _ = w.close();
    }
}
