//! Operasi file dan folder di Explorer (MVP 1): buat, rename, pindah, salin,
//! hapus ke Recycle Bin, dan undo hapus.
//!
//! Sama dengan `fs`: semua path harus di dalam folder milik jendela. Nama
//! terakhir tidak di-canonicalize, jadi symlink dipindah atau dihapus sebagai
//! link, bukan targetnya. Folder root sendiri tidak bisa dihapus atau di-rename.

use std::path::{Path, PathBuf};

use super::fs::display_path;
use super::EditorRoots;

/// Path entri di dalam `root` (induknya di-canonicalize, nama terakhir tidak).
pub fn resolve_entry(root: &Path, path: &str) -> Result<PathBuf, String> {
    let p = Path::new(path);
    let full = if p.is_absolute() { p.to_path_buf() } else { root.join(p) };
    let name = full.file_name().ok_or("invalid path")?.to_os_string();
    let parent = full.parent().ok_or("invalid path")?;
    let parent = std::fs::canonicalize(parent).map_err(|e| format!("{}: {}", display_path(parent), e))?;
    if !parent.starts_with(root) {
        return Err("path is outside this folder".to_string());
    }
    Ok(parent.join(name))
}

/// Nama file yang sah. Windows menolak karakter tertentu dan titik/spasi di akhir.
pub fn check_name(name: &str) -> Result<(), String> {
    let bad_win = ['<', '>', ':', '"', '|', '?', '*'];
    if name.is_empty() || name.trim().is_empty() {
        return Err("name: a name is required".into());
    }
    if name == "." || name == ".." || name.contains('/') || name.contains('\\') {
        return Err(format!("name: {} is not a valid name", name));
    }
    if name.chars().any(|c| (c as u32) < 32) {
        return Err("name: the name has a control character".into());
    }
    if cfg!(windows) {
        if let Some(c) = name.chars().find(|c| bad_win.contains(c)) {
            return Err(format!("name: Windows does not allow {} in file names", c));
        }
        if name.ends_with('.') || name.ends_with(' ') {
            return Err("name: Windows does not allow a name that ends with a dot or space".into());
        }
    }
    Ok(())
}

fn exists(p: &Path) -> bool {
    std::fs::symlink_metadata(p).is_ok()
}

fn err(e: std::io::Error) -> String {
    match e.kind() {
        std::io::ErrorKind::PermissionDenied => "denied: access denied. Another program may be holding the file.".into(),
        _ => e.to_string(),
    }
}

/// Buat file kosong atau folder. Gagal bila sudah ada.
pub fn create(root: &Path, path: &str, dir: bool) -> Result<String, String> {
    let p = resolve_entry(root, path)?;
    check_name(&p.file_name().unwrap_or_default().to_string_lossy())?;
    if exists(&p) {
        return Err(format!("exists: {} already exists", p.file_name().unwrap_or_default().to_string_lossy()));
    }
    if dir {
        std::fs::create_dir(&p).map_err(err)?;
    } else {
        std::fs::OpenOptions::new().write(true).create_new(true).open(&p).map_err(err)?;
    }
    Ok(display_path(&p))
}

/// Dua path untuk satu file: hanya berbeda huruf besar, dan disknya tidak membedakannya.
/// Bila kedua nama ada di daftar isi folder, keduanya file sendiri (juga hard link).
fn same_file(a: &Path, b: &Path) -> bool {
    if a.to_string_lossy().to_lowercase() != b.to_string_lossy().to_lowercase() {
        return false;
    }
    let listed = |p: &Path| {
        let entries = p.parent().and_then(|d| std::fs::read_dir(d).ok());
        entries.is_some_and(|mut d| d.any(|e| e.is_ok_and(|e| Some(e.file_name().as_os_str()) == p.file_name())))
    };
    if listed(a) && listed(b) {
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let id = |p: &Path| std::fs::symlink_metadata(p).ok().map(|m| (m.dev(), m.ino()));
        id(a) == id(b)
    }
    #[cfg(not(unix))]
    true
}

/// Rename atau pindah. Ganti huruf besar/kecil saja (`a.txt` → `A.txt`) boleh.
pub fn rename(root: &Path, from: &str, to: &str) -> Result<String, String> {
    let src = resolve_entry(root, from)?;
    let dst = resolve_entry(root, to)?;
    if src == root || !exists(&src) {
        return Err(format!("missing: {} no longer exists", display_path(&src)));
    }
    check_name(&dst.file_name().unwrap_or_default().to_string_lossy())?;
    if src == dst {
        return Ok(display_path(&dst));
    }
    if exists(&dst) && !same_file(&src, &dst) {
        return Err(format!("exists: {} already exists there", dst.file_name().unwrap_or_default().to_string_lossy()));
    }
    if src.is_dir() && dst.starts_with(&src) {
        return Err("name: a folder can't be moved into itself".into());
    }
    std::fs::rename(&src, &dst).map_err(err)?;
    Ok(display_path(&dst))
}

