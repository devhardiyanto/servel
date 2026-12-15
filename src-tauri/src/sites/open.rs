//! Start on open untuk popup tray dan menu tray (canvas NA3).
//!
//! Open di jendela utama menunggu port di frontend (`useProjectActions.open`).
//! Popup tray adalah jendela terpisah yang disembunyikan begitu kehilangan
//! fokus, dan webview yang tersembunyi bisa memperlambat timer JS. Karena itu
//! untuk tray penantiannya dijalankan di Rust: project (dan service profilnya)
//! dinyalakan, Kova menunggu port menjawab, baru browser dibuka. Gagal atau
//! terlalu lama: browser tidak dibuka dan alasannya ditulis ke Logs project.

use std::collections::HashSet;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::Serialize;
use tauri::{AppHandle, Emitter};

use super::process::SiteState;
use crate::commands::config::Project;

/// Batas tunggu port menjawab (sama dengan `OPEN_TIMEOUT_MS` di frontend).
pub const OPEN_TIMEOUT: Duration = Duration::from_secs(180);
/// Proses yang masih `stopped` selama ini setelah Start dianggap gagal mulai.
const STOPPED_GRACE: Duration = Duration::from_secs(3);
const POLL: Duration = Duration::from_millis(250);

/// Project yang sedang dinyalakan untuk Open dari tray. Dihapus = Cancel.
static OPENING: Mutex<Option<HashSet<String>>> = Mutex::new(None);

fn with_opening<T>(f: impl FnOnce(&mut HashSet<String>) -> T) -> T {
    let mut guard = OPENING.lock().unwrap_or_else(|e| e.into_inner());
    f(guard.get_or_insert_with(HashSet::new))
}

fn opening_list() -> Vec<String> {
    with_opening(|s| {
        let mut v: Vec<String> = s.iter().cloned().collect();
        v.sort();
        v
    })
}

/// UX-11: hasil Open dari tray untuk jendela utama (event `project-open-outcome`).
/// Kontrak sama dengan `OpenOutcome` di `src/utils/openOutcome.ts`.
#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct OpenOutcome {
    pub project_id: String,
    /// `services`, `server` atau `browser`: langkah yang gagal.
    pub stage: &'static str,
    pub cause: String,
    pub service: Option<super::open_services::ServiceFailure>,
}

/// Galat Open beserta langkahnya.
struct Failure {
    stage: &'static str,
    cause: String,
    service: Option<super::open_services::ServiceFailure>,
}

impl From<String> for Failure {
    fn from(cause: String) -> Self {
        Failure { stage: "server", cause, service: None }
    }
}

fn emit_opening(app: &AppHandle) {
    let _ = app.emit("site-opening-changed", opening_list());
}

/// Langkah penantian berikutnya menurut keadaan dev server.
#[derive(Debug, PartialEq, Eq)]
pub enum Step {
    Wait,
    Ready,
    /// Berhenti sendiri.
    Exited,
    /// Tidak pernah mulai.
    NotStarted,
    TimedOut,
    Unresponsive,
}

pub fn step(state: SiteState, elapsed: Duration) -> Step {
    match state {
        SiteState::Running => Step::Ready,
        SiteState::Unresponsive => Step::Unresponsive,
        SiteState::Exited => Step::Exited,
        SiteState::Stopped if elapsed > STOPPED_GRACE => Step::NotStarted,
        _ if elapsed > OPEN_TIMEOUT => Step::TimedOut,
        _ => Step::Wait,
    }
}

fn state_of(app: &AppHandle, id: &str) -> SiteState {
    super::process::snapshot(app)
        .into_iter()
        .find(|r| r.id == id)
        .map(|r| r.state)
        .unwrap_or(SiteState::Stopped)
}

fn unavailable(port: u16) -> String {
    format!("Readiness check failed. localhost:{port} is not answering. Check the command and port, then retry.")
}

async fn browse(app: &AppHandle, project: &Project, cancellable: bool) -> Result<bool, Failure> {
    browse_inner(app, project, cancellable).await.map_err(|cause| Failure { stage: "browser", cause, service: None })
}

async fn browse_inner(app: &AppHandle, project: &Project, cancellable: bool) -> Result<bool, String> {
    use tauri_plugin_opener::OpenerExt;
    // Running direkam saat port pertama kali siap, server bisa sudah berhenti menjawab.
    let ready = super::process::port_open(project.port).await;
    if cancellable && !with_opening(|s| s.contains(&project.id)) {
        return Ok(false);
    }
    if !ready || state_of(app, &project.id) != SiteState::Running {
        return Err(unavailable(project.port));
    }
    let url = format!("http://localhost:{}", project.port);
    app.opener().open_url(&url, None::<&str>)
        .map_err(|e| format!("could not open {}: {}", url, e))?;
    Ok(true)
}

/// Buka project di browser; yang berhenti dinyalakan dulu. `Ok(true)` =
/// browser dibuka, `Ok(false)` = sudah ditunggu di tempat lain atau dibatalkan.
pub async fn start_and_open(app: &AppHandle, project: &Project) -> Result<bool, String> {
    let id = project.id.clone();
    let state = state_of(app, &id);
    if state == SiteState::Unresponsive {
        return report(app, project, Err(unavailable(project.port).into()));
    }
    // CR-03: project yang sudah berjalan juga memakai klaim yang sama, supaya
    // Open dari tray dan jendela utama bersamaan tidak membuka browser dua kali.
    if !with_opening(|s| s.insert(id.clone())) {
        return Ok(false);
    }
    emit_opening(app);
    let result = match state {
        SiteState::Running => browse(app, project, false).await,
        _ => wait_and_open(app, project, state).await,
    };
    with_opening(|s| s.remove(&id));
    emit_opening(app);
    report(app, project, result)
}

