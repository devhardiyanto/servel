//! Proses tambahan project (queue worker, scheduler, Vite) yang berjalan
//! bersama dev server.
//!
//! - Kunci tiap proses: `<project id>#<nama>`. Disimpan terpisah dari dev
//!   server (`process.rs`), jadi tray, CLI, dan status project tidak berubah.
//! - Output masuk ke Logs dengan sumber nama project dan prefiks `[nama]`,
//!   sehingga chip proses di Logs langsung memisahkannya.
//! - Proses yang berhenti sendiri dijalankan lagi bila `auto_restart`, dengan
//!   jeda yang makin panjang. Setelah [`MAX_RESTARTS`] kali dalam
//!   [`RESTART_WINDOW`], Kova berhenti mencoba dan statusnya `exited`.

use crate::commands::util::LockExt;
use serde::Serialize;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager, Runtime};
use tokio::io::{AsyncBufReadExt, BufReader};

use super::process::{self, emit_log, kill_tree, line_level, strip_ansi, SiteState};
use crate::commands::config::{Project, ProjectProcess};
use crate::commands::util::silent_command;

mod launch;
pub use launch::start_one;

const MAX_RESTARTS: usize = 5;
const RESTART_WINDOW: Duration = Duration::from_secs(120);
/// Proses yang hidup selama ini dianggap sudah berjalan normal.
const SETTLE: Duration = Duration::from_secs(2);

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct WorkerRuntime {
    pub project_id: String,
    pub name: String,
    pub state: SiteState,
    pub exit_code: Option<i32>,
    pub last_line: Option<String>,
    /// Berapa kali Kova menjalankan ulang proses ini setelah crash.
    pub restarts: usize,
    /// Kova berhenti mencoba setelah terlalu sering crash.
    pub gave_up: bool,
}

struct Entry {
    pid: Option<u32>,
    state: SiteState,
    exit_code: Option<i32>,
    last_line: Option<String>,
    stopping: bool,
    generation: u64,
    wsl_group: Option<(String, u32)>,
    crashes: Vec<Instant>,
    restarts: usize,
    gave_up: bool,
}

#[derive(Default)]
pub struct Workers {
    entries: Mutex<HashMap<String, Entry>>,
    counter: Mutex<u64>,
}

pub fn key(project_id: &str, name: &str) -> String {
    format!("{}#{}", project_id, name)
}

fn split_key(k: &str) -> (&str, &str) {
    k.split_once('#').unwrap_or((k, ""))
}

impl Workers {
    fn snapshot(&self) -> Vec<WorkerRuntime> {
        let map = self.entries.lock_or_recover();
        let mut out: Vec<WorkerRuntime> = map
            .iter()
            .map(|(k, e)| {
                let (pid, name) = split_key(k);
                WorkerRuntime {
                    project_id: pid.to_string(),
                    name: name.to_string(),
                    state: e.state,
                    exit_code: e.exit_code,
                    last_line: e.last_line.clone(),
                    restarts: e.restarts,
                    gave_up: e.gave_up,
                }
            })
            .collect();
        out.sort_by(|a, b| (&a.project_id, &a.name).cmp(&(&b.project_id, &b.name)));
        out
    }

    fn is_active(&self, k: &str) -> bool {
        self.entries
            .lock_or_recover()
            .get(k)
            .is_some_and(|e| matches!(e.state, SiteState::Starting | SiteState::Running))
    }
}

fn emit_status<R: Runtime>(app: &AppHandle<R>) {
    let _ = app.emit("site-workers-changed", app.state::<Workers>().snapshot());
}

pub fn snapshot<R: Runtime>(app: &AppHandle<R>) -> Vec<WorkerRuntime> {
    app.state::<Workers>().snapshot()
}

/// PID proses yang hidup, untuk RAM project.
pub fn running_pids<R: Runtime>(app: &AppHandle<R>) -> Vec<u32> {
    app.state::<Workers>().entries.lock_or_recover().values().filter_map(|e| e.pid).collect()
}

pub fn pids_of<R: Runtime>(app: &AppHandle<R>, ids: &[String]) -> Vec<u32> {
    let owned = |k: &str| ids.iter().any(|id| id == split_key(k).0);
    app.state::<Workers>().entries.lock_or_recover().iter().filter(|(k, _)| owned(k)).filter_map(|(_, e)| e.pid).collect()
}

/// Nama proses: huruf, angka, `-`, `_`, `.`, `:`; 1–24 karakter. Sama dengan
/// prefiks yang dikenali chip proses di Logs.
pub fn validate_name(name: &str) -> Result<(), String> {
    let ok = !name.is_empty()
        && name.len() <= 24
        && name.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | ':'));
    if ok {
        Ok(())
    } else {
        Err(format!("process name \"{}\": use 1–24 letters, digits, - _ . or :", name))
    }
}

