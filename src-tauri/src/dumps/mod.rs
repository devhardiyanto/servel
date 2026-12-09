//! Kova Dumps (spike AQ, Experimental).
//!
//! Alur: proses PHP yang dijalankan Kova (dev server, proses pendamping)
//! mendapat `PHP_INI_SCAN_DIR` berisi ini milik Kova dengan
//! `auto_prepend_file = prepend.php`. File itu mengisi
//! `$_SERVER['VAR_DUMPER_FORMAT'] = tcp://127.0.0.1:<port>`, sehingga
//! `dump()`/`dd()` dikirim ServerDumper Symfony ke penerima per project.
//! Penerima (`receiver.php`) berjalan dengan PHP dan `vendor/autoload.php`
//! milik project, jadi format serialisasi PHP dibuka oleh PHP sendiri; Kova
//! hanya membaca satu baris JSON per dump. File project tidak diubah.
//!
//! Dinyalakan lewat file penanda `<data>/dumps/enabled` (Settings › About ›
//! Diagnostics), supaya project yang auto-start sebelum UI siap ikut terbaca.

use crate::commands::util::lock;

pub mod replay;
use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::Mutex;

use serde::Serialize;
use serde_json::Value;
use tauri::{AppHandle, Emitter, Manager, Runtime};
use tokio::io::{AsyncBufReadExt, BufReader};

use crate::sites::process::emit_log;

const PREPEND: &str = include_str!("prepend.php");
const RECEIVER: &str = include_str!("receiver.php");
const TREE: &str = include_str!("tree.php");
const INSPECTOR: &str = include_str!("inspector.php");
/// Batch Inspector (satu per request atau job) yang disimpan per project.
const KEEP_BATCHES: usize = 100;
/// Dump terbaru yang disimpan per project (di memori saja).
const KEEP: usize = 200;
/// Batas ukuran dump di memori per project (JSON per baris dijumlahkan).
const KEEP_BYTES: usize = 16 * 1024 * 1024;

#[derive(Default)]
pub struct Dumps {
    map: Mutex<HashMap<String, Receiver>>,
    counter: Mutex<u64>,
}

#[derive(Default)]
struct Receiver {
    generation: u64,
    port: u16,
    pid: Option<u32>,
    state: &'static str,
    error: Option<String>,
    php: Option<String>,
    var_dumper: Option<String>,
    /// Dump dan ukuran barisnya (byte), terlama di depan.
    items: VecDeque<(Value, usize)>,
    bytes: usize,
    /// Inspector: batch per request/job, terlama di depan.
    batches: VecDeque<Value>,
}

