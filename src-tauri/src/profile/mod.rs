//! Profile request (N-E, v3.34). Lihat docs/testing/profile-spike.md.
//!
//! - Ekstensi: xhprof. Di Windows Kova mengunduh `php_xhprof.dll` dari sumber
//!   PECL yang sama dengan extension lain (`pecl.rs`) ke folder extension PHP
//!   project; `php.ini` tidak diubah. macOS/Linux: dipasang pengguna lewat
//!   `pecl install xhprof`.
//! - Memuat: saklar `profiler` per project. Saat dev server dijalankan Kova,
//!   ini milik Kova di `PHP_INI_SCAN_DIR` memuat xhprof (bila php.ini belum)
//!   dan `auto_prepend_file` ke stub Kova. Stub meneruskan ke prepend Dumps
//!   atau `auto_prepend_file` php.ini, supaya keduanya tetap jalan.
//! - Merekam: `armed.json` (filter path, lewati aset, kedaluwarsa). Request
//!   pertama yang cocok mengklaimnya dan menulis `runs/<id>.json` berisi hasil
//!   `xhprof_disable()`. Rust membaca file itu menjadi tabel fungsi dan
//!   flame graph.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::{Mutex, OnceLock};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use tauri::{AppHandle, Manager, Runtime};

use crate::commands::config::Project;
use crate::commands::util::{silent_command, LockExt};
use crate::sites::process::emit_log;

const PROFILE_PHP: &str = include_str!("profile.php");
/// Penanda armed berlaku selama ini (detik).
pub const ARM_SECS: u64 = 300;
/// Rekaman yang disimpan per project.
const KEEP_RUNS: usize = 10;
/// Batas ukuran file rekaman yang dibaca.
const MAX_RUN_BYTES: u64 = 64 * 1024 * 1024;
/// Batas flame graph: kedalaman, jumlah kotak, dan lebar minimum (bagian dari total).
const FLAME_DEPTH: usize = 64;
const FLAME_RECTS: usize = 3000;
const FLAME_MIN_SHARE: f64 = 0.002;
/// Batas baris tabel fungsi yang dikirim ke UI.
const MAX_FUNCS: usize = 500;

mod setup;
pub use setup::*;

mod analysis;
pub use analysis::*;

// ---------------------------------------------------------------------------
// Armed dan daftar rekaman

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Armed {
    pub id: String,
    #[serde(default)]
    pub path: String,
    #[serde(default)]
    pub skip_assets: bool,
    pub expires: u64,
}

/// Filter path dari pengguna: harus diawali `/`, tanpa spasi, maks 200 karakter.
pub fn clean_path(input: &str) -> Result<String, String> {
    let p = input.trim();
    if p.is_empty() {
        return Ok(String::new());
    }
    let p = if p.starts_with('/') { p.to_string() } else { format!("/{}", p) };
    if p.len() > 200 || p.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err("Use a path like /invoices, without spaces.".into());
    }
    Ok(p)
}

/// Id rekaman: hanya angka (dipakai sebagai nama file).
pub fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 20 && id.chars().all(|c| c.is_ascii_digit())
}

fn now_secs() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

fn now_millis() -> u128 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0)
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RunSummary {
    pub id: String,
    pub method: String,
    pub uri: String,
    pub time: u64,
    pub ms: f64,
}

/// Ringkasan rekaman tanpa membaca seluruh data (cukup bagian awal JSON).
fn summary_of(path: &Path) -> Option<RunSummary> {
    let text = std::fs::read_to_string(path).ok()?;
    #[derive(Deserialize)]
    struct Head {
        #[serde(default)]
        method: Option<String>,
        #[serde(default)]
        uri: Option<String>,
        #[serde(default)]
        time: Option<u64>,
        #[serde(default)]
        ms: Option<f64>,
    }
    let h: Head = serde_json::from_str(&text).ok()?;
    let id = path.file_stem()?.to_string_lossy().into_owned();
    Some(RunSummary { id, method: h.method.unwrap_or_else(|| "GET".into()), uri: h.uri.unwrap_or_else(|| "/".into()), time: h.time.unwrap_or(0), ms: h.ms.unwrap_or(0.0) })
}