pub fn validate(site: &Project) -> Result<(), String> {
    let mut seen = std::collections::HashSet::new();
    for p in &site.processes {
        validate_name(&p.name)?;
        if p.command.trim().is_empty() {
            return Err(format!("process {}: the command is empty", p.name));
        }
        if !seen.insert(p.name.as_str()) {
            return Err(format!("process {} is listed twice", p.name));
        }
    }
    Ok(())
}

/// Jalankan semua proses tambahan project yang belum berjalan. Kegagalan satu
/// proses masuk ke Logs dan tidak menghalangi yang lain.
pub async fn start_all<R: Runtime>(app: &AppHandle<R>, site: &Project) {
    if site.processes.is_empty() {
        return;
    }
    if !site.run_mode.is_command() {
        emit_log(app, &site.name, "extra processes only run in Command mode; skipped", Some("warn"));
        return;
    }
    for p in &site.processes {
        if let Err(e) = start_one(app, site, p).await {
            emit_log(app, &site.name, &format!("[{}] could not start: {}", p.name, e), Some("error"));
        }
    }
}

/// Hentikan semua proses tambahan project `project_id`.
pub async fn stop_all_for<R: Runtime>(app: &AppHandle<R>, project_id: &str) {
    let prefix = format!("{}#", project_id);
    let names: Vec<String> = app
        .state::<Workers>()
        .entries
        .lock_or_recover()
        .keys()
        .filter(|k| k.starts_with(&prefix))
        .cloned()
        .collect();
    let handles: Vec<_> = names
        .into_iter()
        .map(|k| {
            let app = app.clone();
            tauri::async_runtime::spawn(async move { stop_key(&app, &k).await })
        })
        .collect();
    for h in handles {
        let _ = h.await;
    }
}

/// Hentikan semua proses tambahan (saat Kova keluar).
pub async fn stop_everything<R: Runtime>(app: &AppHandle<R>) {
    let keys: Vec<String> = app.state::<Workers>().entries.lock_or_recover().keys().cloned().collect();
    let handles: Vec<_> = keys
        .into_iter()
        .map(|k| {
            let app = app.clone();
            tauri::async_runtime::spawn(async move { stop_key(&app, &k).await })
        })
        .collect();
    for h in handles {
        let _ = h.await;
    }
}

pub async fn stop<R: Runtime>(app: &AppHandle<R>, project_id: &str, name: &str) {
    stop_key(app, &key(project_id, name)).await;
}

