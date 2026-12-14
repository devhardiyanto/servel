use super::*;

// ---------------------------------------------------------------------------
// Eksekusi
// ---------------------------------------------------------------------------

pub(super) fn home_dir() -> PathBuf {
    std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
}

/// Tempat mise dijalankan: PC ini, atau distro WSL (Runtimes › WSL · distro).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Host {
    Local,
    Wsl(String),
}

/// `distro` dari frontend → Host. Nama distro dibatasi ke karakter WSL.
pub fn host_of(distro: &Option<String>) -> Result<Host, String> {
    match distro.as_deref().map(str::trim).filter(|d| !d.is_empty()) {
        None => Ok(Host::Local),
        Some(d) if d.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_')) => Ok(Host::Wsl(d.to_string())),
        Some(d) => Err(format!("'{d}' is not a WSL distro name")),
    }
}

/// Argumen `wsl.exe` untuk `mise <args>` di distro. Argumen diteruskan lewat
/// `"$@"`, bukan disusun ke string shell. `linux_cwd` = folder kerja di distro.
pub fn wsl_mise_args(distro: &str, linux_cwd: Option<&str>, args: &[String]) -> Vec<String> {
    let mut a = vec!["-d".to_string(), distro.to_string()];
    if let Some(c) = linux_cwd {
        a.push("--cd".into());
        a.push(c.to_string());
    } else {
        a.push("--cd".into());
        a.push("~".into());
    }
    a.extend(["--exec", "bash", "-lc", "exec mise \"$@\"", "mise"].map(String::from));
    a.extend(args.iter().cloned());
    a
}

fn command_on(host: &Host, args: &[String], cwd: &Path) -> tokio::process::Command {
    match host {
        Host::Local => command(args, cwd),
        Host::Wsl(d) => {
            let linux = crate::wsl::parse(&cwd.display().to_string()).map(|w| w.path);
            let mut cmd = silent_command("wsl.exe");
            cmd.args(wsl_mise_args(d, linux.as_deref(), args))
                .env("NO_COLOR", "1")
                .env("MISE_YES", "1")
                .env("WSLENV", crate::wsl::wslenv(std::env::var("WSLENV").ok().as_deref(), &["NO_COLOR", "MISE_YES"]))
                .env("WSL_UTF8", "1")
                .stdin(Stdio::null())
                .kill_on_drop(true);
            cmd
        }
    }
}

pub(super) fn command(args: &[String], cwd: &Path) -> tokio::process::Command {
    let mut cmd = silent_command(BIN);
    cmd.args(args)
        .current_dir(cwd)
        // Output stabil untuk di-parse & tanpa prompt interaktif.
        .env("NO_COLOR", "1")
        .env("MISE_YES", "1")
        .stdin(Stdio::null())
        .kill_on_drop(true);
    cmd
}

/// Baris ERROR penutup mise yang tidak menjelaskan apa pun.
fn is_error_boilerplate(line: &str) -> bool {
    let l = line.trim_start_matches("mise ERROR").trim();
    l.starts_with("Run with --verbose") || l.starts_with("Version:") || l.is_empty()
}

pub(super) fn map_error(stderr: &str, stdout: &str) -> String {
    if let Some(p) = untrusted_path(stderr).or_else(|| untrusted_path(stdout)) {
        return format!("{}|{}", ERR_UNTRUSTED, p);
    }
    // Pesan paling berguna: baris ERROR terakhir yang bukan penutup ("Run with
    // --verbose…", "Version: …"). Abaikan WARN (mis. notifikasi "mise version
    // X available") yang sering muncul di stderr.
    let lines: Vec<&str> = stderr.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    let msg = lines
        .iter()
        .rev()
        .find(|l| l.contains("ERROR") && !is_error_boilerplate(l))
        .or_else(|| lines.iter().rev().find(|l| !l.contains("WARN") && !l.contains("ERROR")))
        .copied()
        .unwrap_or("mise failed");
    let msg = msg.trim_start_matches("mise ERROR").trim().to_string();
    if cfg!(target_os = "linux") && (msg.contains("Failed to configure PHP") || msg.contains("Failed to build PHP")) {
        return format!("{}. {}", msg, PHP_LINUX_DEPS_HINT);
    }
    msg
}

