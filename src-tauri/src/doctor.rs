//! Project Doctor (fitur B, v3.30): pemeriksaan cepat yang sering membuat
//! project gagal jalan setelah clone, pindah branch, atau `git pull`, dengan
//! perbaikan satu klik. Pemeriksaan hanya membaca file (dan, untuk Laravel,
//! `php artisan migrate:status`); file project hanya diubah lewat tombol
//! perbaikan yang diklik pengguna.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::Mutex;
use std::time::SystemTime;

use serde::Serialize;
use tauri::{AppHandle, Manager, Runtime};
use tokio::io::{AsyncBufReadExt, BufReader};

use crate::commands::config::Project;
use crate::commands::util::{silent_command, LockExt};
use crate::sites::process::emit_log;

mod checks;
pub use checks::*;

#[derive(Default)]
pub struct Doctor {
    busy: Mutex<HashSet<String>>,
}

fn find_project(app: &AppHandle, id: &str) -> Result<Project, String> {
    let state = app.state::<Mutex<crate::commands::config::ConfigState>>();
    let cfg = state.lock_or_recover();
    cfg.projects.iter().find(|p| p.id == id).cloned().ok_or_else(|| "This project is no longer in Kova.".to_string())
}

fn unsupported(site: &Project) -> Option<String> {
    if site.path.is_empty() || !Path::new(&site.path).is_dir() {
        Some("The project folder was not found.".into())
    } else if site.wsl || crate::sites::process::is_unc(&site.path) {
        Some("Health check for projects inside WSL or on a network folder is not available yet.".into())
    } else {
        None
    }
}

async fn tool_env(dir: &Path) -> HashMap<String, String> {
    if crate::mise::version().await.is_some() {
        crate::mise::env_for(dir).await.unwrap_or_default()
    } else {
        HashMap::new()
    }
}

/// Jalankan satu perintah di folder project. Keluaran ke Logs project.
async fn run<R: Runtime>(app: &AppHandle<R>, site: &Project, program: &str, args: &[&str]) -> Result<String, String> {
    let dir = Path::new(&site.path);
    let env = tool_env(dir).await;
    let exe = crate::scaffold::resolve(program, env.get("PATH").map(String::as_str))
        .ok_or_else(|| format!("{} was not found. Install it or add it to PATH, then try again.", program))?;
    emit_log(app, &site.name, &format!("[doctor] $ {} {}", program, args.join(" ")), None);
    let mut cmd = silent_command(&exe.to_string_lossy());
    cmd.args(args)
        .current_dir(dir)
        .envs(&env)
        .env("CI", "1")
        .env("NO_COLOR", "1")
        .env("COMPOSER_NO_INTERACTION", "1")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    let mut child = cmd.spawn().map_err(|e| format!("could not run {}: {}", program, e))?;
    #[cfg(target_os = "windows")]
    if let Some(pid) = child.id() {
        let _ = crate::sites::process::job::assign(pid);
    }
    let last: std::sync::Arc<Mutex<Vec<String>>> = Default::default();
    let mut tasks = vec![];
    for reader in [child.stdout.take().map(|o| Box::new(o) as Box<dyn tokio::io::AsyncRead + Unpin + Send>), child.stderr.take().map(|e| Box::new(e) as Box<dyn tokio::io::AsyncRead + Unpin + Send>)].into_iter().flatten() {
        let app = app.clone();
        let name = site.name.clone();
        let last = last.clone();
        tasks.push(tauri::async_runtime::spawn(async move {
            let mut lines = BufReader::new(reader).lines();
            while let Ok(Some(l)) = lines.next_line().await {
                let l = crate::sites::process::strip_ansi(&l);
                let l = l.rsplit('\r').next().unwrap_or("").trim_end().to_string();
                if l.trim().is_empty() {
                    continue;
                }
                emit_log(&app, &name, &format!("[doctor] {}", l), None);
                let mut v = last.lock_or_recover();
                v.push(l);
                if v.len() > 200 {
                    v.remove(0);
                }
            }
        }));
    }
    let status = tokio::time::timeout(std::time::Duration::from_secs(900), child.wait())
        .await
        .map_err(|_| format!("{} took longer than 15 minutes and was stopped.", program))?
        .map_err(|e| e.to_string())?;
    for t in tasks {
        let _ = t.await;
    }
    let text = last.lock_or_recover().join("\n");
    if status.success() {
        Ok(text)
    } else {
        let tail = text.lines().last().unwrap_or("").to_string();
        let code = status.code().map(|c| format!("exit {}", c)).unwrap_or_else(|| "stopped".into());
        Err(if tail.is_empty() { format!("{} failed ({})", program, code) } else { format!("{} failed: {} ({})", program, tail, code) })
    }
}