/// Id rekaman di folder `runs`, terbaru dulu; yang lewat `KEEP_RUNS` dihapus.
pub fn list_run_ids(runs: &Path) -> Vec<String> {
    let mut ids: Vec<String> = std::fs::read_dir(runs)
        .map(|rd| {
            rd.filter_map(|e| e.ok())
                .filter_map(|e| e.file_name().to_str().and_then(|n| n.strip_suffix(".json")).map(str::to_string))
                .filter(|id| valid_id(id))
                .collect()
        })
        .unwrap_or_default();
    ids.sort_by(|a, b| b.len().cmp(&a.len()).then(b.cmp(a)));
    for old in ids.iter().skip(KEEP_RUNS) {
        let _ = std::fs::remove_file(runs.join(format!("{}.json", old)));
    }
    ids.truncate(KEEP_RUNS);
    ids
}

// ---------------------------------------------------------------------------
// Perintah Tauri

fn find_project(app: &AppHandle, id: &str) -> Result<Project, String> {
    let state = app.state::<std::sync::Mutex<crate::commands::config::ConfigState>>();
    let cfg = state.lock_or_recover();
    cfg.projects.iter().find(|p| p.id == id).cloned().ok_or_else(|| "This project is no longer in Kova.".to_string())
}

/// Alasan project tidak bisa diprofil, atau `None`.
pub fn unsupported_reason(site: &Project) -> Option<String> {
    if site.wsl {
        Some("Profiling projects that run inside WSL is not supported yet. Kova can only load xhprof into PHP it starts on this PC.".into())
    } else if !site.run_mode.is_command() {
        Some("Profiling projects that run in a container is not supported yet. Kova can only load xhprof into PHP it starts on this PC.".into())
    } else {
        None
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileStatus {
    php: bool,
    unsupported: Option<String>,
    php_version: Option<String>,
    /// `8.4, NTS, x64`
    build: Option<String>,
    /// loaded (php.ini) | file (Kova memuatnya) | missing
    xhprof: &'static str,
    xhprof_version: Option<String>,
    /// Kova bisa mengunduh xhprof di platform ini (Windows).
    can_install: bool,
    on: bool,
    /// Dev server yang berjalan sudah dimulai dengan xhprof dari Kova.
    active: bool,
    armed: Option<Armed>,
    /// Penanda lewat waktu tanpa request yang cocok (path filternya).
    timed_out: Option<String>,
    runs: Vec<RunSummary>,
    error: Option<String>,
}

fn build_label(b: &crate::pecl::PhpBuild) -> String {
    format!("{}, {}, {}", b.minor, if b.thread_safe { "TS" } else { "NTS" }, if b.x64 { "x64" } else { "x86" })
}

/// Cek ringan untuk menampilkan tab Profile: project PHP di folder lokal.
#[tauri::command]
pub fn profile_supported(app: AppHandle, project_id: String) -> bool {
    find_project(&app, &project_id).map(|s| !s.path.is_empty() && crate::debug::is_php(&s.path)).unwrap_or(false)
}

#[tauri::command]
pub async fn profile_status(app: AppHandle, project_id: String, probe_php: Option<bool>) -> Result<ProfileStatus, String> {
    let site = find_project(&app, &project_id)?;
    let php = !site.path.is_empty() && crate::debug::is_php(&site.path);
    let mut s = ProfileStatus {
        php,
        unsupported: unsupported_reason(&site),
        php_version: None,
        build: None,
        xhprof: "missing",
        xhprof_version: None,
        can_install: cfg!(windows),
        on: site.profiler,
        active: loaded_set().lock_or_recover().contains(&site.id),
        armed: None,
        timed_out: None,
        runs: vec![],
        error: None,
    };
    if !php || s.unsupported.is_some() {
        return Ok(s);
    }
    if let Some(dir) = project_dir(&app, &site) {
        let armed_file = dir.join("armed.json");
        if let Some(a) = std::fs::read_to_string(&armed_file).ok().and_then(|t| serde_json::from_str::<Armed>(&t).ok()) {
            if a.expires < now_secs() {
                let _ = std::fs::remove_file(&armed_file);
                s.timed_out = Some(a.path);
            } else {
                s.armed = Some(a);
            }
        }
        let runs = dir.join("runs");
        s.runs = list_run_ids(&runs).iter().filter_map(|id| summary_of(&runs.join(format!("{}.json", id)))).collect();
    }
    if probe_php != Some(false) {
        match probe(&site.path).await {
            Ok(p) => {
                s.php_version = Some(p.version);
                s.build = p.build.as_ref().map(build_label);
                s.xhprof = if p.loaded.is_some() { "loaded" } else if p.file.is_some() { "file" } else { "missing" };
                s.xhprof_version = p.loaded;
            }
            Err(e) => s.error = Some(e),
        }
    }
    Ok(s)
}

/// Unduh `php_xhprof.dll` untuk PHP project ini (Windows). php.ini tidak diubah.
#[tauri::command]
pub async fn profile_install(app: AppHandle, project_id: String) -> Result<String, String> {
    let site = find_project(&app, &project_id)?;
    if let Some(r) = unsupported_reason(&site) {
        return Err(r);
    }
    if !cfg!(windows) {
        return Err("Kova downloads xhprof on Windows only. On macOS or Linux run `pecl install xhprof`, then check again.".into());
    }
    let p = probe(&site.path).await?;
    if p.loaded.is_some() || p.file.is_some() {
        return Ok(format!("xhprof is already installed for PHP {}", p.version));
    }
    let build = p.build.clone().ok_or_else(|| "Could not read the PHP build type.".to_string())?;
    let php_dir = p.binary.parent().map(Path::to_path_buf).ok_or_else(|| "The PHP folder is unknown.".to_string())?;
    let got = crate::pecl::install("xhprof", &build, &p.ext_dir, &php_dir).await.map_err(|e| {
        if e.contains("no xhprof build") || e.contains("no stable release") {
            format!("No xhprof build for PHP {} ({}) yet. Nothing was changed in php.ini.", p.version, build_label(&build))
        } else {
            format!("{}. Nothing was changed in php.ini.", e)
        }
    })?;
    let line = format!("[profile] xhprof {} installed for PHP {} ({})", got.version, p.version, got.file);
    emit_log(&app, &site.name, &line, None);
    Ok(format!("xhprof {} installed for PHP {} ({})", got.version, p.version, build_label(&build)))
}

#[tauri::command]
pub fn profile_arm(app: AppHandle, project_id: String, path: String, skip_assets: bool) -> Result<Armed, String> {
    let site = find_project(&app, &project_id)?;
    if let Some(r) = unsupported_reason(&site) {
        return Err(r);
    }
    if !loaded_set().lock_or_recover().contains(&site.id) {
        return Err(format!("xhprof is not loaded in {}. Turn on Load xhprof, then restart the project.", site.name));
    }
    let dir = project_dir(&app, &site).ok_or_else(|| "Kova's data folder is unknown.".to_string())?;
    let armed = Armed { id: now_millis().to_string(), path: clean_path(&path)?, skip_assets, expires: now_secs() + ARM_SECS };
    std::fs::create_dir_all(&dir).map_err(|e| format!("Could not create {}: {}", dir.display(), e))?;
    let text = serde_json::to_string(&armed).map_err(|e| e.to_string())?;
    // Tulis ke file sementara lalu rename, supaya PHP tidak membaca setengah file.
    let tmp = dir.join("armed.tmp");
    std::fs::write(&tmp, text).and_then(|_| std::fs::rename(&tmp, dir.join("armed.json"))).map_err(|e| format!("Could not start recording: {}", e))?;
    Ok(armed)
}

#[tauri::command]
pub fn profile_cancel(app: AppHandle, project_id: String) -> Result<(), String> {
    let site = find_project(&app, &project_id)?;
    if let Some(dir) = project_dir(&app, &site) {
        let _ = std::fs::remove_file(dir.join("armed.json"));
    }
    Ok(())
}

fn run_file(app: &AppHandle, project_id: &str, id: &str) -> Result<(Project, PathBuf), String> {
    if !valid_id(id) {
        return Err("This recording id is not valid.".into());
    }
    let site = find_project(app, project_id)?;
    let dir = project_dir(app, &site).ok_or_else(|| "Kova's data folder is unknown.".to_string())?;
    Ok((site, dir.join("runs").join(format!("{}.json", id))))
}

#[tauri::command]
pub async fn profile_get(app: AppHandle, project_id: String, id: String) -> Result<Profile, String> {
    let (site, file) = run_file(&app, &project_id, &id)?;
    let size = std::fs::metadata(&file).map_err(|_| "This recording is no longer there.".to_string())?.len();
    if size > MAX_RUN_BYTES {
        return Err("This recording is too large to show (over 64 MB).".into());
    }
    tokio::task::spawn_blocking(move || {
        let text = std::fs::read_to_string(&file).map_err(|e| format!("Could not read the recording: {}", e))?;
        parse_run(&text, &site.path)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn profile_delete(app: AppHandle, project_id: String, id: String) -> Result<(), String> {
    let (_, file) = run_file(&app, &project_id, &id)?;
    std::fs::remove_file(&file).or_else(|e| if e.kind() == std::io::ErrorKind::NotFound { Ok(()) } else { Err(e) }).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests;