/// Nama tujuan yang belum dipakai: `a.txt`, `a copy.txt`, `a copy 2.txt`.
pub fn free_name(dir: &Path, name: &str) -> PathBuf {
    let first = dir.join(name);
    if !exists(&first) {
        return first;
    }
    let (stem, ext) = match name.rfind('.') {
        Some(i) if i > 0 => (&name[..i], &name[i..]),
        _ => (name, ""),
    };
    for n in 1.. {
        let cand = if n == 1 { format!("{} copy{}", stem, ext) } else { format!("{} copy {}{}", stem, n, ext) };
        let p = dir.join(cand);
        if !exists(&p) {
            return p;
        }
    }
    unreachable!()
}

/// Nama "Keep both" saat memindah ke folder yang sudah punya nama itu (canvas
/// F5): `web.php` → `web (1).php`, `web (2).php`, … Folder: `app (1)`.
pub fn keep_both_name(dir: &Path, name: &str, is_dir: bool) -> PathBuf {
    let (stem, ext) = match name.rfind('.') {
        Some(i) if i > 0 && !is_dir => (&name[..i], &name[i..]),
        _ => (name, ""),
    };
    for n in 1..10_000 {
        let p = dir.join(format!("{stem} ({n}){ext}"));
        if !exists(&p) {
            return p;
        }
    }
    dir.join(format!("{stem} ({}){ext}", std::process::id()))
}

/// Ukuran dan waktu ubah untuk dialog nama bentrok.
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EntryInfo {
    pub dir: bool,
    pub size: u64,
    /// Milidetik sejak epoch.
    pub modified: u64,
}

#[tauri::command]
pub fn editor_entry_info(window: tauri::WebviewWindow, roots: tauri::State<'_, EditorRoots>, path: String) -> Result<Option<EntryInfo>, String> {
    let root = roots.root_for(window.label(), &path)?;
    let p = resolve_entry(&root, &path)?;
    let Ok(m) = std::fs::metadata(&p) else { return Ok(None) };
    let modified = m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_millis() as u64).unwrap_or(0);
    Ok(Some(EntryInfo { dir: m.is_dir(), size: if m.is_dir() { 0 } else { m.len() }, modified }))
}

/// Path "Keep both" di `dir` untuk `name`.
#[tauri::command]
pub fn editor_keep_both_path(window: tauri::WebviewWindow, roots: tauri::State<'_, EditorRoots>, dir: String, name: String, is_dir: bool) -> Result<String, String> {
    let root = roots.root_for(window.label(), &dir)?;
    let d = resolve_entry(&root, &dir)?;
    check_name(&name)?;
    Ok(display_path(&keep_both_name(&d, &name, is_dir)))
}

fn copy_tree(src: &Path, dst: &Path) -> std::io::Result<()> {
    let meta = std::fs::symlink_metadata(src)?;
    if meta.is_dir() {
        std::fs::create_dir(dst)?;
        for e in std::fs::read_dir(src)? {
            let e = e?;
            copy_tree(&e.path(), &dst.join(e.file_name()))?;
        }
        Ok(())
    } else {
        std::fs::copy(src, dst).map(|_| ())
    }
}

/// Salin file atau folder ke folder `to_dir` (Ctrl C, Ctrl V di Explorer).
pub fn copy(root: &Path, from: &str, to_dir: &str) -> Result<String, String> {
    let src = resolve_entry(root, from)?;
    let dir = super::fs::resolve(root, to_dir)?;
    if !dir.is_dir() {
        return Err("name: paste into a folder".into());
    }
    if src.is_dir() && dir.starts_with(&src) {
        return Err("name: a folder can't be copied into itself".into());
    }
    let name = src.file_name().ok_or("invalid path")?.to_string_lossy().to_string();
    let dst = free_name(&dir, &name);
    if let Err(e) = copy_tree(&src, &dst) {
        let _ = if dst.is_dir() { std::fs::remove_dir_all(&dst) } else { std::fs::remove_file(&dst) };
        return Err(err(e));
    }
    Ok(display_path(&dst))
}

