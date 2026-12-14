use std::process::Stdio;
use std::sync::{Arc, Mutex, MutexGuard};
use tauri::{AppHandle, Emitter};
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::Command;

/// Kunci mutex yang tetap jalan walau pemegang sebelumnya panic (poisoned):
/// datanya dipakai apa adanya, bukan ikut panic dan menjatuhkan Kova.
pub fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// `mutex.lock_or_recover()`: sama dengan [`lock`], untuk rantai method.
pub trait LockExt<T> {
    fn lock_or_recover(&self) -> MutexGuard<'_, T>;
}

impl<T> LockExt<T> for Mutex<T> {
    fn lock_or_recover(&self) -> MutexGuard<'_, T> {
        lock(self)
    }
}


/// Build a `tokio::process::Command` pre-configured with:
/// - CREATE_NO_WINDOW flag on Windows (prevents terminal flicker)
/// - stdout / stderr set to `Stdio::null()` by default
///
/// Caller may override stdio (e.g. `.stdout(Stdio::piped())`) before spawning.
pub fn silent_command(program: &str) -> Command {
    let mut cmd = Command::new(program);
    cmd.stdout(Stdio::null()).stderr(Stdio::null());

    #[cfg(target_os = "windows")]
    {
        const CREATE_NO_WINDOW: u32 = 0x08000000;
        cmd.creation_flags(CREATE_NO_WINDOW);
        // Tool yang dipasang setelah Kova dibuka (wslc, docker, mise, git…)
        // langsung terlihat oleh perintah berikutnya, tanpa restart.
        refresh_windows_path();
    }

    // GUI-launched apps (AppImage / .app dari launcher) TIDAK mewarisi PATH shell
    // interaktif, jadi tool yang di-install via shell rc (mise → ~/.local/bin,
    // dll.) tak ketemu. Inject PATH hasil resolusi login-shell + dir umum.
    #[cfg(not(target_os = "windows"))]
    {
        apply_host_env(&mut cmd);
        cmd.env("PATH", resolved_path().as_str());
    }

    cmd
}

mod host;
pub use host::*;

/// Emit a log line dengan source tag arbitrary ke frontend via `cmd-output`.
/// Menerima `AppHandle` — dipakai oleh polling task untuk emit `[UP]`/`[DOWN]` log lines.
pub fn emit_log_line(app: &tauri::AppHandle, source: &str, message: &str) {
    let _ = app.emit(
        "cmd-output",
        serde_json::json!({
            "line": message,
            "stream": "stdout",
            "source": source,
        }),
    );
}

/// Extract the first semver-like token (`major.minor[.patch]`) from an arbitrary string.
///
/// Strips a leading `v` prefix before scanning. Returns `None` if no digit-dot-digit
/// sequence is found (e.g. warn messages, alias strings, empty input).
///
/// Examples:
///   "PHP 8.3.31 (cli) ..."        → Some("8.3.31")
///   "Active: 8.3 .31 PHP 8.3.31"  → Some("8.3")   ← first occurrence wins
///   "v20.14.0\n"                   → Some("20.14.0")
///   "[warn] No PHP version active" → None
pub fn extract_semver(input: &str) -> Option<String> {
    let s = input.trim().trim_start_matches('v');
    let chars: Vec<char> = s.chars().collect();
    let n = chars.len();
    let mut i = 0;

    while i < n {
        // Find start of a digit run
        if !chars[i].is_ascii_digit() {
            i += 1;
            continue;
        }

        // Collect major digits
        let start = i;
        while i < n && chars[i].is_ascii_digit() {
            i += 1;
        }

        // Must be followed by '.'
        if i >= n || chars[i] != '.' {
            continue;
        }
        i += 1; // consume '.'

        // Must be followed by at least one digit (minor)
        if i >= n || !chars[i].is_ascii_digit() {
            continue;
        }
        while i < n && chars[i].is_ascii_digit() {
            i += 1;
        }

        // Optional: '.patch'
        if i < n && chars[i] == '.' {
            let dot_pos = i;
            i += 1;
            if i < n && chars[i].is_ascii_digit() {
                while i < n && chars[i].is_ascii_digit() {
                    i += 1;
                }
            } else {
                // dot not followed by digit — rewind, don't include it
                i = dot_pos;
            }
        }

        return Some(chars[start..i].iter().collect());
    }

    None
}

const SERVICE_IDS: &[&str] = &[
    "mysql", "postgres", "redis", "rabbitmq", "mongodb",
    "minio", "mailpit", "gotenberg",
];

/// Derive log source tag dari docker compose output line.
/// Scan `servel_<id>` substring — return `<ID>` uppercase. Fallback "KOVA".
pub fn src_from_line(line: &str) -> String {
    for id in SERVICE_IDS {
        if line.contains(&format!("servel_{}", id)) {
            return id.to_uppercase();
        }
    }
    "KOVA".to_string()
}

/// Port yang gagal di-bind Docker ("failed to bind host port 0.0.0.0:3306/tcp:
/// address already in use"), beserta service-nya bila ada di baris yang sama.
pub fn bind_conflicts(stderr_acc: &str) -> Vec<(String, Option<String>)> {
    let mut out: Vec<(String, Option<String>)> = Vec::new();
    for line in stderr_acc.lines() {
        let Some(idx) = line.find("failed to bind host port ") else { continue };
        let after = &line[idx + "failed to bind host port ".len()..];
        let addr = after.split('/').next().unwrap_or("");
        let port: String = addr.rsplit(':').next().unwrap_or("").chars().take_while(|c| c.is_ascii_digit()).collect();
        if port.is_empty() || out.iter().any(|(p, _)| *p == port) {
            continue;
        }
        let svc = SERVICE_IDS.iter().find(|id| line.contains(&format!("servel_{}", id))).map(|s| s.to_string());
        out.push((port, svc));
    }
    out
}

