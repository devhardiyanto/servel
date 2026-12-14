//! Laravel log (canvas NC1): baca `storage/logs/laravel.log` (atau file harian
//! terbaru `laravel-YYYY-MM-DD.log`) dari belakang, gabungkan baris stack trace
//! ke entrinya, dan pisahkan frame milik project dari frame vendor.
//!
//! Hanya membaca; file log tidak pernah diubah. File besar dibaca bagian
//! akhirnya saja ([`TAIL_BYTES`]).

use serde::Serialize;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use tauri::AppHandle;

/// Bagian akhir file yang dibaca.
pub const TAIL_BYTES: u64 = 2 * 1024 * 1024;
/// Entri terbanyak yang dikirim ke UI (yang terbaru).
pub const MAX_ENTRIES: usize = 500;

#[derive(Serialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Frame {
    pub index: u32,
    /// `App\Http\Controllers\InvoiceController->show()`.
    pub call: String,
    /// Path seperti tertulis di log; kosong untuk `[internal function]`.
    pub file: String,
    pub line: Option<u32>,
    /// Di dalam `vendor/`, atau tanpa file.
    pub vendor: bool,
}

#[derive(Serialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    /// `2026-12-04 11:20:41`.
    pub time: String,
    /// `local`, `production`, …
    pub channel: String,
    /// `ERROR`, `WARNING`, `INFO`, `DEBUG`, …
    pub level: String,
    /// Baris pertama pesan, tanpa konteks JSON.
    pub message: String,
    /// `ErrorException`, bila ada.
    pub exception: Option<String>,
    /// Lokasi exception (`.../InvoiceController.php`, 42).
    pub file: Option<String>,
    pub line: Option<u32>,
    pub frames: Vec<Frame>,
    /// Teks lengkap entri (untuk Copy trace).
    pub raw: String,
}

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct LogView {
    /// Path file yang dibaca; `None` bila belum ada log.
    pub file: Option<String>,
    pub size: u64,
    /// File lebih besar dari [`TAIL_BYTES`]: hanya bagian akhir yang dibaca.
    pub partial: bool,
    pub entries: Vec<Entry>,
    /// File harian lain (terbaru dulu), untuk keterangan "Older days".
    pub older: Vec<String>,
    /// Bukan project Laravel.
    pub unsupported: Option<String>,
}

/// `laravel.log`, atau file harian terbaru. Juga file harian lain.
pub fn pick_files(dir: &Path) -> (Option<PathBuf>, Vec<String>) {
    let logs = dir.join("storage").join("logs");
    let single = logs.join("laravel.log");
    let mut daily: Vec<String> = std::fs::read_dir(&logs)
        .map(|rd| {
            rd.filter_map(|e| e.ok())
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .filter(|n| n.starts_with("laravel-") && n.ends_with(".log"))
                .collect()
        })
        .unwrap_or_default();
    daily.sort();
    daily.reverse();
    if single.is_file() {
        return (Some(single), daily);
    }
    let first = daily.first().map(|n| logs.join(n));
    let older = daily.into_iter().skip(1).collect();
    (first, older)
}

/// Header entri Monolog: `[2026-12-04 11:20:41] local.ERROR: pesan`.
fn header(line: &str) -> Option<(String, String, String, String)> {
    let rest = line.strip_prefix('[')?;
    let close = rest.find("] ")?;
    let time = &rest[..close];
    if !time.starts_with(|c: char| c.is_ascii_digit()) || time.len() < 10 {
        return None;
    }
    let rest = &rest[close + 2..];
    let colon = rest.find(": ")?;
    let (chan_level, message) = (&rest[..colon], &rest[colon + 2..]);
    let dot = chan_level.rfind('.')?;
    let level = &chan_level[dot + 1..];
    if level.is_empty() || !level.chars().all(|c| c.is_ascii_uppercase()) {
        return None;
    }
    // ISO 8601 (`2026-12-04T11:20:41.123456+07:00`) jadi `2026-12-04 11:20:41`.
    let time = time.replacen('T', " ", 1);
    let time: String = time.chars().take(19).collect();
    Some((time, chan_level[..dot].to_string(), level.to_string(), message.to_string()))
}

/// `#0 /app/Http/X.php(42): App\X->show()` atau `#3 [internal function]: …`.
fn frame(line: &str) -> Option<Frame> {
    let rest = line.trim_start().strip_prefix('#')?;
    let sp = rest.find(' ')?;
    let index = rest[..sp].parse::<u32>().ok()?;
    let rest = &rest[sp + 1..];
    if let Some(call) = rest.strip_prefix("[internal function]: ") {
        return Some(Frame { index, call: call.to_string(), file: String::new(), line: None, vendor: true });
    }
    if rest == "{main}" {
        return Some(Frame { index, call: "{main}".into(), file: String::new(), line: None, vendor: true });
    }
    let colon = rest.find("): ")?;
    let loc = &rest[..colon];
    let open = loc.rfind('(')?;
    let file = loc[..open].to_string();
    let line_no = loc[open + 1..].parse::<u32>().ok();
    let call = rest[colon + 3..].to_string();
    let norm = file.replace('\\', "/");
    let vendor = norm.contains("/vendor/");
    Some(Frame { index, call, file, line: line_no, vendor })
}

