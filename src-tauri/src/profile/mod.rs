//! Profile request (N-E, v3.34). Lihat docs/testing/profile-spike.md.
//!
//! - Ekstensi: xhprof. Di Windows Kova mengunduh `php_xhprof.dll` dari sumber
//!   PECL yang sama dengan extension lain (`pecl.rs`) ke folder extension PHP
//!   project; `php.ini` tidak diubah. macOS/Linux: dipasang pengguna lewat
//!   `pecl install xhprof`.
//! - Memuat: saklar `profiler` per project. Saat dev server dijalankan Kova,
//!   ini milik Kova di `PHP_INI_SCAN_DIR` memuat xhprof (bila php.ini belum)
//!   dan `auto_prepend_file` ke stub Kova. Stub meneruskan ke prepend Dumps
//!   atau `auto_prepend_file` php.ini, supaya keduanya tetap jalan.
//! - Merekam: `armed.json` (filter path, lewati aset, kedaluwarsa). Request
//!   pertama yang cocok mengklaimnya dan menulis `runs/<id>.json` berisi hasil
//!   `xhprof_disable()`. Rust membaca file itu menjadi tabel fungsi dan
//!   flame graph.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::{Mutex, OnceLock};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use tauri::{AppHandle, Manager, Runtime};

use crate::commands::config::Project;
use crate::commands::util::{silent_command, LockExt};
use crate::sites::process::emit_log;

const PROFILE_PHP: &str = include_str!("profile.php");
/// Penanda armed berlaku selama ini (detik).
pub const ARM_SECS: u64 = 300;
/// Rekaman yang disimpan per project.
const KEEP_RUNS: usize = 10;
/// Batas ukuran file rekaman yang dibaca.
const MAX_RUN_BYTES: u64 = 64 * 1024 * 1024;
/// Batas flame graph: kedalaman, jumlah kotak, dan lebar minimum (bagian dari total).
const FLAME_DEPTH: usize = 64;
const FLAME_RECTS: usize = 3000;
const FLAME_MIN_SHARE: f64 = 0.002;
/// Batas baris tabel fungsi yang dikirim ke UI.
const MAX_FUNCS: usize = 500;

/// Project yang dev server-nya dijalankan dengan xhprof dan prepend Kova.
fn loaded_set() -> &'static Mutex<HashSet<String>> {
    static S: OnceLock<Mutex<HashSet<String>>> = OnceLock::new();
    S.get_or_init(|| Mutex::new(HashSet::new()))
}

// ---------------------------------------------------------------------------
// Probe PHP project

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Probe {
    pub version: String,
    pub binary: PathBuf,
    /// Folder extension (absolut, sudah dihitung dari folder php bila relatif).
    pub ext_dir: PathBuf,
    /// Versi xhprof yang sudah dimuat php.ini, bila ada.
    pub loaded: Option<String>,
    /// File extension xhprof di folder extension, bila ada.
    pub file: Option<PathBuf>,
    pub build: Option<crate::pecl::PhpBuild>,
    /// `auto_prepend_file` milik php.ini project (bukan milik Kova).
    pub prepend: Option<String>,
}

const PROBE: &str = r#"echo PHP_VERSION, "\n", PHP_BINARY, "\n", ini_get('extension_dir'), "\n", (phpversion('xhprof') ?: ''), "\n", PHP_MAJOR_VERSION, '.', PHP_MINOR_VERSION, "\n", PHP_ZTS, "\n", PHP_INT_SIZE, "\n", (string) ini_get('auto_prepend_file'), "\n";"#;

pub fn parse_probe(out: &str, exists: impl Fn(&Path) -> bool) -> Option<Probe> {
    let lines: Vec<&str> = out.lines().map(str::trim).collect();
    let get = |i: usize| lines.get(i).copied().unwrap_or("");
    let version = get(0);
    if version.is_empty() || !version.chars().next().is_some_and(|c| c.is_ascii_digit()) {
        return None;
    }
    let binary = PathBuf::from(get(1));
    let raw_ext = PathBuf::from(get(2));
    let loaded = Some(get(3)).filter(|v| !v.is_empty()).map(str::to_string);
    let build = crate::pecl::parse_build(&format!("{}\n{}\n{}\n", get(4), get(5), get(6)));
    let prepend = Some(get(7)).filter(|v| !v.is_empty()).map(str::to_string);
    let ext_dir = if raw_ext.is_absolute() {
        raw_ext
    } else {
        let rel = if raw_ext.as_os_str().is_empty() { PathBuf::from("ext") } else { raw_ext };
        binary.parent().map(|p| p.join(&rel)).unwrap_or(rel)
    };
    let file = ["php_xhprof.dll", "xhprof.so"].iter().map(|n| ext_dir.join(n)).find(|p| exists(p));
    Some(Probe { version: version.to_string(), binary, ext_dir, loaded, file, build, prepend })
}

async fn probe(path: &str) -> Result<Probe, String> {
    let env: HashMap<String, String> = if crate::mise::version().await.is_some() {
        crate::mise::env_for(Path::new(path)).await.unwrap_or_default()
    } else {
        HashMap::new()
    };
    let exe = crate::scaffold::resolve("php", env.get("PATH").map(String::as_str))
        .ok_or_else(|| "PHP was not found for this project. Install it in Runtimes › PHP.".to_string())?;
    let mut cmd = silent_command(&exe.to_string_lossy());
    cmd.args(["-r", PROBE]).current_dir(path).envs(&env).stdin(Stdio::null()).stdout(Stdio::piped());
    let out = tokio::time::timeout(std::time::Duration::from_secs(15), cmd.output())
        .await
        .map_err(|_| "php did not answer in time.".to_string())?
        .map_err(|e| format!("could not run php: {}", e))?;
    parse_probe(&String::from_utf8_lossy(&out.stdout), |p| p.is_file()).ok_or_else(|| "Could not read the PHP version.".to_string())
}

