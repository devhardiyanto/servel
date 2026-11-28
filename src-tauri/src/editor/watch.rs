//! Watcher file untuk Kova Editor (MVP 1): Explorer dan tab terbuka ikut
//! berubah saat file diubah dari luar (terminal, git, program lain).
//!
//! Event dikumpulkan lalu dikirim per 200 ms sebagai daftar path. `.git`,
//! `node_modules`, dan `vendor` tidak diawasi: di Linux (inotify, satu watch
//! per folder) folder itu tidak didaftarkan sama sekali; di Windows dan macOS
//! watcher rekursif dan event dari folder itu dibuang.

use notify::{RecursiveMode, Watcher};
use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;
use tauri::ipc::Channel;
use tauri::Manager;

use super::EditorRoots;

/// Folder yang tidak diawasi (biaya watcher), tetap tampil di Explorer.
pub const SKIP: [&str; 3] = [".git", "node_modules", "vendor"];
/// Batas folder yang didaftarkan di Linux.
#[cfg(target_os = "linux")]
const MAX_DIRS: usize = 8000;

#[derive(Default)]
pub struct Watchers(Mutex<HashMap<String, notify::RecommendedWatcher>>);

/// Path yang tidak perlu dilaporkan: folder yang dilewati dan file sementara simpan atomik.
pub fn skipped(root: &Path, p: &Path) -> bool {
    let rel = p.strip_prefix(root).unwrap_or(p);
    if rel.components().any(|c| SKIP.iter().any(|s| c.as_os_str() == *s)) {
        return true;
    }
    p.file_name().is_some_and(|n| n.to_string_lossy().ends_with(".kova-tmp"))
}

#[cfg(target_os = "linux")]
fn add_tree(w: &mut notify::RecommendedWatcher, dir: &Path, root: &Path) {
    let walker = ignore::WalkBuilder::new(dir)
        .hidden(false)
        .filter_entry(|e| !SKIP.iter().any(|s| e.file_name() == *s))
        .build();
    let mut n = 0;
    for e in walker.flatten() {
        if e.file_type().is_some_and(|t| t.is_dir()) && !skipped(root, e.path()) {
            let _ = w.watch(e.path(), RecursiveMode::NonRecursive);
            n += 1;
            if n >= MAX_DIRS {
                break;
            }
        }
    }
}

/// Mulai mengawasi folder jendela ini. `on_change` menerima daftar path yang
/// berubah (dibuat, diubah, dihapus, di-rename).
#[tauri::command]
pub fn editor_watch(
    window: tauri::WebviewWindow,
    roots: tauri::State<'_, EditorRoots>,
    watchers: tauri::State<'_, Watchers>,
    on_change: Channel<Vec<String>>,
) -> Result<(), String> {
    let folders = roots.folders(window.label())?;
    let (tx, rx) = std::sync::mpsc::channel::<notify::Event>();
    let mut w = notify::recommended_watcher(move |res: notify::Result<notify::Event>| {
        if let Ok(ev) = res {
            let _ = tx.send(ev);
        }
    })
    .map_err(|e| format!("watcher: {}", e))?;
    for root in &folders {
        #[cfg(target_os = "linux")]
        add_tree(&mut w, root, root);
        #[cfg(not(target_os = "linux"))]
        w.watch(root, RecursiveMode::Recursive).map_err(|e| format!("watcher: {}", e))?;
    }

    let app = window.app_handle().clone();
    let label = window.label().to_string();
    let roots_of = folders.clone();
    // Folder workspace yang memuat path (untuk menilai folder yang dilewati).
    let root_of = move |p: &Path| roots_of.iter().find(|r| p.starts_with(r)).cloned().unwrap_or_else(|| roots_of[0].clone());
    std::thread::spawn(move || {
        // Selesai saat watcher di-drop (pengirim ikut di-drop).
        while let Ok(first) = rx.recv() {
            let mut batch: Vec<notify::Event> = vec![first];
            let until = std::time::Instant::now() + Duration::from_millis(200);
            while let Some(left) = until.checked_duration_since(std::time::Instant::now()) {
                match rx.recv_timeout(left) {
                    Ok(e) => batch.push(e),
                    Err(_) => break,
                }
            }
            let mut paths = BTreeSet::new();
            let mut new_dirs: Vec<PathBuf> = Vec::new();
            for ev in batch {
                if matches!(ev.kind, notify::EventKind::Access(_)) {
                    continue;
                }
                for p in ev.paths {
                    let r = root_of(&p);
                    if skipped(&r, &p) {
                        continue;
                    }
                    if matches!(ev.kind, notify::EventKind::Create(_)) && p.is_dir() {
                        new_dirs.push(p.clone());
                    }
                    paths.insert(super::fs::display_path(&p));
                }
            }
            #[cfg(target_os = "linux")]
            if !new_dirs.is_empty() {
                if let Some(ws) = app.try_state::<Watchers>() {
                    if let Some(w) = ws.0.lock().unwrap().get_mut(&label) {
                        for d in &new_dirs {
                            add_tree(w, d, &root_of(d));
                        }
                    }
                }
            }
            #[cfg(not(target_os = "linux"))]
            let _ = (&new_dirs, &app, &label);
            if !paths.is_empty() && on_change.send(paths.into_iter().collect()).is_err() {
                break;
            }
        }
    });
    watchers.0.lock().unwrap().insert(window.label().to_string(), w);
    Ok(())
}

/// Hentikan watcher jendela yang ditutup.
pub fn stop_window(app: &tauri::AppHandle, label: &str) {
    if let Some(ws) = app.try_state::<Watchers>() {
        ws.0.lock().unwrap().remove(label);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skips_heavy_folders_and_temp_files() {
        let root = Path::new("/home/dev/shop-api");
        assert!(skipped(root, &root.join("node_modules/x/index.js")));
        assert!(skipped(root, &root.join("vendor/autoload.php")));
        assert!(skipped(root, &root.join(".git/HEAD")));
        assert!(skipped(root, &root.join("app/.User.php.kova-tmp")));
        assert!(!skipped(root, &root.join("app/User.php")));
        assert!(!skipped(root, &root.join("app/vendors.php")));
    }

    /// Watcher sungguhan: file baru di folder sementara dilaporkan.
    #[test]
    fn reports_a_new_file() {
        let dir = std::env::temp_dir().join(format!("kova-watch-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("src")).unwrap();
        let root = std::fs::canonicalize(&dir).unwrap();
        let (tx, rx) = std::sync::mpsc::channel();
        let mut w = notify::recommended_watcher(move |res: notify::Result<notify::Event>| {
            if let Ok(ev) = res {
                let _ = tx.send(ev);
            }
        })
        .unwrap();
        #[cfg(target_os = "linux")]
        add_tree(&mut w, &root, &root);
        #[cfg(not(target_os = "linux"))]
        w.watch(&root, RecursiveMode::Recursive).unwrap();
        std::fs::write(root.join("src/a.txt"), "x").unwrap();
        let mut seen = false;
        while let Ok(ev) = rx.recv_timeout(Duration::from_secs(3)) {
            if ev.paths.iter().any(|p| p.ends_with("src/a.txt")) {
                seen = true;
                break;
            }
        }
        drop(w);
        let _ = std::fs::remove_dir_all(&dir);
        assert!(seen);
    }
}
