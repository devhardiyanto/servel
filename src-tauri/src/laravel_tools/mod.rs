//! Laravel tools (BA, v3.35): Route explorer (N-D3) dan Queue & Schedule
//! (N-D4) di detail project Laravel.
//!
//! Semua perintah memakai `php artisan` milik project: PHP versi project
//! (`mise env` di folder itu) dan environment project Kova, seperti
//! `doctor.rs`. Program dan argumen dikirim terpisah, bukan string shell.
//! Hanya membaca, kecuali Retry, Forget dan Run task yang dijalankan dari
//! klik pengguna.

pub mod queue;
pub mod routes;

use std::collections::HashMap;
use std::path::Path;
use std::process::Stdio;
use std::sync::Mutex;

use serde::Serialize;
use tauri::{AppHandle, Manager};

use crate::commands::config::Project;
use crate::commands::util::{silent_command, LockExt};

/// Batas keluaran yang disimpan dari satu perintah artisan.
const MAX_OUT: usize = 4 * 1024 * 1024;

/// Hasil satu perintah artisan.
#[derive(Debug, Clone)]
pub struct Ran {
    pub ok: bool,
    pub code: Option<i32>,
    pub stdout: String,
    pub stderr: String,
}

/// App gagal boot atau perintah gagal (N-D5): pesan, dan bila bisa, file dan
/// baris penyebab di dalam project (bukan vendor/).
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Failure {
    pub command: String,
    pub exit_code: Option<i32>,
    pub message: String,
    /// Path relatif terhadap folder project.
    pub file: Option<String>,
    pub line: Option<u32>,
}

pub(crate) fn find_project(app: &AppHandle, id: &str) -> Result<Project, String> {
    let state = app.state::<Mutex<crate::commands::config::ConfigState>>();
    let cfg = state.lock_or_recover();
    cfg.projects.iter().find(|p| p.id == id).cloned().ok_or_else(|| "This project is no longer in Kova.".to_string())
}

/// Alasan fitur ini tidak bisa dipakai untuk project ini, bila ada.
pub fn unsupported(site: &Project) -> Option<String> {
    let dir = Path::new(&site.path);
    if site.path.is_empty() || !dir.is_dir() {
        Some("The project folder was not found.".into())
    } else if site.wsl || crate::sites::process::is_unc(&site.path) {
        Some("Laravel tools for projects inside WSL or on a network folder are not available yet.".into())
    } else if !dir.join("artisan").is_file() {
        Some("This folder is not a Laravel project (there is no artisan file).".into())
    } else if !dir.join("vendor/autoload.php").is_file() {
        Some("The vendor folder is missing. Run composer install in this project, then try again.".into())
    } else {
        None
    }
}

/// Jalankan `php artisan <args>` di folder project dengan PHP dan env project.
pub async fn artisan(site: &Project, args: &[&str], secs: u64) -> Result<Ran, String> {
    let dir = Path::new(&site.path);
    let env: HashMap<String, String> = if crate::mise::version().await.is_some() {
        crate::mise::env_for(dir).await.unwrap_or_default()
    } else {
        HashMap::new()
    };
    let site_env = site.effective_env();
    let path_var = site_env.get("PATH").or_else(|| env.get("PATH")).map(String::as_str);
    let php = crate::scaffold::resolve("php", path_var)
        .ok_or_else(|| "PHP was not found for this project. Install it in Runtimes › PHP.".to_string())?;
    let mut cmd = silent_command(&php.to_string_lossy());
    cmd.arg("artisan")
        .args(args)
        .args(["--no-ansi", "--no-interaction"])
        .current_dir(dir)
        .envs(&env)
        .envs(&site_env)
        .env("NO_COLOR", "1")
        .env("TERM", "dumb")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    let out = tokio::time::timeout(std::time::Duration::from_secs(secs), cmd.output())
        .await
        .map_err(|_| format!("php artisan {} did not finish in {} seconds.", args.first().copied().unwrap_or(""), secs))?
        .map_err(|e| format!("could not run php artisan: {}", e))?;
    let cut = |b: &[u8]| String::from_utf8_lossy(&b[..b.len().min(MAX_OUT)]).to_string();
    Ok(Ran { ok: out.status.success(), code: out.status.code(), stdout: cut(&out.stdout), stderr: cut(&out.stderr) })
}

/// Teks perintah untuk ditampilkan (bukan untuk dijalankan).
pub fn shown(args: &[&str]) -> String {
    format!("php artisan {}", args.join(" "))
}