impl Receiver {
    /// Simpan dump baru, buang yang terlama bila lewat batas jumlah atau ukuran.
    fn push(&mut self, item: Value, size: usize) {
        self.items.push_back((item, size));
        self.bytes += size;
        while self.items.len() > KEEP || (self.bytes > KEEP_BYTES && self.items.len() > 1) {
            if let Some((_, s)) = self.items.pop_front() {
                self.bytes -= s;
            }
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    enabled: bool,
    /// Project punya `vendor/symfony/var-dumper` dengan DumpServer.
    supported: bool,
    /// off | starting | listening | failed
    state: &'static str,
    port: Option<u16>,
    error: Option<String>,
    php: Option<String>,
    var_dumper: Option<String>,
    count: usize,
    /// Project Laravel: tab Dumps menampilkan Inspector (Requests).
    laravel: bool,
}


fn dir<R: Runtime>(app: &AppHandle<R>) -> Option<PathBuf> {
    app.path().app_data_dir().ok().map(|d| d.join("dumps"))
}

/// Bawaan menyala sejak v3.30 (lepas dari Experimental); file `disabled`
/// mencatat pilihan mematikannya.
pub fn enabled<R: Runtime>(app: &AppHandle<R>) -> bool {
    dir(app).map(|d| !d.join("disabled").is_file()).unwrap_or(false)
}

pub fn supported(project_path: &str) -> bool {
    Path::new(project_path)
        .join("vendor/symfony/var-dumper/Server/DumpServer.php")
        .is_file()
}

/// Kunci daftar project: huruf kecil, garis miring maju, tanpa garis di akhir.
/// Harus sama dengan normalisasi `getcwd()` di `prepend.php`.
fn registry_key(path: &str) -> String {
    path.replace('\\', "/").trim_end_matches('/').to_lowercase()
}

fn write_if_changed(path: &Path, text: &str) -> std::io::Result<()> {
    if std::fs::read_to_string(path).ok().as_deref() == Some(text) {
        return Ok(());
    }
    std::fs::write(path, text)
}

/// Tulis prepend, penerima, dan ini milik Kova. Mengembalikan (folder ini, receiver.php).
fn install(base: &Path) -> std::io::Result<(PathBuf, PathBuf)> {
    let ini_dir = base.join("ini");
    std::fs::create_dir_all(&ini_dir)?;
    let prepend = base.join("prepend.php");
    let receiver = base.join("receiver.php");
    write_if_changed(&prepend, PREPEND)?;
    write_if_changed(&receiver, RECEIVER)?;
    write_if_changed(&base.join("tree.php"), TREE)?;
    write_if_changed(&base.join("inspector.php"), INSPECTOR)?;
    // Garis miring maju: PHP di Windows menerimanya, dan tidak ada escape di ini.
    let ini = format!(
        "; Kova Dumps (Experimental). Hanya untuk proses yang dijalankan Kova.\nauto_prepend_file=\"{}\"\n",
        prepend.to_string_lossy().replace('\\', "/")
    );
    write_if_changed(&ini_dir.join("kova-dumps.ini"), &ini)?;
    Ok((ini_dir, receiver))
}

fn update_registry(base: &Path, project_path: &str, target: Option<Value>) {
    let file = base.join("projects.json");
    let mut map: serde_json::Map<String, Value> = std::fs::read_to_string(&file)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default();
    let key = registry_key(project_path);
    match target {
        Some(t) => {
            map.insert(key, t);
        }
        None => {
            map.remove(&key);
        }
    }
    let _ = std::fs::write(&file, Value::Object(map).to_string());
}

/// `PHP_INI_SCAN_DIR` yang menambahkan folder Kova tanpa membuang folder
/// bawaan PHP (elemen kosong = folder bawaan saat PHP dikompilasi).
fn scan_dir_value(existing: Option<&str>, ours: &Path) -> String {
    let sep = if cfg!(windows) { ';' } else { ':' };
    format!("{}{}{}", existing.unwrap_or(""), sep, ours.to_string_lossy())
}

fn free_port() -> Option<u16> {
    std::net::TcpListener::bind("127.0.0.1:0").ok()?.local_addr().ok().map(|a| a.port())
}

fn emit_status<R: Runtime>(app: &AppHandle<R>, project_id: &str) {
    let _ = app.emit("dumps://status", serde_json::json!({ "projectId": project_id }));
}

/// Dipanggil sebelum dev server atau proses pendamping PHP dijalankan Kova
/// (bukan WSL, bukan container). Menyalakan penerima project bila perlu dan
/// mengembalikan env untuk proses itu. `None` = Dumps tidak dipakai.
pub async fn prepare<R: Runtime>(app: &AppHandle<R>, site: &crate::commands::config::Project) -> Option<Vec<(String, String)>> {
    let (project_id, project_name, project_path) = (site.id.as_str(), site.name.as_str(), site.path.as_str());
    if !enabled(app) || site.dumps == Some(false) || !supported(project_path) {
        return None;
    }
    let base = dir(app)?;
    let (ini_dir, receiver) = match install(&base) {
        Ok(x) => x,
        Err(e) => {
            emit_log(app, project_name, &format!("[dumps] could not write Kova's PHP files: {}", e), Some("warn"));
            return None;
        }
    };
    let state = app.state::<Dumps>();
    let running = lock(&state.map)
        .get(project_id)
        .filter(|r| r.state == "starting" || r.state == "listening")
        .map(|r| r.port);
    let port = match running {
        Some(p) => p,
        None => spawn(app, project_id, project_name, project_path, &receiver).await?,
    };
    let target = format!("tcp://127.0.0.1:{}", port);
    let inspector = inspector_paths(&base, project_path);
    if inspector.is_none() && is_laravel(project_path) {
        emit_log(app, project_name, "[dumps] Inspector is off: run composer install (package:discover) first, or keep the project on the same drive as Kova's data folder", None);
    }
    let mut entry = serde_json::json!({ "target": target, "base": project_path });
    if site.dumps_echo {
        entry["echo"] = Value::Bool(true);
    }
    if let Some((packages, services)) = &inspector {
        entry["packages"] = Value::String(packages.clone());
        entry["services"] = Value::String(services.clone());
        entry["editor"] = Value::Bool(true);
    }
    update_registry(&base, project_path, Some(entry));
    let existing = std::env::var("PHP_INI_SCAN_DIR").ok();
    let mut env = vec![
        ("PHP_INI_SCAN_DIR".into(), scan_dir_value(existing.as_deref(), &ini_dir)),
        ("KOVA_DUMPS".into(), target),
        ("KOVA_DUMPS_REGISTRY".into(), base.join("projects.json").to_string_lossy().into_owned()),
        ("KOVA_PROJECT".into(), project_path.to_string()),
    ];
    if site.dumps_echo {
        env.push(("KOVA_DUMPS_ECHO".into(), "1".into()));
    }
    if let Some((packages, services)) = inspector {
        env.push(("KOVA_INSPECTOR_PACKAGES".into(), packages));
        env.push(("KOVA_INSPECTOR_SERVICES".into(), services));
        // Halaman error Laravel: link file memakai kova:// (lihat deeplink.rs).
        env.push(("KOVA_EDITOR_LINKS".into(), "1".into()));
    }
    Some(env)
}

/// Project Laravel: ada `artisan` dan `bootstrap/app.php`.
pub fn is_laravel(project_path: &str) -> bool {
    let p = Path::new(project_path);
    p.join("artisan").is_file() && p.join("bootstrap/app.php").is_file()
}

/// Inspector (AS): salinan manifest paket Laravel milik Kova yang menambahkan
/// provider `kova/inspector`, dipakai lewat `APP_PACKAGES_CACHE` (dan
/// `APP_SERVICES_CACHE` supaya manifest provider project tidak ditulis ulang).
/// Mengembalikan nilai kedua env itu, atau `None` bila tidak bisa dipakai.
fn inspector_paths(base: &Path, project_path: &str) -> Option<(String, String)> {
    if !is_laravel(project_path) || !Path::new(project_path).join("bootstrap/cache/packages.php").is_file() {
        return None;
    }
    let dir = base.join("laravel").join(short_hash(&registry_key(project_path)));
    std::fs::create_dir_all(&dir).ok()?;
    let packages = dir.join("packages.php");
    let real = Path::new(project_path).join("bootstrap").join("cache").join("packages.php");
    write_if_changed(&packages, &packages_wrapper(&real.to_string_lossy())).ok()?;
    let services = dir.join("services.php");
    Some((laravel_cache_env(Path::new(project_path), &packages)?, laravel_cache_env(Path::new(project_path), &services)?))
}

fn short_hash(s: &str) -> String {
    use sha2::{Digest, Sha256};
    let h = Sha256::digest(s.as_bytes());
    h.iter().take(8).map(|b| format!("{:02x}", b)).collect()
}

/// Isi manifest paket milik Kova: manifest asli project ditambah provider
/// Inspector. Dibaca ulang tiap request, jadi `composer update` di project
/// tetap terlihat.
pub fn packages_wrapper(real: &str) -> String {
    let quoted = real.replace('\\', "\\\\").replace('\'', "\\'");
    format!(
        "<?php\n// Kova Inspector: manifest paket project ditambah provider Kova.\n$m = is_file('{q}') ? (include '{q}') : [];\nif (!is_array($m)) {{\n    $m = [];\n}}\n$m['kova/inspector'] = ['providers' => ['Kova\\\\Inspector\\\\InspectorServiceProvider']];\nreturn $m;\n",
        q = quoted
    )
}

/// Nilai `APP_*_CACHE` untuk Laravel. Laravel hanya menganggap absolut path
/// yang diawali `/` atau `\`; path lain digabung ke folder project. Di
/// Windows (`C:\…`) dipakai path relatif dari folder project, jadi harus satu drive.
pub fn laravel_cache_env(project: &Path, file: &Path) -> Option<String> {
    let shown = file.to_string_lossy().into_owned();
    if shown.starts_with('/') || shown.starts_with('\\') {
        return Some(shown);
    }
    relative(project, file).map(|r| r.replace('\\', "/"))
}

/// Path relatif `to` dari folder `from` (keduanya absolut). `None` bila beda drive.
fn relative(from: &Path, to: &Path) -> Option<String> {
    use std::path::Component;
    let a: Vec<Component> = from.components().collect();
    let b: Vec<Component> = to.components().collect();
    let same = |x: &Component, y: &Component| x.as_os_str().to_string_lossy().eq_ignore_ascii_case(&y.as_os_str().to_string_lossy());
    if a.is_empty() || b.is_empty() || !same(&a[0], &b[0]) {
        return None;
    }
    let common = a.iter().zip(b.iter()).take_while(|(x, y)| same(x, y)).count();
    let mut parts: Vec<String> = std::iter::repeat_n("..".to_string(), a.len() - common).collect();
    parts.extend(b[common..].iter().map(|c| c.as_os_str().to_string_lossy().into_owned()));
    Some(parts.join("/"))
}

async fn spawn<R: Runtime>(
    app: &AppHandle<R>,
    project_id: &str,
    project_name: &str,
    project_path: &str,
    receiver: &Path,
) -> Option<u16> {
    let port = free_port()?;
    let state = app.state::<Dumps>();
    let generation = {
        let mut c = lock(&state.counter);
        *c += 1;
        *c
    };
    let line = format!(
        "php \"{}\" \"{}\" 127.0.0.1:{}",
        receiver.to_string_lossy(),
        Path::new("vendor").join("autoload.php").to_string_lossy(),
        port
    );
    let mut cmd = crate::sites::process::shell_command(&line);
    cmd.current_dir(project_path)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    // PHP yang sama dengan dev server: versi dari mise.toml project.
    if crate::mise::version().await.is_some() {
        if let Ok(env) = crate::mise::env_for(Path::new(project_path)).await {
            cmd.envs(env);
        }
    }
    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            set_failed(app, project_id, generation, port, format!("could not run php: {}", e));
            return None;
        }
    };
    let pid = child.id();
    #[cfg(target_os = "windows")]
    if let Some(pid) = pid {
        let _ = crate::sites::process::job::assign(pid);
    }
    lock(&state.map).insert(
        project_id.to_string(),
        Receiver { generation, port, pid, state: "starting", ..Default::default() },
    );
    emit_status(app, project_id);
    emit_log(app, project_name, &format!("[dumps] receiver on 127.0.0.1:{}", port), None);

