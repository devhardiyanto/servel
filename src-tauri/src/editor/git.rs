//! Status git untuk Explorer (KE1 K1): huruf M, U, D di kanan nama file dan
//! file dari `.gitignore` yang diredupkan.
//!
//! Per folder jendela: `git rev-parse --show-prefix` (sekaligus mengenali
//! folder yang bukan repo), lalu `git status --porcelain=v1 -z --ignored`
//! dibatasi ke folder itu. Path dari git relatif ke root repo; prefix folder
//! dibuang lalu digabung dengan path folder supaya cocok dengan Explorer.

use serde::Serialize;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use super::fs::display_path;
use super::EditorRoots;

/// Satu baris status: path relatif ke root repo (pemisah `/`), tanpa `/` akhir.
#[derive(Serialize, Debug, PartialEq, Clone)]
pub struct Entry {
    pub path: String,
    /// `M` diubah, `U` belum dilacak, `A` ditambah, `D` dihapus, `R` di-rename,
    /// `C` konflik, `I` diabaikan (.gitignore).
    pub status: char,
    /// Git meringkas folder belum dilacak atau diabaikan sebagai `folder/`.
    pub dir: bool,
}

/// Huruf status dari kolom XY porcelain v1.
pub fn status_letter(x: char, y: char) -> Option<char> {
    match (x, y) {
        ('?', '?') => return Some('U'),
        ('!', '!') => return Some('I'),
        ('D', 'D') | ('A', 'U') | ('U', 'D') | ('U', 'A') | ('D', 'U') | ('A', 'A') | ('U', 'U') => return Some('C'),
        _ => {}
    }
    if x == 'R' || y == 'R' {
        Some('R')
    } else if x == 'D' || y == 'D' {
        Some('D')
    } else if x == 'A' || x == 'C' {
        Some('A')
    } else if matches!(x, 'M' | 'T') || matches!(y, 'M' | 'T') {
        Some('M')
    } else {
        None
    }
}

/// Parse keluaran `git status --porcelain=v1 -z`. Rename dan copy punya
/// field kedua (path asal) yang dilewati.
pub fn parse_porcelain(out: &[u8]) -> Vec<Entry> {
    let text = String::from_utf8_lossy(out);
    let mut fields = text.split('\0');
    let mut list = Vec::new();
    while let Some(f) = fields.next() {
        if f.len() < 4 {
            continue;
        }
        let mut cs = f.chars();
        let (x, y) = (cs.next().unwrap_or(' '), cs.next().unwrap_or(' '));
        let raw = &f[3..];
        if x == 'R' || x == 'C' || y == 'R' || y == 'C' {
            fields.next();
        }
        let Some(status) = status_letter(x, y) else { continue };
        let dir = raw.ends_with('/');
        let path = raw.trim_end_matches('/').to_string();
        if path.is_empty() {
            continue;
        }
        list.push(Entry { path, status, dir });
    }
    list
}

/// Buang prefix folder (keluaran `--show-prefix`, mis. `apps/web/`). Path di
/// luar folder dibuang.
pub fn strip_prefix(list: Vec<Entry>, prefix: &str) -> Vec<Entry> {
    if prefix.is_empty() {
        return list;
    }
    list.into_iter()
        .filter_map(|mut e| {
            let rest = e.path.strip_prefix(prefix)?.to_string();
            if rest.is_empty() {
                return None;
            }
            e.path = rest;
            Some(e)
        })
        .collect()
}

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct FileStatus {
    pub path: String,
    pub status: char,
    pub dir: bool,
}

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct FolderStatus {
    pub folder: String,
    /// `ok`, `no-git` (git tidak ada di PATH), `not-repo`, atau `error`.
    pub state: &'static str,
    pub message: String,
    pub files: Vec<FileStatus>,
}

enum Run {
    Ok(Vec<u8>),
    Failed(String),
    Missing,
}

async fn git(dir: &Path, args: &[&str]) -> Run {
    let mut cmd = crate::commands::util::silent_command("git");
    cmd.arg("-C").arg(dir).args(args).stdout(Stdio::piped()).stderr(Stdio::piped()).stdin(Stdio::null());
    let out = match tokio::time::timeout(Duration::from_secs(15), cmd.output()).await {
        Err(_) => return Run::Failed("git status took longer than 15 seconds".into()),
        Ok(Err(e)) if e.kind() == std::io::ErrorKind::NotFound => return Run::Missing,
        Ok(Err(e)) => return Run::Failed(e.to_string()),
        Ok(Ok(o)) => o,
    };
    if out.status.success() {
        Run::Ok(out.stdout)
    } else {
        Run::Failed(String::from_utf8_lossy(&out.stderr).trim().to_string())
    }
}

fn join_rel(folder: &Path, rel: &str) -> String {
    let mut p = PathBuf::from(folder);
    for part in rel.split('/') {
        p.push(part);
    }
    display_path(&p)
}

