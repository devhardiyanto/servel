use super::*;

const BIN: &str = "wslc";

/// Penanda error transien WSLC yang aman di-retry.
const TRANSIENT_MARKERS: &[&str] = &["ERROR_SHARING_VIOLATION", "ERROR_ALREADY_EXISTS"];
const MAX_ATTEMPTS: u32 = 4;
const RETRY_DELAY: Duration = Duration::from_millis(1500);

pub(super) const QUERY_TIMEOUT: Duration = Duration::from_secs(30);
pub(super) const STATS_TIMEOUT: Duration = Duration::from_secs(10);
pub(super) const STOP_TIMEOUT: Duration = Duration::from_secs(90);
/// `run` bisa menarik image besar (pull pertama kali).
pub(super) const RUN_TIMEOUT: Duration = Duration::from_secs(30 * 60);

pub(super) static LOCK: Mutex<()> = Mutex::const_new(());

pub(super) fn command(args: &[String]) -> tokio::process::Command {
    let mut cmd = silent_command(BIN);
    cmd.args(args)
        // Paksa output WSL tooling ke UTF-8 (default wsl.exe = UTF-16LE).
        .env("WSL_UTF8", "1")
        .stdin(Stdio::null())
        .kill_on_drop(true);
    cmd
}

pub(super) fn owned(args: &[&str]) -> Vec<String> {
    args.iter().map(|s| s.to_string()).collect()
}

pub fn is_transient(stderr: &str) -> bool {
    TRANSIENT_MARKERS.iter().any(|m| stderr.contains(m))
}

/// Jalankan wslc dan tangkap output. Serial + retry error transien.
pub(super) async fn capture(args: &[String], timeout: Duration) -> Result<Output, String> {
    let mut attempt = 0;
    loop {
        attempt += 1;
        let result = {
            let _guard = LOCK.lock().await;
            let fut = command(args).stdout(Stdio::piped()).stderr(Stdio::piped()).output();
            tokio::time::timeout(timeout, fut).await
        };

        let output = match result {
            Err(_) => return Err(format!("wslc {} timed out ({} s)", args.join(" "), timeout.as_secs())),
            Ok(Err(e)) => return Err(format!("Could not run wslc: {}", e)),
            Ok(Ok(o)) => o,
        };

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            if is_transient(&stderr) && attempt < MAX_ATTEMPTS {
                tokio::time::sleep(RETRY_DELAY).await;
                continue;
            }
        }
        return Ok(output);
    }
}

/// Seperti [`capture`] tapi exit != 0 → `Err(stderr)`.
pub(super) async fn capture_ok(args: &[String], timeout: Duration) -> Result<String, String> {
    let out = capture(args, timeout).await?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    } else {
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
        Err(if stderr.is_empty() { stdout } else { stderr })
    }
}

pub(super) fn emit(app: &AppHandle, source: &str, stream: &str, line: &str) {
    let _ = app.emit(
        "cmd-output",
        serde_json::json!({ "line": line, "stream": stream, "source": source }),
    );
}

/// Nama container yang dicetak ulang wslc setelah `start`/`stop`/`remove`
/// berhasil. Baris itu tidak ditampilkan di Logs: tanpa konteks, baris
/// `servel_redis` sendirian membingungkan, dan hasilnya sudah terlihat dari
/// baris UP/DOWN. Error tetap tampil karena ditulis ke stderr.
pub(super) fn echoed_target(args: &[String]) -> Option<String> {
    match args.first().map(String::as_str) {
        Some("start" | "stop" | "remove") => args.last().filter(|_| args.len() > 1).cloned(),
        _ => None,
    }
}

