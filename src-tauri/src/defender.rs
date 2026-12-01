//! Pengecualian Windows Defender untuk folder project (fitur C, v3.30).
//!
//! Pemindaian real-time Defender memperlambat `composer install`, `npm
//! install`, watcher, dan dev server di folder project. Kova bisa menambahkan
//! folder project ke daftar pengecualian Defender. Butuh izin admin, jadi
//! Windows selalu menampilkan UAC; Kova tidak pernah menambahkan apa pun tanpa
//! klik pengguna.
//!
//! Daftar pengecualian Defender hanya bisa dibaca admin, jadi Kova mencatat
//! folder yang pernah ia tambahkan sendiri di `<data>/defender.json`.

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::Serialize;
use tauri::{AppHandle, Manager, Runtime};

use crate::commands::util::LockExt;

/// String untuk PowerShell berkutip tunggal: `'` digandakan.
pub fn ps_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "''"))
}

/// Perintah yang dijalankan PowerShell admin.
pub fn exclusion_script(paths: &[String]) -> String {
    let list = paths.iter().map(|p| ps_quote(p)).collect::<Vec<_>>().join(",");
    format!("$ErrorActionPreference='Stop'; Add-MpPreference -ExclusionPath @({})", list)
}

/// Base64 dari UTF-16LE, format `-EncodedCommand` PowerShell. Path tidak
/// pernah masuk ke baris perintah sebagai teks biasa.
pub fn encode_command(script: &str) -> String {
    let bytes: Vec<u8> = script.encode_utf16().flat_map(|u| u.to_le_bytes()).collect();
    base64(&bytes)
}

fn base64(data: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let b = [chunk[0], *chunk.get(1).unwrap_or(&0), *chunk.get(2).unwrap_or(&0)];
        let n = ((b[0] as u32) << 16) | ((b[1] as u32) << 8) | b[2] as u32;
        out.push(T[(n >> 18) as usize & 63] as char);
        out.push(T[(n >> 12) as usize & 63] as char);
        out.push(if chunk.len() > 1 { T[(n >> 6) as usize & 63] as char } else { '=' });
        out.push(if chunk.len() > 2 { T[n as usize & 63] as char } else { '=' });
    }
    out
}

/// Kunci perbandingan path: huruf kecil, `\`, tanpa pemisah di akhir.
pub fn key(path: &str) -> String {
    path.replace('/', "\\").trim_end_matches('\\').to_lowercase()
}

fn store<R: Runtime>(app: &AppHandle<R>) -> Option<PathBuf> {
    app.path().app_data_dir().ok().map(|d| d.join("defender.json"))
}

/// Folder yang pernah dikecualikan lewat Kova (kunci `key`).
pub fn excluded<R: Runtime>(app: &AppHandle<R>) -> Vec<String> {
    store(app)
        .and_then(|f| std::fs::read_to_string(f).ok())
        .and_then(|t| serde_json::from_str::<Vec<String>>(&t).ok())
        .unwrap_or_default()
}

fn remember<R: Runtime>(app: &AppHandle<R>, paths: &[String]) {
    let Some(file) = store(app) else { return };
    let mut all = excluded(app);
    for p in paths {
        let k = key(p);
        if !all.contains(&k) {
            all.push(k);
        }
    }
    if let Some(dir) = file.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let _ = std::fs::write(file, serde_json::to_string_pretty(&all).unwrap_or_default());
}

pub fn is_excluded<R: Runtime>(app: &AppHandle<R>, path: &str) -> bool {
    let k = key(path);
    excluded(app).iter().any(|e| k == *e || k.starts_with(&format!("{}\\", e)))
}

/// Defender real-time aktif (Some(true)), mati atau bukan antivirus utama
/// (Some(false)), atau tidak bisa dibaca (None). Disimpan 10 menit.
static REALTIME: Mutex<Option<(Instant, Option<bool>)>> = Mutex::new(None);

pub async fn realtime() -> Option<bool> {
    if !cfg!(windows) {
        return None;
    }
    if let Some((at, v)) = *REALTIME.lock_or_recover() {
        if at.elapsed() < Duration::from_secs(600) {
            return v;
        }
    }
    let v = read_realtime().await;
    *REALTIME.lock_or_recover() = Some((Instant::now(), v));
    v
}

async fn read_realtime() -> Option<bool> {
    let script = "$s = Get-MpComputerStatus; if ($s.RealTimeProtectionEnabled -and $s.AMRunningMode -eq 'Normal') { 'on' } else { 'off' }";
    let mut cmd = crate::commands::util::silent_command("powershell.exe");
    cmd.args(["-NoProfile", "-NonInteractive", "-Command", script]).stdout(std::process::Stdio::piped());
    let out = tokio::time::timeout(Duration::from_secs(15), cmd.output()).await.ok()?.ok()?;
    match String::from_utf8_lossy(&out.stdout).trim() {
        "on" => Some(true),
        "off" => Some(false),
        _ => None,
    }
}

