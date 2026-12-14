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
/// UX-12: baris fisik terbanyak yang dibaca dari akhir file.
pub const MAX_LINES: usize = 5_000;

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
    /// UX-12: baris fisik yang benar-benar dibaca (setelah batas).
    pub lines_read: usize,
    /// Alasan pemotongan: `lines`, `bytes` atau `entries`; `None` = utuh.
    pub limited_by: Option<&'static str>,
    /// File ada tetapi tidak bisa dibaca; kalimat aman tanpa path sistem.
    pub unreadable: Option<String>,
}

/// Hasil [`read_tail`].
#[derive(Debug, PartialEq)]
pub struct Tail {
    pub text: String,
    pub size: u64,
    pub lines: usize,
    pub limited_by: Option<&'static str>,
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

/// Baca akhir file: paling banyak `max` byte dan `max_lines` baris fisik.
/// Baris pertama yang terpotong dan byte UTF-8 lanjutan di awal dibuang,
/// jadi file besar tidak pernah dimuat utuh dan teks tidak berawal karakter rusak.
pub fn read_tail(path: &Path, max: u64, max_lines: usize) -> std::io::Result<Tail> {
    let mut f = std::fs::File::open(path)?;
    let size = f.metadata()?.len();
    let cut = size > max;
    if cut {
        f.seek(SeekFrom::Start(size - max))?;
    }
    let mut buf = Vec::new();
    f.take(max).read_to_end(&mut buf)?;
    let mut start = 0;
    if cut {
        start = buf.iter().position(|b| *b == b'\n').map(|i| i + 1).unwrap_or_else(|| buf.iter().take_while(|b| (**b & 0xC0) == 0x80).count());
    }
    let text = String::from_utf8_lossy(&buf[start..]).into_owned();
    let all: Vec<&str> = text.lines().collect();
    let (lines, limited_by) = if all.len() > max_lines {
        (&all[all.len() - max_lines..], Some("lines"))
    } else {
        (&all[..], cut.then_some("bytes"))
    };
    Ok(Tail { text: lines.join("\n"), size, lines: lines.len(), limited_by })
}

/// Kalimat aman untuk galat baca (tanpa path atau pesan OS mentah).
pub fn read_error(e: &std::io::Error) -> String {
    match e.kind() {
        std::io::ErrorKind::PermissionDenied => "Permission denied.".into(),
        std::io::ErrorKind::NotFound => "The file was removed.".into(),
        _ => "The file could not be read.".into(),
    }
}

/// Nama file harian yang boleh dibaca dari Older days. Selain itu ditolak,
/// jadi permintaan tidak bisa keluar dari `storage/logs`.
pub fn valid_day_file(name: &str) -> bool {
    let Some(date) = name.strip_prefix("laravel-").and_then(|n| n.strip_suffix(".log")) else { return name == "laravel.log" };
    date.len() == 10 && date.chars().enumerate().all(|(i, c)| if i == 4 || i == 7 { c == '-' } else { c.is_ascii_digit() })
}

fn empty(file: Option<String>, older: Vec<String>) -> LogView {
    LogView { file, size: 0, partial: false, entries: vec![], older, unsupported: None, lines_read: 0, limited_by: None, unreadable: None }
}

/// `day` = nama file harian dari Older days; `None` = file hari ini.
pub fn view_file(dir: &Path, day: Option<&str>) -> LogView {
    let (file, mut older) = pick_files(dir);
    let path = match day {
        Some(name) => {
            if let Some(current) = file.as_ref().and_then(|f| f.file_name()).map(|n| n.to_string_lossy().into_owned()) {
                older.insert(0, current);
            }
            older.retain(|n| n != name);
            dir.join("storage").join("logs").join(name)
        }
        None => match file {
            Some(p) => p,
            None => return empty(None, older),
        },
    };
    let shown = Some(path.to_string_lossy().into_owned());
    match read_tail(&path, TAIL_BYTES, MAX_LINES) {
        Ok(tail) => {
            let mut entries = parse(&tail.text);
            let mut limited_by = tail.limited_by;
            if entries.len() > MAX_ENTRIES {
                entries.drain(..entries.len() - MAX_ENTRIES);
                limited_by = Some("entries");
            }
            let partial = tail.limited_by.is_some();
            LogView { size: tail.size, partial, entries, lines_read: tail.lines, limited_by, ..empty(shown, older) }
        }
        Err(e) => LogView { unreadable: Some(read_error(&e)), ..empty(shown, older) },
    }
}

pub fn view(dir: &Path) -> LogView {
    view_file(dir, None)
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
pub async fn laravel_log(app: AppHandle, project_id: String, day: Option<String>) -> Result<LogView, String> {
    if let Some(d) = &day {
        if !valid_day_file(d) {
            return Err("Kova only reads log files in storage/logs.".into());
        }
    }
    let cfg = crate::commands::config::load_config(&app)?;
    let p = cfg.projects.into_iter().find(|p| p.id == project_id).ok_or("project not found")?;
    if p.path.is_empty() || !crate::dumps::is_laravel(&p.path) {
        return Ok(LogView { unsupported: Some("Laravel log is only for Laravel projects.".into()), ..empty(None, vec![]) });
    }
    let dir = PathBuf::from(p.path);
    tauri::async_runtime::spawn_blocking(move || view_file(&dir, day.as_deref())).await.map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests;
