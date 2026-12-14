use super::*;

// ---------------------------------------------------------------------------
// Runtimes di distro WSL
// ---------------------------------------------------------------------------

/// `~/.config/mise` dan `~/.tool-versions` milik pengguna di distro.
pub(super) async fn wsl_global_roots(distro: &str) -> Vec<String> {
    let out = silent_command("wsl.exe")
        .args(["-d", distro, "--exec", "sh", "-c", "printf %s \"$HOME\""])
        .env("WSL_UTF8", "1")
        .output()
        .await;
    let home = out.ok().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default();
    if home.is_empty() {
        return Vec::new();
    }
    vec![format!("{}/.config/mise", home), format!("{}/.tool-versions", home)]
}

/// Nama distro dari `wsl.exe -l -q` (UTF-16 tanpa WSL_UTF8; dibersihkan dari NUL).
pub fn parse_distros(out: &[u8]) -> Vec<String> {
    let text: String = if out.len() >= 2 && out[1] == 0 {
        let u16s: Vec<u16> = out.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        String::from_utf16_lossy(&u16s)
    } else {
        String::from_utf8_lossy(out).into_owned()
    };
    text.lines()
        .map(|l| l.trim_matches(|c: char| c.is_whitespace() || c == '\u{feff}' || c == '\0').to_string())
        .filter(|l| !l.is_empty() && !l.starts_with("docker-desktop") && l.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_')))
        .collect()
}

/// Distro WSL yang terpasang (Windows saja; di OS lain kosong).
#[tauri::command]
pub async fn wsl_distros() -> Vec<String> {
    if !cfg!(windows) {
        return Vec::new();
    }
    match silent_command("wsl.exe").args(["-l", "-q"]).output().await {
        Ok(o) if o.status.success() => parse_distros(&o.stdout),
        _ => Vec::new(),
    }
}

/// Versi mise di distro, `None` bila belum terpasang.
#[tauri::command]
pub async fn wsl_mise_version(distro: String) -> Result<Option<String>, String> {
    let host = host_of(&Some(distro))?;
    Ok(capture_on(&host, &["--version".into()], &home_dir()).await.ok().and_then(|o| parse_version(&o)))
}

/// Pasang mise di distro dengan installer resminya (`curl https://mise.run | sh`),
/// ke `~/.local/bin` pengguna di distro. Output ke panel log.
#[tauri::command]
pub async fn wsl_mise_install(app: AppHandle, distro: String) -> Result<(), String> {
    let Host::Wsl(d) = host_of(&Some(distro))? else { return Err("no distro".into()) };
    let emit = |line: &str, stream: &str| {
        let _ = app.emit("cmd-output", serde_json::json!({ "line": line, "stream": stream, "source": "MISE" }));
    };
    emit(&format!("curl https://mise.run | sh  (in {})", d), "stdout");
    let out = silent_command("wsl.exe")
        .args(["-d", &d, "--cd", "~", "--exec", "bash", "-lc", "curl -fsSL https://mise.run | sh"])
        .env("WSL_UTF8", "1")
        .output()
        .await
        .map_err(|e| format!("could not run wsl.exe: {}", e))?;
    for l in String::from_utf8_lossy(&out.stdout).lines().chain(String::from_utf8_lossy(&out.stderr).lines()) {
        if let Some(l) = clean_log_line(l) {
            emit(&l, "stdout");
        }
    }
    if out.status.success() {
        Ok(())
    } else {
        Err(format!("installing mise in {} failed (is curl installed there?)", d))
    }
}
