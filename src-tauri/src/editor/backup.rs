//! Cadangan file yang belum disimpan (hot exit, spike 3 dan MVP 1).
//!
//! Halaman editor menulis isi tab yang berubah ke folder data Kova, bukan ke
//! repo, sekitar satu detik setelah mengetik berhenti. Saat jendela dimuat
//! ulang (renderer WebView2 mati, S2) atau dibuka lagi, tab itu kembali
//! dengan isinya. Cadangan dihapus saat file disimpan atau perubahannya dibuang.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use tauri::Manager;

use super::EditorRoots;

#[derive(Serialize, Deserialize, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Backup {
    pub path: String,
    pub text: String,
    pub eol: String,
    pub bom: bool,
    /// Encoding file (MVP 1); cadangan lama tanpa field ini dianggap UTF-8.
    #[serde(default)]
    pub encoding: Option<String>,
    /// mtime file saat dibaca, untuk deteksi konflik saat disimpan nanti.
    pub mtime: Option<u64>,
}

/// Satu folder cadangan per jendela editor (label stabil per folder).
fn dir(window: &tauri::WebviewWindow) -> Result<PathBuf, String> {
    let base = window.app_handle().path().app_data_dir().map_err(|e| e.to_string())?;
    Ok(base.join("editor-backups").join(window.label()))
}

fn hashed(key: &str) -> String {
    use sha2::{Digest, Sha256};
    let h = Sha256::digest(key.as_bytes());
    format!("{}.json", h.iter().take(12).map(|b| format!("{:02x}", b)).collect::<String>())
}

/// Huruf besar diabaikan hanya untuk path Windows, sama dengan `pathKey` di paths.ts.
/// Di Linux `notes.ts` dan `Notes.ts` adalah dua file. Awalan `c-` membuat nama ini tidak
/// mungkin sama dengan `old_name` file lain, yang bisa masih ada di folder yang sama.
fn file_name(path: &str) -> String {
    if path.contains('\\') { old_name(path) } else { format!("c-{}", hashed(path)) }
}

/// Nama sebelum v3.40.5, yang mengabaikan huruf besar di semua OS.
fn old_name(path: &str) -> String {
    hashed(&path.to_lowercase())
}

/// Hapus cadangan bernama lama, hanya bila isinya memang milik `path`.
fn drop_old(d: &Path, path: &str) -> std::io::Result<()> {
    let p = d.join(old_name(path));
    if p == d.join(file_name(path)) || !read(&p).is_some_and(|b| b.path == path) {
        return Ok(());
    }
    std::fs::remove_file(p)
}

fn read(p: &Path) -> Option<Backup> {
    serde_json::from_slice(&std::fs::read(p).ok()?).ok()
}

fn put_in(d: &Path, backup: &Backup) -> Result<(), String> {
    std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
    let data = serde_json::to_vec(backup).map_err(|e| e.to_string())?;
    super::fs::write_atomic(&d.join(file_name(&backup.path)), &data)?;
    // Bila gagal, `list_in` tetap mengutamakan yang baru.
    let _ = drop_old(d, &backup.path);
    Ok(())
}

fn drop_in(d: &Path, path: &str) -> Result<(), String> {
    // Yang lama dulu: kalau gagal di tengah, yang tersisa adalah isi terbaru.
    drop_old(d, path).map_err(|e| e.to_string())?;
    match std::fs::remove_file(d.join(file_name(path))) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.to_string()),
        _ => Ok(()),
    }
}

/// Satu cadangan per file: yang baru, atau yang bernama lama bila yang baru tidak ada atau
/// tidak bisa dibaca.
fn list_in(d: &Path) -> Vec<Backup> {
    let Ok(entries) = std::fs::read_dir(d) else { return vec![] };
    let mut out: Vec<Backup> = entries
        .flatten()
        .filter_map(|e| {
            let b = read(&e.path())?;
            let now = d.join(file_name(&b.path));
            let usable = || read(&now).is_some_and(|n| n.path == b.path);
            (e.path() == now || (e.path() == d.join(old_name(&b.path)) && !usable())).then_some(b)
        })
        .collect();
    out.sort_by(|a, b| a.path.cmp(&b.path));
    out
}