/// Lockfile yang berubah setelah `git pull` atau pindah branch.
const LOCKFILES: [&str; 5] = ["composer.lock", "package-lock.json", "pnpm-lock.yaml", "yarn.lock", "bun.lock"];

/// Stempel lockfile: (nama, ukuran, mtime) per file yang ada. Berubah = dependency
/// project berubah, jadi Health check perlu jalan lagi.
#[derive(Serialize, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LockStamp {
    /// Untuk dibandingkan apa adanya oleh UI.
    pub stamp: String,
    /// Lockfile yang ada, mis. `["composer.lock", "package-lock.json"]`.
    pub files: Vec<String>,
}

pub fn lock_stamp(dir: &Path) -> LockStamp {
    let mut parts = Vec::new();
    let mut files = Vec::new();
    for name in LOCKFILES {
        if let Ok(m) = std::fs::metadata(dir.join(name)) {
            let mtime = m
                .modified()
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_millis())
                .unwrap_or(0);
            parts.push(format!("{name}:{}:{mtime}", m.len()));
            files.push(name.to_string());
        }
    }
    LockStamp { stamp: parts.join("|"), files }
}

#[tauri::command]
pub async fn doctor_lock_stamp(app: AppHandle, project_id: String) -> Result<LockStamp, String> {
    let site = find_project(&app, &project_id)?;
    if site.path.is_empty() {
        return Ok(LockStamp { stamp: String::new(), files: vec![] });
    }
    let dir = PathBuf::from(&site.path);
    tauri::async_runtime::spawn_blocking(move || lock_stamp(&dir)).await.map_err(|e| e.to_string())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    unsupported: Option<String>,
    findings: Vec<Finding>,
    /// Laravel: hasil pemeriksaan migrasi tidak bisa didapat (mis. database mati).
    migrations_note: Option<String>,
    busy: bool,
}

#[tauri::command]
pub async fn doctor_check(app: AppHandle, project_id: String) -> Result<Report, String> {
    let site = find_project(&app, &project_id)?;
    let busy = app.state::<Doctor>().busy.lock_or_recover().contains(&project_id);
    if let Some(u) = unsupported(&site) {
        return Ok(Report { unsupported: Some(u), findings: vec![], migrations_note: None, busy });
    }
    let dir = PathBuf::from(&site.path);
    let kova_env: HashSet<String> = site.env.keys().cloned().collect();
    let mut findings = check_files(&dir, &kova_env);
    // Windows: Defender memindai folder ini (memperlambat install dan dev server).
    if crate::defender::realtime().await == Some(true) && !crate::defender::is_excluded(&app, &site.path) {
        findings.push(Finding {
            id: "defender",
            severity: "info",
            title: "Windows Defender scans this folder".into(),
            detail: "Real-time scanning slows down installs, file watchers and the dev server. Exclude it only if you trust the code in this folder. Windows asks for administrator approval.".into(),
            fix: fix("defender_exclude", "Exclude from Defender"),
        });
    }
    let mut migrations_note = None;
    let can_artisan = is_laravel(&dir) && dir.join("vendor/autoload.php").is_file() && !findings.iter().any(|f| f.id == "env_missing" || f.id == "app_key");
    if can_artisan && !busy {
        let env = tool_env(&dir).await;
        match crate::scaffold::resolve("php", env.get("PATH").map(String::as_str)) {
            None => migrations_note = Some("PHP was not found, so migrations were not checked.".into()),
            Some(php) => {
                let mut cmd = silent_command(&php.to_string_lossy());
                cmd.args(["artisan", "migrate:status", "--no-ansi", "--no-interaction"])
                    .current_dir(&dir)
                    .envs(&env)
                    .envs(site.effective_env())
                    .stdin(Stdio::null())
                    .stdout(Stdio::piped())
                    .stderr(Stdio::piped())
                    .kill_on_drop(true);
                match tokio::time::timeout(std::time::Duration::from_secs(20), cmd.output()).await {
                    Err(_) => migrations_note = Some("Checking migrations took too long; is the database running?".into()),
                    Ok(Err(e)) => migrations_note = Some(format!("Could not check migrations: {}", e)),
                    Ok(Ok(out)) if out.status.success() => {
                        let n = pending_migrations(&String::from_utf8_lossy(&out.stdout));
                        if n > 0 {
                            findings.push(Finding {
                                id: "migrations",
                                severity: "warn",
                                title: format!("{} pending migration{}", n, if n == 1 { "" } else { "s" }),
                                detail: "The database is behind the code, for example after git pull.".into(),
                                fix: fix("migrate", "Run migrations"),
                            });
                        }
                    }
                    Ok(Ok(out)) => {
                        let err = String::from_utf8_lossy(&out.stderr);
                        let text = String::from_utf8_lossy(&out.stdout);
                        let line = err.lines().chain(text.lines()).map(str::trim).find(|l| !l.is_empty()).unwrap_or("unknown error");
                        let line: String = line.chars().take(200).collect();
                        migrations_note = Some(format!("Migrations were not checked: {}. Start the project's database and check again.", line));
                    }
                }
            }
        }
    }
    Ok(Report { unsupported: None, findings, migrations_note, busy })
}

