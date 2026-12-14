use super::*;
use super::platform::mapped_drive;

/// Shell keluar dengan 127 (`sh`) atau 9009 (`cmd`) bila program
/// pertama tidak ditemukan. Pesan shell berbeda per OS, jadi Kova menulis
/// petunjuknya sendiri, dengan nama programnya.
pub(super) fn not_found_hint(code: Option<i32>, command: &str) -> Option<String> {
    if !matches!(code, Some(127) | Some(9009)) {
        return None;
    }
    let program = command.split_whitespace().next()?.trim_matches('"');
    let how = match program {
        "composer" => " Install Composer (getcomposer.org) and make sure it is on PATH, then restart Kova so the new PATH is used.",
        "npm" | "npx" | "node" => " Install Node with Runtimes → Node, or set a Node version for this project.",
        "pnpm" | "yarn" | "bun" => " Install it (for example with corepack enable or mise), then restart Kova.",
        "php" => " Install PHP with Runtimes → PHP, or set a PHP version for this project.",
        _ => " Install it or add it to PATH, then restart Kova.",
    };
    Some(format!("{} was not found.{}", program, how))
}

/// Program tidak ditemukan di distro (bash keluar 127): tool Windows dan
/// Runtimes di Kova tidak berlaku di sana.
pub(super) fn wsl_not_found_hint(code: Option<i32>, command: &str, distro: &str) -> Option<String> {
    if code != Some(127) {
        return None;
    }
    let program = command.split_whitespace().next()?.trim_matches('"');
    Some(format!(
        "{} was not found in {}. Install it inside the distro (or with mise there), or turn off Run inside WSL in Project settings to use the Windows tools.",
        program, distro
    ))
}

/// Proses selesai sendiri dengan exit 0 tanpa port pernah menjawab: biasanya
/// server gagal listen tetapi error-nya diabaikan. Penyebab yang paling sering:
/// app memakai PORT sebagai alamat (Go `http.Server{Addr: os.Getenv("PORT")}`)
/// dan butuh `:8081`, bukan `8081`.
pub(super) fn no_listen_hint(code: Option<i32>, ever_ready: bool, port: u16) -> Option<String> {
    if code != Some(0) || ever_ready {
        return None;
    }
    Some(format!(
        "The app ended without listening on port {port}. If it uses PORT as an address (like Go's http.Server{{Addr: os.Getenv(\"PORT\")}}), put a colon in front in the command: PORT=\":{{port}}\" <command>. Otherwise check that the app starts its server and does not stop right after."
    ))
}

/// Petunjuk untuk baris output yang dikenali. WSL menulis
/// RPC_S_SERVER_UNAVAILABLE bila service-nya tidak bisa dihubungi.
pub(super) fn output_hint(line: &str) -> Option<&'static str> {
    if line.contains("RPC_S_SERVER_UNAVAILABLE") {
        return Some(
            "WSL did not answer. Run `wsl --shutdown`, then Start again. If it keeps happening, run the same command in a terminal: if it fails there too, the problem is in WSL, not in Kova.",
        );
    }
    None
}

/// Port yang dicetak dev server: URL lokal (`http://localhost:3000/`,
/// `http://127.0.0.1:8000`, `http://0.0.0.0:5173`, `http://[::1]:4000`) atau `listening on :8080` /
/// `listening on port 8080`. Port < 1024 diabaikan.
pub fn printed_port(line: &str) -> Option<u16> {
    let lower = line.to_ascii_lowercase();
    let digits = |s: &str| -> Option<u16> {
        let d: String = s.chars().take_while(|c| c.is_ascii_digit()).collect();
        d.parse::<u16>().ok().filter(|p| *p >= 1024)
    };
    let mut found = None;
    // Hanya URL http(s): baris koneksi database (`localhost:5432`) bukan port app.
    for scheme in ["http://", "https://"] {
        let mut rest = lower.as_str();
        while let Some(i) = rest.find(scheme) {
            rest = &rest[i + scheme.len()..];
            for host in ["localhost:", "127.0.0.1:", "0.0.0.0:", "[::1]:", "[::]:"] {
                if let Some(after) = rest.strip_prefix(host) {
                    if let Some(p) = digits(after) {
                        found = Some(p);
                    }
                }
            }
        }
    }
    if found.is_none() {
        for key in ["listening on port ", "listening on :", "listening at :", "running on port ", "started on port "] {
            if let Some(i) = lower.find(key) {
                found = digits(&lower[i + key.len()..]);
                if found.is_some() {
                    break;
                }
            }
        }
    }
    found
}

