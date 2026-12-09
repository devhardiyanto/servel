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

// ---------------------------------------------------------------------------
// Schedule

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Task {
    pub expression: String,
    /// Seperti yang dicetak schedule:list.
    pub command: String,
    /// Nilai untuk `schedule:test --name=`; `None` bila tidak bisa dipilih
    /// (closure tanpa deskripsi).
    pub name: Option<String>,
    pub next_due: Option<String>,
}

fn is_cron_field(t: &str) -> bool {
    !t.is_empty() && t.chars().all(|c| c.is_ascii_alphanumeric() || "*/,-?#".contains(c))
}

/// Teks perintah ke nama untuk `schedule:test --name=`.
pub fn task_name(command: &str) -> Option<String> {
    let c = command.trim();
    if c.is_empty() || c.starts_with("Closure at:") || c == "Closure" || c == "Callback" {
        return None;
    }
    // Laravel 8: `'/usr/bin/php' 'artisan' inspire`.
    if let Some(i) = c.find("'artisan'") {
        return Some(c[i + "'artisan'".len()..].trim().to_string()).filter(|s| !s.is_empty());
    }
    if let Some(rest) = c.strip_prefix("php artisan ") {
        return Some(rest.trim().to_string());
    }
    Some(c.to_string())
}

/// Parse `schedule:list`: baris Laravel 9+ (`0 9 * * *  php artisan x ...
/// Next Due: 14 hours from now`) atau tabel Laravel 8.
pub fn parse_schedule_list(out: &str) -> Vec<Task> {
    let mut tasks = vec![];
    let mut table_cols: Option<(usize, usize, usize)> = None;
    for l in out.lines() {
        let t = l.trim();
        if t.is_empty() {
            continue;
        }
        if t.starts_with('|') && t.ends_with('|') {
            let cells: Vec<&str> = t.trim_matches('|').split('|').map(str::trim).collect();
            let low: Vec<String> = cells.iter().map(|c| c.to_lowercase()).collect();
            if let (Some(c), Some(i)) = (low.iter().position(|c| c == "command"), low.iter().position(|c| c == "interval")) {
                let n = low.iter().position(|c| c == "next due").unwrap_or(usize::MAX);
                table_cols = Some((c, i, n));
                continue;
            }
            if let Some((c, i, n)) = table_cols {
                if let (Some(cmd), Some(expr)) = (cells.get(c), cells.get(i)) {
                    let command = cmd.replace('\'', "");
                    let command = command.split_once(" artisan ").map(|(_, r)| format!("php artisan {}", r)).unwrap_or(command);
                    tasks.push(Task {
                        expression: expr.to_string(),
                        name: task_name(cmd),
                        command,
                        next_due: cells.get(n).map(|s| s.to_string()).filter(|s| !s.is_empty()),
                    });
                }
            }
            continue;
        }
        let tokens: Vec<&str> = t.split_whitespace().collect();
        if tokens.len() < 6 || !tokens[..5].iter().all(|f| is_cron_field(f)) || !tokens[..5].iter().any(|f| f.contains('*') || f.chars().any(|c| c.is_ascii_digit())) {
            continue;
        }
        let mut expr: Vec<&str> = tokens[..5].to_vec();
        let mut rest_from = 5;
        // Laravel 11: task tiap N detik dicetak sebagai field ke-6 (mis. `10s`).
        if tokens.len() > 6 && tokens[5].ends_with('s') && tokens[5][..tokens[5].len() - 1].chars().all(|c| c.is_ascii_digit()) && tokens[5].len() > 1 {
            expr.push(tokens[5]);
            rest_from = 6;
        }
        let rest = tokens[rest_from..].join(" ");
        let (cmd, next) = match rest.split_once("Next Due:") {
            Some((c, n)) => (c.to_string(), Some(n.trim().to_string()).filter(|s| !s.is_empty())),
            None => (rest.clone(), None),
        };
        let cmd = cmd.replace("Has Mutex ›", "");
        let cmd = cmd.trim().trim_end_matches(['.', ' ', '›']).trim().to_string();
        if cmd.is_empty() {
            continue;
        }
        tasks.push(Task { expression: expr.join(" "), name: task_name(&cmd), command: cmd, next_due: next });
    }
    tasks
}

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
mod tests {
    use super::*;