    if let Some(out) = child.stdout.take() {
        let app = app.clone();
        let id = project_id.to_string();
        tauri::async_runtime::spawn(async move {
            let mut lines = BufReader::new(out).lines();
            while let Ok(Some(l)) = lines.next_line().await {
                on_line(&app, &id, generation, &l);
            }
        });
    }
    if let Some(err) = child.stderr.take() {
        let app = app.clone();
        let name = project_name.to_string();
        tauri::async_runtime::spawn(async move {
            let mut lines = BufReader::new(err).lines();
            while let Ok(Some(l)) = lines.next_line().await {
                if !l.trim().is_empty() {
                    emit_log(&app, &name, &format!("[dumps] {}", l), Some("warn"));
                }
            }
        });
    }
    {
        let app = app.clone();
        let id = project_id.to_string();
        tauri::async_runtime::spawn(async move {
            let code = child.wait().await.ok().and_then(|s| s.code());
            let state = app.state::<Dumps>();
            let mut map = lock(&state.map);
            if let Some(r) = map.get_mut(&id).filter(|r| r.generation == generation) {
                if r.state != "off" {
                    r.state = "failed";
                    if r.error.is_none() {
                        r.error = Some(format!(
                            "the receiver stopped (exit {})",
                            code.map(|c| c.to_string()).unwrap_or_else(|| "?".into())
                        ));
                    }
                }
                r.pid = None;
            }
            drop(map);
            emit_status(&app, &id);
        });
    }
    Some(port)
}