pub(crate) fn emit_log<R: Runtime>(app: &AppHandle<R>, source: &str, line: &str, level: Option<&str>) {
    let mut payload = serde_json::json!({ "line": line, "stream": "stdout", "source": source });
    if let Some(l) = level {
        payload["level"] = serde_json::Value::String(l.to_string());
    }
    let _ = app.emit("cmd-output", payload);
}

/// Tebak tingkat sebuah baris output dev server dari isinya, untuk filter
/// "Errors only" di Logs. Sengaja sempit: hanya kata yang jelas menandai
/// masalah, dan ringkasan "0 errors" tidak dihitung.
pub fn line_level(line: &str) -> Option<&'static str> {
    let l = line.to_lowercase();
    let has = |words: &[&str]| words.iter().any(|w| l.contains(w));
    if has(&["0 error", "no error", "without error"]) {
        return None;
    }
    if has(&["error", "exception", "fatal", "panic:", "traceback", "unhandled", "econnrefused", "eaddrinuse"]) {
        return Some("error");
    }
    if has(&["warn", "deprecated"]) {
        return Some("warn");
    }
    None
}

/// Buang escape ANSI (warna) dari output dev server supaya log terbaca.
pub fn strip_ansi(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\u{1b}' {
            if chars.peek() == Some(&'[') {
                chars.next();
                // CSI: parameter sampai byte akhir 0x40–0x7E.
                for n in chars.by_ref() {
                    if ('\u{40}'..='\u{7e}').contains(&n) {
                        break;
                    }
                }
            } else if chars.peek() == Some(&']') {
                // OSC (judul terminal, hyperlink): sampai BEL atau ESC \.
                chars.next();
                while let Some(n) = chars.next() {
                    if n == '\u{7}' {
                        break;
                    }
                    if n == '\u{1b}' && chars.peek() == Some(&'\\') {
                        chars.next();
                        break;
                    }
                }
            }
            continue;
        }
        out.push(c);
    }
    out
}

/// Baris pertama stdout yang dibaca Kova sendiri, tidak ditampilkan.
pub(super) enum Capture {
    /// `cd` setelah `pushd`: drive sementara folder UNC.
    Drive(std::sync::Arc<Mutex<Option<String>>>),
    /// Penanda PGID dari `wsl::start_script`, untuk Stop di dalam distro.
    Pgid(String),
}

pub(super) enum Pipe {
    Out(tokio::process::ChildStdout),
    Err(tokio::process::ChildStderr),
}

pub(super) async fn pump<R: Runtime, B: tokio::io::AsyncBufRead + Unpin>(
    app: AppHandle<R>,
    id: String,
    source: String,
    generation: u64,
    reader: B,
    mut capture: Option<Capture>,
) {
    let mut lines = reader.lines();
    let mut hinted = false;
    while let Ok(Some(raw)) = lines.next_line().await {
        let line = strip_ansi(&raw);
        let line = line.trim_end();
        if line.trim().is_empty() {
            continue;
        }
        // Baris pertama dari `cd` (folder UNC): simpan drive-nya, jangan tampilkan.
        match capture.take() {
            Some(Capture::Drive(slot)) => {
                if let Some(d) = mapped_drive(line) {
                    *slot.lock_or_recover() = Some(d);
                    continue;
                }
            }
            Some(Capture::Pgid(distro)) => {
                if let Some(pgid) = crate::wsl::parse_pgid(line) {
                    let procs = app.state::<SiteProcs>();
                    if let Some(e) = procs.entries.lock_or_recover().get_mut(&id).filter(|e| e.generation == generation) {
                        e.wsl_group = Some((distro, pgid));
                    }
                    continue;
                }
            }
            None => {}
        }
        emit_log(&app, &source, line, line_level(line));
        let hint = if hinted { None } else { output_hint(line) };
        if let Some(h) = hint {
            hinted = true;
            emit_log(&app, &source, h, Some("error"));
        }
        let procs = app.state::<SiteProcs>();
        let mut map = procs.entries.lock_or_recover();
        if let Some(e) = map.get_mut(&id) {
            // Setelah proses selesai, baris terlambat (pipe dipegang proses
            // anak) tidak menimpa ringkasan exit dan petunjuknya.
            if e.generation == generation && !matches!(e.state, SiteState::Exited | SiteState::Stopped) {
                e.last_line = Some(hint.unwrap_or(line).to_string());
                if let Some(port) = printed_port(line) {
                    e.printed_port = Some(port);
                }
            }
        }
    }
}
