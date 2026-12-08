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

#[derive(Deserialize, Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Template {
    Laravel,
    Vue,
    Nuxt,
    Go,
    Python,
}

impl Template {
    /// Tool mise yang dipakai template ini.
    pub fn tool(self) -> &'static str {
        match self {
            Template::Laravel => "php",
            Template::Vue | Template::Nuxt => "node",
            Template::Go => "go",
            Template::Python => "python",
        }
    }
    /// Template Node: nama folder menjadi nama package npm (huruf kecil).
    fn npm_name(self) -> bool {
        matches!(self, Template::Vue | Template::Nuxt)
    }
}

/// Starter kit Laravel resmi (canvas NA1). `None` = Laravel polos.
#[derive(Deserialize, Serialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum StarterKit {
    #[default]
    None,
    React,
    Vue,
    Livewire,
}

impl StarterKit {
    /// Paket Packagist repo starter kit resmi Laravel.
    fn package(self) -> &'static str {
        match self {
            StarterKit::None => "laravel/laravel",
            StarterKit::React => "laravel/react-starter-kit",
            StarterKit::Vue => "laravel/vue-starter-kit",
            StarterKit::Livewire => "laravel/livewire-starter-kit",
        }
    }
}

/// Satu langkah pembuatan project.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    /// Jalankan program dengan argumen. `in_project` = di folder project
    /// (bila tidak, di folder induk).
    Run { program: String, args: Vec<String>, in_project: bool },
    /// Buat folder project.
    Mkdir,
    /// Tulis file di dalam folder project (hanya file awal template Kova).
    Write { file: &'static str, content: &'static str },
}

impl Step {
    fn run(program: &str, args: &[&str], in_project: bool) -> Step {
        Step::Run { program: program.into(), args: args.iter().map(|s| s.to_string()).collect(), in_project }
    }
    /// Teks yang ditampilkan dan disebut saat gagal.
    pub fn label(&self) -> String {
        match self {
            Step::Run { program, args, .. } => {
                let mut s = program.clone();
                for a in args {
                    s.push(' ');
                    s.push_str(a);
                }
                s
            }
            Step::Mkdir => "create the folder".into(),
            Step::Write { file, .. } => format!("write {}", file),
        }
    }
}

const GO_MAIN: &str = r#"package main

import (
	"fmt"
	"log"
	"net/http"
	"os"
)

func main() {
	port := os.Getenv("PORT")
	if port == "" {
		port = "8080"
	}
	http.HandleFunc("/", func(w http.ResponseWriter, r *http.Request) {
		fmt.Fprintln(w, "Hello from Go")
	})
	log.Printf("listening on :%s", port)
	log.Fatal(http.ListenAndServe("127.0.0.1:"+port, nil))
}
"#;

const PY_MAIN: &str = r#"import os
from http.server import BaseHTTPRequestHandler, HTTPServer


class Hello(BaseHTTPRequestHandler):
    def do_GET(self):
        body = b"Hello from Python\n"
        self.send_response(200)
        self.send_header("Content-Type", "text/plain")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)


if __name__ == "__main__":
    port = int(os.environ.get("PORT", "8000"))
    print(f"listening on port {port}", flush=True)
    HTTPServer(("127.0.0.1", port), Hello).serve_forever()
"#;

/// Nama yang ditolak Windows sebagai nama file.
const RESERVED: [&str; 22] = [
    "con", "prn", "aux", "nul", "com1", "com2", "com3", "com4", "com5", "com6", "com7", "com8", "com9", "lpt1", "lpt2",
    "lpt3", "lpt4", "lpt5", "lpt6", "lpt7", "lpt8", "lpt9",
];

/// Nama folder project baru. Dipakai juga sebagai argumen perintah, jadi
/// hanya huruf, angka, `.`, `_`, `-`, diawali huruf atau angka.
pub fn validate_name(name: &str, template: Template) -> Result<(), String> {
    if name.is_empty() {
        return Err("Enter a folder name.".into());
    }
    if name.len() > 64 {
        return Err("Use up to 64 characters.".into());
    }
    if !name.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
        || !name.starts_with(|c: char| c.is_ascii_alphanumeric())
        || name.ends_with('.')
    {
        return Err("Use letters, numbers, dots, - and _, starting with a letter or number.".into());
    }
    let stem = name.split('.').next().unwrap_or("").to_ascii_lowercase();
    if RESERVED.contains(&stem.as_str()) {
        return Err(format!("{} is a reserved name on Windows.", name));
    }
    if template.npm_name() && name.chars().any(|c| c.is_ascii_uppercase()) {
        return Err("Use lowercase letters: the folder name becomes the npm package name.".into());
    }
    Ok(())
}