// ---------------------------------------------------------------------------
// File milik Kova

/// String PHP berkutip tunggal yang aman untuk path apa pun.
pub fn php_str(s: &str) -> String {
    format!("'{}'", s.replace('\\', "\\\\").replace('\'', "\\'"))
}

/// Stub `auto_prepend_file` per project: jalankan profiler Kova, lalu
/// prepend lain (Dumps atau milik php.ini) di lingkup global.
pub fn stub_text(profile_php: &Path, dir: &Path, chain: Option<&str>) -> String {
    let mut s = String::from("<?php\n// Kova Profile request. Dibuat Kova; jangan diubah.\n");
    s.push_str(&format!(
        "(require {})({});\n",
        php_str(&profile_php.to_string_lossy()),
        php_str(&dir.to_string_lossy())
    ));
    if let Some(c) = chain.filter(|c| !c.is_empty()) {
        let c = php_str(c);
        s.push_str(&format!("if (is_file({c})) {{\n    require_once {c};\n}}\n"));
    }
    s
}

/// Isi ini milik Kova. `extension` hanya bila xhprof belum dimuat php.ini.
pub fn ini_text(file: Option<&Path>, stub: &Path) -> String {
    let mut s = String::from("; Kova Profile request. Hanya untuk dev server project ini yang dijalankan Kova.\n");
    if let Some(f) = file {
        s.push_str(&format!("extension=\"{}\"\n", f.to_string_lossy().replace('\\', "/")));
    }
    s.push_str(&format!("auto_prepend_file=\"{}\"\n", stub.to_string_lossy().replace('\\', "/")));
    s
}

fn base_dir<R: Runtime>(app: &AppHandle<R>) -> Option<PathBuf> {
    app.path().app_data_dir().ok().map(|d| d.join("profile"))
}

fn short_id(id: &str) -> String {
    let short: String = id.chars().filter(|c| c.is_ascii_alphanumeric()).take(16).collect();
    if short.is_empty() { "project".into() } else { short }
}

fn project_dir<R: Runtime>(app: &AppHandle<R>, site: &Project) -> Option<PathBuf> {
    base_dir(app).map(|d| d.join(short_id(&site.id)))
}

fn write_if_changed(path: &Path, text: &str) -> std::io::Result<()> {
    if std::fs::read_to_string(path).ok().as_deref() == Some(text) {
        return Ok(());
    }
    std::fs::write(path, text)
}

/// Dipanggil saat dev server start (bukan WSL, bukan container), setelah
/// Dumps dan sebelum Debug. Menambah folder ini Kova ke `PHP_INI_SCAN_DIR`.
pub async fn prepare<R: Runtime>(app: &AppHandle<R>, site: &Project, env: &mut Vec<(String, String)>) {
    loaded_set().lock_or_recover().remove(&site.id);
    if !site.profiler || !crate::debug::is_php(&site.path) {
        return;
    }
    let p = match probe(&site.path).await {
        Ok(p) => p,
        Err(e) => {
            emit_log(app, &site.name, &format!("[profile] {}", e), Some("warn"));
            return;
        }
    };
    if p.loaded.is_none() && p.file.is_none() {
        emit_log(
            app,
            &site.name,
            &format!("[profile] xhprof is not installed for PHP {}. Install it in the Profile tab, then restart.", p.version),
            Some("warn"),
        );
        return;
    }
    let (Some(base), Some(dir)) = (base_dir(app), project_dir(app, site)) else { return };
    // Prepend Dumps sudah dipasang di env ini? Teruskan ke sana; kalau tidak,
    // ke auto_prepend_file milik php.ini project.
    let dumps_on = env.iter().any(|(k, _)| k == "KOVA_DUMPS");
    let dumps_prepend = app.path().app_data_dir().ok().map(|d| d.join("dumps").join("prepend.php"));
    let chain = if dumps_on {
        dumps_prepend.map(|p| p.to_string_lossy().into_owned())
    } else {
        p.prepend.clone()
    };
    let ini_dir = dir.join("ini");
    let profile_php = base.join("profile.php");
    let stub = dir.join("prepend.php");
    let written = std::fs::create_dir_all(&ini_dir)
        .and_then(|_| write_if_changed(&profile_php, PROFILE_PHP))
        .and_then(|_| write_if_changed(&stub, &stub_text(&profile_php, &dir, chain.as_deref())))
        .and_then(|_| write_if_changed(&ini_dir.join("kova-profile.ini"), &ini_text(if p.loaded.is_some() { None } else { p.file.as_deref() }, &stub)));
    if let Err(e) = written {
        emit_log(app, &site.name, &format!("[profile] could not write Kova's profiler settings: {}", e), Some("warn"));
        return;
    }
    // Penanda lama dari sesi sebelumnya tidak boleh merekam diam-diam.
    let _ = std::fs::remove_file(dir.join("armed.json"));
    crate::debug::add_scan_dir(env, &ini_dir);
    loaded_set().lock_or_recover().insert(site.id.clone());
    emit_log(app, &site.name, "[profile] xhprof loaded for this project; it records only when you press Record next request", None);
}

// ---------------------------------------------------------------------------
// Parser rekaman xhprof

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Edge {
    pub ct: u64,
    pub wt: u64,
}

/// `"parent==>child"` → (parent, child). `main()` tidak punya parent.
pub fn split_edge(key: &str) -> (Option<&str>, &str) {
    match key.split_once("==>") {
        Some((p, c)) => (Some(p), c),
        None => (None, key),
    }
}