/// Jalankan wslc sambil men-stream stdout/stderr ke panel log. Serial + retry.
pub(super) async fn run_streamed(
    app: &AppHandle,
    args: &[String],
    source: &str,
    timeout: Duration,
) -> Result<(), String> {
    let mut attempt = 0;
    loop {
        attempt += 1;
        let stderr_acc = {
            let _guard = LOCK.lock().await;
            let mut child = command(args)
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
                .map_err(|e| format!("Could not run wslc: {}", e))?;

            let stdout = child.stdout.take().ok_or("wslc stdout not available")?;
            let stderr = child.stderr.take().ok_or("wslc stderr not available")?;

            let app_out = app.clone();
            let src_out = source.to_string();
            let echo = echoed_target(args);
            let out_task = tokio::spawn(async move {
                let mut lines = BufReader::new(stdout).lines();
                while let Ok(Some(line)) = lines.next_line().await {
                    if !line.trim().is_empty() && echo.as_deref() != Some(line.trim()) {
                        emit(&app_out, &src_out, "stdout", &line);
                    }
                }
            });

            let app_err = app.clone();
            let src_err = source.to_string();
            let err_task = tokio::spawn(async move {
                let mut acc = Vec::new();
                let mut lines = BufReader::new(stderr).lines();
                while let Ok(Some(line)) = lines.next_line().await {
                    if !line.trim().is_empty() {
                        // WSLC menulis progress (pull, "Unable to find image
                        // locally") ke stderr. Tampilkan sebagai output biasa;
                        // pesan error final di-emit caller bila perintah gagal.
                        emit(&app_err, &src_err, "stdout", &line);
                        acc.push(line);
                    }
                }
                acc.join("\n")
            });

            let waited = tokio::time::timeout(timeout, child.wait()).await;
            let status = match waited {
                Err(_) => {
                    let _ = child.kill().await;
                    return Err(format!(
                        "wslc {} timeout ({} menit)",
                        args.first().map(String::as_str).unwrap_or(""),
                        timeout.as_secs() / 60
                    ));
                }
                Ok(Err(e)) => return Err(format!("Waiting for wslc failed: {}", e)),
                Ok(Ok(s)) => s,
            };
            let _ = out_task.await;
            let acc = err_task.await.unwrap_or_default();

            if status.success() {
                return Ok(());
            }
            acc
        };

        if is_transient(&stderr_acc) && attempt < MAX_ATTEMPTS {
            tokio::time::sleep(RETRY_DELAY).await;
            continue;
        }
        return Err(friendly_error(&stderr_acc)
            .unwrap_or_else(|| last_line(&stderr_acc).unwrap_or_else(|| "wslc failed".to_string())));
    }
}

pub(super) fn last_line(s: &str) -> Option<String> {
    s.lines().rev().find(|l| !l.trim().is_empty()).map(|l| l.trim().to_string())
}

/// Terjemahkan stderr WSLC ke pesan yang bisa ditindaklanjuti.
pub fn friendly_error(stderr: &str) -> Option<String> {
    let lower = stderr.to_lowercase();
    if lower.contains("too many volumes") {
        return Some(
            "The WSLC session reached its volume mount limit. Run `wsl --shutdown`, then try again".to_string(),
        );
    }
    if lower.contains("error_sharing_violation") {
        return Some(
            "The WSLC session is locked. Wait a moment; if it keeps happening, run `wsl --shutdown`".to_string(),
        );
    }
    let port_hint = lower.contains("address already in use")
        || lower.contains("port is already allocated")
        || lower.contains("error_address_already_associated")
        || (lower.contains("port") && lower.contains("in use"));
    if port_hint {
        return Some("The port is used by another program. Close that program, then Start again".to_string());
    }
    None
}

// ---------------------------------------------------------------------------
// Deteksi
// ---------------------------------------------------------------------------

pub async fn is_installed() -> bool {
    if !cfg!(target_os = "windows") {
        return false;
    }
    version().await.is_some()
}

/// Sesi WSLC bisa dipakai (perintah list berhasil). Memicu start sesi bila perlu.
pub async fn is_running() -> bool {
    capture_ok(&owned(&["container", "list", "--all", "--format", "json"]), QUERY_TIMEOUT)
        .await
        .is_ok()
}

pub async fn version() -> Option<String> {
    for args in [["--version"], ["version"]] {
        if let Ok(out) = capture_ok(&owned(&args), Duration::from_secs(15)).await {
            if let Some(v) = extract_semver(&out) {
                return Some(v);
            }
        }
    }
    None
}