fn set_failed<R: Runtime>(app: &AppHandle<R>, project_id: &str, generation: u64, port: u16, error: String) {
    let state = app.state::<Dumps>();
    lock(&state.map).insert(
        project_id.to_string(),
        Receiver { generation, port, state: "failed", error: Some(error), ..Default::default() },
    );
    emit_status(app, project_id);
}

fn on_line<R: Runtime>(app: &AppHandle<R>, project_id: &str, generation: u64, line: &str) {
    let Ok(msg) = serde_json::from_str::<Value>(line) else { return };
    let state = app.state::<Dumps>();
    let mut map = lock(&state.map);
    let Some(r) = map.get_mut(project_id).filter(|r| r.generation == generation) else { return };
    match msg.get("type").and_then(Value::as_str) {
        Some("ready") => {
            r.state = "listening";
            r.php = msg.get("php").and_then(Value::as_str).map(str::to_string);
            r.var_dumper = msg.get("varDumper").and_then(Value::as_str).map(str::to_string);
            drop(map);
            emit_status(app, project_id);
        }
        Some("error") => {
            r.state = "failed";
            r.error = msg.get("message").and_then(Value::as_str).map(str::to_string);
            drop(map);
            emit_status(app, project_id);
        }
        Some("inspect") => {
            if r.batches.len() >= KEEP_BATCHES {
                r.batches.pop_front();
            }
            r.batches.push_back(msg.clone());
            drop(map);
            let _ = app.emit("dumps://inspect", serde_json::json!({ "projectId": project_id, "batch": msg }));
        }
        Some("dump") => {
            r.push(msg.clone(), line.len());
            drop(map);
            let _ = app.emit("dumps://new", serde_json::json!({ "projectId": project_id, "dump": msg }));
        }
        _ => {}
    }
}

