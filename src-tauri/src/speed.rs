//! Dev server PHP lebih cepat (fitur A, v3.30). Hanya untuk dev server
//! project PHP yang dijalankan Kova, lewat ini milik Kova di
//! `PHP_INI_SCAN_DIR` (sama dengan Dumps dan Debug); `php.ini` tidak diubah.
//!
//! - OPcache untuk server bawaan PHP (`php -S`, dipakai `php artisan serve`):
//!   kode tidak dikompilasi ulang tiap request. `validate_timestamps=1` dan
//!   `revalidate_freq=0` membuat perubahan file langsung terbaca. Bila
//!   php.ini belum memuat OPcache (umum di PHP Windows tanpa php.ini), Kova
//!   memuat file extension-nya dari folder extension PHP itu.
//!   `opcache.enable_cli` tetap 0, jadi perintah CLI (artisan, queue) tidak
//!   berubah.
//! - realpath cache lebih besar: mengurangi stat file, terasa di Windows.
//! - Linux/macOS: `PHP_CLI_SERVER_WORKERS` supaya server bawaan melayani
//!   beberapa request sekaligus (PHP tidak mendukungnya di Windows).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Stdio;

use serde::Serialize;
use tauri::{AppHandle, Manager, Runtime};

use crate::commands::config::Project;
use crate::commands::util::{silent_command, LockExt};
use crate::sites::process::emit_log;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Probe {
    pub version: String,
    /// OPcache sudah dimuat php.ini.
    pub loaded: bool,
    /// File extension OPcache di folder extension PHP itu, bila ada.
    pub file: Option<PathBuf>,
}

const PROBE: &str = r#"echo PHP_VERSION, "\n", PHP_BINARY, "\n", ini_get('extension_dir'), "\n", (extension_loaded('Zend OPcache') ? '1' : ''), "\n";"#;

/// Baca hasil `PROBE` dan cari file OPcache. Folder extension relatif
/// (Windows: "ext") dihitung dari folder php.
pub fn parse_probe(out: &str, exists: impl Fn(&Path) -> bool) -> Option<Probe> {
    let mut l = out.lines().map(str::trim);
    let version = l.next().filter(|v| !v.is_empty())?.to_string();
    let binary = PathBuf::from(l.next().unwrap_or(""));
    let ext_dir = PathBuf::from(l.next().unwrap_or(""));
    let loaded = l.next() == Some("1");
    let mut dirs = vec![];
    if ext_dir.is_absolute() {
        dirs.push(ext_dir.clone());
    }
    if let Some(parent) = binary.parent() {
        dirs.push(parent.join(if ext_dir.as_os_str().is_empty() || ext_dir.is_absolute() { Path::new("ext") } else { ext_dir.as_path() }));
    }
    let names = ["php_opcache.dll", "opcache.so"];
    let file = dirs.iter().flat_map(|d| names.iter().map(move |n| d.join(n))).find(|p| exists(p));
    Some(Probe { version, loaded, file })
}

async fn probe(path: &str) -> Result<Probe, String> {
    let env: HashMap<String, String> = if crate::mise::version().await.is_some() {
        crate::mise::env_for(Path::new(path)).await.unwrap_or_default()
    } else {
        HashMap::new()
    };
    let exe = crate::scaffold::resolve("php", env.get("PATH").map(String::as_str))
        .ok_or_else(|| "PHP was not found for this project.".to_string())?;
    let mut cmd = silent_command(&exe.to_string_lossy());
    cmd.args(["-r", PROBE]).current_dir(path).envs(&env).stdin(Stdio::null()).stdout(Stdio::piped());
    let out = tokio::time::timeout(std::time::Duration::from_secs(15), cmd.output())
        .await
        .map_err(|_| "php did not answer in time.".to_string())?
        .map_err(|e| format!("could not run php: {}", e))?;
    parse_probe(&String::from_utf8_lossy(&out.stdout), |p| p.is_file()).ok_or_else(|| "Could not read the PHP version.".to_string())
}

/// Isi ini milik Kova. `zend_extension` hanya bila OPcache belum dimuat.
pub fn ini_text(file: Option<&Path>) -> String {
    let mut s = String::from("; Kova: faster PHP dev server. Only for this project's dev server started by Kova.\n");
    if let Some(f) = file {
        s.push_str(&format!("zend_extension=\"{}\"\n", f.to_string_lossy().replace('\\', "/")));
    }
    s.push_str(
        "opcache.enable=1\nopcache.enable_cli=0\nopcache.validate_timestamps=1\nopcache.revalidate_freq=0\n\
         opcache.memory_consumption=256\nopcache.interned_strings_buffer=16\nopcache.max_accelerated_files=50000\n\
         realpath_cache_size=4096K\nrealpath_cache_ttl=600\n",
    );
    s
}

/// Jumlah worker server bawaan PHP: separuh inti CPU, 2 sampai 8. `None` di
/// Windows (PHP tidak mendukung `PHP_CLI_SERVER_WORKERS` di sana).
pub fn workers(cpus: usize) -> Option<u32> {
    if cfg!(windows) {
        return None;
    }
    Some((cpus / 2).clamp(2, 8) as u32)
}

fn cpus() -> usize {
    std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4)
}

pub fn is_on(site: &Project) -> bool {
    site.fast_php != Some(false)
}

fn ini_dir<R: Runtime>(app: &AppHandle<R>, site: &Project) -> Option<PathBuf> {
    let short: String = site.id.chars().filter(|c| c.is_ascii_alphanumeric()).take(16).collect();
    app.path().app_data_dir().ok().map(|d| d.join("speed").join(if short.is_empty() { "project".into() } else { short }))
}

