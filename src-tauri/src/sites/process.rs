//! Menjalankan dan menghentikan dev server tiap site.
//!
//! - Perintah dijalankan lewat shell (`cmd /S /C` di Windows, `sh -c` di
//!   Unix) di folder project, supaya `npm run dev -- --port N` dan sejenisnya
//!   bekerja apa adanya.
//! - Bila mise terpasang, environment hasil `mise env --json` di folder itu
//!   dipakai, jadi PHP/Node/Go mengikuti `mise.toml` project.
//! - Stop mematikan seluruh pohon proses (`taskkill /T` / process group),
//!   karena `npm` → `node` → `vite` adalah tiga proses.

use crate::commands::util::LockExt;
use serde::Serialize;
use std::collections::HashMap;
use std::net::{Ipv4Addr, Ipv6Addr, SocketAddr};
use std::path::Path;
use std::process::Stdio;
use std::sync::Mutex;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager, Runtime};
use tokio::io::{AsyncBufReadExt, BufReader};

use super::detect::render_command;
use crate::commands::config::Project;
use crate::commands::util::silent_command;

mod launch;
mod output;
mod platform;
mod readiness;

pub use launch::start;
pub use output::{line_level, strip_ansi};
pub(crate) use output::emit_log;
pub use platform::{cleanup_leftovers, init_records};
pub(crate) use platform::{is_unc, kill_tree, process_started, shell_command, track_pid, untrack_pid};
#[cfg(target_os = "windows")]
pub(crate) use platform::job;
pub use readiness::{port_bindable, port_free, port_open};

/// ENV untuk Terminal here: sama dengan Start, tanpa variabel tampilan log.
pub fn terminal_env(site: &Project) -> Vec<(String, String)> {
    let mut out = vec![
        ("PORT".to_string(), site.port.to_string()),
        ("SERVER_PORT".to_string(), site.port.to_string()),
        ("SERVER_HOST".to_string(), "127.0.0.1".to_string()),
    ];
    for (k, v) in site.effective_env() {
        out.retain(|(x, _)| *x != k);
        out.push((k, v));
    }
    out
}

#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum SiteState {
    Stopped,
    Starting,
    Running,
    /// Proses hidup, tetapi port belum menerima koneksi setelah batas waktu.
    Unresponsive,
    /// Proses berhenti sendiri (crash atau selesai).
    Exited,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SiteRuntime {
    pub id: String,
    pub state: SiteState,
    pub exit_code: Option<i32>,
    /// Baris output terakhir sebelum proses berhenti.
    pub last_line: Option<String>,
    /// Environment yang dipakai saat proses ini dimulai. `None` =
    /// Default. Dipakai UI untuk "Restart to use …".
    pub env_name: Option<String>,
    /// Port terakhir yang dicetak app di output (`http://localhost:3000`,
    /// `listening on :8080`). UI membandingkannya dengan port project.
    pub printed_port: Option<u16>,
}

struct Entry {
    pid: Option<u32>,
    state: SiteState,
    exit_code: Option<i32>,
    last_line: Option<String>,
    /// Stop diminta pengguna → exit berikutnya adalah `Stopped`, bukan `Exited`.
    stopping: bool,
    /// Membedakan start lama dan baru untuk site yang sama.
    generation: u64,
    env_name: Option<String>,
    /// Project WSL: (distro, PGID) proses di dalam distro, untuk Stop.
    wsl_group: Option<(String, u32)>,
    printed_port: Option<u16>,
}

#[derive(Default)]
pub struct SiteProcs {
    entries: Mutex<HashMap<String, Entry>>,
    counter: Mutex<u64>,
    /// Catatan dev server yang sedang jalan, disimpan ke disk supaya sisa
    /// dari sesi yang mati paksa bisa dibersihkan saat Kova dibuka lagi.
    /// `None` = tidak disimpan (mis. di unit test).
    records_path: Mutex<Option<std::path::PathBuf>>,
    records: Mutex<HashMap<String, Record>>,
    /// Id yang sedang di tengah `start`, sebelum entrinya ada. Mencegah dua
    /// start bersamaan (dobel klik tray, UI + CLI) menjalankan dua proses.
    starting: Mutex<std::collections::HashSet<String>>,
}