/// Matikan semua penerima (Dumps dimatikan, atau Kova keluar).
pub async fn stop_all<R: Runtime>(app: &AppHandle<R>) {
    let pids: Vec<(String, u32)> = {
        let state = app.state::<Dumps>();
        let mut map = lock(&state.map);
        map.iter_mut()
            .filter_map(|(id, r)| {
                r.state = "off";
                r.pid.take().map(|p| (id.clone(), p))
            })
            .collect()
    };
    if let Some(base) = dir(app) {
        let _ = std::fs::remove_file(base.join("projects.json"));
    }
    for (id, pid) in pids {
        crate::sites::process::kill_tree(pid).await;
        emit_status(app, &id);
    }
}

#[tauri::command]
pub fn dumps_enabled(app: AppHandle) -> bool {
    enabled(&app)
}

#[tauri::command]
pub async fn dumps_set_enabled(app: AppHandle, on: bool) -> Result<(), String> {
    let base = dir(&app).ok_or("no data folder")?;
    std::fs::create_dir_all(&base).map_err(|e| e.to_string())?;
    let off = base.join("disabled");
    let _ = std::fs::remove_file(base.join("enabled"));
    if on {
        let _ = std::fs::remove_file(&off);
    } else {
        std::fs::write(&off, "1").map_err(|e| e.to_string())?;
        stop_all(&app).await;
    }
    Ok(())
}

#[tauri::command]
pub fn dumps_status(app: AppHandle, project_id: String, project_path: String) -> Status {
    let state = app.state::<Dumps>();
    let map = lock(&state.map);
    let r = map.get(&project_id);
    Status {
        enabled: enabled(&app),
        supported: supported(&project_path),
        state: r.map(|r| r.state).unwrap_or("off"),
        port: r.map(|r| r.port),
        error: r.and_then(|r| r.error.clone()),
        php: r.and_then(|r| r.php.clone()),
        var_dumper: r.and_then(|r| r.var_dumper.clone()),
        count: r.map(|r| r.items.len()).unwrap_or(0),
        laravel: is_laravel(&project_path),
    }
}

#[tauri::command]
pub fn dumps_list(app: AppHandle, project_id: String) -> Vec<Value> {
    let state = app.state::<Dumps>();
    let map = lock(&state.map);
    map.get(&project_id).map(|r| r.items.iter().map(|(v, _)| v.clone()).collect()).unwrap_or_default()
}

/// Batch Inspector project ini (request/job), terlama di depan.
#[tauri::command]
pub fn dumps_inspect_list(app: AppHandle, project_id: String) -> Vec<Value> {
    let state = app.state::<Dumps>();
    let map = lock(&state.map);
    map.get(&project_id).map(|r| r.batches.iter().cloned().collect()).unwrap_or_default()
}

