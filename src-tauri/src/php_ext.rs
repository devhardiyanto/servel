//! PHP extensions dan sertifikat HTTPS per versi PHP.
//!
//! `php.ini` berlaku per instalasi PHP, jadi perubahan di sini berlaku untuk
//! semua project yang memakai versi itu, di Kova maupun di terminal.
//!
//! Setiap penulisan:
//! 1. mem-backup `php.ini` (`php.ini.servel-<epoch>.bak`, 5 terakhir),
//! 2. menulis perubahan,
//! 3. menjalankan `php -m` lagi. Bila PHP gagal start atau extension yang
//!    diminta tidak berubah status, `php.ini` dikembalikan dari backup.
//!
//! Modul ini hanya mengaktifkan extension yang file-nya sudah ada di folder
//! extension; unduhan PECL (Windows) ada di `pecl.rs`.

use serde::Serialize;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;
use tokio::sync::Mutex;

use crate::commands::util::silent_command;

/// Satu operasi tulis `php.ini` pada satu waktu.
static WRITE_LOCK: Mutex<()> = Mutex::const_new(());

const BACKUP_PREFIX: &str = "php.ini.servel-";
const BACKUP_SUFFIX: &str = ".bak";
const BACKUP_KEEP: usize = 5;

mod ini;
pub use ini::*;