/// `{"exception":"[object] (ErrorException(code: 0): Pesan at /x/Y.php:42)` →
/// (`ErrorException`, `/x/Y.php`, 42).
fn exception_of(message: &str) -> (Option<String>, Option<String>, Option<u32>) {
    // Konteks Monolog berupa JSON: `\\` dan `\/` di dalam string.
    let message = &message.replace("\\\\", "\\").replace("\\/", "/");
    let Some(i) = message.find("[object] (") else { return (None, None, None) };
    let rest = &message[i + 10..];
    let class = rest.split(['(', ':']).next().map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    let (file, line) = match rest.rfind(" at ") {
        Some(at) => {
            let loc = rest[at + 4..].trim_end_matches(|c: char| c == ')' || c == '"' || c == '}' || c.is_whitespace());
            match loc.rfind(':') {
                Some(c) => (Some(loc[..c].to_string()), loc[c + 1..].parse::<u32>().ok()),
                None => (None, None),
            }
        }
        None => (None, None),
    };
    (class, file, line)
}

/// Pesan tanpa konteks JSON di belakangnya.
fn short_message(message: &str) -> String {
    let cut = message.find(" {\"").or_else(|| message.find(" [stacktrace]")).unwrap_or(message.len());
    message[..cut].trim().to_string()
}

pub fn parse(text: &str) -> Vec<Entry> {
    let mut out: Vec<Entry> = Vec::new();
    for line in text.lines() {
        if let Some((time, channel, level, message)) = header(line) {
            let (exception, file, line_no) = exception_of(&message);
            out.push(Entry {
                time,
                channel,
                level,
                message: short_message(&message),
                exception,
                file,
                line: line_no,
                frames: Vec::new(),
                raw: line.to_string(),
            });
            continue;
        }
        let Some(cur) = out.last_mut() else { continue };
        cur.raw.push('\n');
        cur.raw.push_str(line);
        // Trace ada di dalam string JSON Monolog: `\\` di nama class dan path Windows.
        if let Some(f) = frame(&line.replace("\\\\", "\\")) {
            cur.frames.push(f);
        } else if cur.exception.is_none() && line.contains("[object] (") {
            let (e, f, l) = exception_of(line);
            cur.exception = e;
            cur.file = f;
            cur.line = l;
        }
    }
    out
}

/// Baca akhir file: (teks, ukuran, sebagian?). Baris pertama yang terpotong dibuang.
pub fn read_tail(path: &Path, max: u64) -> std::io::Result<(String, u64, bool)> {
    let mut f = std::fs::File::open(path)?;
    let size = f.metadata()?.len();
    let partial = size > max;
    if partial {
        f.seek(SeekFrom::Start(size - max))?;
    }
    let mut buf = Vec::new();
    f.take(max).read_to_end(&mut buf)?;
    let mut text = String::from_utf8_lossy(&buf).into_owned();
    if partial {
        if let Some(nl) = text.find('\n') {
            text.drain(..=nl);
        }
    }
    Ok((text, size, partial))
}

pub fn view(dir: &Path) -> LogView {
    let (file, older) = pick_files(dir);
    let Some(path) = file else {
        return LogView { file: None, size: 0, partial: false, entries: vec![], older, unsupported: None };
    };
    match read_tail(&path, TAIL_BYTES) {
        Ok((text, size, partial)) => {
            let mut entries = parse(&text);
            if entries.len() > MAX_ENTRIES {
                entries.drain(..entries.len() - MAX_ENTRIES);
            }
            LogView { file: Some(path.to_string_lossy().into_owned()), size, partial, entries, older, unsupported: None }
        }
        Err(e) => LogView {
            file: Some(path.to_string_lossy().into_owned()),
            size: 0,
            partial: false,
            entries: vec![],
            older,
            unsupported: Some(format!("Kova could not read the log file: {}", e)),
        },
    }
}

fn same_path(a: &str, b: &str) -> bool {
    let norm = |s: &str| s.trim().replace('\\', "/").to_lowercase();
    norm(a) == norm(b)
}

/// Ringkasan entri terbaru yang menunjuk `file:line` (lokasi exception atau
/// salah satu frame), untuk baris "Opened from a kova:// link" di editor.
pub fn note_for(entries: &[Entry], file: &str, line: Option<u32>) -> Option<String> {
    let hits = |f: &str, l: Option<u32>| same_path(f, file) && (line.is_none() || l == line);
    let e = entries.iter().rev().find(|e| {
        e.file.as_deref().is_some_and(|f| hits(f, e.line)) || e.frames.iter().any(|fr| hits(&fr.file, fr.line))
    })?;
    let class = e.exception.as_deref().map(|c| c.rsplit('\\').next().unwrap_or(c).to_string());
    Some(match class {
        Some(c) => format!("{}: {}", c, e.message),
        None => e.message.clone(),
    })
}

/// [`note_for`] dari log project di `dir` (bagian akhir file saja).
pub fn note_in(dir: &Path, file: &str, line: Option<u32>) -> Option<String> {
    note_for(&view(dir).entries, file, line)
}

#[tauri::command]
pub async fn laravel_log(app: AppHandle, project_id: String) -> Result<LogView, String> {
    let cfg = crate::commands::config::load_config(&app)?;
    let p = cfg.projects.into_iter().find(|p| p.id == project_id).ok_or("project not found")?;
    if p.path.is_empty() || !crate::dumps::is_laravel(&p.path) {
        return Ok(LogView {
            file: None,
            size: 0,
            partial: false,
            entries: vec![],
            older: vec![],
            unsupported: Some("Laravel log is only for Laravel projects.".into()),
        });
    }
    let dir = PathBuf::from(p.path);
    tauri::async_runtime::spawn_blocking(move || view(&dir)).await.map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests;
