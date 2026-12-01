//! Debug satu klik (AW): Xdebug hanya untuk dev server dan proses pendamping
//! project PHP yang saklar Debug-nya menyala. Kova tidak mengubah `php.ini`:
//! bila Xdebug belum dimuat, ini milik Kova per project (lewat
//! `PHP_INI_SCAN_DIR`, sama dengan Dumps) memuat file extension yang sudah
//! diunduh di Runtimes › PHP. Env `XDEBUG_MODE`/`XDEBUG_CONFIG` mengaktifkan
//! step debugging ke VS Code di 127.0.0.1:9003.

use crate::commands::util::LockExt;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Stdio;

use serde::Serialize;
use tauri::{AppHandle, Manager, Runtime};

use crate::commands::config::Project;
use crate::commands::util::silent_command;
use crate::sites::process::emit_log;

pub const PORT: u16 = 9003;

/// Project PHP: ada composer.json, artisan, atau index.php.
pub fn is_php(path: &str) -> bool {
    let p = Path::new(path);
    ["composer.json", "artisan", "index.php", "public/index.php"].iter().any(|f| p.join(f).is_file())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Probe {
    pub version: String,
    /// Versi Xdebug yang sudah dimuat (lewat php.ini), bila ada.
    pub loaded: Option<String>,
    /// File extension Xdebug di folder extension PHP itu, bila ada.
    pub file: Option<PathBuf>,
}

const PROBE: &str = r#"echo PHP_VERSION, "\n", PHP_BINARY, "\n", ini_get('extension_dir'), "\n", (phpversion('xdebug') ?: ''), "\n";"#;

/// Baca hasil `PROBE` dan cari file Xdebug. Folder extension relatif
/// (Windows: "ext") dihitung dari folder php.
pub fn parse_probe(out: &str, exists: impl Fn(&Path) -> bool) -> Option<Probe> {
    let mut l = out.lines().map(str::trim);
    let version = l.next().filter(|v| !v.is_empty())?.to_string();
    let binary = PathBuf::from(l.next().unwrap_or(""));
    let ext_dir = PathBuf::from(l.next().unwrap_or(""));
    let loaded = l.next().filter(|v| !v.is_empty()).map(str::to_string);
    let mut dirs = vec![];
    if ext_dir.is_absolute() {
        dirs.push(ext_dir.clone());
    }
    if let Some(parent) = binary.parent() {
        dirs.push(parent.join(if ext_dir.as_os_str().is_empty() || ext_dir.is_absolute() { Path::new("ext") } else { ext_dir.as_path() }));
    }
    let names = ["php_xdebug.dll", "xdebug.so"];
    let file = dirs.iter().flat_map(|d| names.iter().map(move |n| d.join(n))).find(|p| exists(p));
    Some(Probe { version, loaded, file })
}

/// `php` di folder project dengan env mise project (versi yang sama dengan
/// dev server), dengan php.ini-nya: perlu tahu apakah php.ini sudah memuat Xdebug.
async fn probe(path: &str) -> Result<Probe, String> {
    let env: HashMap<String, String> = if crate::mise::version().await.is_some() {
        crate::mise::env_for(Path::new(path)).await.unwrap_or_default()
    } else {
        HashMap::new()
    };
    let exe = crate::scaffold::resolve("php", env.get("PATH").map(String::as_str))
        .ok_or_else(|| "PHP was not found for this project. Install it in Runtimes › PHP.".to_string())?;
    let mut cmd = silent_command(&exe.to_string_lossy());
    cmd.args(["-r", PROBE]).current_dir(path).envs(&env).stdin(Stdio::null()).stdout(Stdio::piped());
    let out = tokio::time::timeout(std::time::Duration::from_secs(15), cmd.output())
        .await
        .map_err(|_| "php did not answer in time.".to_string())?
        .map_err(|e| format!("could not run php: {}", e))?;
    parse_probe(&String::from_utf8_lossy(&out.stdout), |p| p.is_file()).ok_or_else(|| "Could not read the PHP version.".to_string())
}

/// Isi ini milik Kova. `zend_extension` hanya bila Xdebug belum dimuat php.ini.
pub fn ini_text(file: Option<&Path>) -> String {
    let mut s = String::from("; Kova Debug. Hanya untuk proses project ini yang dijalankan Kova.\n");
    if let Some(f) = file {
        s.push_str(&format!("zend_extension=\"{}\"\n", f.to_string_lossy().replace('\\', "/")));
    }
    // `trigger`: Xdebug hanya tersambung untuk request yang memintanya
    // (cookie XDEBUG_SESSION dari ekstensi browser, `?XDEBUG_TRIGGER=1`, atau
    // env XDEBUG_TRIGGER=1 untuk perintah CLI). Request lain hampir tanpa beban.
    s.push_str("xdebug.mode=debug\nxdebug.start_with_request=trigger\nxdebug.client_host=127.0.0.1\n");
    s.push_str(&format!("xdebug.client_port={}\n", PORT));
    s
}

pub fn env_vars() -> Vec<(String, String)> {
    vec![
        ("XDEBUG_MODE".into(), "debug".into()),
        ("XDEBUG_CONFIG".into(), format!("client_host=127.0.0.1 client_port={} start_with_request=trigger", PORT)),
    ]
}

/// Gabungkan folder ini ke `PHP_INI_SCAN_DIR` di env (bisa sudah diisi Dumps).
pub fn add_scan_dir(env: &mut Vec<(String, String)>, dir: &Path) {
    let sep = if cfg!(windows) { ';' } else { ':' };
    if let Some((_, v)) = env.iter_mut().find(|(k, _)| k == "PHP_INI_SCAN_DIR") {
        v.push(sep);
        v.push_str(&dir.to_string_lossy());
    } else {
        let existing = std::env::var("PHP_INI_SCAN_DIR").unwrap_or_default();
        env.push(("PHP_INI_SCAN_DIR".into(), format!("{}{}{}", existing, sep, dir.to_string_lossy())));
    }
}

fn ini_dir<R: Runtime>(app: &AppHandle<R>, site: &Project) -> Option<PathBuf> {
    let short: String = site.id.chars().filter(|c| c.is_ascii_alphanumeric()).take(16).collect();
    app.path().app_data_dir().ok().map(|d| d.join("debug").join(if short.is_empty() { "project".into() } else { short }))
}

/// Dipanggil saat start (bukan WSL, bukan container). Menambah env Xdebug ke
/// `env` bila Debug menyala untuk project ini.
pub async fn prepare<R: Runtime>(app: &AppHandle<R>, site: &Project, env: &mut Vec<(String, String)>) {
    if !site.debug || !is_php(&site.path) {
        return;
    }
    let p = match probe(&site.path).await {
        Ok(p) => p,
        Err(e) => {
            emit_log(app, &site.name, &format!("[debug] {}", e), Some("warn"));
            return;
        }
    };
    if p.loaded.is_none() && p.file.is_none() {
        emit_log(
            app,
            &site.name,
            &format!("[debug] Xdebug is not installed for PHP {}. Install it in Runtimes › PHP › Extensions, then restart.", p.version),
            Some("warn"),
        );
        return;
    }
    let Some(dir) = ini_dir(app, site) else { return };
    let text = ini_text(if p.loaded.is_some() { None } else { p.file.as_deref() });
    if std::fs::create_dir_all(&dir).and_then(|_| std::fs::write(dir.join("kova-xdebug.ini"), text)).is_err() {
        emit_log(app, &site.name, "[debug] could not write Kova's Xdebug settings", Some("warn"));
        return;
    }
    add_scan_dir(env, &dir);
    env.extend(env_vars());
    emit_log(app, &site.name, &format!("[debug] Xdebug on for this project, VS Code listens on port {}", PORT), None);
}

pub fn launch_json() -> String {
    format!(
        "{{\n  \"version\": \"0.2.0\",\n  \"configurations\": [\n    {{\n      \"name\": \"Listen for Xdebug (Kova)\",\n      \"type\": \"php\",\n      \"request\": \"launch\",\n      \"port\": {}\n    }}\n  ]\n}}\n",
        PORT
    )
}

/// Keadaan `.vscode/launch.json`: missing | php (sudah punya konfigurasi PHP) | other.
pub fn launch_state(dir: &Path) -> &'static str {
    match std::fs::read_to_string(dir.join(".vscode").join("launch.json")) {
        Err(_) => "missing",
        Ok(t) if t.contains("\"php\"") => "php",
        Ok(_) => "other",
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DebugStatus {
    php: bool,
    /// Project di WSL atau mode container: belum didukung.
    unsupported: Option<String>,
    on: bool,
    php_version: Option<String>,
    /// loaded (php.ini) | file (Kova memuatnya) | missing
    xdebug: &'static str,
    xdebug_version: Option<String>,
    launch_json: &'static str,
    port: u16,
    error: Option<String>,
}

fn find_project(app: &AppHandle, id: &str) -> Result<Project, String> {
    let state = app.state::<std::sync::Mutex<crate::commands::config::ConfigState>>();
    let cfg = state.lock_or_recover();
    cfg.projects.iter().find(|p| p.id == id).cloned().ok_or_else(|| "This project is no longer in Kova.".to_string())
}

#[tauri::command]
pub async fn debug_status(app: AppHandle, project_id: String) -> Result<DebugStatus, String> {
    let site = find_project(&app, &project_id)?;
    let php = !site.path.is_empty() && is_php(&site.path);
    let unsupported = if site.wsl {
        Some("Debug for projects that run inside WSL is not supported yet.".to_string())
    } else if !site.run_mode.is_command() {
        Some("Debug for projects that run in a container is not supported yet.".to_string())
    } else {
        None
    };
    let mut s = DebugStatus {
        php,
        unsupported,
        on: site.debug,
        php_version: None,
        xdebug: "missing",
        xdebug_version: None,
        launch_json: if php { launch_state(Path::new(&site.path)) } else { "missing" },
        port: PORT,
        error: None,
    };
    if php && s.unsupported.is_none() {
        match probe(&site.path).await {
            Ok(p) => {
                s.php_version = Some(p.version);
                s.xdebug = if p.loaded.is_some() { "loaded" } else if p.file.is_some() { "file" } else { "missing" };
                s.xdebug_version = p.loaded;
            }
            Err(e) => s.error = Some(e),
        }
    }
    Ok(s)
}

/// Buat `.vscode/launch.json` bila belum ada (setelah pengguna setuju di dialog).
/// File yang sudah ada tidak pernah ditimpa.
#[tauri::command]
pub fn debug_create_launch(app: AppHandle, project_id: String) -> Result<String, String> {
    let site = find_project(&app, &project_id)?;
    let dir = Path::new(&site.path).join(".vscode");
    let file = dir.join("launch.json");
    if file.exists() {
        return Err(".vscode/launch.json already exists; Kova did not change it.".into());
    }
    std::fs::create_dir_all(&dir).map_err(|e| format!("Could not create .vscode: {}", e))?;
    std::fs::write(&file, launch_json()).map_err(|e| format!("Could not write launch.json: {}", e))?;
    Ok(file.to_string_lossy().into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn probe_finds_the_extension_file() {
        let out = "8.3.6\n/opt/php/bin/php\n/opt/php/lib/ext\n\n";
        let p = parse_probe(out, |f| f == Path::new("/opt/php/lib/ext/xdebug.so")).unwrap();
        assert_eq!(p.version, "8.3.6");
        assert_eq!(p.loaded, None);
        assert_eq!(p.file.as_deref(), Some(Path::new("/opt/php/lib/ext/xdebug.so")));
        // Folder relatif (Windows "ext"): dihitung dari folder php.
        let win = "8.3.6\n/php/php.exe\next\n3.4.1\n";
        let p = parse_probe(win, |f| f == Path::new("/php/ext/php_xdebug.dll")).unwrap();
        assert_eq!(p.loaded.as_deref(), Some("3.4.1"));
        assert!(p.file.is_some());
        assert!(parse_probe("", |_| true).is_none());
    }

    #[test]
    fn ini_and_env() {
        let with = ini_text(Some(Path::new("/opt/php/ext/xdebug.so")));
        assert!(with.contains("zend_extension=\"/opt/php/ext/xdebug.so\""));
        assert!(with.contains("xdebug.mode=debug") && with.contains("xdebug.client_port=9003"));
        assert!(!ini_text(None).contains("zend_extension"));
        let env: HashMap<_, _> = env_vars().into_iter().collect();
        assert_eq!(env["XDEBUG_MODE"], "debug");
        assert!(env["XDEBUG_CONFIG"].starts_with("client_host=127.0.0.1 client_port=9003"));
        let sep = if cfg!(windows) { ';' } else { ':' };
        let mut e = vec![("PHP_INI_SCAN_DIR".to_string(), format!("{sep}/data/dumps/ini"))];
        add_scan_dir(&mut e, Path::new("/data/debug/p1"));
        assert_eq!(e[0].1, format!("{sep}/data/dumps/ini{sep}/data/debug/p1"));
    }

    #[test]
    fn launch_json_is_valid_and_never_overwritten() {
        let v: serde_json::Value = serde_json::from_str(&launch_json()).unwrap();
        assert_eq!(v["configurations"][0]["type"], "php");
        assert_eq!(v["configurations"][0]["port"], 9003);
        let dir = std::env::temp_dir().join(format!("kova-launch-{}", std::process::id()));
        std::fs::create_dir_all(dir.join(".vscode")).unwrap();
        assert_eq!(launch_state(&dir), "missing");
        std::fs::write(dir.join(".vscode/launch.json"), "{\"configurations\":[{\"type\":\"node\"}]}").unwrap();
        assert_eq!(launch_state(&dir), "other");
        std::fs::write(dir.join(".vscode/launch.json"), launch_json()).unwrap();
        assert_eq!(launch_state(&dir), "php");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