/// Ubah keluaran perintah yang gagal menjadi `Failure`.
pub fn failure(args: &[&str], ran: &Ran, project_dir: &Path) -> Failure {
    let text = format!("{}\n{}", ran.stderr, ran.stdout);
    let (file, line) = match cause_location(&text, &project_dir.to_string_lossy(), |f| project_dir.join(f).is_file()) {
        Some((f, l)) => (Some(f), Some(l)),
        None => (None, None),
    };
    Failure { command: shown(args), exit_code: ran.code, message: error_message(&text), file, line }
}

/// Kalimat error pertama dari keluaran Collision atau Symfony Console:
/// lewati judul kelas exception (satu kata), `In X.php line N:` dan `at ...`.
pub fn error_message(text: &str) -> String {
    let msg = text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .filter(|l| l.contains(' '))
        .filter(|l| !(l.starts_with("In ") && l.ends_with(':')))
        .filter(|l| !l.starts_with("at ") && !l.starts_with("Exception trace") && !l.starts_with('+'))
        .find(|l| !l.chars().all(|c| c.is_ascii_digit() || c.is_whitespace()))
        .unwrap_or("The command failed without a message.");
    let msg = msg.trim_start_matches("ERROR").trim();
    msg.chars().take(400).collect()
}

/// File dan baris penyebab: lokasi `.php:N` atau `.php line N` pertama yang
/// bukan vendor/ dan ada di project (`exists`), relatif terhadap folder project.
pub fn cause_location(text: &str, project_dir: &str, exists: impl Fn(&str) -> bool) -> Option<(String, u32)> {
    let re = regex::Regex::new(r"([A-Za-z]:[\\/][^\s:]*?\.php|[A-Za-z0-9_./\\-]+\.php)(?::| line )(\d+)").ok()?;
    let base = project_dir.replace('\\', "/").trim_end_matches('/').to_string();
    for c in re.captures_iter(text) {
        let mut f = c[1].replace('\\', "/");
        if !base.is_empty() && f.to_lowercase().starts_with(&(base.to_lowercase() + "/")) {
            f = f[base.len() + 1..].to_string();
        }
        if f.starts_with('/') || f.contains(":/") || f.starts_with("vendor/") || f.contains("/vendor/") {
            continue;
        }
        if let (Ok(n), true) = (c[2].parse::<u32>(), exists(&f)) {
            return Some((f, n));
        }
    }
    None
}

/// Artisan menolak opsi atau perintah yang tidak dikenal versi Laravel ini.
pub fn not_supported(ran: &Ran) -> bool {
    let t = format!("{}\n{}", ran.stderr, ran.stdout);
    t.contains("option does not exist") || (t.contains("Command \"") && t.contains("is not defined"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn in_project(f: &str) -> bool {
        f.starts_with("routes/")
    }

    #[test]
    fn collision_error_points_at_routes_file() {
        let out = "\n   Error \n\n  Class \"App\\Http\\Controllers\\RefundController\" does not exist\n\n  at vendor/laravel/framework/src/Illuminate/Container/Container.php:914\n\n  1   /home/dev/acme-shop/routes/web.php:31\n      Illuminate\\Foundation\\Application::make()\n";
        assert_eq!(error_message(out), "Class \"App\\Http\\Controllers\\RefundController\" does not exist");
        assert_eq!(cause_location(out, "/home/dev/acme-shop", in_project), Some(("routes/web.php".into(), 31)));
    }

    #[test]
    fn symfony_error_and_windows_paths() {
        let out = "\nIn Container.php line 914:\n\n  Target class [App\\Http\\Controllers\\RefundController] does not exist.\n\nC:\\dev\\shop-api\\routes\\api.php:12\n";
        assert_eq!(error_message(out), "Target class [App\\Http\\Controllers\\RefundController] does not exist.");
        assert_eq!(cause_location(out, "C:\\dev\\shop-api", in_project), Some(("routes/api.php".into(), 12)));
        assert_eq!(cause_location("at vendor/x/y.php:3", "/p", in_project), None);
    }

    #[test]
    fn detects_unknown_options_and_commands() {
        let r = |e: &str| Ran { ok: false, code: Some(1), stdout: String::new(), stderr: e.into() };
        assert!(not_supported(&r("The \"--json\" option does not exist.")));
        assert!(not_supported(&r("Command \"schedule:test\" is not defined.")));
        assert!(!not_supported(&r("SQLSTATE[HY000] [2002] Connection refused")));
    }
}