/// Dipanggil saat dev server start (bukan WSL, bukan container, bukan proses
/// pendamping). Menambah env ke `env` bila fitur menyala untuk project ini.
pub async fn prepare<R: Runtime>(app: &AppHandle<R>, site: &Project, env: &mut Vec<(String, String)>) {
    if !is_on(site) || !crate::debug::is_php(&site.path) {
        return;
    }
    let p = match probe(&site.path).await {
        Ok(p) => p,
        Err(e) => {
            emit_log(app, &site.name, &format!("[speed] {}", e), Some("warn"));
            return;
        }
    };
    let mut notes = vec![];
    if p.loaded || p.file.is_some() {
        if let Some(dir) = ini_dir(app, site) {
            let text = ini_text(if p.loaded { None } else { p.file.as_deref() });
            if std::fs::create_dir_all(&dir).and_then(|_| std::fs::write(dir.join("kova-speed.ini"), text)).is_ok() {
                crate::debug::add_scan_dir(env, &dir);
                notes.push("OPcache");
            }
        }
    } else {
        emit_log(app, &site.name, &format!("[speed] OPcache is not available for PHP {}; running without it", p.version), None);
    }
    let user_set = site.effective_env().contains_key("PHP_CLI_SERVER_WORKERS");
    let w = workers(cpus());
    if let (Some(n), false) = (w, user_set) {
        env.push(("PHP_CLI_SERVER_WORKERS".into(), n.to_string()));
    }
    let workers_note = match (w, user_set) {
        (Some(n), false) => format!(", {} workers", n),
        _ => String::new(),
    };
    if !notes.is_empty() || !workers_note.is_empty() {
        emit_log(app, &site.name, &format!("[speed] faster PHP dev server: {}{}", notes.join(", "), workers_note), None);
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SpeedStatus {
    php: bool,
    unsupported: Option<String>,
    on: bool,
    php_version: Option<String>,
    /// loaded (php.ini) | file (Kova memuatnya) | missing
    opcache: &'static str,
    workers: Option<u32>,
    error: Option<String>,
}

#[tauri::command]
pub async fn speed_status(app: AppHandle, project_id: String) -> Result<SpeedStatus, String> {
    let site = {
        let state = app.state::<std::sync::Mutex<crate::commands::config::ConfigState>>();
        let cfg = state.lock_or_recover();
        cfg.projects.iter().find(|p| p.id == project_id).cloned().ok_or_else(|| "This project is no longer in Kova.".to_string())?
    };
    let php = !site.path.is_empty() && crate::debug::is_php(&site.path);
    let unsupported = if site.wsl {
        Some("Not available for projects that run inside WSL yet.".to_string())
    } else if !site.run_mode.is_command() {
        Some("Not available for projects that run in a container.".to_string())
    } else {
        None
    };
    let mut s = SpeedStatus {
        php,
        unsupported,
        on: is_on(&site),
        php_version: None,
        opcache: "missing",
        workers: workers(cpus()),
        error: None,
    };
    if php && s.unsupported.is_none() {
        match probe(&site.path).await {
            Ok(p) => {
                s.php_version = Some(p.version);
                s.opcache = if p.loaded { "loaded" } else if p.file.is_some() { "file" } else { "missing" };
            }
            Err(e) => s.error = Some(e),
        }
    }
    Ok(s)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn probe_finds_opcache() {
        let out = "8.4.1\n/php/php.exe\next\n\n";
        let p = parse_probe(out, |f| f == Path::new("/php/ext/php_opcache.dll")).unwrap();
        assert_eq!((p.version.as_str(), p.loaded), ("8.4.1", false));
        assert_eq!(p.file.as_deref(), Some(Path::new("/php/ext/php_opcache.dll")));
        let p = parse_probe("8.3.6\n/usr/bin/php\n/usr/lib/php/20230831\n1\n", |_| false).unwrap();
        assert!(p.loaded);
    }

    #[test]
    fn ini_loads_opcache_only_when_needed() {
        let with = ini_text(Some(Path::new("C:\\php\\ext\\php_opcache.dll")));
        assert!(with.contains("zend_extension=\"C:/php/ext/php_opcache.dll\""));
        let without = ini_text(None);
        assert!(!without.contains("zend_extension"));
        assert!(without.contains("opcache.enable_cli=0"));
        assert!(without.contains("opcache.revalidate_freq=0"));
    }

    #[test]
    fn worker_count_is_bounded() {
        if cfg!(windows) {
            assert_eq!(workers(16), None);
        } else {
            assert_eq!(workers(1), Some(2));
            assert_eq!(workers(8), Some(4));
            assert_eq!(workers(64), Some(8));
        }
    }

    /// PHP sungguhan: ini Kova terbaca lewat PHP_INI_SCAN_DIR dan OPcache
    /// tetap mati untuk CLI.
    #[test]
    fn real_php_reads_the_ini() {
        let dir = std::env::temp_dir().join(format!("kova-speed-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("kova-speed.ini"), ini_text(None)).unwrap();
        let Ok(out) = std::process::Command::new("php")
            .args(["-r", "echo ini_get('realpath_cache_size'), '|', ini_get('opcache.enable_cli');"])
            .env("PHP_INI_SCAN_DIR", format!(":{}", dir.display()))
            .output()
        else {
            return;
        };
        let text = String::from_utf8_lossy(&out.stdout);
        let _ = std::fs::remove_dir_all(&dir);
        if cfg!(windows) || !out.status.success() {
            return;
        }
        assert!(text.starts_with("4096K|"), "{}", text);
        assert!(text.ends_with("|0") || text.ends_with('|'), "{}", text);
    }
}