/// Nama modul Go dari nama folder.
fn go_module(name: &str) -> String {
    name.to_ascii_lowercase()
}

/// Langkah per template. `uv` = uv tersedia (Python). `version` = versi mise
/// yang dipilih (ditulis ke mise.toml project di langkah terakhir).
pub fn plan(template: Template, kit: StarterKit, name: &str, version: Option<&str>, uv: bool) -> Vec<Step> {
    let mut steps = match template {
        Template::Laravel => {
            let mut s = vec![Step::run(
                "composer",
                &["create-project", kit.package(), name, "--no-interaction", "--prefer-dist"],
                false,
            )];
            // Starter kit membawa halaman Inertia/Livewire yang dibundel Vite:
            // tanpa build pertama, halaman awal error sampai `npm run dev`.
            if kit != StarterKit::None {
                s.push(Step::run("npm", &["install"], true));
                s.push(Step::run("npm", &["run", "build"], true));
            }
            s
        }
        Template::Vue => vec![
            Step::run("npm", &["create", "--yes", "vite@latest", name, "--", "--template", "vue-ts", "--no-interactive"], false),
            Step::run("npm", &["install"], true),
        ],
        Template::Nuxt => vec![Step::run(
            "npx",
            &["--yes", "nuxi@latest", "init", name, "--packageManager", "npm", "--gitInit", "false"],
            false,
        )],
        Template::Go => vec![
            Step::Mkdir,
            Step::Run { program: "go".into(), args: vec!["mod".into(), "init".into(), go_module(name)], in_project: true },
            Step::Write { file: "main.go", content: GO_MAIN },
        ],
        Template::Python if uv => vec![
            Step::run("uv", &["init", name, "--app", "--no-workspace"], false),
            Step::Write { file: "main.py", content: PY_MAIN },
        ],
        Template::Python => vec![
            Step::Mkdir,
            Step::run(if cfg!(windows) { "python" } else { "python3" }, &["-m", "venv", ".venv"], true),
            Step::Write { file: "main.py", content: PY_MAIN },
        ],
    };
    if let Some(v) = version {
        steps.push(Step::Run { program: "mise".into(), args: vec!["use".into(), format!("{}@{}", template.tool(), v)], in_project: true });
    }
    steps
}

/// Cari program di PATH. Windows: ikut PATHEXT, supaya `npm.cmd` dan
/// `composer.bat` ketemu (Rust tidak menambahkan ekstensi selain .exe).
pub fn resolve(program: &str, path_var: Option<&str>) -> Option<PathBuf> {
    let exts: Vec<String> = if cfg!(windows) {
        std::env::var("PATHEXT")
            .unwrap_or_else(|_| ".COM;.EXE;.BAT;.CMD".into())
            .split(';')
            .filter(|e| !e.is_empty())
            .map(|e| e.to_ascii_lowercase())
            .collect()
    } else {
        vec![String::new()]
    };
    let path = path_var.map(str::to_string).or_else(|| std::env::var("PATH").ok())?;
    for dir in std::env::split_paths(&path) {
        for ext in &exts {
            let p = dir.join(format!("{}{}", program, ext));
            if p.is_file() {
                return Some(p);
            }
        }
    }
    None
}

fn missing_hint(program: &str) -> String {
    let how = match program {
        "composer" => "Install Composer (getcomposer.org) and make sure it is on PATH, then restart Kova.",
        "npm" | "npx" => "Install Node with Runtimes, or pick a Node version above.",
        "go" => "Install Go with Runtimes, or pick a Go version above.",
        "python" | "python3" => "Install Python with Runtimes, or pick a Python version above.",
        "mise" => "Install mise from Runtimes.",
        _ => "Install it or add it to PATH, then restart Kova.",
    };
    format!("{} was not found. {}", program, how)
}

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
    let mut created = run(&app, job.clone(), template, kit, parent, name.clone(), version.clone(), taken).await?;
    if connect.any() {
        let target = PathBuf::from(&created.path);
        created.notes = connect_services(&app, &job, &target, &name, version.as_deref(), &connect)
            .await
            .map_err(|e| kept(&target, &e))?;
    }
    Ok(created)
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
    lock(&app.state::<Jobs>().cancelled).remove(&job);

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