// ---------------------------------------------------------------------------
// Bagian yang menjalankan PHP dan menulis file
// ---------------------------------------------------------------------------

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct PhpExt {
    pub name: String,
    pub loaded: bool,
    /// Ada file-nya di folder extension (bisa diaktifkan/nonaktifkan).
    pub available: bool,
    /// Dimuat tanpa file terpisah (dikompilasi ke dalam PHP); tidak bisa diubah.
    pub builtin: bool,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct HttpsStatus {
    pub ok: bool,
    pub cainfo: Option<String>,
    pub cafile: Option<String>,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct PhpExtStatus {
    pub version: String,
    pub binary: String,
    pub ini_path: String,
    pub ini_exists: bool,
    pub extension_dir: String,
    pub extensions: Vec<PhpExt>,
    /// Hanya Windows: PHP di Windows tidak membawa daftar CA sendiri.
    pub https: Option<HttpsStatus>,
    /// Extension PECL bisa diunduh dari aplikasi (hanya Windows; di
    /// macOS/Linux extension dikompilasi lewat `pecl install`).
    pub can_install: bool,
}

struct PhpInstall {
    version: String,
    binary: PathBuf,
}

/// Lokasi `php` untuk versi tertentu. Dengan mise: `mise where php@<v>`.
/// Tanpa mise: `php` di PATH, versinya apa pun yang aktif.
async fn locate(version: Option<&str>) -> Result<PhpInstall, String> {
    if crate::mise::provider_is_mise().await {
        let version = match version {
            Some(v) => v.to_string(),
            None => crate::mise::get_active("php")
                .await?
                .ok_or_else(|| "no active PHP version yet".to_string())?,
        };
        let dir = crate::mise::install_dir("php", &version).await?;
        let candidates = [dir.join("php.exe"), dir.join("bin").join("php"), dir.join("php")];
        let binary = candidates
            .into_iter()
            .find(|p| p.is_file())
            .ok_or_else(|| format!("php not found in {}", dir.display()))?;
        return Ok(PhpInstall { version, binary });
    }
    let out = run(Path::new("php"), &["-r", "echo PHP_BINARY, \"\\n\", PHP_VERSION;"]).await?;
    let mut lines = out.0.lines();
    let binary = lines.next().unwrap_or("").trim().to_string();
    let version = lines.next().unwrap_or("").trim().to_string();
    if binary.is_empty() {
        return Err("php not found on PATH".to_string());
    }
    Ok(PhpInstall { version, binary: PathBuf::from(binary) })
}

/// Jalankan php → (stdout, stderr, sukses).
async fn run(binary: &Path, args: &[&str]) -> Result<(String, String, bool), String> {
    let mut cmd = silent_command(&binary.to_string_lossy());
    cmd.args(args).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let out = tokio::time::timeout(Duration::from_secs(20), cmd.output())
        .await
        .map_err(|_| "php did not respond (timeout)".to_string())?
        .map_err(|e| format!("could not run php: {}", e))?;
    Ok((
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
        out.status.success(),
    ))
}

/// `php.ini` yang dipakai, atau lokasi yang akan dibuat bila belum ada.
async fn ini_path(install: &PhpInstall) -> Result<PathBuf, String> {
    // Utamakan fungsi PHP: tidak bergantung pada format `php --ini`, yang
    // berubah di PHP 8.5 (path dikutip; `--ini` bisa ditolak dengan
    // "Unknown argument for --ini"). `--ini` tetap jadi cadangan.
    let (out, _, ok) = run(&install.binary, &["-r", INI_PROBE]).await?;
    let (loaded, config_dir) = if ok { parse_ini_probe(&out) } else { (None, None) };
    let (loaded, config_dir) = if loaded.is_none() && config_dir.is_none() {
        let (out, _, _) = run(&install.binary, &["--ini"]).await?;
        (
            ini_field(&out, "Loaded Configuration File"),
            ini_field(&out, "Configuration File (php.ini) Path"),
        )
    } else {
        (loaded, config_dir)
    };
    if let Some(p) = loaded {
        return Ok(PathBuf::from(p));
    }
    // Windows mencari php.ini di samping php.exe; di Unix pakai folder
    // konfigurasi yang dilaporkan PHP.
    if cfg!(windows) {
        if let Some(dir) = install.binary.parent() {
            return Ok(dir.join("php.ini"));
        }
    }
    let dir = config_dir.ok_or_else(|| "php.ini location is unknown".to_string())?;
    Ok(PathBuf::from(dir).join("php.ini"))
}

/// Baris 1: php.ini yang dimuat (kosong bila tidak ada); baris 2: folder
/// konfigurasi bawaan PHP.
const INI_PROBE: &str = "echo php_ini_loaded_file() ?: '', PHP_EOL, PHP_CONFIG_FILE_PATH, PHP_EOL;";

fn parse_ini_probe(out: &str) -> (Option<String>, Option<String>) {
    let mut lines = out.lines().map(|l| l.trim().to_string());
    let loaded = lines.next().filter(|l| !l.is_empty());
    let dir = lines.next().filter(|l| !l.is_empty());
    (loaded, dir)
}

/// Folder extension yang benar-benar dipakai. Di Windows `extension_dir`
/// bawaan bisa relatif ("ext") atau menunjuk folder yang tidak ada; dalam
/// kasus itu dipakai `<folder php>\ext`.
fn resolve_ext_dir(reported: &str, binary: &Path) -> (PathBuf, bool) {
    let p = PathBuf::from(reported.trim());
    if p.is_absolute() && p.is_dir() {
        return (p, false);
    }
    let fallback = binary.parent().map(|d| d.join("ext")).unwrap_or_default();
    (fallback, true)
}

async fn modules(install: &PhpInstall) -> Result<(BTreeSet<String>, Option<String>, bool), String> {
    let (out, err, ok) = run(&install.binary, &["-m"]).await?;
    let warning = startup_warning(&err).or_else(|| startup_warning(&out));
    Ok((parse_modules(&out), warning, ok))
}

mod status;
use status::{status_of};

mod backup;
use backup::{initial_ini, write_checked};

#[tauri::command]
pub async fn php_ext_status(version: Option<String>) -> Result<PhpExtStatus, String> {
    let install = locate(version.as_deref()).await?;
    status_of(&install).await
}

#[tauri::command]
pub async fn php_ext_set(version: Option<String>, name: String, enable: bool) -> Result<PhpExtStatus, String> {
    let _guard = WRITE_LOCK.lock().await;
    let install = locate(version.as_deref()).await?;
    set_ext(&install, &name, enable).await
}

async fn set_ext(install: &PhpInstall, name: &str, enable: bool) -> Result<PhpExtStatus, String> {
    let name = ext_name(name);
    if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
        return Err(format!("extension name is not valid: {}", name));
    }
    let before = status_of(install).await?;
    let ext = before
        .extensions
        .iter()
        .find(|e| e.name == name)
        .ok_or_else(|| format!("extension {} is not in {}", name, before.extension_dir))?;
    if ext.builtin {
        return Err(format!("{} is built into this PHP and cannot be turned off", name));
    }

    let ini = PathBuf::from(&before.ini_path);
    let mut text = if ini.is_file() {
        std::fs::read_to_string(&ini).map_err(|e| format!("could not read php.ini: {}", e))?
    } else {
        initial_ini(&ini)
    };
    if enable {
        // extension_dir bawaan Windows bisa relatif ("ext") → extension gagal
        // dimuat bila PHP dijalankan dari folder lain. Tetapkan path absolut.
        let (info, _, _) = run(&install.binary, &["-r", "echo ini_get('extension_dir');"]).await?;
        let (dir, needs_fix) = resolve_ext_dir(&info, &install.binary);
        if needs_fix && dir.is_dir() {
            text = set_directive(&text, "extension_dir", &dir.to_string_lossy());
        }
    }
    let text = set_extension(&text, &name, enable);
    let wanted = name.clone();
    write_checked(install, &ini, &text, move |loaded| match (enable, loaded.contains(&wanted)) {
        (true, false) => Err(format!("{} still does not load", wanted)),
        (false, true) => Err(format!("{} is still loaded (another .ini file may turn it on)", wanted)),
        _ => Ok(()),
    })
    .await?;
    status_of(install).await
}

/// Unduh extension PECL (redis, xdebug, imagick, ...) untuk versi PHP ini,
/// pasang DLL-nya, lalu aktifkan. Bila PHP menolak DLL itu, `php.ini`
/// dikembalikan (oleh `set_ext`) dan DLL yang baru ditulis dihapus lagi.
#[tauri::command]
pub async fn php_ext_install(app: tauri::AppHandle, version: Option<String>, name: String) -> Result<PhpExtStatus, String> {
    if !cfg!(windows) {
        return Err("extension downloads are for Windows only; on macOS/Linux use `pecl install`".to_string());
    }
    let name = name.trim().to_ascii_lowercase();
    if !crate::pecl::valid_name(&name) {
        return Err(format!("extension name is not valid: {}", name));
    }
    let _guard = WRITE_LOCK.lock().await;
    let install = locate(version.as_deref()).await?;
    let before = status_of(&install).await?;
    if let Some(e) = before.extensions.iter().find(|e| e.name == name) {
        return Err(if e.loaded {
            format!("{} is already on", name)
        } else {
            format!("{} is already in the extension folder; turn it on with its switch", name)
        });
    }
    let (out, _, _) = run(
        &install.binary,
        &["-r", "echo PHP_MAJOR_VERSION, '.', PHP_MINOR_VERSION, \"\\n\", PHP_ZTS, \"\\n\", PHP_INT_SIZE;"],
    )
    .await?;
    let build = crate::pecl::parse_build(&out).ok_or_else(|| "could not read the PHP build type".to_string())?;
    let ext_dir = PathBuf::from(&before.extension_dir);
    let php_dir = install.binary.parent().map(Path::to_path_buf).ok_or_else(|| "php folder is unknown".to_string())?;
    let got = crate::pecl::install(&name, &build, &ext_dir, &php_dir).await?;
    {
        use tauri::Emitter;
        let extra = if got.support_dlls > 0 { format!(", {} support libraries", got.support_dlls) } else { String::new() };
        let line = format!("{} {} installed for PHP {} ({}{})", name, got.version, install.version, got.file, extra);
        let _ = app.emit("cmd-output", serde_json::json!({ "line": line, "stream": "stdout", "source": "PHP" }));
    }
    match set_ext(&install, &name, true).await {
        Ok(status) => Ok(status),
        Err(e) => {
            let _ = std::fs::remove_file(ext_dir.join(format!("php_{}.dll", name)));
            Err(format!("{} {} was downloaded, but PHP rejected it: {}", name, got.version, e))
        }
    }
}

/// File CA bundle yang sudah ada di mesin (Git for Windows), atau `None`.
#[cfg(target_os = "windows")]
fn find_ca_bundle() -> Option<PathBuf> {
    let mut roots: Vec<PathBuf> = Vec::new();
    for var in ["ProgramFiles", "ProgramW6432", "LOCALAPPDATA"] {
        if let Some(v) = std::env::var_os(var) {
            let base = PathBuf::from(v);
            roots.push(base.join("Git"));
            roots.push(base.join("Programs").join("Git"));
        }
    }
    let rel = ["mingw64/etc/ssl/certs/ca-bundle.crt", "usr/ssl/certs/ca-bundle.crt", "mingw64/ssl/certs/ca-bundle.crt"];
    roots
        .iter()
        .flat_map(|r| rel.iter().map(move |p| r.join(p)))
        .find(|p| p.is_file())
}

/// Tanpa Git: ekspor sertifikat root Windows ke PEM di folder data Kova.
/// Windows mengunduh sebagian root hanya saat dibutuhkan, jadi daftar ini bisa
/// kurang lengkap dibanding bundle Git; dipakai hanya sebagai cadangan.
#[cfg(target_os = "windows")]
fn export_windows_roots(target: &Path) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    if let Some(dir) = target.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("could not create {}: {}", dir.display(), e))?;
    }
    let script = format!(
        "$c = @(Get-ChildItem Cert:\\LocalMachine\\Root) + @(Get-ChildItem Cert:\\CurrentUser\\Root) | Sort-Object Thumbprint -Unique; \
         $o = foreach ($x in $c) {{ '-----BEGIN CERTIFICATE-----'; [Convert]::ToBase64String($x.RawData, 'InsertLineBreaks'); '-----END CERTIFICATE-----' }}; \
         [IO.File]::WriteAllLines('{}', [string[]]$o)",
        target.to_string_lossy().replace('\'', "''")
    );
    let ok = std::process::Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command", &script])
        .creation_flags(0x08000000)
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    if ok && target.is_file() {
        Ok(())
    } else {
        Err("could not export the Windows certificates".to_string())
    }
}