/// Tambahkan folder ke pengecualian Defender lewat PowerShell admin (UAC).
pub async fn exclude<R: Runtime>(app: &AppHandle<R>, paths: Vec<String>) -> Result<String, String> {
    if !cfg!(windows) {
        return Err("Windows Defender exclusions are only for Windows.".into());
    }
    let mut clean = vec![];
    for p in paths {
        let path = Path::new(&p);
        if !path.is_absolute() || !path.is_dir() {
            return Err(format!("Folder not found: {}", p));
        }
        if crate::sites::process::is_unc(&p) {
            return Err("Network and WSL folders cannot be excluded from Windows Defender here.".into());
        }
        clean.push(p.trim_end_matches(['\\', '/']).to_string());
    }
    if clean.is_empty() {
        return Ok("Nothing to add.".into());
    }
    let inner = encode_command(&exclusion_script(&clean));
    // PowerShell biasa membuka PowerShell admin (UAC) dan menunggu hasilnya.
    let outer = format!(
        "try {{ $p = Start-Process powershell.exe -Verb RunAs -Wait -PassThru -WindowStyle Hidden -ArgumentList '-NoProfile','-NonInteractive','-EncodedCommand','{}'; exit $p.ExitCode }} catch {{ exit 1223 }}",
        inner
    );
    let mut cmd = crate::commands::util::silent_command("powershell.exe");
    cmd.args(["-NoProfile", "-NonInteractive", "-Command", &outer]);
    let status = cmd.status().await.map_err(|e| format!("Could not start PowerShell: {}", e))?;
    match status.code() {
        Some(0) => {
            remember(app, &clean);
            Ok(format!(
                "Windows Defender no longer scans {}.",
                if clean.len() == 1 { clean[0].clone() } else { format!("{} folders", clean.len()) }
            ))
        }
        // ERROR_CANCELLED: UAC ditolak.
        Some(1223) => Err("Windows did not get administrator approval, so nothing changed.".into()),
        Some(c) => Err(format!(
            "Windows Defender did not accept the exclusion (exit {}). It may be managed by your organization or another antivirus.",
            c
        )),
        None => Err("PowerShell stopped before it finished.".into()),
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DefenderStatus {
    /// Windows saja.
    supported: bool,
    /// Real-time Defender aktif: true/false, atau null bila tidak terbaca.
    realtime: Option<bool>,
    /// Folder project yang belum dikecualikan lewat Kova.
    pending: Vec<String>,
    /// Folder project yang sudah dikecualikan lewat Kova.
    done: Vec<String>,
}

fn project_folders(app: &AppHandle) -> Vec<String> {
    let state = app.state::<Mutex<crate::commands::config::ConfigState>>();
    let cfg = state.lock_or_recover();
    let mut v: Vec<String> = cfg
        .projects
        .iter()
        .filter(|p| !p.path.is_empty() && !p.wsl && !crate::sites::process::is_unc(&p.path))
        .map(|p| p.path.clone())
        .collect();
    v.sort_by_key(|p| key(p));
    v.dedup_by_key(|p| key(p));
    v
}

#[tauri::command]
pub async fn defender_status(app: AppHandle) -> DefenderStatus {
    if !cfg!(windows) {
        return DefenderStatus { supported: false, realtime: None, pending: vec![], done: vec![] };
    }
    let rt = realtime().await;
    let (done, pending): (Vec<String>, Vec<String>) = project_folders(&app).into_iter().partition(|p| is_excluded(&app, p));
    DefenderStatus { supported: true, realtime: rt, pending, done }
}

/// Hanya folder project yang ada di Kova yang bisa dikecualikan dari sini.
#[tauri::command]
pub async fn defender_exclude(app: AppHandle, paths: Vec<String>) -> Result<String, String> {
    let known: Vec<String> = project_folders(&app).iter().map(|p| key(p)).collect();
    if let Some(p) = paths.iter().find(|p| !known.contains(&key(p))) {
        return Err(format!("{} is not a Kova project folder.", p));
    }
    exclude(&app, paths).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn script_quotes_paths() {
        let s = exclusion_script(&["C:\\dev\\acme".into(), "C:\\dev\\it's here".into()]);
        assert_eq!(s, "$ErrorActionPreference='Stop'; Add-MpPreference -ExclusionPath @('C:\\dev\\acme','C:\\dev\\it''s here')");
    }

    #[test]
    fn encoded_command_is_utf16_base64() {
        // "ab" → 61 00 62 00
        assert_eq!(encode_command("ab"), "YQBiAA==");
        assert_eq!(base64(b"Man"), "TWFu");
        assert_eq!(base64(b"Ma"), "TWE=");
        assert_eq!(base64(b"M"), "TQ==");
    }

    #[test]
    fn keys_ignore_case_and_trailing_slash() {
        assert_eq!(key("C:/Dev/Acme/"), "c:\\dev\\acme");
        assert_eq!(key("C:\\dev\\acme"), "c:\\dev\\acme");
    }
}