// ---------------------------------------------------------------------------
// AU · tersambung ke service Kova (Laravel)
// ---------------------------------------------------------------------------

/// Pilihan service untuk project Laravel baru.
#[derive(Deserialize, Default, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Connect {
    /// `mysql` | `postgres`
    pub database: Option<String>,
    /// `redis`
    pub cache: Option<String>,
    /// Isi MAIL_* ke Mailpit.
    #[serde(default)]
    pub mail: bool,
    /// Jalankan `php artisan migrate` setelah database dibuat.
    #[serde(default)]
    pub migrate: bool,
}

impl Connect {
    fn any(&self) -> bool {
        self.database.is_some() || self.cache.is_some() || self.mail
    }
    fn validate(&self, template: Template) -> Result<(), String> {
        if self.any() && template != Template::Laravel {
            return Err("Connecting services is available for Laravel projects only.".into());
        }
        if !matches!(self.database.as_deref(), None | Some("mysql") | Some("postgres")) {
            return Err("Pick MySQL or PostgreSQL.".into());
        }
        if !matches!(self.cache.as_deref(), None | Some("redis")) {
            return Err("Pick Redis as the cache.".into());
        }
        if self.migrate && self.database.is_none() {
            return Err("Pick a database to run the migration.".into());
        }
        Ok(())
    }
}

/// Nama database dari nama folder: huruf kecil, angka, `_` (aman di SQL dan sh).
pub fn db_name(folder: &str) -> String {
    let mut out: String = folder
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '_' })
        .collect();
    if out.starts_with(|c: char| c.is_ascii_digit()) {
        out.insert(0, '_');
    }
    out.truncate(63);
    if out.trim_matches('_').is_empty() { "app".into() } else { out }
}

/// Perintah `sh -c` di container untuk membuat database bila belum ada.
/// `db` sudah melewati `db_name`, jadi hanya `[a-z0-9_]`.
pub fn create_db_command(service: &str, db: &str) -> Option<String> {
    match service {
        "mysql" => Some(format!(
            r#"MYSQL_PWD="${{MYSQL_ROOT_PASSWORD:-}}" mysql -uroot -e 'CREATE DATABASE IF NOT EXISTS `{db}` CHARACTER SET utf8mb4 COLLATE utf8mb4_unicode_ci'"#
        )),
        "postgres" => Some(format!(
            r#"U="${{POSTGRES_USER:-postgres}}"; psql -U "$U" -d postgres -tAc "SELECT 1 FROM pg_database WHERE datname='{db}'" | grep -q 1 || psql -v ON_ERROR_STOP=1 -U "$U" -d postgres -c 'CREATE DATABASE "{db}"'"#
        )),
        _ => None,
    }
}

/// Ganti atau tambahkan `KEY=VALUE` di teks .env. Baris `# KEY=` (contoh
/// yang dikomentari, seperti di .env Laravel 11) diganti di tempat.
pub fn set_env(text: &str, pairs: &[(String, String)]) -> String {
    let mut lines: Vec<String> = text.lines().map(str::to_string).collect();
    for (k, v) in pairs {
        let line = format!("{}={}", k, v);
        let matches = |l: &str, commented: bool| {
            let t = l.trim_start();
            let t = if commented { t.strip_prefix('#').map(str::trim_start).unwrap_or("") } else { t };
            t.strip_prefix(k.as_str()).is_some_and(|r| r.trim_start().starts_with('='))
        };
        if let Some(i) = lines.iter().position(|l| matches(l, false)) {
            lines[i] = line;
        } else if let Some(i) = lines.iter().position(|l| matches(l, true)) {
            lines[i] = line;
        } else {
            lines.push(line);
        }
    }
    let mut out = lines.join("\n");
    out.push('\n');
    out
}