/// Lepas reservasi `starting` saat `start` selesai, berhasil atau gagal.
struct StartingGuard<'a> {
    procs: &'a SiteProcs,
    id: String,
}

impl Drop for StartingGuard<'_> {
    fn drop(&mut self) {
        self.procs.starting.lock_or_recover().remove(&self.id);
    }
}

/// Dev server yang sedang jalan. `started` = waktu mulai proses menurut OS,
/// untuk memastikan PID belum dipakai ulang proses lain sebelum dimatikan.
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq)]
pub struct Record {
    pub pid: u32,
    pub started: String,
}

impl SiteProcs {
    fn snapshot(&self) -> Vec<SiteRuntime> {
        let map = self.entries.lock_or_recover();
        let mut out: Vec<SiteRuntime> = map
            .iter()
            .map(|(id, e)| SiteRuntime {
                id: id.clone(),
                state: e.state,
                exit_code: e.exit_code,
                last_line: e.last_line.clone(),
                env_name: e.env_name.clone(),
                printed_port: e.printed_port,
            })
            .collect();
        out.sort_by(|a, b| a.id.cmp(&b.id));
        out
    }

    fn is_active(&self, id: &str) -> bool {
        self.entries
            .lock_or_recover()
            .get(id)
            .is_some_and(|e| matches!(e.state, SiteState::Starting | SiteState::Running | SiteState::Unresponsive))
    }
}

fn emit_status<R: Runtime>(app: &AppHandle<R>) {
    let procs = app.state::<SiteProcs>();
    let _ = app.emit("site-status-changed", procs.snapshot());
}

pub fn validate(site: &Project) -> Result<(), String> {
    if site.path.trim().is_empty() {
        return Err("the project folder is not chosen yet".to_string());
    }
    if !Path::new(&site.path).is_dir() {
        return Err(format!("folder not found: {}", site.path));
    }
    if site.command.trim().is_empty() && site.run_mode.is_command() {
        return Err("the command is empty".to_string());
    }
    if site.port < 1024 {
        return Err("port must be 1024–65535".to_string());
    }
    for (key, value) in &site.env {
        validate_env(key, value)?;
    }
    for e in &site.envs {
        for (key, value) in &e.vars {
            validate_env(key, value).map_err(|err| format!("{} ({})", err, e.name))?;
        }
    }
    Ok(())
}

/// Nama variabel: tanpa spasi, `=`, atau NUL. `PORT` milik Kova (port site).
pub fn validate_env(key: &str, value: &str) -> Result<(), String> {
    if key.is_empty() || key.chars().any(|c| c == '=' || c == '\0' || c.is_whitespace()) {
        return Err(format!("environment variable name is not valid: \"{}\"", key));
    }
    if key.eq_ignore_ascii_case("PORT") {
        return Err("PORT is set in the Port field, not in Environment".to_string());
    }
    if value.contains('\0') {
        return Err(format!("the value of {} contains a NUL character", key));
    }
    Ok(())
}

pub async fn stop<R: Runtime>(app: &AppHandle<R>, id: &str) -> Result<(), String> {
    let procs = app.state::<SiteProcs>();
    let target = {
        let mut map = procs.entries.lock_or_recover();
        match map.get_mut(id) {
            Some(e) if e.pid.is_some() => {
                e.stopping = true;
                e.pid.map(|p| (p, e.wsl_group.clone()))
            }
            _ => None,
        }
    };
    if let Some((pid, group)) = target {
        stop_one(app, id, pid, group).await;
    }
    Ok(())
}