async fn folder_status(folder: &Path) -> FolderStatus {
    let name = display_path(folder);
    let fail = |state: &'static str, message: String| FolderStatus { folder: name.clone(), state, message, files: Vec::new() };
    let prefix = match git(folder, &["rev-parse", "--show-prefix"]).await {
        Run::Missing => return fail("no-git", "git was not found on PATH".into()),
        Run::Failed(e) if e.to_lowercase().contains("not a git repository") => return fail("not-repo", String::new()),
        Run::Failed(e) => return fail("error", e),
        Run::Ok(o) => String::from_utf8_lossy(&o).trim().to_string(),
    };
    let out = match git(folder, &["status", "--porcelain=v1", "-z", "--ignored", "--untracked-files=normal", "--", "."]).await {
        Run::Ok(o) => o,
        Run::Missing => return fail("no-git", "git was not found on PATH".into()),
        Run::Failed(e) => return fail("error", e),
    };
    let files = strip_prefix(parse_porcelain(&out), &prefix)
        .into_iter()
        .map(|e| FileStatus { path: join_rel(folder, &e.path), status: e.status, dir: e.dir })
        .collect();
    FolderStatus { folder: name, state: "ok", message: String::new(), files }
}

/// Status git semua folder jendela ini.
#[tauri::command]
pub async fn editor_git_status(window: tauri::WebviewWindow, roots: tauri::State<'_, EditorRoots>) -> Result<Vec<FolderStatus>, String> {
    let folders = roots.folders(window.label())?;
    let mut out = Vec::new();
    for f in &folders {
        out.push(folder_status(f).await);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn e(path: &str, status: char, dir: bool) -> Entry {
        Entry { path: path.into(), status, dir }
    }

    #[test]
    fn letters() {
        assert_eq!(status_letter(' ', 'M'), Some('M'));
        assert_eq!(status_letter('M', ' '), Some('M'));
        assert_eq!(status_letter('M', 'M'), Some('M'));
        assert_eq!(status_letter(' ', 'T'), Some('M'));
        assert_eq!(status_letter('A', ' '), Some('A'));
        assert_eq!(status_letter('A', 'M'), Some('A'));
        assert_eq!(status_letter(' ', 'D'), Some('D'));
        assert_eq!(status_letter('D', ' '), Some('D'));
        assert_eq!(status_letter('R', ' '), Some('R'));
        assert_eq!(status_letter('?', '?'), Some('U'));
        assert_eq!(status_letter('!', '!'), Some('I'));
        assert_eq!(status_letter('U', 'U'), Some('C'));
        assert_eq!(status_letter('A', 'A'), Some('C'));
        assert_eq!(status_letter(' ', ' '), None);
    }

    #[test]
    fn parses_porcelain_z() {
        let out = b" M app/Http/Controllers/InvoiceController.php\0?? scratch.php\0!! vendor/\0!! .env\0 D old.php\0";
        assert_eq!(
            parse_porcelain(out),
            vec![
                e("app/Http/Controllers/InvoiceController.php", 'M', false),
                e("scratch.php", 'U', false),
                e("vendor", 'I', true),
                e(".env", 'I', false),
                e("old.php", 'D', false),
            ]
        );
    }

    #[test]
    fn rename_skips_source_path() {
        let out = b"R  routes/api.php\0routes/old.php\0 M web.php\0";
        assert_eq!(parse_porcelain(out), vec![e("routes/api.php", 'R', false), e("web.php", 'M', false)]);
    }

    #[test]
    fn copy_counts_as_added() {
        let out = b"C  b.txt\0a.txt\0";
        assert_eq!(parse_porcelain(out), vec![e("b.txt", 'A', false)]);
    }

    #[test]
    fn names_with_spaces_and_unicode() {
        let out = "?? docs/read me.md\0 M caf\u{e9}.txt\0".as_bytes();
        assert_eq!(parse_porcelain(out), vec![e("docs/read me.md", 'U', false), e("caf\u{e9}.txt", 'M', false)]);
    }

    #[test]
    fn empty_and_garbage() {
        assert!(parse_porcelain(b"").is_empty());
        assert!(parse_porcelain(b"\0\0xx\0").is_empty());
    }

    #[test]
    fn untracked_folder() {
        assert_eq!(parse_porcelain(b"?? storage/new/\0"), vec![e("storage/new", 'U', true)]);
    }

    #[test]
    fn strips_folder_prefix() {
        let list = vec![e("apps/web/a.ts", 'M', false), e("apps/api/b.ts", 'M', false), e("apps/web/", 'U', true)];
        assert_eq!(strip_prefix(list.clone(), "apps/web/"), vec![e("a.ts", 'M', false)]);
        assert_eq!(strip_prefix(list.clone(), ""), list);
    }

    #[test]
    fn joins_relative_path() {
        let got = join_rel(Path::new("/home/dev/acme-api"), "app/Models/Invoice.php");
        let want = display_path(&Path::new("/home/dev/acme-api").join("app").join("Models").join("Invoice.php"));
        assert_eq!(got, want);
    }
}