/// Di Linux mise meng-compile PHP dari source; gagal configure hampir selalu
/// karena paket build belum terpasang.
pub const PHP_LINUX_DEPS_HINT: &str = "On Linux, mise builds PHP from source and needs build packages first. Debian/Ubuntu: sudo apt install build-essential autoconf bison re2c pkg-config libxml2-dev libsqlite3-dev libssl-dev libcurl4-openssl-dev libonig-dev libzip-dev libreadline-dev libpng-dev libjpeg-dev libfreetype-dev libicu-dev libgd-dev. Fedora: sudo dnf install gcc make autoconf bison re2c pkgconf libxml2-devel sqlite-devel openssl-devel libcurl-devel oniguruma-devel libzip-devel readline-devel libpng-devel libjpeg-turbo-devel freetype-devel libicu-devel gd-devel. Then install again.";

/// Level baris output mise untuk Logs: `mise ERROR …` dan `✗` adalah
/// error, `mise WARN …` peringatan. Progres (yang juga ditulis ke stderr) tidak.
pub fn line_level(line: &str) -> Option<&'static str> {
    let has = |w: &str| line.split_whitespace().take(3).any(|t| t == w);
    if has("ERROR") || has("✗") {
        Some("error")
    } else if has("WARN") {
        Some("warn")
    } else {
        None
    }
}

/// Uninstall gagal karena folder versi itu sedang dipakai proses lain
/// (Windows: "Access is denied (os error 5)" / "used by another process").
pub(super) fn uninstall_in_use(err: &str) -> bool {
    let e = err.to_lowercase();
    e.contains("in use") || e.contains("os error 5") || e.contains("os error 32") || e.contains("failed to remove")
}

pub(super) async fn capture(args: &[String], cwd: &Path) -> Result<String, String> {
    capture_on(&Host::Local, args, cwd).await
}

pub(super) async fn capture_on(host: &Host, args: &[String], cwd: &Path) -> Result<String, String> {
    let fut = command_on(host, args, cwd).stdout(Stdio::piped()).stderr(Stdio::piped()).output();
    let out = tokio::time::timeout(std::time::Duration::from_secs(30), fut)
        .await
        .map_err(|_| format!("mise {} timeout", args.join(" ")))?
        .map_err(|e| format!("could not run mise: {}", e))?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    } else {
        Err(map_error(&String::from_utf8_lossy(&out.stderr), &String::from_utf8_lossy(&out.stdout)))
    }
}

/// Parse `mise env --json`: objek `{ "NAMA": "nilai", ... }`. Nilai non-string
/// diabaikan.
pub fn parse_env(stdout: &str) -> Result<std::collections::HashMap<String, String>, String> {
    let v: Value = serde_json::from_str(stdout.trim()).map_err(|e| format!("mise env output is not valid: {}", e))?;
    let obj = v.as_object().ok_or_else(|| "mise env output is not an object".to_string())?;
    Ok(obj
        .iter()
        .filter_map(|(k, v)| v.as_str().map(|s| (k.clone(), s.to_string())))
        .collect())
}

/// Environment (PATH dan variabel lain) yang berlaku di `dir` menurut mise,
/// untuk menjalankan dev server project dengan versi tool yang benar.
pub async fn env_for(dir: &Path) -> Result<std::collections::HashMap<String, String>, String> {
    let out = capture(&["env".into(), "--json".into()], dir).await?;
    parse_env(&out)
}