/// Folder workspace yang memuat kedua path. Pindah/salin antar folder
/// workspace yang berbeda ditolak.
fn same_root(window: &tauri::WebviewWindow, roots: &EditorRoots, a: &str, b: &str) -> Result<PathBuf, String> {
    let ra = roots.root_for(window.label(), a)?;
    let rb = roots.root_for(window.label(), b)?;
    if ra != rb {
        return Err("name: moving between folders of a workspace is not supported yet".into());
    }
    Ok(ra)
}

#[tauri::command]
pub fn editor_create(window: tauri::WebviewWindow, roots: tauri::State<'_, EditorRoots>, path: String, dir: bool) -> Result<String, String> {
    create(&roots.root_for(window.label(), &path)?, &path, dir)
}

#[tauri::command]
pub fn editor_rename(window: tauri::WebviewWindow, roots: tauri::State<'_, EditorRoots>, from: String, to: String) -> Result<String, String> {
    rename(&same_root(&window, &roots, &from, &to)?, &from, &to)
}

#[tauri::command]
pub async fn editor_copy(window: tauri::WebviewWindow, roots: tauri::State<'_, EditorRoots>, from: String, to_dir: String) -> Result<String, String> {
    let root = same_root(&window, &roots, &from, &to_dir)?;
    tokio::task::spawn_blocking(move || copy(&root, &from, &to_dir)).await.map_err(|e| e.to_string())?
}

/// Pindahkan ke Recycle Bin (Windows) atau trash (Linux, macOS).
#[tauri::command]
pub async fn editor_trash(window: tauri::WebviewWindow, roots: tauri::State<'_, EditorRoots>, paths: Vec<String>) -> Result<(), String> {
    let mut list = Vec::new();
    for p in &paths {
        let root = roots.root_for(window.label(), p)?;
        let e = resolve_entry(&root, p)?;
        if e == root {
            return Err("name: the folder itself can't be deleted here".into());
        }
        list.push(e);
    }
    tokio::task::spawn_blocking(move || trash::delete_all(&list).map_err(|e| format!("trash: couldn't move to the Recycle Bin: {}", e)))
        .await
        .map_err(|e| e.to_string())?
}

/// Undo hapus: kembalikan item dari Recycle Bin ke path asalnya (yang terbaru
/// bila ada beberapa). Tidak tersedia di macOS (API Trash tidak mendukung).
#[tauri::command]
pub async fn editor_untrash(window: tauri::WebviewWindow, roots: tauri::State<'_, EditorRoots>, paths: Vec<String>) -> Result<(), String> {
    let mut want = Vec::new();
    for p in &paths {
        let root = roots.root_for(window.label(), p)?;
        want.push(resolve_entry(&root, p)?);
    }
    tokio::task::spawn_blocking(move || restore(&want)).await.map_err(|e| e.to_string())?
}

/// Item Trash terbaru untuk `want`. Tanpa `ignore_case`, `notes.ts` dan `Notes.ts` dua file.
#[cfg_attr(target_os = "macos", allow(dead_code))]
fn newest(items: &[(PathBuf, i64)], want: &Path, ignore_case: bool) -> Option<usize> {
    let same = |p: &Path| p == want || ignore_case && p.to_string_lossy().to_lowercase() == want.to_string_lossy().to_lowercase();
    items.iter().enumerate().filter(|(_, (p, _))| same(p)).max_by_key(|(_, (_, at))| *at).map(|(i, _)| i)
}

#[cfg(any(windows, all(unix, not(target_os = "macos"))))]
fn restore(want: &[PathBuf]) -> Result<(), String> {
    let items = trash::os_limited::list().map_err(|e| format!("trash: {}", e))?;
    let known: Vec<(PathBuf, i64)> = items.iter().map(|i| (i.original_path(), i.time_deleted)).collect();
    let mut picked = Vec::new();
    for w in want {
        if exists(w) {
            return Err(format!("exists: {} already exists again", display_path(w)));
        }
        match newest(&known, w, cfg!(windows)) {
            Some(i) => picked.push(items[i].clone()),
            None => return Err(format!("missing: {} is not in the Recycle Bin anymore", display_path(w))),
        }
    }
    trash::os_limited::restore_all(picked).map_err(|e| format!("trash: couldn't restore: {}", e))
}

#[cfg(not(any(windows, all(unix, not(target_os = "macos")))))]
fn restore(_want: &[PathBuf]) -> Result<(), String> {
    Err("trash: restore it from the Trash in Finder".into())
}

#[cfg(test)]
mod tests;
