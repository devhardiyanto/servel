//! Backend WSLC (`wslc.exe`, WSL containers — Windows, WSL >= 3.0.1).
//!
//! WSLC belum punya `compose` maupun endpoint Docker API, jadi orkestrasi
//! dilakukan imperatif per service: `volume create` → `run -d` / `start` /
//! `stop`. Desainnya mengikuti perilaku yang sudah terbukti di CLI PowerShell
//! (`assets/cli/servel.ps1`) dan catatan proyek komunitas wslc-compose:
//!
//! - **Serialisasi.** WSLC bisa mengembalikan `ERROR_SHARING_VIOLATION` saat
//!   dipanggil paralel, jadi semua pemanggilan lewat satu mutex [`LOCK`] dan
//!   error transien di-retry.
//! - **Flag minimal.** Hanya `run -d --name -p -v -e <image> <cmd...>` — flag yang
//!   sudah terbukti. Tidak pakai label: sidik definisi (spec hash) disimpan di
//!   file state lokal (`wslc-state.json`), bukan di container.
//! - **Adopsi.** Container `servel_<id>` yang ada tapi tidak tercatat di state
//!   (mis. dibuat skrip manual) dipakai apa adanya — tidak di-recreate, supaya
//!   env/volume buatan user tidak tertimpa.
//! - **Recreate saat definisi berubah.** Container tercatat dengan hash berbeda
//!   dihapus lalu dibuat ulang. Data aman di named volume.
//! - **Stop tidak menghapus container** (beda dengan `compose down`), supaya
//!   container adopsi tidak hilang.
//! - Port di-bind ke `127.0.0.1` (dev lokal tidak perlu terbuka ke LAN).
//!
//! Catatan sesi: sesi WSLC terpisah per user **dan per elevation**. Kova yang
//! dijalankan "as Administrator" tidak melihat container dari sesi biasa.