/// Nama tanpa penanda rekursi xhprof (`foo@2` → `foo`).
pub fn base_name(sym: &str) -> &str {
    match sym.rsplit_once('@') {
        Some((b, n)) if !b.is_empty() && !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()) => b,
        _ => sym,
    }
}

pub fn parse_edges(data: &serde_json::Map<String, Value>) -> Vec<(Option<String>, String, Edge)> {
    data.iter()
        .map(|(k, v)| {
            let (p, c) = split_edge(k);
            let num = |f: &str| v.get(f).and_then(|x| x.as_f64().or_else(|| x.as_str().and_then(|s| s.parse().ok()))).unwrap_or(0.0).max(0.0) as u64;
            (p.map(str::to_string), c.to_string(), Edge { ct: num("ct"), wt: num("wt") })
        })
        .collect()
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Func {
    pub name: String,
    pub calls: u64,
    /// Mikrodetik.
    pub incl: u64,
    pub excl: u64,
    pub file: Option<String>,
    pub line: Option<u32>,
    /// File di folder project, bukan `vendor/`.
    pub own: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Rect {
    /// Indeks ke `names`.
    pub n: usize,
    pub d: usize,
    /// Awal dan lebar dalam mikrodetik.
    pub x: f64,
    pub w: f64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Profile {
    pub id: String,
    pub method: String,
    pub uri: String,
    pub status: u16,
    pub time: u64,
    /// Lama request saat merekam (ms), dari prepend.
    pub ms: f64,
    /// Waktu `main()` (mikrodetik).
    pub total: u64,
    pub calls: u64,
    pub functions: Vec<Func>,
    /// Jumlah fungsi sebelum dipotong `MAX_FUNCS`.
    pub function_count: usize,
    pub names: Vec<String>,
    pub flame: Vec<Rect>,
    pub php: Option<String>,
    pub xhprof: Option<String>,
}

#[derive(Deserialize)]
struct RawRun {
    #[serde(default)]
    id: Value,
    #[serde(default)]
    method: Option<String>,
    #[serde(default)]
    uri: Option<String>,
    #[serde(default)]
    status: Option<u16>,
    #[serde(default)]
    time: Option<u64>,
    #[serde(default)]
    ms: Option<f64>,
    #[serde(default)]
    php: Option<String>,
    #[serde(default)]
    xhprof: Option<String>,
    #[serde(default)]
    data: Value,
    #[serde(default)]
    files: Value,
}

fn under(file: &str, root: &str) -> bool {
    let norm = |s: &str| s.replace('\\', "/").trim_end_matches('/').to_lowercase();
    let (f, r) = (norm(file), norm(root));
    !r.is_empty() && f.starts_with(&format!("{}/", r)) && !f[r.len()..].starts_with("/vendor/")
}

/// Tabel fungsi: calls dan exclusive dijumlah dari semua level rekursi;
/// inclusive diambil dari level terluar (tanpa `@N`) supaya tidak dihitung dua kali.
pub fn functions(edges: &[(Option<String>, String, Edge)]) -> Vec<(String, u64, u64, u64)> {
    let mut incl_raw: HashMap<&str, u64> = HashMap::new();
    let mut out_raw: HashMap<&str, u64> = HashMap::new();
    let mut calls: HashMap<&str, u64> = HashMap::new();
    for (p, c, e) in edges {
        *incl_raw.entry(c.as_str()).or_default() += e.wt;
        *calls.entry(base_name(c)).or_default() += e.ct;
        if let Some(p) = p {
            *out_raw.entry(p.as_str()).or_default() += e.wt;
        }
    }
    let mut merged: BTreeMap<&str, (u64, u64, u64)> = BTreeMap::new();
    for (sym, incl) in &incl_raw {
        let excl = incl.saturating_sub(out_raw.get(sym).copied().unwrap_or(0));
        let b = base_name(sym);
        let m = merged.entry(b).or_default();
        if b == *sym {
            m.1 += incl;
        }
        m.2 += excl;
    }
    let mut v: Vec<(String, u64, u64, u64)> = merged
        .into_iter()
        .map(|(name, (_, incl, excl))| (name.to_string(), calls.get(name).copied().unwrap_or(0), incl, excl))
        .collect();
    v.sort_by(|a, b| b.2.cmp(&a.2).then(b.3.cmp(&a.3)).then(a.0.cmp(&b.0)));
    v
}

/// Flame graph dari graf panggilan xhprof. xhprof hanya menyimpan pasangan
/// pemanggil-dipanggil, jadi anak sebuah fungsi dibagi menurut porsi waktu
/// panggilan ini terhadap seluruh waktu fungsi itu (pendekatan biasa).
pub fn flame(edges: &[(Option<String>, String, Edge)]) -> (Vec<String>, Vec<Rect>) {
    let mut children: HashMap<&str, Vec<(&str, u64)>> = HashMap::new();
    let mut incl: HashMap<&str, u64> = HashMap::new();
    let mut root: Option<(&str, u64)> = None;
    for (p, c, e) in edges {
        *incl.entry(c.as_str()).or_default() += e.wt;
        match p {
            Some(p) => children.entry(p.as_str()).or_default().push((c.as_str(), e.wt)),
            None => root = Some((c.as_str(), e.wt)),
        }
    }
    for list in children.values_mut() {
        list.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
    }
    let mut names: Vec<String> = Vec::new();
    let mut index: HashMap<String, usize> = HashMap::new();
    let mut rects = Vec::new();
    let Some((root, total)) = root else { return (names, rects) };
    let min = (total as f64 * FLAME_MIN_SHARE).max(1.0);
    // Tumpukan eksplisit: (simbol, kedalaman, x, lebar, jejak untuk mencegah siklus).
    let mut stack: Vec<(&str, usize, f64, f64, Vec<&str>)> = vec![(root, 0, 0.0, total as f64, vec![])];
    while let Some((sym, depth, x, w, path)) = stack.pop() {
        if rects.len() >= FLAME_RECTS {
            break;
        }
        let name = base_name(sym).to_string();
        let n = *index.entry(name.clone()).or_insert_with(|| {
            names.push(name);
            names.len() - 1
        });
        rects.push(Rect { n, d: depth, x, w });
        if depth + 1 >= FLAME_DEPTH || path.contains(&sym) {
            continue;
        }
        let own = incl.get(sym).copied().unwrap_or(0) as f64;
        if own <= 0.0 {
            continue;
        }
        let scale = w / own;
        let mut cx = x;
        let mut next = Vec::new();
        for (child, wt) in children.get(sym).map(Vec::as_slice).unwrap_or(&[]) {
            let cw = *wt as f64 * scale;
            if cw >= min {
                let mut p = path.clone();
                p.push(sym);
                next.push((*child, depth + 1, cx, cw, p));
            }
            cx += cw;
        }
        // Dibalik supaya anak terbesar diproses dulu (urutan kotak stabil).
        stack.extend(next.into_iter().rev());
    }
    (names, rects)
}

/// Baca satu rekaman JSON dari prepend.
pub fn parse_run(text: &str, project_path: &str) -> Result<Profile, String> {
    let raw: RawRun = serde_json::from_str(text).map_err(|e| format!("The recording could not be read: {}", e))?;
    let empty = serde_json::Map::new();
    let data = raw.data.as_object().unwrap_or(&empty);
    let edges = parse_edges(data);
    let files = raw.files.as_object().unwrap_or(&empty);
    let total = edges.iter().find(|(p, _, _)| p.is_none()).map(|(_, _, e)| e.wt).unwrap_or(0);
    let calls = edges.iter().map(|(_, _, e)| e.ct).sum();
    let all = functions(&edges);
    let function_count = all.len();
    let functions = all
        .into_iter()
        .take(MAX_FUNCS)
        .map(|(name, calls, incl, excl)| {
            let loc = files.get(&name).and_then(Value::as_array);
            let file = loc.and_then(|a| a.first()).and_then(Value::as_str).map(str::to_string);
            let line = loc.and_then(|a| a.get(1)).and_then(Value::as_u64).map(|l| l as u32);
            let own = file.as_deref().is_some_and(|f| under(f, project_path));
            Func { name, calls, incl, excl, file, line, own }
        })
        .collect();
    let (names, flame) = flame(&edges);
    let id = match &raw.id {
        Value::String(s) => s.clone(),
        Value::Number(n) => n.to_string(),
        _ => String::new(),
    };
    Ok(Profile {
        id,
        method: raw.method.unwrap_or_else(|| "GET".into()),
        uri: raw.uri.unwrap_or_else(|| "/".into()),
        status: raw.status.unwrap_or(0),
        time: raw.time.unwrap_or(0),
        ms: raw.ms.unwrap_or(0.0),
        total,
        calls,
        functions,
        function_count,
        names,
        flame,
        php: raw.php.filter(|s| !s.is_empty()),
        xhprof: raw.xhprof.filter(|s| !s.is_empty()),
    })
}

// ---------------------------------------------------------------------------
// Armed dan daftar rekaman

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Armed {
    pub id: String,
    #[serde(default)]
    pub path: String,
    #[serde(default)]
    pub skip_assets: bool,
    pub expires: u64,
}

/// Filter path dari pengguna: harus diawali `/`, tanpa spasi, maks 200 karakter.
pub fn clean_path(input: &str) -> Result<String, String> {
    let p = input.trim();
    if p.is_empty() {
        return Ok(String::new());
    }
    let p = if p.starts_with('/') { p.to_string() } else { format!("/{}", p) };
    if p.len() > 200 || p.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err("Use a path like /invoices, without spaces.".into());
    }
    Ok(p)
}

/// Id rekaman: hanya angka (dipakai sebagai nama file).
pub fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 20 && id.chars().all(|c| c.is_ascii_digit())
}

fn now_secs() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

fn now_millis() -> u128 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0)
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RunSummary {
    pub id: String,
    pub method: String,
    pub uri: String,
    pub time: u64,
    pub ms: f64,
}