/// Key `.env.example` yang belum ada di `.env` maupun env Default, dengan nilai
/// contohnya. Jendela utama menyimpannya ke env Default lewat config.
#[tauri::command]
pub async fn doctor_env_missing(app: AppHandle, project_id: String) -> Result<Vec<(String, String)>, String> {
    let site = find_project(&app, &project_id)?;
    let dir = Path::new(&site.path);
    let example = std::fs::read_to_string(dir.join(".env.example")).map_err(|e| format!("Could not read .env.example: {}", e))?;
    let env = std::fs::read_to_string(dir.join(".env")).unwrap_or_default();
    let kova_env: HashSet<String> = site.env.keys().cloned().collect();
    Ok(missing_from_example(&env, &example, &kova_env))
}

/// Jalankan satu perbaikan. Hanya dari klik pengguna.
#[tauri::command]
pub async fn doctor_fix(app: AppHandle, project_id: String, fix_id: String) -> Result<String, String> {
    let site = find_project(&app, &project_id)?;
    if let Some(u) = unsupported(&site) {
        return Err(u);
    }
    {
        let state = app.state::<Doctor>();
        let mut busy = state.busy.lock_or_recover();
        if !busy.insert(project_id.clone()) {
            return Err("Another fix is still running for this project.".into());
        }
    }
    let result = apply(&app, &site, &fix_id).await;
    app.state::<Doctor>().busy.lock_or_recover().remove(&project_id);
    match &result {
        Ok(m) => emit_log(&app, &site.name, &format!("[doctor] {}", m), None),
        Err(e) => emit_log(&app, &site.name, &format!("[doctor] {}", e), Some("warn")),
    }
    result
}

async fn apply(app: &AppHandle, site: &Project, fix_id: &str) -> Result<String, String> {
    let dir = Path::new(&site.path);
    match fix_id {
        "env_copy" => {
            let dest = dir.join(".env");
            if dest.exists() {
                return Err(".env already exists; Kova did not change it.".into());
            }
            std::fs::copy(dir.join(".env.example"), &dest).map_err(|e| format!("Could not create .env: {}", e))?;
            Ok("Created .env from .env.example.".into())
        }
        "key_generate" => run(app, site, "php", &["artisan", "key:generate", "--no-interaction"]).await.map(|_| "Generated APP_KEY.".into()),
        "composer_install" => run(app, site, "composer", &["install", "--no-interaction"]).await.map(|_| "composer install finished.".into()),
        "node_install" => {
            let pm = node_manager(dir).map(|(p, _, _)| p).unwrap_or("npm");
            run(app, site, pm, &["install"]).await.map(|_| format!("{} install finished.", pm))
        }
        "migrate" => run(app, site, "php", &["artisan", "migrate", "--no-interaction"]).await.map(|_| "Migrations finished.".into()),
        "storage_link" => run(app, site, "php", &["artisan", "storage:link", "--no-interaction"]).await.map(|_| "Created the public/storage link.".into()),
        "defender_exclude" => crate::defender::exclude(app, vec![site.path.clone()]).await,
        other => Err(format!("Unknown fix: {}", other)),
    }
}

#[cfg(test)]
mod tests;