/// Nilai .env Laravel untuk service terpilih, dari definisi service Kova.
pub fn env_pairs(
    connect: &Connect,
    defs: &[crate::commands::services::ServiceDef],
    db: &str,
    redis_ext: bool,
) -> Vec<(String, String)> {
    let host = |id: &str, container: &str| -> String {
        defs.iter()
            .find(|d| d.id == id)
            .and_then(|d| d.ports.iter().find(|p| p.container == container).or(d.ports.first()))
            .map(|p| p.host.clone())
            .unwrap_or_default()
    };
    let env = |id: &str, key: &str| defs.iter().find(|d| d.id == id).and_then(|d| d.environment.get(key).cloned());
    let mut out: Vec<(String, String)> = Vec::new();
    let mut put = |k: &str, v: String| out.push((k.to_string(), v));
    match connect.database.as_deref() {
        Some("mysql") => {
            put("DB_CONNECTION", "mysql".into());
            put("DB_HOST", "127.0.0.1".into());
            put("DB_PORT", host("mysql", "3306"));
            put("DB_DATABASE", db.into());
            put("DB_USERNAME", "root".into());
            put("DB_PASSWORD", env("mysql", "MYSQL_ROOT_PASSWORD").unwrap_or_default());
        }
        Some("postgres") => {
            put("DB_CONNECTION", "pgsql".into());
            put("DB_HOST", "127.0.0.1".into());
            put("DB_PORT", host("postgres", "5432"));
            put("DB_DATABASE", db.into());
            put("DB_USERNAME", env("postgres", "POSTGRES_USER").unwrap_or_else(|| "postgres".into()));
            put("DB_PASSWORD", env("postgres", "POSTGRES_PASSWORD").unwrap_or_default());
        }
        _ => {}
    }
    if connect.cache.as_deref() == Some("redis") {
        put("REDIS_HOST", "127.0.0.1".into());
        put("REDIS_PORT", host("redis", "6379"));
        put("REDIS_PASSWORD", "null".into());
        // Klien bawaan Laravel (phpredis) butuh ekstensi redis; tanpa itu
        // cache tetap seperti semula supaya app tidak rusak.
        if redis_ext {
            put("CACHE_STORE", "redis".into());
            put("CACHE_DRIVER", "redis".into());
        }
    }
    if connect.mail {
        put("MAIL_MAILER", "smtp".into());
        put("MAIL_HOST", "127.0.0.1".into());
        put("MAIL_PORT", host("mailpit", "1025"));
        put("MAIL_USERNAME", "null".into());
        put("MAIL_PASSWORD", "null".into());
        put("MAIL_ENCRYPTION", "null".into());
    }
    out
}

/// Laravel 10 memakai CACHE_DRIVER, 11 ke atas CACHE_STORE: tulis hanya yang ada di .env.
fn keep_known_cache_key(text: &str, pairs: Vec<(String, String)>) -> Vec<(String, String)> {
    pairs
        .into_iter()
        .filter(|(k, _)| {
            if k != "CACHE_STORE" && k != "CACHE_DRIVER" {
                return true;
            }
            text.lines().any(|l| l.trim_start().trim_start_matches('#').trim_start().starts_with(&format!("{}=", k)))
        })
        .collect()
}

async fn php_has_redis(target: &Path, version: Option<&str>, env: &HashMap<String, String>) -> bool {
    let (prog, args): (String, Vec<String>) = match version {
        Some(v) => ("mise".into(), vec!["exec".into(), format!("php@{}", v), "--".into(), "php".into(), "-m".into()]),
        None => ("php".into(), vec!["-m".into()]),
    };
    let Some(exe) = resolve(&prog, env.get("PATH").map(String::as_str)) else { return false };
    let mut c = silent_command(&exe.to_string_lossy());
    c.args(&args).current_dir(target).envs(env).stdin(Stdio::null()).stdout(Stdio::piped());
    match c.output().await {
        Ok(o) => String::from_utf8_lossy(&o.stdout).lines().any(|l| l.trim().eq_ignore_ascii_case("redis")),
        Err(_) => false,
    }
}