/// Ringkasan rekaman tanpa membaca seluruh data (cukup bagian awal JSON).
fn summary_of(path: &Path) -> Option<RunSummary> {
    let text = std::fs::read_to_string(path).ok()?;
    #[derive(Deserialize)]
    struct Head {
        #[serde(default)]
        method: Option<String>,
        #[serde(default)]
        uri: Option<String>,
        #[serde(default)]
        time: Option<u64>,
        #[serde(default)]
        ms: Option<f64>,
    }
    let h: Head = serde_json::from_str(&text).ok()?;
    let id = path.file_stem()?.to_string_lossy().into_owned();
    Some(RunSummary { id, method: h.method.unwrap_or_else(|| "GET".into()), uri: h.uri.unwrap_or_else(|| "/".into()), time: h.time.unwrap_or(0), ms: h.ms.unwrap_or(0.0) })
}

/// Id rekaman di folder `runs`, terbaru dulu; yang lewat `KEEP_RUNS` dihapus.
pub fn list_run_ids(runs: &Path) -> Vec<String> {
    let mut ids: Vec<String> = std::fs::read_dir(runs)
        .map(|rd| {
            rd.filter_map(|e| e.ok())
                .filter_map(|e| e.file_name().to_str().and_then(|n| n.strip_suffix(".json")).map(str::to_string))
                .filter(|id| valid_id(id))
                .collect()
        })
        .unwrap_or_default();
    ids.sort_by(|a, b| b.len().cmp(&a.len()).then(b.cmp(a)));
    for old in ids.iter().skip(KEEP_RUNS) {
        let _ = std::fs::remove_file(runs.join(format!("{}.json", old)));
    }
    ids.truncate(KEEP_RUNS);
    ids
}

