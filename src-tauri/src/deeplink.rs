//! Link `kova://open?file=<path>&line=<n>` (canvas NC2–NC4).
//!
//! Halaman error Laravel menulis link file memakai `config('app.editor')`;
//! nama editor yang tidak dikenal Laravel menjadi `<nama>://open?file=..&line=..`.
//! Provider Inspector milik Kova mengisi `app.editor = kova` bila project belum
//! mengaturnya, jadi file project tidak diubah.
//!
//! Klik link → OS menjalankan `kova "<url>"` → proses itu meneruskan URL ke
//! Kova yang sedang berjalan lewat kanal kontrol (`control.rs`) → file dibuka
//! di Kova Editor pada barisnya. Hanya file di dalam folder project yang
//! terdaftar di Kova yang dibuka; selain itu ditolak dengan pesan di UI.

use serde::Serialize;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Emitter, Manager};

/// Hasil parse link.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenLink {
    pub file: String,
    pub line: Option<u32>,
}

fn hex(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

/// Percent-decoding. `+` dibiarkan: path Windows dan Linux boleh memuatnya.
fn decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(h), Some(l)) = (hex(bytes[i + 1]), hex(bytes[i + 2])) {
                out.push(h * 16 + l);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// `kova://open?file=..&line=..`. Path dari Laravel tidak di-encode (dan bisa
/// memuat `&` di nama folder), jadi `line` dicari dari belakang.
pub fn parse(url: &str) -> Option<OpenLink> {
    let rest = url.trim().strip_prefix("kova://")?;
    let rest = rest.strip_prefix("open").map(|r| r.trim_start_matches('/'))?;
    let query = rest.strip_prefix('?')?;
    let (file_part, line) = match query.rfind("&line=") {
        Some(i) => (&query[..i], query[i + 6..].trim().parse::<u32>().ok()),
        None => (query, None),
    };
    let file = decode(file_part.strip_prefix("file=")?);
    if file.trim().is_empty() {
        return None;
    }
    Some(OpenLink { file, line: line.filter(|l| *l > 0) })
}

/// Folder project terdaftar yang memuat `file` (keduanya dinormalkan).
pub fn owning_project(file: &Path, roots: &[String]) -> Option<PathBuf> {
    let file = std::fs::canonicalize(file).ok()?;
    roots
        .iter()
        .filter(|r| !r.is_empty())
        .filter_map(|r| std::fs::canonicalize(r).ok())
        .filter(|root| file.starts_with(root))
        .max_by_key(|root| root.as_os_str().len())
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Refused {
    pub path: String,
    pub reason: String,
}

fn show_main(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
    }
}

fn refuse(app: &AppHandle, path: &str, reason: &str) {
    show_main(app);
    let _ = app.emit("kova-link-refused", Refused { path: path.to_string(), reason: reason.to_string() });
}

/// Buka link di Kova yang sedang berjalan.
pub async fn handle(app: &AppHandle, url: &str) -> Result<(), String> {
    let Some(link) = parse(url) else {
        refuse(app, url, "This kova:// link is not one Kova understands.");
        return Err("unknown link".into());
    };
    let roots: Vec<String> = crate::commands::config::load_config(app)
        .map(|c| c.projects.into_iter().map(|p| p.path).collect())
        .unwrap_or_default();
    let path = PathBuf::from(&link.file);
    if !path.is_file() {
        refuse(app, &link.file, "The file does not exist on this PC.");
        return Err("missing file".into());
    }
    let Some(root) = owning_project(&path, &roots) else {
        refuse(app, &link.file, "Links from the browser only open files inside a project folder in Kova.");
        return Err("outside projects".into());
    };
    let file = std::fs::canonicalize(&path).map_err(|e| e.to_string())?;
    let shown = |p: &Path| crate::editor::fs::display_path(p);
    // Baris info di editor (NC3): error terbaru di Laravel log yang menunjuk baris ini.
    let note = {
        let (root, raw, line) = (root.clone(), link.file.clone(), link.line);
        tauri::async_runtime::spawn_blocking(move || crate::laravel_log::note_in(&root, &raw, line))
            .await
            .ok()
            .flatten()
    };
    crate::editor::editor_open(app.clone(), shown(&root), Some(shown(&file)), link.line, Some("link".into()), note)
        .await
        .map(|_| ())
}

/// URL `kova://` di argumen program (diberikan OS saat link diklik).
pub fn url_from_args(args: impl Iterator<Item = String>) -> Option<String> {
    args.skip(1).find(|a| a.starts_with("kova://"))
}

/// Daftarkan Kova sebagai pembuka `kova://` untuk pengguna ini. Tanpa hak
/// admin; aman dijalankan tiap start.
pub async fn register() {
    let Ok(exe) = std::env::current_exe() else { return };
    let exe = exe.to_string_lossy().into_owned();
    #[cfg(target_os = "windows")]
    {
        let key = r"HKCU\Software\Classes\kova";
        let cmd = format!("\"{}\" \"%1\"", exe);
        let runs: [Vec<String>; 3] = [
            vec!["add".into(), key.into(), "/ve".into(), "/d".into(), "URL:Kova".into(), "/f".into()],
            vec!["add".into(), key.into(), "/v".into(), "URL Protocol".into(), "/d".into(), String::new(), "/f".into()],
            vec!["add".into(), format!(r"{}\shell\open\command", key), "/ve".into(), "/d".into(), cmd, "/f".into()],
        ];
        for args in runs {
            let _ = crate::commands::util::silent_command("reg").args(&args).status().await;
        }
    }
    #[cfg(target_os = "linux")]
    {
        let Some(home) = std::env::var_os("HOME") else { return };
        let dir = PathBuf::from(home).join(".local/share/applications");
        if std::fs::create_dir_all(&dir).is_err() {
            return;
        }
        let desktop = format!(
            "[Desktop Entry]\nType=Application\nName=Kova link handler\nExec=\"{}\" %u\nNoDisplay=true\nMimeType=x-scheme-handler/kova;\n",
            exe.replace('"', "\\\"")
        );
        if std::fs::write(dir.join("kova-url.desktop"), desktop).is_ok() {
            let _ = crate::commands::util::silent_command("xdg-mime")
                .args(["default", "kova-url.desktop", "x-scheme-handler/kova"])
                .status()
                .await;
        }
    }
    let _ = exe;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_laravel_links() {
        let l = parse(r"kova://open?file=C:\Users\dev\code\acme-shop\app\Http\Controllers\InvoiceController.php&line=42").unwrap();
        assert_eq!(l.file, r"C:\Users\dev\code\acme-shop\app\Http\Controllers\InvoiceController.php");
        assert_eq!(l.line, Some(42));
        let l = parse("kova://open?file=/home/dev/code/acme%20shop/routes/web.php&line=7").unwrap();
        assert_eq!(l.file, "/home/dev/code/acme shop/routes/web.php");
        let l = parse("kova://open/?file=/home/dev/a&b/x.php&line=3").unwrap();
        assert_eq!(l.file, "/home/dev/a&b/x.php", "& di path tidak memotong file");
        assert_eq!(parse("kova://open?file=/x.php").unwrap().line, None);
        assert!(parse("kova://evil?file=/x").is_none());
        assert!(parse("vscode://file/x").is_none());
        assert!(parse("kova://open?file=&line=1").is_none());
    }

    #[test]
    fn only_files_inside_a_project_are_opened() {
        let base = std::env::temp_dir().join(format!("kova-deeplink-{}", std::process::id()));
        let proj = base.join("acme-shop");
        std::fs::create_dir_all(proj.join("app")).unwrap();
        std::fs::write(proj.join("app/a.php"), "<?php").unwrap();
        std::fs::write(base.join("hosts"), "x").unwrap();
        let roots = vec![proj.to_string_lossy().into_owned(), String::new()];
        assert!(owning_project(&proj.join("app/a.php"), &roots).is_some());
        assert!(owning_project(&base.join("hosts"), &roots).is_none());
        // ../ tidak lolos: path dinormalkan dulu.
        assert!(owning_project(&proj.join("app/../../hosts"), &roots).is_none());
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn finds_the_url_argument() {
        let args = vec!["kova.exe".to_string(), "--hidden".into(), "kova://open?file=/a&line=1".into()];
        assert_eq!(url_from_args(args.into_iter()).as_deref(), Some("kova://open?file=/a&line=1"));
        assert_eq!(url_from_args(vec!["kova".to_string()].into_iter()), None);
    }
}