/// Buat database, isi .env project baru, dan jalankan migrasi pertama.
/// Mengembalikan catatan untuk dialog.
async fn connect_services(
    app: &AppHandle,
    job: &str,
    target: &Path,
    folder: &str,
    version: Option<&str>,
    connect: &Connect,
) -> Result<Vec<String>, String> {
    let mut notes = Vec::new();
    let defs = crate::commands::services::load_services_internal(app).await?;
    let db = db_name(folder);
    let env = if crate::mise::version().await.is_some() { crate::mise::env_for(target).await.unwrap_or_default() } else { HashMap::new() };
    for id in connect.database.iter().chain(connect.cache.iter()) {
        let def = defs.iter().find(|d| d.id == *id).ok_or_else(|| format!("{} is not in Services.", id))?;
        let label = format!("start {}", def.name);
        emit_line(app, job, &format!("$ {}", label), "cmd");
        crate::runtime::restore::start_and_wait(app, &defs, id, &def.container_name)
            .await
            .map_err(|e| format!("Could not start {}: {}", def.name, e))?;
    }
    if let Some(service) = connect.database.as_deref() {
        let def = defs.iter().find(|d| d.id == service).ok_or("The database service is missing.")?;
        let cmd = create_db_command(service, &db).ok_or("Pick MySQL or PostgreSQL.")?;
        emit_line(app, job, &format!("$ create database {} in {}", db, def.name), "cmd");
        let source = service.to_uppercase();
        let r = match crate::runtime::ensure_resolved().await {
            crate::runtime::RuntimeKind::Wslc => crate::runtime::wslc::exec_streamed(app, &def.container_name, &cmd, &source).await,
            crate::runtime::RuntimeKind::Docker => crate::runtime::docker::exec_streamed(app, &def.container_name, &cmd, &source).await,
        };
        r.map_err(|e| format!("Could not create the database {} in {}: {}", db, def.name, e))?;
    }
    // .env project baru (milik Kova karena baru dibuat). Laravel menyalin
    // .env.example saat create-project; bila tidak ada, mulai dari contohnya.
    let env_file = target.join(".env");
    let text = std::fs::read_to_string(&env_file)
        .or_else(|_| std::fs::read_to_string(target.join(".env.example")))
        .unwrap_or_default();
    let redis_ext = connect.cache.is_some() && php_has_redis(target, version, &env).await;
    if connect.cache.is_some() && !redis_ext {
        notes.push("Redis values are in .env, but the cache stays as it was: PHP has no redis extension. Turn it on in Runtimes › PHP, then set CACHE_STORE=redis.".into());
    }
    let pairs = keep_known_cache_key(&text, env_pairs(connect, &defs, &db, redis_ext));
    let keys: Vec<&str> = pairs.iter().map(|(k, _)| k.as_str()).collect();
    emit_line(app, job, &format!("$ write .env ({})", keys.join(", ")), "cmd");
    std::fs::write(&env_file, set_env(&text, &pairs)).map_err(|e| format!("Could not write .env: {}", e))?;

    if connect.migrate {
        let base = ["artisan", "migrate", "--force"];
        let (prog, args): (String, Vec<String>) = match version {
            Some(v) => {
                let mut a = vec!["exec".to_string(), format!("php@{}", v), "--".into(), "php".into()];
                a.extend(base.iter().map(|s| s.to_string()));
                ("mise".into(), a)
            }
            None => ("php".into(), base.iter().map(|s| s.to_string()).collect()),
        };
        emit_line(app, job, "$ php artisan migrate --force", "cmd");
        let exe = resolve(&prog, env.get("PATH").map(String::as_str)).ok_or_else(|| missing_hint(&prog))?;
        run_step(app, job, &exe, &args, target, &env).await.map_err(|e| {
            format!("`php artisan migrate --force` failed: {}. The database and .env are ready; run the migration again from Terminal here.", e)
        })?;
    }
    Ok(notes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn proxy_skips_the_online_check() {
        assert!(proxy_configured(|k| (k == "https_proxy").then(|| "http://proxy.local:3128".to_string())));
        assert!(!proxy_configured(|k| (k == "HTTPS_PROXY").then(|| "  ".to_string())));
        assert!(!proxy_configured(|_| None));
    }

    fn plan_t(template: Template, name: &str, version: Option<&str>, uv: bool) -> Vec<Step> {
        plan(template, StarterKit::None, name, version, uv)
    }

    #[test]
    fn laravel_starter_kit_uses_the_official_repo_and_builds_assets() {
        let s = plan(Template::Laravel, StarterKit::React, "acme-shop", None, false);
        assert_eq!(s[0].label(), "composer create-project laravel/react-starter-kit acme-shop --no-interaction --prefer-dist");
        assert_eq!(s[1].label(), "npm install");
        assert_eq!(s[2].label(), "npm run build");
        assert_eq!(plan(Template::Laravel, StarterKit::None, "x", None, false).len(), 1);
        let k: StarterKit = serde_json::from_str("\"livewire\"").unwrap();
        assert_eq!(k, StarterKit::Livewire);
    }

    #[test]
    fn database_names_and_commands() {
        assert_eq!(db_name("shop-api"), "shop_api");
        assert_eq!(db_name("Shop.Api_v2"), "shop_api_v2");
        assert_eq!(db_name("2fa"), "_2fa");
        let m = create_db_command("mysql", "shop_api").unwrap();
        assert!(m.contains("CREATE DATABASE IF NOT EXISTS `shop_api`"));
        let p = create_db_command("postgres", "shop_api").unwrap();
        assert!(p.contains("datname='shop_api'") && p.contains(r#"CREATE DATABASE "shop_api""#));
        assert!(create_db_command("redis", "x").is_none());
    }

    #[test]
    fn env_lines_are_replaced_in_place() {
        let laravel11 = "APP_NAME=Laravel\nDB_CONNECTION=sqlite\n# DB_HOST=127.0.0.1\n# DB_PORT=3306\nCACHE_STORE=database\n";
        let pairs = vec![
            ("DB_CONNECTION".to_string(), "mysql".to_string()),
            ("DB_HOST".to_string(), "127.0.0.1".to_string()),
            ("DB_PORT".to_string(), "3307".to_string()),
            ("REDIS_HOST".to_string(), "127.0.0.1".to_string()),
        ];
        assert_eq!(
            set_env(laravel11, &pairs),
            "APP_NAME=Laravel\nDB_CONNECTION=mysql\nDB_HOST=127.0.0.1\nDB_PORT=3307\nCACHE_STORE=database\nREDIS_HOST=127.0.0.1\n"
        );
        // Kunci yang mirip (DB_HOST_X) tidak ikut diganti.
        assert_eq!(set_env("DB_HOST_X=1\n", &[("DB_HOST".into(), "h".into())]), "DB_HOST_X=1\nDB_HOST=h\n");
        let kept = keep_known_cache_key(laravel11, vec![("CACHE_STORE".into(), "redis".into()), ("CACHE_DRIVER".into(), "redis".into())]);
        assert_eq!(kept, vec![("CACHE_STORE".to_string(), "redis".to_string())]);
    }

    #[test]
    fn env_pairs_follow_service_ports() {
        let defs: Vec<crate::commands::services::ServiceDef> =
            serde_json::from_str(include_str!("../../assets/services/services.json")).unwrap();
        let c = Connect { database: Some("postgres".into()), cache: Some("redis".into()), mail: true, migrate: false };
        let pairs: HashMap<String, String> = env_pairs(&c, &defs, "shop_api", false).into_iter().collect();
        assert_eq!(pairs["DB_CONNECTION"], "pgsql");
        assert_eq!(pairs["DB_PORT"], "5432");
        assert_eq!(pairs["DB_DATABASE"], "shop_api");
        assert_eq!(pairs["REDIS_PORT"], "6379");
        assert_eq!(pairs["MAIL_PORT"], "1025");
        assert!(!pairs.contains_key("CACHE_STORE"));
    }

    #[test]
    fn connect_options_are_checked() {
        let c = Connect { database: Some("mysql".into()), migrate: true, ..Default::default() };
        assert!(c.validate(Template::Laravel).is_ok());
        assert!(c.validate(Template::Vue).is_err());
        assert!(Connect { database: Some("sqlite".into()), ..Default::default() }.validate(Template::Laravel).is_err());
        assert!(Connect { migrate: true, ..Default::default() }.validate(Template::Laravel).is_err());
        assert!(Connect::default().validate(Template::Go).is_ok());
    }

    #[test]
    fn names_are_strict() {
        assert!(validate_name("shop-api", Template::Vue).is_ok());
        assert!(validate_name("Shop_Api.v2", Template::Laravel).is_ok());
        assert!(validate_name("ShopApi", Template::Vue).is_err());
        for bad in ["", ".hidden", "-x", "a b", "a&b", "a;rm", "x.", "con", "CON.txt", "lpt1", "../x", "a/b", "a\\b", "é"] {
            assert!(validate_name(bad, Template::Laravel).is_err(), "{bad:?}");
        }
        assert!(validate_name(&"a".repeat(65), Template::Go).is_err());
    }

    #[test]
    fn plans_use_official_commands() {
        let l = plan_t(Template::Laravel, "shop-api", None, false);
        assert_eq!(l[0].label(), "composer create-project laravel/laravel shop-api --no-interaction --prefer-dist");
        let v = plan_t(Template::Vue, "docs-site", Some("22"), false);
        assert_eq!(v[0].label(), "npm create --yes vite@latest docs-site -- --template vue-ts --no-interactive");
        assert_eq!(v[1], Step::run("npm", &["install"], true));
        assert_eq!(v.last().unwrap().label(), "mise use node@22");
        assert!(plan_t(Template::Nuxt, "web", None, false)[0].label().starts_with("npx --yes nuxi@latest init web"));
        let g = plan_t(Template::Go, "Billing-Worker", None, false);
        assert_eq!(g[0], Step::Mkdir);
        assert_eq!(g[1].label(), "go mod init billing-worker");
        assert!(matches!(g[2], Step::Write { file: "main.go", .. }));
        assert_eq!(plan_t(Template::Python, "api", None, true)[0].label(), "uv init api --app --no-workspace");
        let venv = plan_t(Template::Python, "api", Some("3.12"), false);
        assert_eq!(venv[0], Step::Mkdir);
        assert!(venv[1].label().ends_with("-m venv .venv"));
        assert_eq!(venv.last().unwrap().label(), "mise use python@3.12");
    }

    #[test]
    fn generated_files_are_detected() {
        let dir = std::env::temp_dir().join(format!("kova-scaffold-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("go")).unwrap();
        std::fs::write(dir.join("go/go.mod"), "module x\n").unwrap();
        std::fs::write(dir.join("go/main.go"), GO_MAIN).unwrap();
        assert_eq!(detect::detect(&dir.join("go")).command, "go run .");
        std::fs::create_dir_all(dir.join("py")).unwrap();
        std::fs::write(dir.join("py/main.py"), PY_MAIN).unwrap();
        let d = detect::detect(&dir.join("py"));
        assert_eq!(d.kind, "python");
        assert!(d.command.ends_with("main.py"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Jalankan template Go dan Python sungguhan bila tool-nya ada (tanpa jaringan).
    #[tokio::test]
    async fn go_and_python_templates_run_end_to_end() {
        let app = tauri::test::mock_app();
        app.manage(Jobs::default());
        let h = app.handle().clone();
        let parent = std::env::temp_dir().join(format!("kova-scaffold-run-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&parent);
        std::fs::create_dir_all(&parent).unwrap();
        let p = parent.to_string_lossy().into_owned();
        if resolve("go", None).is_some() {
            let c = run(&h, "j1".into(), Template::Go, StarterKit::None, p.clone(), "billing-worker".into(), None, vec![]).await.unwrap();
            assert_eq!(c.suggestion.detection.kind, "go");
            assert!(parent.join("billing-worker/go.mod").is_file());
            // Folder yang sudah ada ditolak, tidak ditimpa.
            assert!(run(&h, "j2".into(), Template::Go, StarterKit::None, p.clone(), "billing-worker".into(), None, vec![]).await.is_err());
        }
        if resolve(if cfg!(windows) { "python" } else { "python3" }, None).is_some() || resolve("uv", None).is_some() {
            let c = run(&h, "j3".into(), Template::Python, StarterKit::None, p.clone(), "docs-site".into(), None, vec![]).await.unwrap();
            assert_eq!(c.suggestion.detection.kind, "python");
            assert!(c.suggestion.port >= 8000);
        }
        let _ = std::fs::remove_dir_all(&parent);
    }

    #[test]
    fn resolve_finds_programs_on_the_given_path() {
        let dir = std::env::temp_dir().join(format!("kova-resolve-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let name = if cfg!(windows) { "fakeprog.cmd" } else { "fakeprog" };
        std::fs::write(dir.join(name), "").unwrap();
        let path = dir.to_string_lossy().into_owned();
        assert_eq!(resolve("fakeprog", Some(&path)), Some(dir.join(name)));
        assert_eq!(resolve("nope-not-here", Some(&path)), None);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
