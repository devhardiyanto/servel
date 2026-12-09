//! Artisan di palet (canvas ND1, ND2): daftar perintah dari
//! `php artisan list --format=json` project, form dari signature, dan
//! menjalankan perintah dengan PHP dan env project. Output mengalir ke UI dan
//! ke Logs project; file yang dibuat (`[app/Models/Refund.php]`) dikenali
//! supaya bisa dibuka di Kova Editor.
//!
//! Daftar disimpan per project sampai `composer.lock` berubah (perintah dari
//! paket baru ikut muncul setelah `composer install`).

use serde::Serialize;
use serde_json::Value;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::Mutex;
use tauri::{AppHandle, Emitter, Manager};
use tokio::io::{AsyncBufReadExt, BufReader};

use crate::commands::config::{load_config, Project};
use crate::commands::util::{silent_command, LockExt};

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Arg {
    pub name: String,
    pub required: bool,
    pub array: bool,
    pub description: String,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Opt {
    /// Tanpa `--`, mis. `migration`.
    pub name: String,
    /// Tanpa `-`, mis. `m`. Kosong bila tidak ada.
    pub shortcut: String,
    /// `false` = checkbox; `true` = isian nilai.
    pub accept_value: bool,
    pub value_required: bool,
    pub array: bool,
    pub description: String,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Cmd {
    pub name: String,
    pub description: String,
    pub arguments: Vec<Arg>,
    pub options: Vec<Opt>,
}

/// Opsi global Symfony Console yang tidak berguna di form.
const GLOBAL_OPTS: [&str; 9] = ["help", "quiet", "verbose", "version", "ansi", "no-ansi", "no-interaction", "env", "silent"];

pub fn parse_list(json: &str) -> Result<Vec<Cmd>, String> {
    let v: Value = serde_json::from_str(json).map_err(|e| format!("artisan list did not return JSON: {e}"))?;
    let mut out = Vec::new();
    for c in v.get("commands").and_then(Value::as_array).cloned().unwrap_or_default() {
        if c.get("hidden").and_then(Value::as_bool) == Some(true) {
            continue;
        }
        let Some(name) = c.get("name").and_then(Value::as_str) else { continue };
        if name.starts_with('_') || name == "help" || name == "list" || name == "completion" {
            continue;
        }
        let def = c.get("definition").cloned().unwrap_or(Value::Null);
        let arguments = def
            .get("arguments")
            .and_then(Value::as_object)
            .map(|m| {
                m.values()
                    .filter(|a| a.get("name").and_then(Value::as_str) != Some("command"))
                    .map(|a| Arg {
                        name: a.get("name").and_then(Value::as_str).unwrap_or("").to_string(),
                        required: a.get("is_required").and_then(Value::as_bool).unwrap_or(false),
                        array: a.get("is_array").and_then(Value::as_bool).unwrap_or(false),
                        description: a.get("description").and_then(Value::as_str).unwrap_or("").to_string(),
                    })
                    .collect()
            })
            .unwrap_or_default();
        let options = def
            .get("options")
            .and_then(Value::as_object)
            .map(|m| {
                m.values()
                    .filter_map(|o| {
                        let name = o.get("name").and_then(Value::as_str)?.trim_start_matches('-').to_string();
                        if GLOBAL_OPTS.contains(&name.as_str()) {
                            return None;
                        }
                        let shortcut = o.get("shortcut").and_then(Value::as_str).unwrap_or("").trim_start_matches('-').split('|').next().unwrap_or("").to_string();
                        Some(Opt {
                            name,
                            shortcut,
                            accept_value: o.get("accept_value").and_then(Value::as_bool).unwrap_or(false),
                            value_required: o.get("is_value_required").and_then(Value::as_bool).unwrap_or(false),
                            array: o.get("is_multiple").and_then(Value::as_bool).unwrap_or(false),
                            description: o.get("description").and_then(Value::as_str).unwrap_or("").to_string(),
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();
        out.push(Cmd { name: name.to_string(), description: c.get("description").and_then(Value::as_str).unwrap_or("").to_string(), arguments, options });
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(out)
}

/// File yang disebut output `make:*`: `[app/Models/Refund.php]`.
pub fn created_files(output: &str) -> Vec<String> {
    let mut out = Vec::new();
    for line in output.lines() {
        let (Some(a), Some(b)) = (line.find('['), line.rfind(']')) else { continue };
        if b <= a + 1 {
            continue;
        }
        let path = line[a + 1..b].trim();
        let looks = path.contains('/') || path.contains('\\');
        if looks && path.rsplit('.').next().is_some_and(|ext| ["php", "js", "ts", "vue", "json"].contains(&ext)) && !out.iter().any(|p| p == path) {
            out.push(path.to_string());
        }
    }
    out
}

/// Nama perintah yang aman dikirim sebagai argumen pertama.
pub fn valid_name(name: &str) -> bool {
    !name.is_empty() && !name.starts_with('-') && name.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, ':' | '-' | '_' | '.'))
}

#[derive(Default)]
pub struct ArtisanCache(Mutex<HashMap<String, (String, Vec<Cmd>)>>);

fn stamp(dir: &Path) -> String {
    std::fs::metadata(dir.join("composer.lock"))
        .ok()
        .map(|m| format!("{}:{:?}", m.len(), m.modified().ok()))
        .unwrap_or_default()
}

fn find_project(app: &AppHandle, id: &str) -> Result<Project, String> {
    let p = load_config(app)?.projects.into_iter().find(|p| p.id == id).ok_or("project not found")?;
    if p.wsl || crate::sites::process::is_unc(&p.path) {
        return Err("Artisan for projects inside WSL or on a network folder is not available yet.".into());
    }
    if !crate::dumps::is_laravel(&p.path) {
        return Err(format!("{} is not a Laravel project.", p.name));
    }
    if !Path::new(&p.path).join("vendor/autoload.php").is_file() {
        return Err(format!("{} has no vendor folder yet. Run composer install first.", p.name));
    }
    Ok(p)
}

async fn php_command(p: &Project) -> Result<tokio::process::Command, String> {
    let dir = PathBuf::from(&p.path);
    let env = if crate::mise::version().await.is_some() { crate::mise::env_for(&dir).await.unwrap_or_default() } else { HashMap::new() };
    let php = crate::scaffold::resolve("php", env.get("PATH").map(String::as_str)).ok_or("PHP was not found for this project.")?;
    let mut cmd = silent_command(&php.to_string_lossy());
    cmd.current_dir(&dir)
        .envs(&env)
        .envs(p.effective_env())
        .env("NO_COLOR", "1")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    Ok(cmd)
}

/// Pesan boot gagal: baris terakhir yang berisi teks, tanpa ANSI.
fn failure_text(stderr: &str, stdout: &str, code: Option<i32>) -> String {
    let text = format!("{stderr}\n{stdout}");
    let lines: Vec<String> = text.lines().map(crate::sites::process::strip_ansi).map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect();
    let pick = lines.iter().find(|l| l.contains("Exception") || l.contains("Error") || l.contains("does not exist")).or(lines.last()).cloned().unwrap_or_default();
    format!("exit {}: {}", code.map(|c| c.to_string()).unwrap_or_else(|| "?".into()), pick)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListResult {
    pub commands: Vec<Cmd>,
    /// `true` bila diambil dari cache (composer.lock belum berubah).
    pub cached: bool,
}

#[tauri::command]
pub async fn artisan_list(app: AppHandle, project_id: String, refresh: Option<bool>) -> Result<ListResult, String> {
    let p = find_project(&app, &project_id)?;
    let st = stamp(Path::new(&p.path));
    if !refresh.unwrap_or(false) {
        if let Some((s, cmds)) = app.state::<ArtisanCache>().0.lock_or_recover().get(&project_id) {
            if *s == st {
                return Ok(ListResult { commands: cmds.clone(), cached: true });
            }
        }
    }
    let mut cmd = php_command(&p).await?;
    cmd.args(["artisan", "list", "--format=json", "--no-ansi"]);
    let out = tokio::time::timeout(std::time::Duration::from_secs(60), cmd.output())
        .await
        .map_err(|_| "php artisan list took longer than 60 seconds.".to_string())?
        .map_err(|e| e.to_string())?;
    let stdout = String::from_utf8_lossy(&out.stdout);
    if !out.status.success() {
        return Err(format!("boot: {}", failure_text(&String::from_utf8_lossy(&out.stderr), &stdout, out.status.code())));
    }
    let cmds = parse_list(&stdout)?;
    app.state::<ArtisanCache>().0.lock_or_recover().insert(project_id, (st, cmds.clone()));
    Ok(ListResult { commands: cmds, cached: false })
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct Line {
    job: String,
    line: String,
    err: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RunResult {
    pub code: Option<i32>,
    pub ms: u64,
    pub files: Vec<String>,
}

/// Jalankan `php artisan <args>` (args[0] = nama perintah). Baris output
/// dikirim sebagai event `artisan-output` dan ke Logs project.
#[tauri::command]
pub async fn artisan_run(app: AppHandle, project_id: String, args: Vec<String>, job: String) -> Result<RunResult, String> {
    let p = find_project(&app, &project_id)?;
    let name = args.first().cloned().unwrap_or_default();
    if !valid_name(&name) {
        return Err("Choose an Artisan command.".into());
    }
    let mut cmd = php_command(&p).await?;
    cmd.arg("artisan").args(&args).arg("--no-interaction").arg("--no-ansi");
    let started = std::time::Instant::now();
    crate::sites::process::emit_log(&app, &p.name, &format!("[artisan] $ php artisan {}", args.join(" ")), None);
    let mut child = cmd.spawn().map_err(|e| format!("could not run php: {e}"))?;
    #[cfg(target_os = "windows")]
    if let Some(pid) = child.id() {
        let _ = crate::sites::process::job::assign(pid);
    }
    let all: std::sync::Arc<Mutex<String>> = Default::default();
    let mut tasks = vec![];
    for (reader, err) in [
        (child.stdout.take().map(|o| Box::new(o) as Box<dyn tokio::io::AsyncRead + Unpin + Send>), false),
        (child.stderr.take().map(|e| Box::new(e) as Box<dyn tokio::io::AsyncRead + Unpin + Send>), true),
    ] {
        let Some(reader) = reader else { continue };
        let (app, job, name, all) = (app.clone(), job.clone(), p.name.clone(), all.clone());
        tasks.push(tauri::async_runtime::spawn(async move {
            let mut lines = BufReader::new(reader).lines();
            while let Ok(Some(l)) = lines.next_line().await {
                let l = crate::sites::process::strip_ansi(&l).trim_end().to_string();
                {
                    let mut a = all.lock_or_recover();
                    if a.len() < 512 * 1024 {
                        a.push_str(&l);
                        a.push('\n');
                    }
                }
                if !l.trim().is_empty() {
                    crate::sites::process::emit_log(&app, &name, &format!("[artisan] {l}"), if err { Some("error") } else { None });
                }
                let _ = app.emit("artisan-output", Line { job: job.clone(), line: l, err });
            }
        }));
    }
    let status = tokio::time::timeout(std::time::Duration::from_secs(30 * 60), child.wait())
        .await
        .map_err(|_| "The command ran longer than 30 minutes and was stopped.".to_string())?
        .map_err(|e| e.to_string())?;
    for t in tasks {
        let _ = t.await;
    }
    let text = all.lock_or_recover().clone();
    // composer.lock tidak berubah, tapi perintah baru (mis. make:command) bisa
    // menambah daftar: buang cache bila perintahnya membuat file.
    let files = created_files(&text);
    if !files.is_empty() {
        app.state::<ArtisanCache>().0.lock_or_recover().remove(&project_id);
    }
    Ok(RunResult { code: status.code(), ms: started.elapsed().as_millis() as u64, files })
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIST: &str = r#"{"application":{"name":"Laravel Framework"},"commands":[
      {"name":"make:model","description":"Create a new Eloquent model class","hidden":false,"definition":{
        "arguments":{"name":{"name":"name","is_required":true,"is_array":false,"description":"The name of the model","default":null}},
        "options":{"help":{"name":"--help","shortcut":"-h","accept_value":false,"is_value_required":false,"is_multiple":false,"description":"Display help","default":false},
                   "migration":{"name":"--migration","shortcut":"-m","accept_value":false,"is_value_required":false,"is_multiple":false,"description":"Create a new migration file for the model","default":false},
                   "path":{"name":"--path","shortcut":"","accept_value":true,"is_value_required":false,"is_multiple":false,"description":"The location where the model file should be created","default":null}}}},
      {"name":"_complete","description":"","hidden":true,"definition":{}},
      {"name":"list","description":"List commands","hidden":false,"definition":{}},
      {"name":"migrate","description":"Run the database migrations","hidden":false,"definition":{"arguments":{},"options":{"force":{"name":"--force","shortcut":"","accept_value":false,"is_value_required":false,"is_multiple":false,"description":"Force","default":false}}}}
    ]}"#;

    #[test]
    fn parses_commands_without_global_options() {
        let c = parse_list(LIST).unwrap();
        assert_eq!(c.iter().map(|x| x.name.as_str()).collect::<Vec<_>>(), ["make:model", "migrate"]);
        let m = &c[0];
        assert_eq!(m.arguments, vec![Arg { name: "name".into(), required: true, array: false, description: "The name of the model".into() }]);
        assert!(m.options.iter().all(|o| o.name != "help"));
        let mig = m.options.iter().find(|o| o.name == "migration").unwrap();
        assert_eq!((mig.shortcut.as_str(), mig.accept_value), ("m", false));
        assert!(m.options.iter().find(|o| o.name == "path").unwrap().accept_value);
        assert!(parse_list("not json").is_err());
    }

    #[test]
    fn finds_created_files() {
        let out = "   INFO  Model [app/Models/Refund.php] created successfully.\n   INFO  Migration [database/migrations/2026_12_04_112244_create_refunds_table.php] created successfully.\n   INFO  Something [not a file].\n";
        assert_eq!(created_files(out), ["app/Models/Refund.php", "database/migrations/2026_12_04_112244_create_refunds_table.php"]);
    }

    #[test]
    fn command_names_are_checked() {
        assert!(valid_name("make:model"));
        assert!(valid_name("queue:retry-batch"));
        assert!(!valid_name("--env=production"));
        assert!(!valid_name("make model"));
        assert!(!valid_name(""));
    }

    #[test]
    fn boot_failures_name_the_cause() {
        let t = failure_text("PHP Fatal error: Class \"App\\Http\\Controllers\\RefundController\" does not exist\n", "", Some(1));
        assert!(t.starts_with("exit 1: "));
        assert!(t.contains("does not exist"));
    }
}