/// Rapikan satu baris output mise untuk panel log. mise menggambar progress
/// bar dengan `\r`, kode ANSI, dan karakter blok/spinner walau tanpa terminal;
/// yang disimpan hanya keadaan terakhir baris itu, tanpa gambar bar-nya.
pub fn clean_log_line(raw: &str) -> Option<String> {
    let last = raw.rsplit('\r').find(|seg| !seg.trim().is_empty())?;
    let text: String = crate::sites::process::strip_ansi(last)
        .chars()
        .filter(|c| {
            let u = *c as u32;
            // Block Elements, Braille (spinner), dan karakter kontrol lain.
            !(0x2580..=0x259F).contains(&u) && !(0x2800..=0x28FF).contains(&u) && (!c.is_control() || *c == '\t')
        })
        .collect();
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if text.is_empty() { None } else { Some(text) }
}

fn log_payload(line: &str) -> serde_json::Value {
    let mut v = serde_json::json!({ "line": line, "stream": "stdout", "source": "MISE" });
    if let Some(level) = line_level(line) {
        v["level"] = serde_json::Value::String(level.into());
    }
    v
}

/// `mise install` yang sedang berjalan, untuk tombol Cancel.
pub(super) static INSTALL_PID: std::sync::Mutex<Option<u32>> = std::sync::Mutex::new(None);
pub(super) static INSTALL_CANCELLED: AtomicBool = AtomicBool::new(false);

/// Jalankan mise sambil men-stream output ke panel log (source `MISE`).
pub(super) async fn run_logged(app: &AppHandle, args: &[String], cwd: &Path) -> Result<(), String> {
    run_logged_on(app, &Host::Local, args, cwd).await
}

pub(super) async fn run_logged_on(app: &AppHandle, host: &Host, args: &[String], cwd: &Path) -> Result<(), String> {
    let emit = |line: &str, stream: &str| {
        let _ = app.emit("cmd-output", serde_json::json!({ "line": line, "stream": stream, "source": "MISE" }));
    };
    let where_ = match host {
        Host::Local => String::new(),
        Host::Wsl(d) => format!("  (in {})", d),
    };
    emit(&format!("mise {}{}", args.join(" "), where_), "stdout");

    let mut child = command_on(host, args, cwd)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("could not run mise: {}", e))?;
    let is_install = args.first().map(String::as_str) == Some("install");
    if is_install {
        INSTALL_CANCELLED.store(false, Ordering::SeqCst);
        *INSTALL_PID.lock().unwrap_or_else(|e| e.into_inner()) = child.id();
    }
    let stdout = child.stdout.take().ok_or("mise stdout not available")?;
    let stderr = child.stderr.take().ok_or("mise stderr not available")?;

    let app_out = app.clone();
    let out_task = tokio::spawn(async move {
        let mut lines = BufReader::new(stdout).lines();
        while let Ok(Some(l)) = lines.next_line().await {
            if let Some(l) = clean_log_line(&l) {
                let _ = app_out.emit("cmd-output", log_payload(&l));
            }
        }
    });
    let app_err = app.clone();
    let err_task = tokio::spawn(async move {
        let mut acc = Vec::new();
        let mut lines = BufReader::new(stderr).lines();
        while let Ok(Some(l)) = lines.next_line().await {
            if let Some(l) = clean_log_line(&l) {
                // mise menulis progress install ke stderr — bukan error; level
                // diambil dari isi baris.
                let _ = app_err.emit("cmd-output", log_payload(&l));
                acc.push(l);
            }
        }
        acc.join("\n")
    });

    let status = tokio::time::timeout(std::time::Duration::from_secs(20 * 60), child.wait())
        .await
        .map_err(|_| "mise timeout (20 menit)".to_string())?
        .map_err(|e| format!("waiting for mise failed: {}", e))?;
    let _ = out_task.await;
    let err = err_task.await.unwrap_or_default();
    if is_install {
        *INSTALL_PID.lock().unwrap_or_else(|e| e.into_inner()) = None;
        if INSTALL_CANCELLED.swap(false, Ordering::SeqCst) {
            emit("install cancelled", "stderr");
            return Err("Install cancelled.".to_string());
        }
    }
    if status.success() {
        Ok(())
    } else {
        let e = map_error(&err, "");
        emit(&e, "stderr");
        Err(e)
    }
}
