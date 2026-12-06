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

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Fix {
    pub id: &'static str,
    pub label: String,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Finding {
    pub id: &'static str,
    /// error | warn | info
    pub severity: &'static str,
    pub title: String,
    pub detail: String,
    pub fix: Option<Fix>,
}

fn fix(id: &'static str, label: &str) -> Option<Fix> {
    Some(Fix { id, label: label.to_string() })
}

/// Kunci yang ditulis (bukan komentar) di file .env.
pub fn env_keys(text: &str) -> Vec<String> {
    let mut seen = HashSet::new();
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .filter_map(|l| l.strip_prefix("export ").unwrap_or(l).split_once('='))
        .map(|(k, _)| k.trim().to_string())
        .filter(|k| !k.is_empty() && seen.insert(k.clone()))
        .collect()
}

fn env_value(text: &str, key: &str) -> Option<String> {
    text.lines().map(str::trim).filter(|l| !l.starts_with('#')).find_map(|l| {
        let (k, v) = l.strip_prefix("export ").unwrap_or(l).split_once('=')?;
        (k.trim() == key).then(|| v.trim().trim_matches('"').trim_matches('\'').to_string())
    })
}

fn mtime(p: &Path) -> Option<SystemTime> {
    std::fs::metadata(p).and_then(|m| m.modified()).ok()
}

/// Lockfile lebih baru dari penanda install: dependency belum mengikuti.
fn stale(lock: &Path, stamp: &Path) -> bool {
    match (mtime(lock), mtime(stamp)) {
        (Some(l), Some(s)) => l > s,
        (Some(_), None) => true,
        _ => false,
    }
}

/// Package manager Node dari lockfile: (program, lockfile, penanda install).
pub fn node_manager(dir: &Path) -> Option<(&'static str, PathBuf, PathBuf)> {
    let nm = dir.join("node_modules");
    [
        ("pnpm", "pnpm-lock.yaml", nm.join(".modules.yaml")),
        ("yarn", "yarn.lock", nm.join(".yarn-integrity")),
        ("bun", "bun.lock", nm.clone()),
        ("bun", "bun.lockb", nm.clone()),
        ("npm", "package-lock.json", nm.join(".package-lock.json")),
    ]
    .into_iter()
    .find(|(_, lock, _)| dir.join(lock).is_file())
    .map(|(pm, lock, stamp)| {
        // Yarn berry tidak menulis .yarn-integrity.
        let stamp = if pm == "yarn" && !stamp.exists() { nm.join(".yarn-state.yml") } else { stamp };
        (pm, dir.join(lock), stamp)
    })
}

pub fn is_laravel(dir: &Path) -> bool {
    dir.join("artisan").is_file() && dir.join("bootstrap/app.php").is_file()
}

/// Pemeriksaan yang hanya membaca file.
pub fn check_files(dir: &Path) -> Vec<Finding> {
    let mut out = vec![];
    let laravel = is_laravel(dir);
    let example = std::fs::read_to_string(dir.join(".env.example")).ok();
    let env = std::fs::read_to_string(dir.join(".env")).ok();
    match (&example, &env) {
        (Some(_), None) => out.push(Finding {
            id: "env_missing",
            severity: "error",
            title: ".env is missing".into(),
            detail: "The project has .env.example but no .env, so it starts without its settings.".into(),
            fix: fix("env_copy", "Create .env from .env.example"),
        }),
        (Some(ex), Some(e)) => {
            let have: HashSet<String> = env_keys(e).into_iter().collect();
            let missing: Vec<String> = env_keys(ex).into_iter().filter(|k| !have.contains(k)).collect();
            if !missing.is_empty() {
                let shown = missing.iter().take(8).cloned().collect::<Vec<_>>().join(", ");
                let more = if missing.len() > 8 { format!(" and {} more", missing.len() - 8) } else { String::new() };
                out.push(Finding {
                    id: "env_keys",
                    severity: "warn",
                    title: format!("{} key{} from .env.example missing in .env", missing.len(), if missing.len() == 1 { "" } else { "s" }),
                    detail: format!("{}{}. Adding them copies the example values to the end of .env.", shown, more),
                    fix: fix("env_keys", "Add missing keys"),
                });
            }
        }
        _ => {}
    }
    if laravel {
        if let Some(e) = &env {
            if env_value(e, "APP_KEY").is_none_or(|v| v.is_empty()) {
                out.push(Finding {
                    id: "app_key",
                    severity: "error",
                    title: "APP_KEY is empty".into(),
                    detail: "Laravel cannot encrypt sessions and cookies without it.".into(),
                    fix: fix("key_generate", "Generate key"),
                });
            }
        }
    }
    if dir.join("composer.json").is_file() {
        let vendor = dir.join("vendor");
        let installed = vendor.join("composer").join("installed.json");
        if !vendor.is_dir() {
            out.push(Finding {
                id: "composer_missing",
                severity: "error",
                title: "PHP dependencies are not installed".into(),
                detail: "The vendor folder is missing.".into(),
                fix: fix("composer_install", "Run composer install"),
            });
        } else if stale(&dir.join("composer.lock"), &installed) {
            out.push(Finding {
                id: "composer_stale",
                severity: "warn",
                title: "composer.lock changed since the last install".into(),
                detail: "vendor may not match the lockfile, for example after git pull or switching branches.".into(),
                fix: fix("composer_install", "Run composer install"),
            });
        }
    }
    if dir.join("package.json").is_file() {
        let nm = dir.join("node_modules");
        let pm = node_manager(dir);
        let program = pm.as_ref().map(|(p, _, _)| *p).unwrap_or("npm");
        if !nm.is_dir() {
            out.push(Finding {
                id: "node_missing",
                severity: "error",
                title: "Node dependencies are not installed".into(),
                detail: "The node_modules folder is missing.".into(),
                fix: Some(Fix { id: "node_install", label: format!("Run {} install", program) }),
            });
        } else if let Some((pm, lock, stamp)) = &pm {
            if stale(lock, stamp) {
                let name = lock.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                out.push(Finding {
                    id: "node_stale",
                    severity: "warn",
                    title: format!("{} changed since the last install", name),
                    detail: "node_modules may not match the lockfile, for example after git pull or switching branches.".into(),
                    fix: Some(Fix { id: "node_install", label: format!("Run {} install", pm) }),
                });
            }
        }
    }
    if laravel && dir.join("storage/app/public").is_dir() && !dir.join("public/storage").exists() {
        out.push(Finding {
            id: "storage_link",
            severity: "info",
            title: "public/storage link is missing".into(),
            detail: "Files saved to the public disk will not load in the browser until it exists.".into(),
            fix: fix("storage_link", "Run storage:link"),
        });
    }
    out
}

/// Jumlah migrasi berstatus Pending dari keluaran `migrate:status`.
pub fn pending_migrations(output: &str) -> usize {
    output.lines().filter(|l| l.trim_end().ends_with("Pending")).count()
}

/// Tambah kunci yang hilang (dengan nilai contoh) di akhir .env.
pub fn append_missing(env: &str, example: &str) -> (String, usize) {
    let have: HashSet<String> = env_keys(env).into_iter().collect();
    let add: Vec<String> = example
        .lines()
        .map(str::trim)
        .filter(|l| !l.starts_with('#'))
        .filter_map(|l| {
            let (k, _) = l.strip_prefix("export ").unwrap_or(l).split_once('=')?;
            (!k.trim().is_empty() && !have.contains(k.trim())).then(|| l.to_string())
        })
        .collect();
    if add.is_empty() {
        return (env.to_string(), 0);
    }
    let mut s = env.to_string();
    if !s.is_empty() && !s.ends_with('\n') {
        s.push('\n');
    }
    s.push_str("\n# Added by Kova from .env.example\n");
    for l in &add {
        s.push_str(l);
        s.push('\n');
    }
    (s, add.len())
}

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
    let mut findings = check_files(&dir);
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
        "env_keys" => {
            let env = std::fs::read_to_string(dir.join(".env")).map_err(|e| format!("Could not read .env: {}", e))?;
            let example = std::fs::read_to_string(dir.join(".env.example")).map_err(|e| format!("Could not read .env.example: {}", e))?;
            let (text, n) = append_missing(&env, &example);
            if n == 0 {
                return Ok("Nothing to add.".into());
            }
            std::fs::write(dir.join(".env"), text).map_err(|e| format!("Could not write .env: {}", e))?;
            Ok(format!("Added {} key{} to .env.", n, if n == 1 { "" } else { "s" }))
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
mod tests {

    #[test]
    fn lock_stamp_changes_when_a_lockfile_changes() {
        let dir = std::env::temp_dir().join(format!("kova-lockstamp-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(lock_stamp(&dir).stamp, "");
        std::fs::write(dir.join("composer.lock"), "{}").unwrap();
        let a = lock_stamp(&dir);
        assert_eq!(a.files, vec!["composer.lock".to_string()]);
        std::fs::write(dir.join("composer.lock"), "{\"packages\":[]}").unwrap();
        assert_ne!(lock_stamp(&dir).stamp, a.stamp, "ukuran berubah");
        let _ = std::fs::remove_dir_all(&dir);
    }
    use super::*;

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("kova-doctor-{}-{}", name, std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn env_keys_skip_comments_and_duplicates() {
        let t = "APP_NAME=Acme\n# DB_HOST=127.0.0.1\nexport APP_KEY=\n\nAPP_NAME=x\nMAIL_FROM=\"a b\"\n";
        assert_eq!(env_keys(t), vec!["APP_NAME", "APP_KEY", "MAIL_FROM"]);
        assert_eq!(env_value(t, "MAIL_FROM").as_deref(), Some("a b"));
        assert_eq!(env_value(t, "APP_KEY").as_deref(), Some(""));
        assert_eq!(env_value(t, "DB_HOST"), None);
    }

    #[test]
    fn append_missing_adds_only_new_keys() {
        let (s, n) = append_missing("APP_NAME=Acme", "APP_NAME=Laravel\nAPP_DEBUG=true\n# DB_HOST=x\nQUEUE=sync\n");
        assert_eq!(n, 2);
        assert_eq!(s, "APP_NAME=Acme\n\n# Added by Kova from .env.example\nAPP_DEBUG=true\nQUEUE=sync\n");
        assert_eq!(append_missing("A=1\n", "A=2\n").1, 0);
    }

    #[test]
    fn pending_migrations_are_counted() {
        let out = "  Migration name .............. Batch / Status\n  0001_01_01_000000_create_users_table .... [1] Ran\n  2026_11_01_000000_add_x ............ Pending\n  2026_11_02_000000_add_y ............ Pending  \n";
        assert_eq!(pending_migrations(out), 2);
    }

    #[test]
    fn laravel_findings() {
        let d = tmp("laravel");
        std::fs::write(d.join("artisan"), "").unwrap();
        std::fs::create_dir_all(d.join("bootstrap")).unwrap();
        std::fs::write(d.join("bootstrap/app.php"), "").unwrap();
        std::fs::write(d.join(".env.example"), "APP_KEY=\nAPP_DEBUG=true\n").unwrap();
        std::fs::write(d.join("composer.json"), "{}").unwrap();
        std::fs::create_dir_all(d.join("storage/app/public")).unwrap();
        let ids: Vec<&str> = check_files(&d).iter().map(|f| f.id).collect();
        assert_eq!(ids, vec!["env_missing", "composer_missing", "storage_link"]);

        std::fs::write(d.join(".env"), "APP_KEY=\n").unwrap();
        std::fs::create_dir_all(d.join("vendor/composer")).unwrap();
        std::fs::write(d.join("vendor/composer/installed.json"), "{}").unwrap();
        std::thread::sleep(std::time::Duration::from_millis(20));
        std::fs::write(d.join("composer.lock"), "{}").unwrap();
        let ids: Vec<&str> = check_files(&d).iter().map(|f| f.id).collect();
        assert_eq!(ids, vec!["env_keys", "app_key", "composer_stale", "storage_link"]);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn node_findings_follow_the_lockfile() {
        let d = tmp("node");
        std::fs::write(d.join("package.json"), "{}").unwrap();
        std::fs::write(d.join("pnpm-lock.yaml"), "").unwrap();
        let f = check_files(&d);
        assert_eq!(f[0].id, "node_missing");
        assert_eq!(f[0].fix.as_ref().unwrap().label, "Run pnpm install");
        std::fs::create_dir_all(d.join("node_modules")).unwrap();
        std::fs::write(d.join("node_modules/.modules.yaml"), "").unwrap();
        assert!(check_files(&d).is_empty(), "baru diinstal: tidak ada temuan");
        std::thread::sleep(std::time::Duration::from_millis(20));
        std::fs::write(d.join("pnpm-lock.yaml"), "x").unwrap();
        assert_eq!(check_files(&d)[0].id, "node_stale");
        let _ = std::fs::remove_dir_all(&d);
    }
}
