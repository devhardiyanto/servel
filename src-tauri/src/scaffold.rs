//! New project (AT): buat project dari template dengan perintah resmi
//! (`composer create-project`, `npm create vite`, `nuxi init`, `go mod init`,
//! `uv init` / venv), output langsung ke dialog, lalu project dikenali dengan
//! `sites::detect` supaya port dan perintah start terisi.
//!
//! Keamanan: nama folder divalidasi ketat (huruf, angka, `.`, `_`, `-`) dan
//! tiap perintah dijalankan sebagai program + argumen dengan `current_dir`,
//! tidak pernah disusun menjadi string shell (sama dengan `open_in.rs`).
//! Gagal di tengah: folder tidak dihapus, pesan menyebut perintah yang gagal.

use crate::commands::util::lock;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, Runtime};
use tokio::io::{AsyncBufReadExt, BufReader};

use crate::commands::util::silent_command;
use crate::sites::detect;

mod templates;
pub use templates::*;

#[derive(Default)]
pub struct Jobs {
    /// Job → PID langkah yang sedang berjalan.
    pids: Mutex<HashMap<String, u32>>,
    cancelled: Mutex<HashSet<String>>,
}


fn emit_line<R: Runtime>(app: &AppHandle<R>, job: &str, line: &str, kind: &str) {
    let _ = app.emit("scaffold://output", serde_json::json!({ "job": job, "line": line, "kind": kind }));
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Runtimes {
    tool: &'static str,
    mise: bool,
    installed: Vec<String>,
    /// Python: uv tersedia (dipakai `uv init`), selain itu venv.
    uv: bool,
}

#[tauri::command]
pub async fn scaffold_runtimes(template: Template) -> Runtimes {
    let mise = crate::mise::version().await.is_some();
    let installed = if mise {
        crate::mise::list_installed(template.tool())
            .await
            .map(|v| v.into_iter().map(|i| i.version).collect())
            .unwrap_or_default()
    } else {
        Vec::new()
    };
    Runtimes { tool: template.tool(), mise, installed, uv: resolve("uv", None).is_some() }
}

/// Proxy diatur lewat environment: koneksi langsung bisa gagal walau
/// Composer tetap bisa mengunduh, jadi cek online dilewati.
fn proxy_configured(get: impl Fn(&str) -> Option<String>) -> bool {
    ["HTTPS_PROXY", "https_proxy", "HTTP_PROXY", "http_proxy", "ALL_PROXY", "all_proxy"]
        .iter()
        .any(|k| get(k).is_some_and(|v| !v.trim().is_empty()))
}

async fn reachable(host: &str) -> bool {
    matches!(
        tokio::time::timeout(std::time::Duration::from_secs(4), tokio::net::TcpStream::connect(host)).await,
        Ok(Ok(_))
    )
}

/// New project (canvas NA6): starter kit diunduh Composer dari Packagist dan
/// GitHub. `false` hanya bila keduanya tidak bisa dihubungi dalam 4 detik.
#[tauri::command]
pub async fn scaffold_online() -> bool {
    if proxy_configured(|k| std::env::var(k).ok()) {
        return true;
    }
    let (packagist, github) = tokio::join!(reachable("repo.packagist.org:443"), reachable("github.com:443"));
    packagist || github
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Created {
    pub path: String,
    pub suggestion: crate::sites::ProjectSuggestion,
    /// Catatan untuk dialog selesai (mis. ekstensi redis belum ada).
    pub notes: Vec<String>,
}

/// Periksa nama dan folder induk sebelum mulai (dipanggil juga saat mengetik).
#[tauri::command]
pub fn scaffold_check(template: Template, parent: String, name: String) -> Result<String, String> {
    validate_name(&name, template)?;
    if cfg!(windows) && crate::sites::process::is_unc(&parent) {
        return Err("Creating projects in WSL or network folders is not supported yet. Pick a folder on this PC.".into());
    }
    let parent = Path::new(&parent);
    if !parent.is_dir() {
        return Err("Choose a folder that exists.".into());
    }
    let target = parent.join(&name);
    if target.exists() {
        return Err(format!("{} already exists. Pick another name.", target.display()));
    }
    Ok(target.to_string_lossy().into_owned())
}

/// Jalankan semua langkah. Error = pesan yang menyebut perintah yang gagal.
#[tauri::command]
pub async fn scaffold_run(
    app: AppHandle,
    job: String,
    template: Template,
    parent: String,
    name: String,
    version: Option<String>,
    taken: Vec<u16>,
    connect: Option<Connect>,
    kit: Option<StarterKit>,
) -> Result<Created, String> {
    let kit = if template == Template::Laravel { kit.unwrap_or_default() } else { StarterKit::None };
    let connect = connect.unwrap_or_default();
    connect.validate(template)?;
    let result = async {
        let mut created = run(&app, job.clone(), template, kit, parent, name.clone(), version.clone(), taken).await?;
        if connect.any() {
            let target = PathBuf::from(&created.path);
            created.notes = connect_services(&app, &job, &target, &name, version.as_deref(), &connect)
                .await
                .map_err(|e| kept(&target, &e))?;
        }
        Ok(created)
    }
    .await;
    // Penanda cancel milik job ini dibuang saat job berakhir, apa pun hasilnya.
    lock(&app.state::<Jobs>().cancelled).remove(&job);
    result
}

pub async fn run<R: Runtime>(
    app: &AppHandle<R>,
    job: String,
    template: Template,
    kit: StarterKit,
    parent: String,
    name: String,
    version: Option<String>,
    taken: Vec<u16>,
) -> Result<Created, String> {
    let target = PathBuf::from(scaffold_check(template, parent.clone(), name.clone())?);
    let version = version.filter(|v| !v.trim().is_empty());
    if let Some(v) = &version {
        crate::mise::validate_version(v)?;
    }
    let mise = crate::mise::version().await.is_some();
    if version.is_some() && !mise {
        return Err(missing_hint("mise"));
    }
    let uv = resolve("uv", None).is_some();
    let steps = plan(template, kit, &name, version.as_deref(), uv);
    // Cancel yang tiba sebelum job mulai (frontend masih memasang listener) tetap berlaku.
    if lock(&app.state::<Jobs>().cancelled).remove(&job) {
        return Err("Cancelled.".into());
    }

    // PATH dan env dari mise di folder induk (versi global).
    let base_env = if mise { crate::mise::env_for(Path::new(&parent)).await.unwrap_or_default() } else { HashMap::new() };
    let total = steps.len();
    for (i, step) in steps.iter().enumerate() {
        if lock(&app.state::<Jobs>().cancelled).contains(&job) {
            return Err(kept(&target, "Cancelled."));
        }
        let _ = app.emit("scaffold://step", serde_json::json!({ "job": job, "index": i, "total": total, "label": step.label() }));
        emit_line(app, &job, &format!("$ {}", step.label()), "cmd");
        match step {
            Step::Mkdir => std::fs::create_dir(&target).map_err(|e| format!("Could not create {}: {}", target.display(), e))?,
            Step::Write { file, content } => {
                std::fs::write(target.join(file), content).map_err(|e| kept(&target, &format!("Could not write {}: {}", file, e)))?
            }
            Step::Run { program, args, in_project } => {
                let cwd = if *in_project { target.clone() } else { PathBuf::from(&parent) };
                // Versi pilihan: `mise exec tool@versi -- program …`, kecuali `mise use` sendiri.
                let (prog, full_args): (String, Vec<String>) = match &version {
                    Some(v) if program != "mise" => {
                        let mut a = vec!["exec".into(), format!("{}@{}", template.tool(), v), "--".into(), program.clone()];
                        a.extend(args.iter().cloned());
                        ("mise".into(), a)
                    }
                    _ => (program.clone(), args.clone()),
                };
                let path_var = base_env.get("PATH").cloned().or_else(|| std::env::var("PATH").ok());
                let Some(exe) = resolve(&prog, path_var.as_deref()) else {
                    return Err(kept_if(&target, &missing_hint(&prog)));
                };
                run_step(app, &job, &exe, &full_args, &cwd, &base_env)
                    .await
                    .map_err(|e| kept_if(&target, &format!("`{}` failed: {}", step.label(), e)))?;
            }
        }
    }
    if !target.is_dir() {
        return Err(format!("The commands finished, but {} was not created.", target.display()));
    }
    let detection = detect::detect(&target);
    let taken: HashSet<u16> = taken.into_iter().collect();
    let port = detect::pick_port(detection.default_port.max(1024), &taken, crate::sites::process::port_bindable).unwrap_or(0);
    let path = target.to_string_lossy().into_owned();
    emit_line(app, &job, &format!("Created {} ({})", path, if detection.label.is_empty() { "type not detected" } else { &detection.label }), "done");
    Ok(Created {
        suggestion: crate::sites::ProjectSuggestion {
            name: name.clone(),
            evidence: detect::evidence(&target),
            detection,
            port,
        },
        path,
        notes: Vec::new(),
    })
}

fn kept(target: &Path, msg: &str) -> String {
    format!("{} The folder {} was kept so you can check it.", msg, target.display())
}

fn kept_if(target: &Path, msg: &str) -> String {
    if target.exists() { kept(target, msg) } else { msg.to_string() }
}

async fn run_step<R: Runtime>(
    app: &AppHandle<R>,
    job: &str,
    exe: &Path,
    args: &[String],
    cwd: &Path,
    env: &HashMap<String, String>,
) -> Result<(), String> {
    let mut cmd = silent_command(&exe.to_string_lossy());
    cmd.args(args)
        .current_dir(cwd)
        .envs(env)
        // Tanpa prompt: stdin kosong, mode CI, tanpa warna.
        .env("CI", "1")
        .env("NO_COLOR", "1")
        .env("FORCE_COLOR", "0")
        .env("COMPOSER_NO_INTERACTION", "1")
        .env("npm_config_yes", "true")
        .env("MISE_YES", "1")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    #[cfg(unix)]
    cmd.process_group(0);
    let mut child = cmd.spawn().map_err(|e| format!("could not start it ({})", e))?;
    let pid = child.id();
    if let Some(pid) = pid {
        #[cfg(target_os = "windows")]
        let _ = crate::sites::process::job::assign(pid);
        lock(&app.state::<Jobs>().pids).insert(job.to_string(), pid);
    }
    let mut tasks = Vec::new();
    let last: std::sync::Arc<Mutex<Vec<String>>> = Default::default();
    if let Some(out) = child.stdout.take() {
        tasks.push(pump(app.clone(), job.to_string(), BufReader::new(out), last.clone()));
    }
    if let Some(err) = child.stderr.take() {
        tasks.push(pump(app.clone(), job.to_string(), BufReader::new(err), last.clone()));
    }
    let status = child.wait().await.map_err(|e| e.to_string())?;
    for t in tasks {
        let _ = t.await;
    }
    lock(&app.state::<Jobs>().pids).remove(job);
    if lock(&app.state::<Jobs>().cancelled).contains(job) {
        return Err("cancelled".into());
    }
    if status.success() {
        return Ok(());
    }
    let tail = lock(&last).last().cloned().unwrap_or_default();
    let code = status.code().map(|c| format!("exit {}", c)).unwrap_or_else(|| "stopped".into());
    Err(if tail.is_empty() { code } else { format!("{} ({})", tail, code) })
}

fn pump<R: Runtime, B: tokio::io::AsyncRead + Unpin + Send + 'static>(
    app: AppHandle<R>,
    job: String,
    reader: BufReader<B>,
    last: std::sync::Arc<Mutex<Vec<String>>>,
) -> tauri::async_runtime::JoinHandle<()> {
    tauri::async_runtime::spawn(async move {
        let mut lines = reader.lines();
        while let Ok(Some(l)) = lines.next_line().await {
            let l = crate::sites::process::strip_ansi(&l);
            // Progress bar memakai \r: hanya keadaan terakhir baris yang dipakai.
            let l = l.rsplit('\r').next().unwrap_or("").trim_end().to_string();
            if l.trim().is_empty() {
                continue;
            }
            {
                let mut v = lock(&last);
                v.push(l.clone());
                if v.len() > 20 {
                    v.remove(0);
                }
            }
            emit_line(&app, &job, &l, "out");
        }
    })
}

#[tauri::command]
pub async fn scaffold_cancel(app: AppHandle, job: String) {
    lock(&app.state::<Jobs>().cancelled).insert(job.clone());
    let pid = lock(&app.state::<Jobs>().pids).get(&job).copied();
    if let Some(pid) = pid {
        crate::sites::process::kill_tree(pid).await;
    }
}

mod services;
pub use services::*;

#[cfg(test)]
mod tests;