/// Hentikan satu dev server. Di WSL, grup proses di distro diberi TERM dulu
/// (dev server sempat menutup port), lalu KILL bila belum selesai dalam 5 dtk.
/// `wsl.exe` di Windows dimatikan terakhir.
async fn stop_one<R: Runtime>(app: &AppHandle<R>, id: &str, pid: u32, group: Option<(String, u32)>) {
    if let Some((distro, pgid)) = &group {
        crate::wsl::kill_group(distro, *pgid, "TERM").await;
        let procs = app.state::<SiteProcs>();
        let deadline = tokio::time::Instant::now() + Duration::from_secs(5);
        while procs.entries.lock_or_recover().get(id).is_some_and(|e| e.pid == Some(pid)) {
            if tokio::time::Instant::now() >= deadline {
                crate::wsl::kill_group(distro, *pgid, "KILL").await;
                break;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    }
    kill_tree(pid).await;
}

/// Stop lalu start lagi. Menunggu proses lama benar-benar selesai dan port
/// bebas, supaya start baru tidak ditolak dengan "port sedang dipakai".
pub async fn restart<R: Runtime>(app: &AppHandle<R>, site: &Project) -> Result<(), String> {
    validate(site)?;
    stop(app, &site.id).await?;
    let procs = app.state::<SiteProcs>();
    let deadline = tokio::time::Instant::now() + Duration::from_secs(15);
    while procs.is_active(&site.id) || !port_free(site.port).await {
        if tokio::time::Instant::now() >= deadline {
            return Err(format!(
                "{} has not stopped after 15 s; port {} is still in use",
                site.name, site.port
            ));
        }
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
    start(app, site).await
}

/// Hentikan semua dev server (dipanggil saat Kova keluar).
pub async fn stop_all<R: Runtime>(app: &AppHandle<R>) {
    let workers_app = app.clone();
    let workers = tauri::async_runtime::spawn(async move { super::workers::stop_everything(&workers_app).await });
    let procs = app.state::<SiteProcs>();
    let targets: Vec<_> = {
        let mut map = procs.entries.lock_or_recover();
        map.iter_mut()
            .filter_map(|(id, e)| {
                e.stopping = true;
                e.pid.map(|p| (id.clone(), p, e.wsl_group.clone()))
            })
            .collect()
    };
    // Semua sekaligus: tiap project WSL bisa menunggu sampai 5 dtk.
    let handles: Vec<_> = targets
        .into_iter()
        .map(|(id, pid, group)| {
            let app = app.clone();
            tauri::async_runtime::spawn(async move { stop_one(&app, &id, pid, group).await })
        })
        .collect();
    for h in handles {
        let _ = h.await;
    }
    let _ = workers.await;
    // Tunggu proses benar-benar selesai (maks 10 dtk), supaya port dan drive
    // sementara sudah lepas sebelum Kova keluar atau installer berjalan.
    let deadline = tokio::time::Instant::now() + Duration::from_secs(10);
    while procs.entries.lock_or_recover().values().any(|e| e.pid.is_some()) {
        if tokio::time::Instant::now() >= deadline {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

/// Hapus catatan site yang sudah tidak berjalan (mis. setelah site dihapus).
pub fn forget<R: Runtime>(app: &AppHandle<R>, id: &str) {
    let procs = app.state::<SiteProcs>();
    let mut map = procs.entries.lock_or_recover();
    if map.get(id).is_some_and(|e| e.pid.is_none()) {
        map.remove(id);
    }
}

pub fn snapshot<R: Runtime>(app: &AppHandle<R>) -> Vec<SiteRuntime> {
    app.state::<SiteProcs>().snapshot()
}

/// PID akar dev server yang sedang hidup, untuk menghitung RAM project.
pub fn running_pids<R: Runtime>(app: &AppHandle<R>) -> Vec<u32> {
    let mut pids: Vec<u32> = app.state::<SiteProcs>().entries.lock_or_recover().values().filter_map(|e| e.pid).collect();
    pids.extend(super::workers::running_pids(app));
    pids
}

/// Pid dev server dan proses pendamping milik project-project ini.
pub fn pids_of<R: Runtime>(app: &AppHandle<R>, ids: &[String]) -> Vec<u32> {
    let mut pids: Vec<u32> = app.state::<SiteProcs>().entries.lock_or_recover().iter().filter(|(id, _)| ids.contains(id)).filter_map(|(_, e)| e.pid).collect();
    pids.extend(super::workers::pids_of(app, ids));
    pids
}

#[cfg(test)]
mod tests;