    #[test]
    fn parses_failed_json() {
        let out = r#"[{"id":"0e4a6c1b-1111-2222-3333-444455556666","connection":"redis","queue":"mail","class":"App\\Jobs\\SendInvoiceReminder","failed_at":"2026-12-09 11:02:03","exception":"Symfony\\Component\\Mailer\\Exception\\TransportException: Connection refused [tcp://127.0.0.1:1025]\n#0 vendor/x.php(12)"},
{"id":7,"connection":"database","queue":"default","payload":"{\"displayName\":\"App\\\\Jobs\\\\SyncPayments\"}","failed_at":"2026-12-09 09:40:00"}]"#;
        let j = parse_failed_json(out).unwrap();
        assert_eq!(j.len(), 2);
        assert_eq!(j[0].job, "App\\Jobs\\SendInvoiceReminder");
        assert_eq!(j[0].exception.as_deref(), Some("Symfony\\Component\\Mailer\\Exception\\TransportException: Connection refused [tcp://127.0.0.1:1025]"));
        assert_eq!(j[1].id, "7");
        assert_eq!(j[1].job, "App\\Jobs\\SyncPayments");
        assert_eq!(j[1].exception, None);
        assert_eq!(parse_failed_json("   INFO  No failed jobs found."), None);
    }

    #[test]
    fn parses_failed_text_and_table() {
        let out = "\n  2026-12-09 11:02:03 0e4a6c1b-1111-2222-3333-444455556666 ........ redis@mail App\\Jobs\\SendInvoiceReminder  \n  2026-12-09 09:40:00 12 ..................................... database@default App\\Jobs\\SyncPayments\n";
        let j = parse_failed_text(out);
        assert_eq!(j.len(), 2);
        assert_eq!(j[0].id, "0e4a6c1b-1111-2222-3333-444455556666");
        assert_eq!((j[0].connection.as_str(), j[0].queue.as_str()), ("redis", "mail"));
        assert_eq!(j[0].job, "App\\Jobs\\SendInvoiceReminder");
        assert_eq!(j[1].id, "12");
        let table = "+----+------------+---------+---------------------------+---------------------+\n| ID | Connection | Queue   | Class                     | Failed At           |\n+----+------------+---------+---------------------------+---------------------+\n| 3  | database   | default | App\\Jobs\\SyncPayments | 2026-12-09 09:40:00 |\n+----+------------+---------+---------------------------+---------------------+\n";
        let j = parse_failed_text(table);
        assert_eq!(j.len(), 1);
        assert_eq!(j[0].id, "3");
        assert_eq!(j[0].job, "App\\Jobs\\SyncPayments");
        assert!(parse_failed_text("\n   INFO  No failed jobs found.\n").is_empty());
    }

    #[test]
    fn job_ids_cannot_be_options() {
        assert!(valid_id("0e4a6c1b-1111-2222-3333-444455556666"));
        assert!(valid_id("12"));
        assert!(!valid_id("--force"));
        assert!(!valid_id("all;rm"));
        assert!(!valid_id(""));
    }

    #[test]
    fn queue_connection_sources() {
        assert_eq!(dotenv_value("APP_NAME=acme\nQUEUE_CONNECTION=sync # local\n", "QUEUE_CONNECTION").as_deref(), Some("sync"));
        assert_eq!(dotenv_value("QUEUE_CONNECTION=\"redis\"\n", "QUEUE_CONNECTION").as_deref(), Some("redis"));
        assert_eq!(dotenv_value("APP_NAME=acme\n", "QUEUE_CONNECTION"), None);
        assert_eq!(config_default("'default' => env('QUEUE_CONNECTION', 'database'),").as_deref(), Some("database"));
    }

    #[test]
    fn parses_schedule_list() {
        let out = "\n  0    9 * * *  php artisan invoices:remind-overdue ...... Next Due: 14 hours from now\n  */15 * * * *  php artisan payments:sync --queue=default  Next Due: 3 minutes from now\n  0    2 * * *  Closure at: routes/console.php:12 ............ Next Due: 5 hours from now\n  * * * * * 10s  App\\Jobs\\SyncPayments ........ Has Mutex › Next Due: 1 second from now\n";
        let t = parse_schedule_list(out);
        assert_eq!(t.len(), 4);
        assert_eq!(t[0].expression, "0 9 * * *");
        assert_eq!(t[0].command, "php artisan invoices:remind-overdue");
        assert_eq!(t[0].name.as_deref(), Some("invoices:remind-overdue"));
        assert_eq!(t[0].next_due.as_deref(), Some("14 hours from now"));
        assert_eq!(t[1].name.as_deref(), Some("payments:sync --queue=default"));
        assert_eq!(t[2].command, "Closure at: routes/console.php:12");
        assert_eq!(t[2].name, None);
        assert_eq!(t[3].expression, "* * * * * 10s");
        assert_eq!(t[3].command, "App\\Jobs\\SyncPayments");
        assert!(parse_schedule_list("\n   INFO  No scheduled tasks have been defined.\n").is_empty());
    }

    #[test]
    fn parses_laravel8_schedule_table() {
        let out = "+------------------------------------------+-----------+-------------+----------------------------+\n| Command                                  | Interval  | Description | Next Due                   |\n+------------------------------------------+-----------+-------------+----------------------------+\n| '/usr/bin/php' 'artisan' model:prune     | 0 2 * * * |             | 2026-12-10 02:00:00 +00:00 |\n+------------------------------------------+-----------+-------------+----------------------------+\n";
        let t = parse_schedule_list(out);
        assert_eq!(t.len(), 1);
        assert_eq!(t[0].command, "php artisan model:prune");
        assert_eq!(t[0].name.as_deref(), Some("model:prune"));
        assert_eq!(t[0].expression, "0 2 * * *");
        assert_eq!(t[0].next_due.as_deref(), Some("2026-12-10 02:00:00 +00:00"));
    }
}