// ---------------------------------------------------------------------------
// Perintah Tauri

fn find_project(app: &AppHandle, id: &str) -> Result<Project, String> {
    let state = app.state::<std::sync::Mutex<crate::commands::config::ConfigState>>();
    let cfg = state.lock_or_recover();
    cfg.projects.iter().find(|p| p.id == id).cloned().ok_or_else(|| "This project is no longer in Kova.".to_string())
}

/// Alasan project tidak bisa diprofil, atau `None`.
pub fn unsupported_reason(site: &Project) -> Option<String> {
    if site.wsl {
        Some("Profiling projects that run inside WSL is not supported yet. Kova can only load xhprof into PHP it starts on this PC.".into())
    } else if !site.run_mode.is_command() {
        Some("Profiling projects that run in a container is not supported yet. Kova can only load xhprof into PHP it starts on this PC.".into())
    } else {
        None
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileStatus {
    php: bool,
    unsupported: Option<String>,
    php_version: Option<String>,
    /// `8.4, NTS, x64`
    build: Option<String>,
    /// loaded (php.ini) | file (Kova memuatnya) | missing
    xhprof: &'static str,
    xhprof_version: Option<String>,
    /// Kova bisa mengunduh xhprof di platform ini (Windows).
    can_install: bool,
    on: bool,
    /// Dev server yang berjalan sudah dimulai dengan xhprof dari Kova.
    active: bool,
    armed: Option<Armed>,
    /// Penanda lewat waktu tanpa request yang cocok (path filternya).
    timed_out: Option<String>,
    runs: Vec<RunSummary>,
    error: Option<String>,
}

fn build_label(b: &crate::pecl::PhpBuild) -> String {
    format!("{}, {}, {}", b.minor, if b.thread_safe { "TS" } else { "NTS" }, if b.x64 { "x64" } else { "x86" })
}

/// Cek ringan untuk menampilkan tab Profile: project PHP di folder lokal.
#[tauri::command]
pub fn profile_supported(app: AppHandle, project_id: String) -> bool {
    find_project(&app, &project_id).map(|s| !s.path.is_empty() && crate::debug::is_php(&s.path)).unwrap_or(false)
}

#[tauri::command]
pub async fn profile_status(app: AppHandle, project_id: String, probe_php: Option<bool>) -> Result<ProfileStatus, String> {
    let site = find_project(&app, &project_id)?;
    let php = !site.path.is_empty() && crate::debug::is_php(&site.path);
    let mut s = ProfileStatus {
        php,
        unsupported: unsupported_reason(&site),
        php_version: None,
        build: None,
        xhprof: "missing",
        xhprof_version: None,
        can_install: cfg!(windows),
        on: site.profiler,
        active: loaded_set().lock_or_recover().contains(&site.id),
        armed: None,
        timed_out: None,
        runs: vec![],
        error: None,
    };
    if !php || s.unsupported.is_some() {
        return Ok(s);
    }
    if let Some(dir) = project_dir(&app, &site) {
        let armed_file = dir.join("armed.json");
        if let Some(a) = std::fs::read_to_string(&armed_file).ok().and_then(|t| serde_json::from_str::<Armed>(&t).ok()) {
            if a.expires < now_secs() {
                let _ = std::fs::remove_file(&armed_file);
                s.timed_out = Some(a.path);
            } else {
                s.armed = Some(a);
            }
        }
        let runs = dir.join("runs");
        s.runs = list_run_ids(&runs).iter().filter_map(|id| summary_of(&runs.join(format!("{}.json", id)))).collect();
    }
    if probe_php != Some(false) {
        match probe(&site.path).await {
            Ok(p) => {
                s.php_version = Some(p.version);
                s.build = p.build.as_ref().map(build_label);
                s.xhprof = if p.loaded.is_some() { "loaded" } else if p.file.is_some() { "file" } else { "missing" };
                s.xhprof_version = p.loaded;
            }
            Err(e) => s.error = Some(e),
        }
    }
    Ok(s)
}

/// Unduh `php_xhprof.dll` untuk PHP project ini (Windows). php.ini tidak diubah.
#[tauri::command]
pub async fn profile_install(app: AppHandle, project_id: String) -> Result<String, String> {
    let site = find_project(&app, &project_id)?;
    if let Some(r) = unsupported_reason(&site) {
        return Err(r);
    }
    if !cfg!(windows) {
        return Err("Kova downloads xhprof on Windows only. On macOS or Linux run `pecl install xhprof`, then check again.".into());
    }
    let p = probe(&site.path).await?;
    if p.loaded.is_some() || p.file.is_some() {
        return Ok(format!("xhprof is already installed for PHP {}", p.version));
    }
    let build = p.build.clone().ok_or_else(|| "Could not read the PHP build type.".to_string())?;
    let php_dir = p.binary.parent().map(Path::to_path_buf).ok_or_else(|| "The PHP folder is unknown.".to_string())?;
    let got = crate::pecl::install("xhprof", &build, &p.ext_dir, &php_dir).await.map_err(|e| {
        if e.contains("no xhprof build") || e.contains("no stable release") {
            format!("No xhprof build for PHP {} ({}) yet. Nothing was changed in php.ini.", p.version, build_label(&build))
        } else {
            format!("{}. Nothing was changed in php.ini.", e)
        }
    })?;
    let line = format!("[profile] xhprof {} installed for PHP {} ({})", got.version, p.version, got.file);
    emit_log(&app, &site.name, &line, None);
    Ok(format!("xhprof {} installed for PHP {} ({})", got.version, p.version, build_label(&build)))
}

#[tauri::command]
pub fn profile_arm(app: AppHandle, project_id: String, path: String, skip_assets: bool) -> Result<Armed, String> {
    let site = find_project(&app, &project_id)?;
    if let Some(r) = unsupported_reason(&site) {
        return Err(r);
    }
    if !loaded_set().lock_or_recover().contains(&site.id) {
        return Err(format!("xhprof is not loaded in {}. Turn on Load xhprof, then restart the project.", site.name));
    }
    let dir = project_dir(&app, &site).ok_or_else(|| "Kova's data folder is unknown.".to_string())?;
    let armed = Armed { id: now_millis().to_string(), path: clean_path(&path)?, skip_assets, expires: now_secs() + ARM_SECS };
    std::fs::create_dir_all(&dir).map_err(|e| format!("Could not create {}: {}", dir.display(), e))?;
    let text = serde_json::to_string(&armed).map_err(|e| e.to_string())?;
    // Tulis ke file sementara lalu rename, supaya PHP tidak membaca setengah file.
    let tmp = dir.join("armed.tmp");
    std::fs::write(&tmp, text).and_then(|_| std::fs::rename(&tmp, dir.join("armed.json"))).map_err(|e| format!("Could not start recording: {}", e))?;
    Ok(armed)
}

#[tauri::command]
pub fn profile_cancel(app: AppHandle, project_id: String) -> Result<(), String> {
    let site = find_project(&app, &project_id)?;
    if let Some(dir) = project_dir(&app, &site) {
        let _ = std::fs::remove_file(dir.join("armed.json"));
    }
    Ok(())
}

fn run_file(app: &AppHandle, project_id: &str, id: &str) -> Result<(Project, PathBuf), String> {
    if !valid_id(id) {
        return Err("This recording id is not valid.".into());
    }
    let site = find_project(app, project_id)?;
    let dir = project_dir(app, &site).ok_or_else(|| "Kova's data folder is unknown.".to_string())?;
    Ok((site, dir.join("runs").join(format!("{}.json", id))))
}

#[tauri::command]
pub async fn profile_get(app: AppHandle, project_id: String, id: String) -> Result<Profile, String> {
    let (site, file) = run_file(&app, &project_id, &id)?;
    let size = std::fs::metadata(&file).map_err(|_| "This recording is no longer there.".to_string())?.len();
    if size > MAX_RUN_BYTES {
        return Err("This recording is too large to show (over 64 MB).".into());
    }
    tokio::task::spawn_blocking(move || {
        let text = std::fs::read_to_string(&file).map_err(|e| format!("Could not read the recording: {}", e))?;
        parse_run(&text, &site.path)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn profile_delete(app: AppHandle, project_id: String, id: String) -> Result<(), String> {
    let (_, file) = run_file(&app, &project_id, &id)?;
    std::fs::remove_file(&file).or_else(|e| if e.kind() == std::io::ErrorKind::NotFound { Ok(()) } else { Err(e) }).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    const RUN: &str = include_str!("testdata/run.json");

    fn edges_of(v: Value) -> Vec<(Option<String>, String, Edge)> {
        parse_edges(v.as_object().unwrap())
    }

    #[test]
    fn probe_reads_build_and_extension() {
        let out = "8.4.14\nC:\\php\\php.exe\next\n\n8.4\n0\n8\n\n";
        let p = parse_probe(out, |f| f.ends_with("php_xhprof.dll")).unwrap();
        assert_eq!(p.version, "8.4.14");
        assert_eq!(p.build, Some(crate::pecl::PhpBuild { minor: "8.4".into(), thread_safe: false, x64: true }));
        assert!(p.file.is_some());
        assert_eq!(p.loaded, None);
        assert_eq!(p.prepend, None);
        let out = "8.3.6\n/usr/bin/php\n/usr/lib/php/20230831\n2.3.10\n8.3\n1\n8\n/srv/acme-shop/prepend.php\n";
        let p = parse_probe(out, |_| false).unwrap();
        assert_eq!(p.ext_dir, PathBuf::from("/usr/lib/php/20230831"));
        assert_eq!(p.loaded.as_deref(), Some("2.3.10"));
        assert!(p.build.unwrap().thread_safe);
        assert_eq!(p.prepend.as_deref(), Some("/srv/acme-shop/prepend.php"));
        assert!(parse_probe("PHP Warning: x\n", |_| true).is_none());
        assert!(parse_probe("", |_| true).is_none());
    }

    #[test]
    fn stub_and_ini() {
        assert_eq!(php_str("C:\\a\\it's"), "'C:\\\\a\\\\it\\'s'");
        let stub = stub_text(Path::new("/data/profile/profile.php"), Path::new("/data/profile/p1"), Some("/data/dumps/prepend.php"));
        assert!(stub.starts_with("<?php\n"));
        assert!(stub.contains("(require '/data/profile/profile.php')('/data/profile/p1');"));
        assert!(stub.contains("require_once '/data/dumps/prepend.php';"));
        assert!(!stub_text(Path::new("/a"), Path::new("/b"), None).contains("require_once"));
        let ini = ini_text(Some(Path::new("C:\\php\\ext\\php_xhprof.dll")), Path::new("C:\\data\\p1\\prepend.php"));
        assert!(ini.contains("extension=\"C:/php/ext/php_xhprof.dll\""));
        assert!(ini.contains("auto_prepend_file=\"C:/data/p1/prepend.php\""));
        assert!(!ini_text(None, Path::new("/x")).contains("extension="));
    }

    #[test]
    fn edge_names() {
        assert_eq!(split_edge("main()==>foo"), (Some("main()"), "foo"));
        assert_eq!(split_edge("main()"), (None, "main()"));
        assert_eq!(base_name("foo@2"), "foo");
        assert_eq!(base_name("App\\A::b@12"), "App\\A::b");
        assert_eq!(base_name("user@example"), "user@example");
        assert_eq!(base_name("@1"), "@1");
    }

    #[test]
    fn functions_inclusive_exclusive_and_recursion() {
        let e = edges_of(serde_json::json!({
            "main()": {"ct": 1, "wt": 1000},
            "main()==>a": {"ct": 1, "wt": 600},
            "main()==>b": {"ct": 2, "wt": 300},
            "a==>b": {"ct": 3, "wt": 200},
            "b==>b@1": {"ct": 1, "wt": 50},
            "a==>PDOStatement::execute": {"ct": 4, "wt": "250"},
        }));
        let f = functions(&e);
        let get = |n: &str| f.iter().find(|x| x.0 == n).cloned().unwrap();
        assert_eq!(f[0].0, "main()");
        assert_eq!(get("main()"), ("main()".into(), 1, 1000, 100));
        assert_eq!(get("a"), ("a".into(), 1, 600, 150));
        // b: 2 + 3 panggilan + 1 rekursi; inclusive dari level terluar saja
        // (300 + 200); exclusive = (500 - 50) + 50.
        assert_eq!(get("b"), ("b".into(), 6, 500, 500));
        assert_eq!(get("PDOStatement::execute"), ("PDOStatement::execute".into(), 4, 250, 250));
        assert!(!f.iter().any(|x| x.0.contains('@')));
    }

    #[test]
    fn flame_splits_children_by_share() {
        let e = edges_of(serde_json::json!({
            "main()": {"ct": 1, "wt": 1000},
            "main()==>a": {"ct": 1, "wt": 600},
            "main()==>b": {"ct": 1, "wt": 200},
            "a==>b": {"ct": 1, "wt": 200},
            "b==>c": {"ct": 2, "wt": 400},
        }));
        let (names, rects) = flame(&e);
        let at = |n: &str, d: usize| rects.iter().filter(|r| names[r.n] == n && r.d == d).cloned().collect::<Vec<_>>();
        assert_eq!(at("main()", 0), vec![Rect { n: 0, d: 0, x: 0.0, w: 1000.0 }]);
        assert_eq!(at("a", 1)[0].w, 600.0);
        assert_eq!(at("b", 1)[0].x, 600.0);
        // b (400 total) punya c 400; dipanggil 200 dari main → c selebar 200.
        assert_eq!(at("c", 2)[0].w, 200.0);
        assert_eq!(at("c", 3)[0].w, 200.0);
        // Kotak anak tidak melebihi induknya.
        for r in &rects {
            assert!(r.x >= 0.0 && r.x + r.w <= 1000.0 + 1e-6);
        }
        assert_eq!(flame(&[]).1.len(), 0);
    }

    #[test]
    fn flame_survives_cycles() {
        // Data rusak dengan siklus tetap berhenti.
        let e = edges_of(serde_json::json!({
            "main()": {"ct": 1, "wt": 100},
            "main()==>a": {"ct": 1, "wt": 100},
            "a==>b": {"ct": 1, "wt": 100},
            "b==>a": {"ct": 1, "wt": 100},
        }));
        let (_, rects) = flame(&e);
        assert!(rects.len() < 10);
    }

    #[test]
    fn parse_real_run() {
        let p = parse_run(RUN, "C:\\dev\\acme-shop").unwrap();
        assert_eq!(p.method, "GET");
        assert_eq!(p.uri, "/invoices?page=2");
        assert_eq!(p.status, 200);
        assert_eq!(p.id, "1765280000000");
        assert_eq!(p.total, 690_000);
        assert_eq!(p.functions[0].name, "main()");
        let ctrl = p.functions.iter().find(|f| f.name == "App\\Http\\Controllers\\InvoiceController::index").unwrap();
        assert_eq!(ctrl.line, Some(14));
        assert!(ctrl.own);
        let vendor = p.functions.iter().find(|f| f.name.starts_with("Illuminate\\Database\\Connection::select")).unwrap();
        assert!(vendor.file.is_some() && !vendor.own);
        let pdo = p.functions.iter().find(|f| f.name == "PDOStatement::execute").unwrap();
        assert_eq!((pdo.calls, pdo.incl, pdo.excl), (27, 261_000, 261_000));
        assert!(pdo.file.is_none());
        assert!(!p.flame.is_empty());
        assert_eq!(p.function_count, p.functions.len());
    }

    #[test]
    fn empty_and_broken_runs() {
        let p = parse_run(r#"{"id":"1","method":"GET","uri":"/","data":{}}"#, "/srv/acme").unwrap();
        assert!(p.functions.is_empty() && p.flame.is_empty());
        assert_eq!(p.total, 0);
        assert!(parse_run("{not json", "/srv").unwrap_err().contains("could not be read"));
        let p = parse_run(r#"{"id":12,"data":[]}"#, "/srv").unwrap();
        assert_eq!(p.id, "12");
    }

    #[test]
    fn own_files_exclude_vendor() {
        assert!(under("C:\\dev\\Acme-Shop\\app\\X.php", "c:/dev/acme-shop"));
        assert!(!under("C:\\dev\\acme-shop\\vendor\\x.php", "C:\\dev\\acme-shop"));
        assert!(!under("/srv/acme-shop-2/app/x.php", "/srv/acme-shop"));
        assert!(!under("/srv/x.php", ""));
    }

    #[test]
    fn paths_and_ids() {
        assert_eq!(clean_path("").unwrap(), "");
        assert_eq!(clean_path(" invoices* ").unwrap(), "/invoices*");
        assert!(clean_path("/a b").is_err());
        assert!(valid_id("1765280000000"));
        assert!(!valid_id("../x"));
        assert!(!valid_id(""));
    }

    #[test]
    fn runs_are_listed_newest_first_and_pruned() {
        let dir = std::env::temp_dir().join(format!("kova-profile-runs-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for i in 0..12u64 {
            std::fs::write(dir.join(format!("{}.json", 1000 + i)), "{}").unwrap();
        }
        std::fs::write(dir.join("999.json"), "{}").unwrap();
        std::fs::write(dir.join("x.tmp"), "").unwrap();
        std::fs::write(dir.join("bad.json"), "").unwrap();
        let ids = list_run_ids(&dir);
        assert_eq!(ids.len(), KEEP_RUNS);
        assert_eq!(ids[0], "1011");
        assert!(!dir.join("999.json").exists());
        assert!(dir.join("bad.json").exists());
        let s = summary_of(&dir.join("1011.json")).unwrap();
        assert_eq!((s.id.as_str(), s.method.as_str()), ("1011", "GET"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn http_get(port: u16, path: &str) -> String {
        use std::io::{Read, Write};
        // `php -S` bisa menerima koneksi sebelum siap melayani (respons
        // kosong di runner CI yang lambat): ulangi sampai ada respons HTTP.
        let mut last = String::new();
        for _ in 0..50 {
            if let Ok(mut c) = std::net::TcpStream::connect(("127.0.0.1", port)) {
                let _ = c.set_read_timeout(Some(std::time::Duration::from_secs(5)));
                let _ = write!(c, "GET {} HTTP/1.0\r\nHost: localhost\r\n\r\n", path);
                let mut s = String::new();
                let _ = c.read_to_string(&mut s);
                if s.starts_with("HTTP/") {
                    return s;
                }
                last = s;
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        last
    }

    /// PHP sungguhan (server bawaan `php -S`) dengan xhprof tiruan: prepend
    /// Kova hanya merekam request yang cocok, sekali saja, dan hasilnya
    /// terbaca parser. Dilewati bila php tidak ada.
    #[test]
    fn real_php_records_one_matching_request() {
        if std::process::Command::new("php").arg("-v").output().map(|o| !o.status.success()).unwrap_or(true) {
            return;
        }
        let dir = std::env::temp_dir().join(format!("kova-profile-php-{}", std::process::id()));
        let root = dir.join("www");
        std::fs::create_dir_all(&root).unwrap();
        let profile_php = dir.join("profile.php");
        std::fs::write(&profile_php, PROFILE_PHP).unwrap();
        // xhprof tiruan bila ekstensi asli tidak ada, lalu stub Kova.
        let fake = "if (!function_exists('xhprof_enable')) { function xhprof_enable($f = 0) {} \
                    function xhprof_disable() { return ['main()' => ['ct' => 1, 'wt' => 900], 'main()==>acme_work' => ['ct' => 2, 'wt' => 700]]; } }\n";
        let stub = stub_text(&profile_php, &dir, None).replacen("<?php\n", &format!("<?php\n{}", fake), 1);
        std::fs::write(dir.join("prepend.php"), stub).unwrap();
        std::fs::write(root.join("index.php"), "<?php function acme_work() { return 1; } acme_work(); acme_work(); echo 'ok';").unwrap();
        let armed = Armed { id: "42".into(), path: "/invoices".into(), skip_assets: true, expires: now_secs() + 60 };
        std::fs::write(dir.join("armed.json"), serde_json::to_string(&armed).unwrap()).unwrap();
        let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        let mut server = std::process::Command::new("php")
            .arg("-d")
            .arg(format!("auto_prepend_file={}", dir.join("prepend.php").display()))
            .args(["-S", &format!("127.0.0.1:{}", port), "-t"])
            .arg(&root)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        // Tidak cocok: path lain dan aset.
        let first = http_get(port, "/");
        assert!(first.contains("ok"), "unexpected response from php -S: {:?}", first);
        http_get(port, "/invoices/app.css");
        assert!(dir.join("armed.json").exists());
        assert!(http_get(port, "/invoices?page=2").contains("ok"));
        http_get(port, "/invoices");
        let run = dir.join("runs").join("42.json");
        for _ in 0..30 {
            if run.exists() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        let _ = server.kill();
        let _ = server.wait();
        assert!(!dir.join("armed.json").exists());
        let ids = list_run_ids(&dir.join("runs"));
        let text = std::fs::read_to_string(&run).unwrap_or_default();
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(ids, vec!["42".to_string()]);
        let p = parse_run(&text, "/srv/acme-shop").unwrap();
        assert_eq!(p.uri, "/invoices?page=2");
        assert_eq!(p.total, 900);
        let work = p.functions.iter().find(|f| f.name == "acme_work").unwrap();
        assert_eq!((work.calls, work.incl), (2, 700));
        assert!(work.file.as_deref().is_some_and(|f| f.ends_with("index.php")));
        assert_eq!(work.line, Some(1));
    }
}
