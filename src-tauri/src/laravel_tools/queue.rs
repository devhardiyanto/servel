//! Queue & Schedule (N-D4): job gagal dari `queue:failed` (JSON bila versi
//! Laravel mendukung, kalau tidak teks/tabel), Retry dan Forget per job,
//! Retry all, `schedule:list`, dan menjalankan satu task lewat
//! `schedule:test --name=`. Perintah yang mengubah data hanya dari klik.

use std::path::{Path, PathBuf};

use serde::Serialize;
use serde_json::Value;
use tauri::AppHandle;

use super::{artisan, failure, find_project, not_supported, shown, unsupported, Failure, Ran};
use crate::sites::process::emit_log;

fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct FailedJob {
    pub id: String,
    pub connection: String,
    pub queue: String,
    /// Nama kelas job.
    pub job: String,
    pub failed_at: String,
    /// Hanya dari keluaran JSON; baris pertama exception.
    pub exception: Option<String>,
}

// ---------------------------------------------------------------------------
// Parser queue:failed

fn s(v: Option<&Value>) -> Option<String> {
    match v? {
        Value::String(s) if !s.is_empty() => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

/// Nama job dari payload (`displayName`) bila kelas tidak ada di baris.
fn display_name(payload: Option<&Value>) -> Option<String> {
    let p = payload?;
    let v: Value = match p {
        Value::String(t) => serde_json::from_str(t).ok()?,
        other => other.clone(),
    };
    s(v.get("displayName"))
}

/// Parse `queue:failed --json`. `None` bila bukan JSON.
pub fn parse_failed_json(out: &str) -> Option<Vec<FailedJob>> {
    let start = out.find('[')?;
    let end = out.rfind(']')?;
    let v: Value = serde_json::from_str(out.get(start..=end)?).ok()?;
    let arr = v.as_array()?;
    Some(
        arr.iter()
            .filter_map(|j| {
                let id = s(j.get("uuid")).or_else(|| s(j.get("id")))?;
                let job = s(j.get("class")).or_else(|| s(j.get("name"))).or_else(|| s(j.get("job"))).or_else(|| display_name(j.get("payload"))).unwrap_or_default();
                let exception = s(j.get("exception")).map(|e| e.lines().next().unwrap_or("").trim().chars().take(400).collect());
                Some(FailedJob {
                    id,
                    connection: s(j.get("connection")).unwrap_or_default(),
                    queue: s(j.get("queue")).unwrap_or_default(),
                    job,
                    failed_at: s(j.get("failed_at")).or_else(|| s(j.get("failedAt"))).unwrap_or_default(),
                    exception,
                })
            })
            .collect(),
    )
}

/// Parse keluaran teks `queue:failed`: baris Laravel 9+
/// (`2026-12-09 11:02:03 <id> ..... redis@mail App\Jobs\X`) atau tabel
/// Laravel 8 (`| ID | Connection | Queue | Class | Failed At |`).
pub fn parse_failed_text(out: &str) -> Vec<FailedJob> {
    let line_re = regex::Regex::new(r"^\s*(\d{4}-\d{2}-\d{2} \d{2}:\d{2}:\d{2})\s+(\S+)\s*\.*\s*([^\s@]*)@(\S*)\s+(\S.*?)\s*$").expect("regex");
    let mut jobs = vec![];
    for l in out.lines() {
        if let Some(c) = line_re.captures(l) {
            jobs.push(FailedJob {
                id: c[2].to_string(),
                connection: c[3].to_string(),
                queue: c[4].to_string(),
                job: c[5].to_string(),
                failed_at: c[1].to_string(),
                exception: None,
            });
            continue;
        }
        let t = l.trim();
        if t.starts_with('|') && t.ends_with('|') {
            let cells: Vec<&str> = t.trim_matches('|').split('|').map(str::trim).collect();
            if cells.len() == 5 && !cells[0].eq_ignore_ascii_case("id") && !cells[0].is_empty() {
                jobs.push(FailedJob {
                    id: cells[0].to_string(),
                    connection: cells[1].to_string(),
                    queue: cells[2].to_string(),
                    job: cells[3].to_string(),
                    failed_at: cells[4].to_string(),
                    exception: None,
                });
            }
        }
    }
    jobs
}

// ---------------------------------------------------------------------------
// Queue connection

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Connection {
    pub name: Option<String>,
    /// "environment" (Environment di Kova), ".env", atau "config/queue.php".
    pub source: Option<String>,
}

/// Nilai satu kunci dari teks .env (tanpa interpolasi).
pub fn dotenv_value(text: &str, key: &str) -> Option<String> {
    text.lines().rev().find_map(|l| {
        let l = l.trim().strip_prefix("export ").unwrap_or(l.trim());
        let (k, v) = l.split_once('=')?;
        if k.trim() != key {
            return None;
        }
        let v = v.trim();
        let v = if (v.starts_with('"') && v.ends_with('"') && v.len() >= 2) || (v.starts_with('\'') && v.ends_with('\'') && v.len() >= 2) {
            &v[1..v.len() - 1]
        } else {
            v.split(" #").next().unwrap_or(v).trim()
        };
        Some(v.to_string())
    })
}

/// Default `env('QUEUE_CONNECTION', '...')` di config/queue.php.
pub fn config_default(text: &str) -> Option<String> {
    let re = regex::Regex::new(r#"env\(\s*['"]QUEUE_CONNECTION['"]\s*,\s*['"]([^'"]+)['"]"#).ok()?;
    re.captures(text).map(|c| c[1].to_string())
}

fn connection(site: &crate::commands::config::Project, dir: &Path) -> Connection {
    if let Some(v) = site.effective_env().get("QUEUE_CONNECTION").filter(|v| !v.is_empty()) {
        return Connection { name: Some(v.clone()), source: Some("environment".into()) };
    }
    if let Some(v) = std::fs::read_to_string(dir.join(".env")).ok().and_then(|t| dotenv_value(&t, "QUEUE_CONNECTION")).filter(|v| !v.is_empty()) {
        return Connection { name: Some(v), source: Some(".env".into()) };
    }
    if let Some(v) = std::fs::read_to_string(dir.join("config/queue.php")).ok().and_then(|t| config_default(&t)) {
        return Connection { name: Some(v), source: Some("config/queue.php".into()) };
    }
    Connection { name: None, source: None }
}

// ---------------------------------------------------------------------------
// Commands: failed jobs

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QueueResult {
    pub unsupported: Option<String>,
    pub failure: Option<Failure>,
    pub connection: Connection,
    pub jobs: Vec<FailedJob>,
    /// Keluaran memuat teks exception (queue:failed --json).
    pub exceptions: bool,
    pub loaded_at: u64,
}

#[tauri::command]
pub async fn laravel_queue_failed(app: AppHandle, project_id: String) -> Result<QueueResult, String> {
    let site = find_project(&app, &project_id)?;
    let dir = PathBuf::from(&site.path);
    let conn = connection(&site, &dir);
    let base = |unsupported, failure, conn| QueueResult { unsupported, failure, connection: conn, jobs: vec![], exceptions: false, loaded_at: now() };
    if let Some(u) = unsupported(&site) {
        return Ok(base(Some(u), None, conn));
    }
    let json_args = ["queue:failed", "--json"];
    let ran = artisan(&site, &json_args, 60).await?;
    if ran.ok {
        if let Some(jobs) = parse_failed_json(&ran.stdout) {
            let exceptions = jobs.iter().any(|j| j.exception.is_some());
            return Ok(QueueResult { jobs, exceptions, ..base(None, None, conn) });
        }
    } else if !not_supported(&ran) {
        return Ok(base(None, Some(failure(&json_args, &ran, &dir)), conn));
    }
    // Versi Laravel tanpa --json: baca teks.
    let args = ["queue:failed"];
    let ran = artisan(&site, &args, 60).await?;
    if !ran.ok {
        return Ok(base(None, Some(failure(&args, &ran, &dir)), conn));
    }
    Ok(QueueResult { jobs: parse_failed_text(&ran.stdout), ..base(None, None, conn) })
}

/// Id job dari keluaran artisan: angka atau UUID, tidak boleh menjadi opsi.
pub fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 64 && !id.starts_with('-') && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}

/// Ringkasan keluaran untuk pesan dan log.
fn summary(ran: &Ran) -> String {
    let t = format!("{}\n{}", ran.stdout, ran.stderr);
    let lines: Vec<&str> = t.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    let s = lines.join(" ");
    s.chars().take(400).collect()
}

async fn run_logged(app: &AppHandle, site: &crate::commands::config::Project, args: &[&str], secs: u64) -> Result<Ran, String> {
    emit_log(app, &site.name, &format!("[queue] $ {}", shown(args)), None);
    let ran = artisan(site, args, secs).await;
    match &ran {
        Ok(r) if r.ok => emit_log(app, &site.name, &format!("[queue] {}", summary(r)), None),
        Ok(r) => emit_log(app, &site.name, &format!("[queue] {}", summary(r)), Some("warn")),
        Err(e) => emit_log(app, &site.name, &format!("[queue] {}", e), Some("warn")),
    }
    ran
}

/// `queue:retry <id>` atau `queue:retry all` (all = true). Hanya dari klik.
#[tauri::command]
pub async fn laravel_queue_retry(app: AppHandle, project_id: String, id: Option<String>, all: bool) -> Result<String, String> {
    let site = find_project(&app, &project_id)?;
    if let Some(u) = unsupported(&site) {
        return Err(u);
    }
    let target = if all { "all".to_string() } else { id.filter(|i| valid_id(i)).ok_or("This job id is not valid.")? };
    let args = ["queue:retry", target.as_str()];
    let ran = run_logged(&app, &site, &args, 120).await?;
    if !ran.ok {
        return Err(failure(&args, &ran, Path::new(&site.path)).message);
    }
    Ok(if all { "Sent all failed jobs back to the queue.".into() } else { "Sent the job back to the queue.".into() })
}

/// `queue:forget <id>`. Hanya dari klik.
#[tauri::command]
pub async fn laravel_queue_forget(app: AppHandle, project_id: String, id: String) -> Result<String, String> {
    let site = find_project(&app, &project_id)?;
    if let Some(u) = unsupported(&site) {
        return Err(u);
    }
    if !valid_id(&id) {
        return Err("This job id is not valid.".into());
    }
    let args = ["queue:forget", id.as_str()];
    let ran = run_logged(&app, &site, &args, 60).await?;
    if !ran.ok {
        return Err(failure(&args, &ran, Path::new(&site.path)).message);
    }
    Ok("Removed the failed job.".into())
}

mod schedule;
pub use schedule::*;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScheduleResult {
    pub unsupported: Option<String>,
    pub failure: Option<Failure>,
    pub tasks: Vec<Task>,
    pub loaded_at: u64,
}

#[tauri::command]
pub async fn laravel_schedule_list(app: AppHandle, project_id: String) -> Result<ScheduleResult, String> {
    let site = find_project(&app, &project_id)?;
    let base = |unsupported, failure| ScheduleResult { unsupported, failure, tasks: vec![], loaded_at: now() };
    if let Some(u) = unsupported(&site) {
        return Ok(base(Some(u), None));
    }
    let args = ["schedule:list"];
    let ran = artisan(&site, &args, 60).await?;
    if !ran.ok {
        if not_supported(&ran) {
            return Ok(base(Some("This Laravel version has no schedule:list command (it needs Laravel 8 or newer).".into()), None));
        }
        return Ok(base(None, Some(failure(&args, &ran, Path::new(&site.path)))));
    }
    Ok(ScheduleResult { tasks: parse_schedule_list(&ran.stdout), ..base(None, None) })
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RunResult {
    pub ok: bool,
    /// Versi Laravel tidak bisa menjalankan satu task berdasarkan nama.
    pub unsupported: bool,
    pub message: String,
    pub output: String,
}

/// Akhir keluaran (maks. 4000 karakter) untuk ditampilkan.
fn tail(s: &str) -> String {
    let t = s.trim();
    let n = t.chars().count();
    if n <= 4000 {
        t.to_string()
    } else {
        t.chars().skip(n - 4000).collect()
    }
}

/// Jalankan satu task sekali: `schedule:test --name=<name>`. Hanya dari klik.
#[tauri::command]
pub async fn laravel_schedule_run(app: AppHandle, project_id: String, name: String) -> Result<RunResult, String> {
    let site = find_project(&app, &project_id)?;
    if let Some(u) = unsupported(&site) {
        return Err(u);
    }
    if name.trim().is_empty() {
        return Err("This task has no name Laravel can select.".into());
    }
    let opt = format!("--name={}", name.trim());
    let args = ["schedule:test", opt.as_str()];
    emit_log(&app, &site.name, &format!("[schedule] $ {}", shown(&args)), None);
    let ran = artisan(&site, &args, 300).await?;
    let output = tail(&format!("{}\n{}", ran.stdout, ran.stderr));
    if not_supported(&ran) {
        let message = "This Laravel version cannot run one task by name (schedule:test --name needs Laravel 9 or newer). Kova did not run anything.".to_string();
        emit_log(&app, &site.name, &format!("[schedule] {}", message), Some("warn"));
        return Ok(RunResult { ok: false, unsupported: true, message, output });
    }
    if output.contains("No matching scheduled command found") || output.contains("No scheduled commands have been defined") {
        let message = "Laravel found no task with this name, so nothing ran. Refresh the schedule and try again.".to_string();
        emit_log(&app, &site.name, &format!("[schedule] {}", message), Some("warn"));
        return Ok(RunResult { ok: false, unsupported: false, message, output });
    }
    let message = if ran.ok { "Task finished.".to_string() } else { failure(&args, &ran, Path::new(&site.path)).message };
    emit_log(&app, &site.name, &format!("[schedule] {}", message), if ran.ok { None } else { Some("warn") });
    Ok(RunResult { ok: ran.ok, unsupported: false, message, output })
}

#[cfg(test)]
mod tests;