fn check(window: &tauri::WebviewWindow, roots: &EditorRoots, path: &str) -> Result<(), String> {
    let root = roots.root_for(window.label(), path)?;
    super::fs::resolve(&root, path).map(|_| ())
}

#[tauri::command]
pub fn editor_backup_put(window: tauri::WebviewWindow, roots: tauri::State<'_, EditorRoots>, backup: Backup) -> Result<(), String> {
    check(&window, &roots, &backup.path)?;
    put_in(&dir(&window)?, &backup)
}

#[tauri::command]
pub fn editor_backup_drop(window: tauri::WebviewWindow, path: String) -> Result<(), String> {
    drop_in(&dir(&window)?, &path)
}

#[tauri::command]
pub fn editor_backup_list(window: tauri::WebviewWindow, roots: tauri::State<'_, EditorRoots>) -> Result<Vec<Backup>, String> {
    let mut out = list_in(&dir(&window)?);
    out.retain(|b| check(&window, &roots, &b.path).is_ok());
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn backup(path: &str, text: &str) -> Backup {
        Backup { path: path.into(), text: text.into(), eol: "\n".into(), bom: false, encoding: None, mtime: Some(1) }
    }
    fn folder(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("kova-backup-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }
    fn texts(d: &Path) -> Vec<(String, String)> {
        list_in(d).into_iter().map(|b| (b.path, b.text)).collect()
    }
    fn pair(a: &str, b: &str) -> (String, String) {
        (a.into(), b.into())
    }

    #[test]
    fn name_ignores_case_only_for_windows_paths() {
        assert_eq!(file_name("C:\\dev\\A.php"), file_name("c:\\dev\\a.php"));
        assert_ne!(file_name("C:\\dev\\a.php"), file_name("C:\\dev\\b.php"));
        assert_ne!(file_name("/dev/A.php"), file_name("/dev/a.php"));
        // Cadangan Windows dari versi lama tetap ditemukan dengan nama yang sama.
        assert_eq!(file_name("C:\\dev\\A.php"), old_name("C:\\dev\\A.php"));
    }

    /// CR-146-11
    #[test]
    fn files_that_differ_only_in_case_keep_their_own_backup() {
        let d = folder("case");
        put_in(&d, &backup("/p/notes.ts", "lower")).unwrap();
        put_in(&d, &backup("/p/Notes.ts", "upper")).unwrap();
        assert_eq!(texts(&d), [pair("/p/Notes.ts", "upper"), pair("/p/notes.ts", "lower")]);
        drop_in(&d, "/p/Notes.ts").unwrap();
        assert_eq!(texts(&d), [pair("/p/notes.ts", "lower")]);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn backups_from_older_versions_are_read_replaced_and_dropped() {
        let d = folder("old");
        std::fs::create_dir_all(&d).unwrap();
        let old = d.join(old_name("/p/Notes.ts"));
        let write_old = || std::fs::write(&old, serde_json::to_vec(&backup("/p/Notes.ts", "old")).unwrap()).unwrap();
        write_old();
        assert_eq!(texts(&d), [pair("/p/Notes.ts", "old")]);
        put_in(&d, &backup("/p/Notes.ts", "new")).unwrap();
        assert!(!old.exists());
        // Keduanya ada karena yang lama gagal dihapus: yang baru yang dipakai.
        write_old();
        assert_eq!(texts(&d), [pair("/p/Notes.ts", "new")]);
        drop_in(&d, "/p/Notes.ts").unwrap();
        assert!(texts(&d).is_empty());
        put_in(&d, &backup("/p/notes.ts", "other")).unwrap();
        put_in(&d, &backup("/p/Notes.ts", "new")).unwrap();
        drop_in(&d, "/p/Notes.ts").unwrap();
        assert_eq!(texts(&d), [pair("/p/notes.ts", "other")]);
        let _ = std::fs::remove_dir_all(&d);
    }

    /// CR-146-14: nama lama `Notes.ts` tidak boleh dipakai atau dihapus oleh `notes.ts`, dan sebaliknya.
    #[test]
    fn older_backup_of_a_file_that_differs_in_case_is_left_alone() {
        for (owner, other) in [("/p/Notes.ts", "/p/notes.ts"), ("/p/notes.ts", "/p/Notes.ts"), ("/p/Notes.ts", "/p/NOTES.ts")] {
            let d = folder("collide");
            std::fs::create_dir_all(&d).unwrap();
            let old = d.join(old_name(owner));
            std::fs::write(&old, serde_json::to_vec(&backup(owner, "old")).unwrap()).unwrap();
            drop_in(&d, other).unwrap();
            assert_eq!(texts(&d), [pair(owner, "old")]);

            put_in(&d, &backup(other, "new")).unwrap();
            let mut both = [pair(owner, "old"), pair(other, "new")];
            both.sort();
            assert_eq!(texts(&d), both);
            drop_in(&d, other).unwrap();
            assert_eq!(texts(&d), [pair(owner, "old")]);

            // Pemiliknya sendiri memindahkannya ke nama baru.
            put_in(&d, &backup(owner, "newer")).unwrap();
            assert!(!old.exists());
            assert_eq!(texts(&d), [pair(owner, "newer")]);
            let _ = std::fs::remove_dir_all(&d);
        }
    }

    #[test]
    fn older_backup_survives_when_the_new_one_cannot_be_written() {
        let d = folder("fail");
        // Folder di tempat file baru: rename di akhir penulisan gagal.
        std::fs::create_dir_all(d.join(file_name("/p/Notes.ts")).join("x")).unwrap();
        let old = d.join(old_name("/p/Notes.ts"));
        std::fs::write(&old, serde_json::to_vec(&backup("/p/Notes.ts", "old")).unwrap()).unwrap();
        assert!(put_in(&d, &backup("/p/Notes.ts", "new")).is_err());
        assert_eq!(texts(&d), [pair("/p/Notes.ts", "old")]);
        let _ = std::fs::remove_dir_all(&d);
    }

    /// CR-146-16: file baru yang rusak atau milik path lain tidak menyembunyikan cadangan lama.
    #[test]
    fn older_backup_is_listed_when_the_new_one_is_unusable() {
        let d = folder("broken");
        std::fs::create_dir_all(&d).unwrap();
        let json = |path: &str, text: &str| serde_json::to_vec(&backup(path, text)).unwrap();
        std::fs::write(d.join(old_name("/p/Notes.ts")), json("/p/Notes.ts", "old")).unwrap();
        let now = d.join(file_name("/p/Notes.ts"));
        for bad in [b"{\"path\":".to_vec(), json("/p/other.ts", "wrong place")] {
            std::fs::write(&now, bad).unwrap();
            assert_eq!(texts(&d), [pair("/p/Notes.ts", "old")]);
        }
        // Sisa penulisan yang terputus bukan cadangan kedua untuk file yang sama.
        std::fs::write(d.join(".x.json.kova-tmp"), json("/p/Notes.ts", "partial")).unwrap();
        assert_eq!(texts(&d), [pair("/p/Notes.ts", "old")]);
        put_in(&d, &backup("/p/Notes.ts", "new")).unwrap();
        assert_eq!(texts(&d), [pair("/p/Notes.ts", "new")]);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn round_trips_as_json() {
        let b = Backup { path: "a".into(), text: "x\ny".into(), eol: "\r\n".into(), bom: false, encoding: Some("utf-16le".into()), mtime: Some(5) };
        let v: Backup = serde_json::from_slice(&serde_json::to_vec(&b).unwrap()).unwrap();
        assert_eq!(v, b);
    }
}