use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::PathBuf;
use std::process::{Output, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::sync::Mutex;

use crate::commands::services::{id_from_container_name, ServiceDef, ServiceStatus};
use crate::commands::stats::{parse_mem_usage_to_mb, ContainerMemStat};
use crate::commands::util::{extract_semver, silent_command};

mod process;
pub use process::*;

mod output;
pub use output::*;

mod spec;
pub use spec::*;

// ---------------------------------------------------------------------------
// State lokal: container yang dibuat Kova + hash definisinya
// ---------------------------------------------------------------------------

fn state_path(app: &AppHandle) -> Option<PathBuf> {
    app.path().app_config_dir().ok().map(|d| d.join("wslc-state.json"))
}

fn load_state(app: &AppHandle) -> HashMap<String, String> {
    state_path(app)
        .and_then(|p| std::fs::read_to_string(p).ok())
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn save_state(app: &AppHandle, state: &HashMap<String, String>) {
    let Some(path) = state_path(app) else { return };
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(json) = serde_json::to_string_pretty(state) {
        let tmp = path.with_extension("tmp");
        if std::fs::write(&tmp, json).is_ok() {
            let _ = std::fs::rename(&tmp, &path);
        }
    }
}

// ---------------------------------------------------------------------------
// Operasi
// ---------------------------------------------------------------------------

mod transfer;
pub use transfer::*;

/// Hapus container (Delete data / Remove service). Tidak ada = berhasil.
pub async fn remove_container(name: &str) -> Result<(), String> {
    match capture_ok(&owned(&["remove", "-f", name]), STOP_TIMEOUT).await {
        Ok(_) => Ok(()),
        Err(e) if e.to_lowercase().contains("not found") || e.to_lowercase().contains("no such") => Ok(()),
        Err(e) => Err(e),
    }
}

/// Hapus volume. Nama subperintah WSLC dicoba `remove` lalu `rm`.
pub async fn remove_volume(name: &str) -> Result<(), String> {
    if capture_ok(&owned(&["volume", "remove", name]), QUERY_TIMEOUT).await.is_ok() {
        return Ok(());
    }
    match capture_ok(&owned(&["volume", "rm", name]), QUERY_TIMEOUT).await {
        Ok(_) => Ok(()),
        Err(e) if e.to_lowercase().contains("not found") || e.to_lowercase().contains("no such") => Ok(()),
        Err(e) => Err(e),
    }
}

/// `wslc exec <name> sh -c <cmd>` dengan stdout dialirkan (untuk backup).
pub fn exec_command(name: &str, cmd: &str) -> tokio::process::Command {
    let mut c = command(&owned(&["exec", name, "sh", "-c", cmd]));
    c.stdout(Stdio::piped()).stderr(Stdio::piped());
    c
}

/// `exec <name> sh -c <cmd>` dengan output di-stream ke panel log.
pub async fn exec_streamed(app: &AppHandle, name: &str, cmd: &str, source: &str) -> Result<(), String> {
    run_streamed(app, &owned(&["exec", name, "sh", "-c", cmd]), source, RUN_TIMEOUT).await
}

/// `wslc logs -f --tail <n> <name>` untuk diikuti terus (log service di Logs).
pub fn follow_command(name: &str, n: u32) -> tokio::process::Command {
    let mut c = command(&owned(&["logs", "-f", "--tail", &n.to_string(), name]));
    c.stdout(Stdio::piped()).stderr(Stdio::piped());
    c
}

/// stdout + stderr dari `wslc logs --tail <n> <name>`.
pub async fn logs_tail(name: &str, n: u32) -> Option<String> {
    let out = capture(&owned(&["logs", "--tail", &n.to_string(), name]), QUERY_TIMEOUT).await.ok()?;
    out.status.success().then(|| {
        format!("{}\n{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr))
    })
}

/// `wslc exec <name> sh -c <cmd>` → exit code (None bila gagal dijalankan/timeout).
/// Satu percobaan saja (tanpa retry transien): dipakai probe readiness yang
/// diulang tiap tick polling.
pub async fn exec_status(name: &str, cmd: &str, timeout: Duration) -> Option<i32> {
    let args = owned(&["exec", name, "sh", "-c", cmd]);
    let _guard = LOCK.lock().await;
    let fut = command(&args).stdout(Stdio::null()).stderr(Stdio::null()).status();
    tokio::time::timeout(timeout, fut).await.ok()?.ok()?.code()
}

pub async fn status() -> Result<Vec<ServiceStatus>, String> {
    let out = capture_ok(&owned(&["container", "list", "--all", "--format", "json"]), QUERY_TIMEOUT)
        .await
        .map_err(|e| format!("wslc container list failed: {}", e))?;
    Ok(parse_list_json(&out))
}

static STATS_FAILURES: AtomicU32 = AtomicU32::new(0);
/// Setelah gagal beruntun sebanyak ini, stats dimatikan untuk sesi app ini
/// supaya tidak terus memegang lock WSLC.
const STATS_MAX_FAILURES: u32 = 3;

/// `wslc stats --format json` — snapshot (WSLC 3.0.5 tidak mengenal
/// `--no-stream`; terverifikasi: "Option name was not recognized").
/// Output kosong saat tidak ada container running → `Ok(vec![])`.
pub async fn stats() -> Result<Vec<ContainerMemStat>, String> {
    if STATS_FAILURES.load(Ordering::Relaxed) >= STATS_MAX_FAILURES {
        return Err("wslc stats is off for this session".to_string());
    }
    match capture_ok(&owned(&["stats", "--format", "json"]), STATS_TIMEOUT).await {
        Ok(out) => {
            STATS_FAILURES.store(0, Ordering::Relaxed);
            Ok(parse_stats_json(&out))
        }
        Err(e) => {
            STATS_FAILURES.fetch_add(1, Ordering::Relaxed);
            Err(format!("wslc stats failed: {}", e))
        }
    }
}

async fn existing_volumes() -> Option<HashSet<String>> {
    capture_ok(&owned(&["volume", "list", "--format", "json"]), QUERY_TIMEOUT)
        .await
        .ok()
        .map(|out| parse_names_json(&out))
}

async fn ensure_volumes(app: &AppHandle, def: &ServiceDef, known: &mut Option<HashSet<String>>) {
    let source = def.id.to_uppercase();
    for spec in def.volumes.iter().flatten() {
        let Some(name) = named_volume(spec) else { continue };
        if known.as_ref().is_some_and(|k| k.contains(&name)) {
            continue;
        }
        // Gagal create (mis. sudah ada tapi list gagal dibaca) tidak fatal —
        // `run` yang akan melaporkan bila volume benar-benar bermasalah.
        if capture_ok(&owned(&["volume", "create", &name]), QUERY_TIMEOUT).await.is_ok() {
            emit(app, &source, "stdout", &format!("volume {} created", name));
        }
        if let Some(k) = known.as_mut() {
            k.insert(name);
        }
    }
}

/// Container adopsi yang sudah pernah diberitahukan (`wslc-adopted.json`), supaya
/// pemberitahuannya muncul sekali saja, bukan di setiap sesi. Sengaja terpisah
/// dari `wslc-state.json`: entri di sana berarti "dibuat Kova" dan bisa memicu recreate.
fn adopted_path(app: &AppHandle) -> Option<PathBuf> {
    app.path().app_config_dir().ok().map(|d| d.join("wslc-adopted.json"))
}

/// `true` bila `name` belum tercatat; mencatatnya sekaligus.
fn record_adoption(path: &std::path::Path, name: &str) -> bool {
    let mut names: Vec<String> = std::fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default();
    if names.iter().any(|n| n == name) {
        return false;
    }
    names.push(name.to_string());
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(json) = serde_json::to_string_pretty(&names) {
        let _ = std::fs::write(path, json);
    }
    true
}

/// `true` hanya pada pemanggilan pertama untuk `name` dalam sesi aplikasi ini.
fn first_adoption_notice(name: &str) -> bool {
    use std::sync::{Mutex, OnceLock};
    static SEEN: OnceLock<Mutex<HashSet<String>>> = OnceLock::new();
    SEEN.get_or_init(|| Mutex::new(HashSet::new()))
        .lock()
        .map(|mut seen| seen.insert(name.to_string()))
        .unwrap_or(true)
}

async fn start_one(
    app: &AppHandle,
    def: &ServiceDef,
    existing: Option<&ServiceStatus>,
    state: &mut HashMap<String, String>,
    volumes: &mut Option<HashSet<String>>,
) -> Result<(), String> {
    let source = def.id.to_uppercase();
    let name = &def.container_name;
    let desired = spec_hash(def);
    let recorded = state.get(name).map(String::as_str);
    let action = plan_start(existing, recorded, &desired);

    // Container adopsi (tidak tercatat di wslc-state.json): beri tahu sekali saja
    // (dicatat di wslc-adopted.json), bukan di setiap start atau setiap sesi.
    if existing.is_some()
        && recorded.is_none()
        && first_adoption_notice(name)
        && adopted_path(app).is_none_or(|p| record_adoption(&p, name))
    {
        emit(
            app,
            &source,
            "stdout",
            &format!(
                "{} was not created by Kova; using it as it is (changes to the service definition are not applied to it)",
                name
            ),
        );
    }

    match action {
        StartAction::AlreadyRunning => Ok(()),
        StartAction::Start => {
            emit(app, &source, "stdout", &format!("wslc start {}", name));
            run_streamed(app, &owned(&["start", name]), &source, STOP_TIMEOUT).await
        }
        StartAction::Recreate | StartAction::Create => {
            if action == StartAction::Recreate {
                emit(app, &source, "stdout", &format!("the definition of {} changed; recreating the container (volume data is kept)", name));
                run_streamed(app, &owned(&["remove", "-f", name]), &source, STOP_TIMEOUT).await?;
                state.remove(name);
            }
            ensure_volumes(app, def, volumes).await;
            emit(app, &source, "stdout", &format!("wslc run {} ({})", name, def.image));
            run_streamed(app, &build_run_args(def), &source, RUN_TIMEOUT).await?;
            state.insert(name.clone(), desired);
            Ok(())
        }
    }
}

pub async fn start(app: &AppHandle, defs: &[ServiceDef], services: &[String]) -> Result<(), String> {
    let current = status().await?;
    let by_name: HashMap<&str, &ServiceStatus> =
        current.iter().map(|s| (s.container_name.as_str(), s)).collect();

    let mut state = load_state(app);
    let mut volumes = existing_volumes().await;
    let mut failed: Vec<String> = Vec::new();

    for id in services {
        let Some(def) = defs.iter().find(|d| &d.id == id) else {
            emit(app, "KOVA", "stderr", &format!("unknown service '{}', skipped", id));
            continue;
        };
        let existing = by_name.get(def.container_name.as_str()).copied();
        let result = start_one(app, def, existing, &mut state, &mut volumes).await;
        // Simpan setiap langkah: kegagalan service berikutnya tidak menghapus catatan.
        save_state(app, &state);
        if let Err(e) = result {
            emit(app, &def.id.to_uppercase(), "stderr", &e);
            failed.push(format!("{}: {}", def.name, e));
        }
    }

    if failed.is_empty() {
        Ok(())
    } else {
        Err(format!("Could not start {}", failed.join("; ")))
    }
}

async fn stop_names(app: &AppHandle, targets: Vec<(String, String)>) -> Result<(), String> {
    let mut failed = Vec::new();
    for (source, name) in targets {
        emit(app, &source, "stdout", &format!("wslc stop {}", name));
        if let Err(e) = run_streamed(app, &owned(&["stop", "-t", "30", &name]), &source, STOP_TIMEOUT).await {
            failed.push(format!("{}: {}", name, e));
        }
    }
    if failed.is_empty() {
        Ok(())
    } else {
        Err(format!("Could not stop {}", failed.join("; ")))
    }
}

pub async fn stop(app: &AppHandle, defs: &[ServiceDef], services: &[String]) -> Result<(), String> {
    let running: HashSet<String> = status()
        .await?
        .into_iter()
        .filter(|s| s.running)
        .map(|s| s.container_name)
        .collect();

    let targets = services
        .iter()
        .filter_map(|id| {
            let name = defs
                .iter()
                .find(|d| &d.id == id)
                .map(|d| d.container_name.clone())
                .unwrap_or_else(|| format!("servel_{}", id));
            running.contains(&name).then(|| (id.to_uppercase(), name))
        })
        .collect();
    stop_names(app, targets).await
}

/// Stop semua container `servel_*` yang running (urutan terbalik dari services.json).
/// Container tidak dihapus — lihat catatan modul.
pub async fn stop_all(app: &AppHandle, defs: &[ServiceDef]) -> Result<(), String> {
    let current = status().await?;
    let order: HashMap<&str, usize> =
        defs.iter().enumerate().map(|(i, d)| (d.container_name.as_str(), i)).collect();

    let mut running: Vec<&ServiceStatus> = current.iter().filter(|s| s.running).collect();
    running.sort_by_key(|s| std::cmp::Reverse(order.get(s.container_name.as_str()).copied().unwrap_or(0)));

    let targets = running
        .into_iter()
        .map(|s| (s.id.to_uppercase(), s.container_name.clone()))
        .collect();
    stop_names(app, targets).await
}

#[cfg(test)]
mod tests;