async fn stop_key<R: Runtime>(app: &AppHandle<R>, k: &str) {
    let target = {
        let workers = app.state::<Workers>();
        let mut map = workers.entries.lock_or_recover();
        match map.get_mut(k) {
            Some(e) => {
                e.stopping = true;
                e.pid.map(|p| (p, e.wsl_group.clone()))
            }
            None => None,
        }
    };
    let Some((pid, group)) = target else { return };
    if let Some((distro, pgid)) = &group {
        crate::wsl::kill_group(distro, *pgid, "TERM").await;
        let deadline = tokio::time::Instant::now() + Duration::from_secs(5);
        while app.state::<Workers>().entries.lock_or_recover().get(k).is_some_and(|e| e.pid == Some(pid)) {
            if tokio::time::Instant::now() >= deadline {
                crate::wsl::kill_group(distro, *pgid, "KILL").await;
                break;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    }
    kill_tree(pid).await;
    // Tunggu `wait` mencatat status, supaya restart sesudahnya tidak ditolak.
    let deadline = tokio::time::Instant::now() + Duration::from_secs(10);
    while app.state::<Workers>().entries.lock_or_recover().get(k).is_some_and(|e| e.pid.is_some()) {
        if tokio::time::Instant::now() >= deadline {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

pub async fn restart<R: Runtime>(app: &AppHandle<R>, site: &Project, name: &str) -> Result<(), String> {
    let p = site
        .processes
        .iter()
        .find(|p| p.name == name)
        .ok_or_else(|| format!("{} has no process named {}", site.name, name))?
        .clone();
    stop(app, &site.id, name).await;
    start_one(app, site, &p).await
}

/// Lupakan proses yang sudah tidak ada di config dan tidak berjalan.
pub fn forget_missing<R: Runtime>(app: &AppHandle<R>, site: &Project) {
    let prefix = format!("{}#", site.id);
    let workers = app.state::<Workers>();
    let mut map = workers.entries.lock_or_recover();
    map.retain(|k, e| {
        !(k.starts_with(&prefix) && e.pid.is_none() && !site.processes.iter().any(|p| key(&site.id, &p.name) == *k))
    });
}

pub fn forget_project<R: Runtime>(app: &AppHandle<R>, project_id: &str) {
    let prefix = format!("{}#", project_id);
    let workers = app.state::<Workers>();
    workers.entries.lock_or_recover().retain(|k, e| !(k.starts_with(&prefix) && e.pid.is_none()));
}

/// Usulan proses tambahan dari isi folder: queue dan scheduler untuk Laravel,
/// Vite bila `package.json` punya script `dev` dan perintah utama bukan itu.
pub fn suggestions(dir: &Path, main_command: &str) -> Vec<ProjectProcess> {
    let mut out = Vec::new();
    let is_laravel = dir.join("artisan").is_file();
    let main = main_command.to_lowercase();
    // `composer run dev` / `artisan dev` sudah menjalankan queue dan Vite sendiri.
    let runs_bundle = main.contains("composer run dev") || main.contains("artisan dev");
    if is_laravel && !runs_bundle {
        out.push(ProjectProcess {
            name: "queue".into(),
            command: "php artisan queue:listen --tries=1".into(),
            auto_restart: true,
        });
    }
    if is_laravel {
        out.push(ProjectProcess { name: "scheduler".into(), command: "php artisan schedule:work".into(), auto_restart: true });
    }
    let has_dev_script = std::fs::read_to_string(dir.join("package.json"))
        .ok()
        .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
        .and_then(|v| v.get("scripts").and_then(|s| s.get("dev")).cloned())
        .is_some();
    let main_is_node_dev = main.contains("npm run dev") || main.contains("pnpm dev") || main.contains("yarn dev");
    if is_laravel && has_dev_script && !main_is_node_dev && !runs_bundle {
        out.push(ProjectProcess { name: "vite".into(), command: "npm run dev".into(), auto_restart: true });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_follow_log_prefix_rules() {
        assert!(validate_name("queue").is_ok());
        assert!(validate_name("horizon:main").is_ok());
        assert!(validate_name("").is_err());
        assert!(validate_name("has space").is_err());
        assert!(validate_name(&"x".repeat(25)).is_err());
    }

    #[test]
    fn duplicate_or_empty_processes_are_rejected() {
        let mut p: Project = serde_json::from_str(r#"{"id":"1","name":"api"}"#).unwrap();
        assert!(validate(&p).is_ok());
        p.processes = vec![
            ProjectProcess { name: "queue".into(), command: "a".into(), auto_restart: true },
            ProjectProcess { name: "queue".into(), command: "b".into(), auto_restart: true },
        ];
        assert!(validate(&p).unwrap_err().contains("twice"));
        p.processes.pop();
        p.processes[0].command = " ".into();
        assert!(validate(&p).unwrap_err().contains("empty"));
    }

    #[test]
    fn auto_restart_defaults_on_and_old_configs_load() {
        let p: Project = serde_json::from_str(r#"{"id":"1","name":"api","processes":[{"name":"queue","command":"x"}]}"#).unwrap();
        assert!(p.processes[0].auto_restart);
        let p: Project = serde_json::from_str(r#"{"id":"1","name":"api"}"#).unwrap();
        assert!(p.processes.is_empty());
        // Tanpa proses, field tidak ditulis (config Kova lama tetap sama).
        assert!(!serde_json::to_string(&p).unwrap().contains("processes"));
    }

    #[test]
    fn backoff_grows_and_caps() {
        use super::launch::backoff;
        assert_eq!(backoff(1), Duration::from_secs(1));
        assert_eq!(backoff(3), Duration::from_secs(5));
        assert_eq!(backoff(9), Duration::from_secs(20));
    }

    #[test]
    fn key_round_trips() {
        assert_eq!(split_key(&key("p1", "queue")), ("p1", "queue"));
    }

    #[test]
    fn suggestions_for_laravel() {
        let dir = std::env::temp_dir().join(format!("kova-workers-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("artisan"), "").unwrap();
        std::fs::write(dir.join("package.json"), r#"{"scripts":{"dev":"vite"}}"#).unwrap();
        let names: Vec<String> = suggestions(&dir, "php artisan serve --port {port}").into_iter().map(|p| p.name).collect();
        assert_eq!(names, vec!["queue", "scheduler", "vite"]);
        let names: Vec<String> = suggestions(&dir, "composer run dev").into_iter().map(|p| p.name).collect();
        assert_eq!(names, vec!["scheduler"]);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
