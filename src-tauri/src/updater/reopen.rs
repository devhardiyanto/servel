//! Penanda "tampilkan jendela setelah update". Installer menjalankan ulang Kova
//! dengan argumen proses lama, termasuk `--hidden` dari autostart, sehingga
//! tanpa penanda ini Kova kembali tersembunyi di tray setelah Restart now.

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

const FILE: &str = "show-after-update";
/// Penanda yang lebih tua dari ini diabaikan (update gagal atau tidak dijalankan ulang).
const MAX_AGE: Duration = Duration::from_secs(15 * 60);

fn path(dir: &Path) -> PathBuf {
    dir.join(FILE)
}

pub(crate) fn mark(dir: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    std::fs::write(path(dir), b"")
}

pub(crate) fn clear(dir: &Path) {
    let _ = std::fs::remove_file(path(dir));
}

/// Ambil lalu hapus penanda. `true` bila penanda ada dan masih baru.
pub(crate) fn take(dir: &Path, now: SystemTime) -> bool {
    let p = path(dir);
    let fresh = std::fs::metadata(&p)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| now.duration_since(t).ok())
        .is_some_and(|age| age <= MAX_AGE);
    clear(dir);
    fresh
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("kova-reopen-{}-{}", name, std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn marker_is_taken_once() {
        let d = tmp("once");
        assert!(!take(&d, SystemTime::now()), "tanpa penanda");
        mark(&d).unwrap();
        assert!(take(&d, SystemTime::now()));
        assert!(!take(&d, SystemTime::now()), "penanda sudah dihapus");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn old_marker_is_ignored_and_removed() {
        let d = tmp("old");
        mark(&d).unwrap();
        assert!(!take(&d, SystemTime::now() + MAX_AGE + Duration::from_secs(60)));
        assert!(!path(&d).exists());
        let _ = std::fs::remove_dir_all(&d);
    }
}