/// Hasil Open: galat masuk log project dan event `project-open-outcome`.
fn report(app: &AppHandle, project: &Project, result: Result<bool, Failure>) -> Result<bool, String> {
    let id = project.id.clone();
    match result {
        Ok(opened) => Ok(opened),
        Err(f) => {
            crate::commands::util::emit_log_line(app, &project.name, &format!("[kova] {}", f.cause));
            let outcome = OpenOutcome { project_id: id, stage: f.stage, cause: f.cause.clone(), service: f.service };
            let _ = app.emit("project-open-outcome", outcome);
            Err(f.cause)
        }
    }
}

async fn wait_and_open(app: &AppHandle, project: &Project, state: SiteState) -> Result<bool, Failure> {
    if state != SiteState::Starting {
        // UX-08: service profil dulu; gagal = dev server dilewati.
        if let Some(service) = super::open_services::prepare(app, project).await {
            return Err(Failure { stage: "services", cause: service.cause.clone(), service: Some(service) });
        }
        if !with_opening(|s| s.contains(&project.id)) {
            return Ok(false);
        }
        super::start_with_services(app, project).await?;
    }
    let started = Instant::now();
    loop {
        tokio::time::sleep(POLL).await;
        if !with_opening(|s| s.contains(&project.id)) {
            return Ok(false);
        }
        match step(state_of(app, &project.id), started.elapsed()) {
            Step::Wait => continue,
            Step::Ready => return browse(app, project, true).await,
            Step::Unresponsive => return Err(unavailable(project.port).into()),
            Step::Exited | Step::NotStarted => {
                return Err(format!(
                    "{} stopped before localhost:{} answered, so the browser was not opened.",
                    project.name, project.port
                )
                .into())
            }
            Step::TimedOut => {
                return Err(format!(
                    "localhost:{} did not answer within {} seconds, so the browser was not opened.",
                    project.port,
                    OPEN_TIMEOUT.as_secs()
                )
                .into())
            }
        }
    }
}

/// Periksa ulang port sebelum membuka browser dari jendela utama.
#[tauri::command]
pub async fn site_port_ready(port: u16) -> bool {
    super::process::port_open(port).await
}

/// Popup tray: Open pada project (yang berhenti dinyalakan dulu).
#[tauri::command]
pub async fn site_open(app: AppHandle, project: Project) -> Result<bool, String> {
    start_and_open(&app, &project).await
}

/// Cancel: berhenti menunggu dan hentikan dev server yang baru dinyalakan.
/// Service profil tetap menyala, sama dengan Cancel di jendela utama.
#[tauri::command]
pub async fn site_open_cancel(app: AppHandle, id: String) -> Result<(), String> {
    if !with_opening(|s| s.remove(&id)) {
        return Ok(());
    }
    emit_opening(&app);
    super::stop_project(&app, &id).await
}

/// UX-11: Open di jendela utama memakai daftar yang sama dengan tray, supaya
/// klik dari dua tempat tidak menyalakan atau membuka browser dua kali.
/// `false` = project sedang dibuka di tempat lain.
#[tauri::command]
pub fn site_open_claim(app: AppHandle, id: String) -> bool {
    let claimed = with_opening(|s| s.insert(id));
    if claimed {
        emit_opening(&app);
    }
    claimed
}

/// Lepas klaim jendela utama (selesai, gagal atau dibatalkan).
#[tauri::command]
pub fn site_open_release(app: AppHandle, id: String) {
    if with_opening(|s| s.remove(&id)) {
        emit_opening(&app);
    }
}

/// Project yang sedang ditunggu (popup dibuka ulang di tengah penantian).
#[tauri::command]
pub fn sites_opening() -> Vec<String> {
    opening_list()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn waits_for_the_port_then_opens() {
        let s = Duration::from_secs;
        assert_eq!(step(SiteState::Starting, s(4)), Step::Wait);
        assert_eq!(step(SiteState::Unresponsive, s(60)), Step::Unresponsive, "jangan membuka browser saat server tidak menjawab");
        assert_eq!(step(SiteState::Running, s(1)), Step::Ready);
        assert_eq!(step(SiteState::Exited, s(1)), Step::Exited);
        // Event status pertama bisa datang sedikit setelah Start.
        assert_eq!(step(SiteState::Stopped, s(1)), Step::Wait);
        assert_eq!(step(SiteState::Stopped, s(4)), Step::NotStarted);
        assert_eq!(step(SiteState::Starting, s(181)), Step::TimedOut);
    }

    #[tokio::test]
    async fn periksa_ulang_port_sebelum_membuka_browser() {
        let listener = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        assert!(site_port_ready(port).await);
        drop(listener);
        assert!(!site_port_ready(port).await);
        assert!(unavailable(port).contains(&format!("localhost:{port}")));
    }

    #[test]
    fn one_wait_per_project() {
        assert!(with_opening(|s| s.insert("acme-shop-test".into())));
        assert!(!with_opening(|s| s.insert("acme-shop-test".into())), "klik kedua tidak menyalakan lagi");
        assert!(opening_list().contains(&"acme-shop-test".to_string()));
        assert!(with_opening(|s| s.remove("acme-shop-test")));
    }
}