/// Baris progres per layer image ("49ec2dab01d9 Downloading 93.32MB"). Ratusan
/// baris per image dan tidak berguna di log; ringkasan "Image … Pulling/Pulled"
/// tetap tampil.
pub fn is_layer_progress(line: &str) -> bool {
    let t = line.trim_start();
    let id: String = t.chars().take_while(|c| c.is_ascii_hexdigit()).collect();
    id.len() == 12 && t[12..].starts_with(' ')
}

/// Parse accumulated stderr dari docker compose untuk pesan error friendly.
pub fn parse_docker_error(stderr_acc: &str) -> Option<String> {
    let lower = stderr_acc.to_lowercase();
    let binds = bind_conflicts(stderr_acc);
    if !binds.is_empty() {
        let list = binds
            .iter()
            .map(|(p, s)| match s {
                Some(s) => format!("{} ({})", p, s),
                None => p.clone(),
            })
            .collect::<Vec<_>>()
            .join(", ");
        let (word, verb) = if binds.len() == 1 { ("Port", "is") } else { ("Ports", "are") };
        return Some(format!(
            "{} {} {} already used by another program on this computer, for example a database installed outside Docker. Stop that program, then press Retry. Services in the same start were not started either.",
            word, list, verb
        ));
    }
    if lower.contains("port is already allocated") {
        if let Some(idx) = stderr_acc.find("Bind for 0.0.0.0:") {
            let after = &stderr_acc[idx + "Bind for 0.0.0.0:".len()..];
            let port: String = after.chars().take_while(|c| c.is_ascii_digit()).collect();
            if !port.is_empty() {
                return Some(format!(
                    "Port {} is used by another program. Close it before starting this service",
                    port
                ));
            }
        }
        return Some("Port conflict: one of the service ports is used by another program".to_string());
    }
    if lower.contains("network") && lower.contains("already exists") {
        return Some("Network conflict. Restart Docker Desktop".to_string());
    }
    if lower.contains("cannot connect to the docker daemon") {
        return Some("Docker Desktop is not running. Start Docker first".to_string());
    }
    None
}

/// Stream stdout/stderr dari `cmd` ke frontend via `cmd-output` event, pakai `AppHandle`.
/// Source tag di-derive dari konten line via `src_from_line` (per-service tagging).
/// Tunggu sampai proses selesai; return Err kalau exit code != 0.
pub async fn stream_and_wait_app(cmd: Command, app: &AppHandle) -> Result<(), String> {
    stream_and_wait_as(cmd, app, None).await
}

/// Seperti `stream_and_wait_app`; `source` = sumber log tetap (mis. `MYSQL`
/// untuk `docker exec` restore) dan pesan gagal tidak menyebut compose.
pub async fn stream_and_wait_as(mut cmd: Command, app: &AppHandle, source: Option<&str>) -> Result<(), String> {
    cmd.stdout(Stdio::piped()).stderr(Stdio::piped());
    let fixed = source.map(str::to_string);

    let mut child = cmd.spawn().map_err(|e| format!("Could not run docker: {}", e))?;

    let stdout = child.stdout.take().ok_or("stdout not available")?;
    let stderr = child.stderr.take().ok_or("stderr not available")?;

    let stderr_buf: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));

    let app_out = app.clone();
    let fixed_out = fixed.clone();
    let stdout_task = tokio::spawn(async move {
        let mut reader = BufReader::new(stdout).lines();
        while let Ok(Some(line)) = reader.next_line().await {
            if is_layer_progress(&line) {
                continue;
            }
            let source = fixed_out.clone().unwrap_or_else(|| src_from_line(&line));
            let _ = app_out.emit(
                "cmd-output",
                serde_json::json!({ "line": line, "stream": "stdout", "source": source }),
            );
        }
    });

    let app_err = app.clone();
    let stderr_buf_clone = Arc::clone(&stderr_buf);
    let fixed_err = fixed.clone();
    let stderr_task = tokio::spawn(async move {
        let mut reader = BufReader::new(stderr).lines();
        while let Ok(Some(line)) = reader.next_line().await {
            if let Ok(mut buf) = stderr_buf_clone.lock() {
                buf.push(line.clone());
            }
            if is_layer_progress(&line) {
                continue;
            }
            let source = fixed_err.clone().unwrap_or_else(|| src_from_line(&line));
            // docker compose menulis progress (Pulling, Created, Started) ke
            // stderr — tampilkan sebagai output biasa. Pesan error final
            // di-emit di bawah bila perintah gagal.
            let _ = app_err.emit(
                "cmd-output",
                serde_json::json!({ "line": line, "stream": "stdout", "source": source }),
            );
        }
    });

    let _ = tokio::join!(stdout_task, stderr_task);

    let status = child
        .wait()
        .await
        .map_err(|e| format!("Waiting for docker failed: {}", e))?;

    if !status.success() {
        let acc = stderr_buf
            .lock()
            .map(|b| b.join("\n"))
            .unwrap_or_default();
        // Compose tidak ada / socket ditolak → pesan dengan langkah perbaikan.
        let msg = crate::runtime::docker::friendly_error(&acc)
            .or_else(|| parse_docker_error(&acc))
            // `ExitStatus` sudah menulis "exit status: 1".
            .unwrap_or_else(|| match &fixed {
                Some(_) => format!("the command failed ({})", status),
                None => format!("docker compose failed ({})", status),
            });
        let _ = app.emit(
            "cmd-output",
            serde_json::json!({ "line": msg, "stream": "stderr", "source": fixed.as_deref().unwrap_or("KOVA") }),
        );
        return Err(msg);
    }

    Ok(())
}

#[cfg(test)]
mod tests;