#[tauri::command]
pub fn dumps_clear(app: AppHandle, project_id: String) {
    let state = app.state::<Dumps>();
    if let Some(r) = lock(&state.map).get_mut(&project_id) {
        r.items.clear();
        r.bytes = 0;
        r.batches.clear();
    }
    emit_status(&app, &project_id);
}

/// Buka file sumber dump di VS Code pada barisnya (`code --goto`). File harus
/// berada di dalam folder project: path datang dari proses PHP, bukan dari Kova.
#[tauri::command]
pub async fn dumps_open_source(project_path: String, file: String, line: Option<u32>) -> Result<(), String> {
    let root = std::fs::canonicalize(&project_path).map_err(|_| format!("Folder not found: {}", project_path))?;
    let path = std::fs::canonicalize(&file).map_err(|_| format!("File not found: {}", file))?;
    if !path.starts_with(&root) || !path.is_file() {
        return Err("This file is outside the project folder.".into());
    }
    let shown = crate::editor::fs::display_path(&path);
    if shown.contains('%') || shown.contains('"') {
        return Err("This file name cannot be passed to VS Code safely.".into());
    }
    let goto = format!("{}:{}", shown, line.unwrap_or(1).max(1));
    let mut cmd = if cfg!(windows) {
        let mut c = crate::commands::util::silent_command("cmd");
        c.args(["/C", "code", "--goto", &goto]);
        c
    } else {
        let mut c = crate::commands::util::silent_command("code");
        c.args(["--goto", &goto]);
        c
    };
    cmd.current_dir(&root).stdin(Stdio::null());
    cmd.spawn().map(|_| ()).map_err(|_| {
        "VS Code was not found. Install it and turn on the `code` command (Shell Command: Install 'code' command in PATH)."
            .to_string()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registry_key_matches_prepend() {
        assert_eq!(registry_key("C:\\dev\\Acme-Api\\"), "c:/dev/acme-api");
        assert_eq!(registry_key("/home/dev/shop/"), "/home/dev/shop");
    }

    #[test]
    fn scan_dir_keeps_the_default() {
        let ours = Path::new("/data/dumps/ini");
        let sep = if cfg!(windows) { ';' } else { ':' };
        assert_eq!(scan_dir_value(None, ours), format!("{}/data/dumps/ini", sep));
        assert_eq!(scan_dir_value(Some("/etc/php"), ours), format!("/etc/php{}/data/dumps/ini", sep));
    }

    #[test]
    fn receiver_keeps_count_and_size_limits() {
        let mut r = Receiver::default();
        for i in 0..(KEEP + 5) {
            r.push(serde_json::json!({ "i": i }), 10);
        }
        assert_eq!(r.items.len(), KEEP);
        assert_eq!(r.bytes, KEEP * 10);
        assert_eq!(r.items.front().unwrap().0["i"], 5);
        // Satu dump besar menggusur yang lama, tetapi dump terbaru selalu ada.
        r.push(serde_json::json!({ "big": true }), KEEP_BYTES + 1);
        assert_eq!(r.items.len(), 1);
        assert_eq!(r.bytes, KEEP_BYTES + 1);
    }

    /// `tree.php` dengan stub kelas VarDumper 7. Dilewati bila `php` tidak ada.
    #[test]
    fn tree_php_builds_nested_json() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/dumps");
        let run = |mode: &str| -> Option<Value> {
            let out = std::process::Command::new("php")
                .arg(dir.join("testdata/tree_stub.php"))
                .arg(dir.join("tree.php"))
                .arg(mode)
                .output()
                .ok()?;
            assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
            Some(serde_json::from_slice(&out.stdout).unwrap())
        };
        let Some(full) = run("full") else { return };
        assert_eq!(full["t"], "array");
        let user = &full["ch"][1];
        assert_eq!((user["k"].as_str(), user["t"].as_str(), user["c"].as_str()), (Some("user"), Some("object"), Some("App\\User")));
        assert_eq!(user["id"], 12);
        let kinds: Vec<&str> = user["ch"].as_array().unwrap().iter().map(|n| n["kt"].as_str().unwrap()).collect();
        assert_eq!(kinds, ["public", "protected", "private"]);
        assert_eq!(full["ch"][2]["cut"], 3);
        assert_eq!(full["ch"][2]["ch"][1]["cut"], 40);
        assert_eq!(full["ch"][3]["v"], "1.0");
        let small = run("small").unwrap();
        assert_eq!(small["more"], 2);
        let deep = run("deep").unwrap();
        assert_eq!(deep["ch"][1]["deep"], true);
        assert!(deep["ch"][1].get("ch").is_none());
    }

    /// Semua file PHP milik Kova lolos `php -l`. Dilewati bila `php` tidak ada.
    #[test]
    fn php_files_have_valid_syntax() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/dumps");
        for f in ["prepend.php", "receiver.php", "tree.php", "inspector.php"] {
            let Ok(out) = std::process::Command::new("php").arg("-l").arg(dir.join(f)).output() else { return };
            assert!(out.status.success(), "{}: {}", f, String::from_utf8_lossy(&out.stdout));
        }
    }

    /// prepend.php: env Kova mengisi VAR_DUMPER_FORMAT, dan Inspector hanya
    /// menyala bila manifest paket project ada.
    #[test]
    fn prepend_sets_inspector_env_only_with_a_package_manifest() {
        let base = std::env::temp_dir().join(format!("kova-prepend-{}", std::process::id()));
        let project = base.join("shop");
        std::fs::create_dir_all(project.join("bootstrap/cache")).unwrap();
        let prepend = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/dumps/prepend.php");
        let script = base.join("show.php");
        std::fs::write(
            &script,
            "<?php echo json_encode([$_SERVER['VAR_DUMPER_FORMAT'] ?? null, $_SERVER['APP_PACKAGES_CACHE'] ?? null, $_SERVER['KOVA_INSPECTOR'] ?? null]);",
        )
        .unwrap();
        let run = || -> Option<Value> {
            let out = std::process::Command::new("php")
                .arg("-d")
                .arg(format!("auto_prepend_file={}", prepend.display()))
                .arg(&script)
                .env("KOVA_DUMPS", "tcp://127.0.0.1:9912")
                .env("KOVA_PROJECT", &project)
                .env("KOVA_INSPECTOR_PACKAGES", "/data/p.php")
                .env("KOVA_INSPECTOR_SERVICES", "/data/s.php")
                .env_remove("APP_PACKAGES_CACHE")
                .output()
                .ok()?;
            Some(serde_json::from_slice(&out.stdout).unwrap())
        };
        let Some(without) = run() else {
            let _ = std::fs::remove_dir_all(&base);
            return;
        };
        assert_eq!(without, serde_json::json!(["tcp://127.0.0.1:9912", null, null]));
        std::fs::write(project.join("bootstrap/cache/packages.php"), "<?php return [];").unwrap();
        assert_eq!(run().unwrap(), serde_json::json!(["tcp://127.0.0.1:9912", "/data/p.php", "1"]));
        let _ = std::fs::remove_dir_all(&base);
    }

    /// "Also show dumps in the page": dump dikirim ke Kova dan tetap ditulis lokal.
    #[test]
    fn echo_handler_sends_and_prints() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/dumps");
        let Ok(out) = std::process::Command::new("php")
            .arg(dir.join("testdata/echo_stub.php"))
            .arg(dir.join("inspector.php"))
            .output()
        else {
            return;
        };
        assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
        let text = String::from_utf8_lossy(&out.stdout);
        assert!(text.contains("CLI:{\"a\":1}"), "{}", text);
        assert!(text.contains("server:{\"a\":1}:tcp://127.0.0.1:9"), "{}", text);
        assert!(text.contains("providers:cli,source"), "{}", text);
    }

    /// inspector.php dengan stub Laravel: satu batch per request, terkirim sekali.
    #[test]
    fn inspector_php_records_a_request() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/dumps");
        let Ok(out) = std::process::Command::new("php")
            .arg(dir.join("testdata/inspector_stub.php"))
            .arg(dir.join("inspector.php"))
            .output()
        else {
            return;
        };
        assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
        let sent: Value = serde_json::from_slice(&out.stdout).unwrap();
        assert_eq!(sent.as_array().unwrap().len(), 1, "terkirim sekali walau shutdown juga flush");
        assert_eq!(sent[0]["context"]["kova"]["inspector"], 1);
        let b = &sent[0]["batch"];
        assert_eq!(b["request"]["uri"], "/users?page=2");
        assert_eq!(b["status"], 500);
        let types: Vec<&str> = b["events"].as_array().unwrap().iter().map(|e| e["type"].as_str().unwrap()).collect();
        assert_eq!(types, ["route", "view", "query", "query", "query", "log", "exception"]);
        assert_eq!(b["events"][4]["bindings"][0], 3);
        // NB1-NB3: controller, view dengan datanya, dan baris app yang menjalankan query.
        assert_eq!(b["events"][0]["action"], "UserController@index");
        assert_eq!(b["request"]["action"], "UserController@index");
        assert_eq!(b["events"][1]["name"], "users.index");
        assert_eq!(b["events"][1]["file"], "resources/views/users/index.blade.php");
        assert_eq!(b["events"][1]["data"]["users"], "ArrayObject(2)");
        assert_eq!(b["events"][1]["data"]["title"], "'Users'");
        assert!(b["events"][1]["data"].get("__env").is_none());
        assert_eq!(b["events"][2]["file"], "inspector_stub.php");
        assert!(b["events"][2]["line"].as_u64().unwrap() > 0);
    }

    #[test]
    fn laravel_cache_paths() {
        assert_eq!(
            laravel_cache_env(Path::new("/home/dev/shop"), Path::new("/data/kova/dumps/laravel/ab/packages.php")).as_deref(),
            Some("/data/kova/dumps/laravel/ab/packages.php")
        );
        assert_eq!(
            relative(Path::new("/home/dev/shop"), Path::new("/home/dev/.local/kova/p.php")).as_deref(),
            Some("../.local/kova/p.php")
        );
        assert_eq!(relative(Path::new("/a/b/c"), Path::new("/a/x.php")).as_deref(), Some("../../x.php"));
    }

    /// Wrapper manifest dijalankan PHP sungguhan: paket project tetap ada,
    /// provider Inspector ditambahkan. Dilewati bila `php` tidak ada.
    #[test]
    fn packages_wrapper_keeps_project_packages() {
        let dir = std::env::temp_dir().join(format!("kova-wrapper-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let real = dir.join("it's packages.php");
        std::fs::write(&real, "<?php return ['laravel/sanctum' => ['providers' => ['Laravel\\\\Sanctum\\\\SanctumServiceProvider']]];").unwrap();
        let wrapper = dir.join("wrapper.php");
        std::fs::write(&wrapper, packages_wrapper(&real.to_string_lossy())).unwrap();
        let out = std::process::Command::new("php")
            .args(["-r", &format!("echo json_encode(include {:?});", wrapper.to_string_lossy())])
            .output();
        let _ = std::fs::remove_dir_all(&dir);
        let Ok(out) = out else { return };
        let v: Value = serde_json::from_slice(&out.stdout).unwrap_or_else(|_| panic!("{}", String::from_utf8_lossy(&out.stderr)));
        assert_eq!(v["laravel/sanctum"]["providers"][0], "Laravel\\Sanctum\\SanctumServiceProvider");
        assert_eq!(v["kova/inspector"]["providers"][0], "Kova\\Inspector\\InspectorServiceProvider");
    }

    #[test]
    fn install_writes_an_ini_that_points_at_prepend() {
        let base = std::env::temp_dir().join(format!("kova-dumps-test-{}", std::process::id()));
        let (ini_dir, receiver) = install(&base).unwrap();
        let ini = std::fs::read_to_string(ini_dir.join("kova-dumps.ini")).unwrap();
        assert!(ini.contains("auto_prepend_file=\""));
        assert!(ini.contains("prepend.php\""));
        assert!(!ini.contains('\\'));
        assert!(receiver.is_file());
        update_registry(&base, "/home/dev/Shop", Some(serde_json::json!({ "target": "tcp://127.0.0.1:9" })));
        let reg = std::fs::read_to_string(base.join("projects.json")).unwrap();
        assert!(reg.contains("\"/home/dev/shop\":{\"target\":\"tcp://127.0.0.1:9\"}"));
        update_registry(&base, "/home/dev/Shop", None);
        assert_eq!(std::fs::read_to_string(base.join("projects.json")).unwrap(), "{}");
        let _ = std::fs::remove_dir_all(&base);
    }
}