/// Isi `curl.cainfo` dan `openssl.cafile` di php.ini versi ini (Windows).
#[tauri::command]
pub async fn php_ext_fix_https(app: tauri::AppHandle, version: Option<String>) -> Result<PhpExtStatus, String> {
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (&app, &version);
        Err("only needed on Windows; PHP on macOS/Linux uses the system certificates".to_string())
    }
    #[cfg(target_os = "windows")]
    {
        use tauri::Manager;
        let _guard = WRITE_LOCK.lock().await;
        let install = locate(version.as_deref()).await?;
        let bundle = match find_ca_bundle() {
            Some(b) => b,
            None => {
                let target = app
                    .path()
                    .app_data_dir()
                    .map_err(|e| format!("Kova's data folder is unknown: {}", e))?
                    .join("certs")
                    .join("ca-bundle.pem");
                export_windows_roots(&target)?;
                target
            }
        };
        // Garis miring maju: aman di php.ini tanpa escape.
        let bundle_str = bundle.to_string_lossy().replace('\\', "/");
        let ini = ini_path(&install).await?;
        let text = if ini.is_file() {
            std::fs::read_to_string(&ini).map_err(|e| format!("could not read php.ini: {}", e))?
        } else {
            initial_ini(&ini)
        };
        let text = set_directive(&text, "curl.cainfo", &bundle_str);
        let text = set_directive(&text, "openssl.cafile", &bundle_str);
        write_checked(&install, &ini, &text, |_| Ok(())).await?;
        status_of(&install).await
    }
}

#[cfg(test)]
mod tests;
