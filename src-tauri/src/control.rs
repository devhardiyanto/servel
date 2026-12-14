//! Kanal kontrol lokal untuk CLI `kova`: start/stop/restart project
//! lewat aplikasi yang sedang berjalan.
//!
//! Dev server adalah proses anak aplikasi (log, status, job object), jadi CLI
//! tidak menjalankannya sendiri; ia meminta aplikasi melakukannya.
//!
//! - Aplikasi mendengarkan di `127.0.0.1:<port acak>` dan menulis
//!   `control.json` (`port`, `token`, `pid`) ke folder data aplikasi.
//! - Satu koneksi = satu baris permintaan `<token> <aksi> [nama project]`,
//!   dibalas satu baris JSON `{ ok, message, projects }`.
//! - `<token> plain <aksi> ...` dibalas teks baris-per-baris (lihat
//!   [`to_plain`]) untuk CLI shell di macOS/Linux, dan aksi service
//!   `up [id...]`, `down [id...]`, `services`.
//! - Token acak per sesi; hanya proses yang bisa membaca folder data pengguna
//!   yang bisa memerintah. Tidak ada aksi selain yang sudah ada di UI.

use serde::Serialize;
use std::time::Duration;
use tauri::{AppHandle, Manager};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};

use crate::commands::config::{load_config, Project};
use crate::sites::process::{self, SiteState};

const MAX_LINE: usize = 1024;

mod protocol;
mod instance;

use protocol::*;
pub use instance::{forget, forward_url, hand_off_to_running_instance};

/// Cari project dari nama (tanpa beda huruf besar/kecil) atau id. Nama yang
/// dipakai lebih dari satu project ditolak supaya tidak salah sasaran.
pub fn find_project<'a>(projects: &'a [Project], target: &str) -> Result<&'a Project, String> {
    if let Some(p) = projects.iter().find(|p| p.id == target) {
        return Ok(p);
    }
    let hits: Vec<&Project> = projects.iter().filter(|p| p.name.eq_ignore_ascii_case(target)).collect();
    match hits.len() {
        0 => Err(format!("no project named \"{}\"", target)),
        1 => Ok(hits[0]),
        n => Err(format!("{} projects are named \"{}\"; rename one of them", n, target)),
    }
}

fn statuses(app: &AppHandle, projects: &[Project]) -> Vec<ProjectStatus> {
    let runtime = process::snapshot(app);
    projects
        .iter()
        .filter(|p| !p.command.trim().is_empty())
        .map(|p| {
            let rt = runtime.iter().find(|r| r.id == p.id);
            ProjectStatus {
                name: p.name.clone(),
                state: rt.map(|r| r.state).unwrap_or(SiteState::Stopped),
                port: p.port,
                exit_code: rt.and_then(|r| r.exit_code),
            }
        })
        .collect()
}

async fn service_rows() -> Result<Vec<ServiceRow>, String> {
    let mut rows: Vec<ServiceRow> = crate::runtime::status()
        .await?
        .into_iter()
        .map(|s| ServiceRow { id: s.id, state: s.state, image: String::new(), ports: String::new() })
        .collect();
    rows.sort_by(|a, b| a.id.cmp(&b.id));
    Ok(rows)
}

/// Id service dari `target`; id yang tidak dikenal ditolak dengan daftar yang ada.
pub fn service_ids(target: &str, known: &[String]) -> Result<Vec<String>, String> {
    let ids: Vec<String> = target.split_whitespace().map(|s| s.to_ascii_lowercase()).collect();
    if let Some(bad) = ids.iter().find(|id| !known.contains(id)) {
        return Err(format!("no service named \"{}\" (available: {})", bad, known.join(", ")));
    }
    Ok(ids)
}

/// Baris `list` dari definisi service. Tidak menyentuh engine container,
/// jadi tetap menjawab saat Docker mati.
pub fn catalog_rows(defs: &[crate::commands::services::ServiceDef]) -> Vec<ServiceRow> {
    defs.iter()
        .map(|d| ServiceRow {
            id: d.id.clone(),
            state: String::new(),
            image: d.image.clone(),
            ports: d.ports.iter().map(|p| format!("{}->{}", p.host, p.container)).collect::<Vec<_>>().join(", "),
        })
        .collect()
}

async fn handle_services(app: &AppHandle, req: &Request) -> Result<Response, String> {
    use crate::commands::services::{services_start, services_stop, services_stop_all};
    if req.action == Action::Catalog {
        let defs = crate::commands::services::load_services(app.clone()).await?;
        return Ok(Response { ok: true, message: String::new(), projects: Vec::new(), services: catalog_rows(&defs) });
    }
    let message = match req.action {
        Action::Services => String::new(),
        Action::Up | Action::Down => {
            let defs = crate::commands::services::load_services(app.clone()).await?;
            let known: Vec<String> = defs.iter().map(|d| d.id.clone()).collect();
            let mut ids = service_ids(&req.target, &known)?;
            if req.action == Action::Up {
                if ids.is_empty() {
                    ids = load_config(app)?.selected_service_ids;
                }
                if ids.is_empty() {
                    return Err("no services are selected in Kova; name them: kova up mysql redis".to_string());
                }
                services_start(app.clone(), ids.clone()).await?;
                format!("started {}", ids.join(", "))
            } else if ids.is_empty() {
                services_stop_all(app.clone()).await?;
                "stopped every service".to_string()
            } else {
                services_stop(app.clone(), ids.clone()).await?;
                format!("stopped {}", ids.join(", "))
            }
        }
        _ => unreachable!("handle_services is only called for service actions"),
    };
    Ok(Response { ok: true, message, projects: Vec::new(), services: service_rows().await? })
}

async fn handle(app: &AppHandle, req: &Request) -> Response {
    if req.action == Action::OpenUrl {
        // Penolakan ditampilkan di jendela Kova; pengirim cukup tahu pesannya sampai.
        let message = match crate::deeplink::handle(app, &req.target).await {
            Ok(()) => "opened".to_string(),
            Err(e) => e,
        };
        return Response { ok: true, message, projects: Vec::new(), services: Vec::new() };
    }
    if req.action == Action::Show {
        if let Some(w) = app.get_webview_window("main") {
            let _ = w.unminimize();
            let _ = w.show();
            let _ = w.set_focus();
        }
        return Response { ok: true, message: "shown".to_string(), projects: Vec::new(), services: Vec::new() };
    }
    if matches!(req.action, Action::Up | Action::Down | Action::Services | Action::Catalog) {
        return handle_services(app, req).await.unwrap_or_else(Response::fail);
    }
    let cfg = match load_config(app) {
        Ok(c) => c,
        Err(e) => return Response::fail(e),
    };
    if req.action == Action::Status && req.target.is_empty() {
        return Response { ok: true, message: String::new(), projects: statuses(app, &cfg.projects), services: Vec::new() };
    }
    let project = match find_project(&cfg.projects, &req.target) {
        Ok(p) => p.clone(),
        Err(e) => return Response::fail(e),
    };
    let result = match req.action {
        Action::Start => crate::sites::start_with_services(app, &project).await.map(|_| "started"),
        Action::Restart => crate::sites::restart_with_services(app, &project).await.map(|_| "restarted"),
        Action::Stop => crate::sites::stop_project(app, &project.id).await.map(|_| "stopped"),
        _ => Ok(""),
    };
    match result {
        Ok(what) => Response {
            ok: true,
            message: if what.is_empty() { String::new() } else { format!("{} {}", project.name, what) },
            projects: statuses(app, std::slice::from_ref(&project)),
            services: Vec::new(),
        },
        Err(e) => Response::fail(format!("{}: {}", project.name, e)),
    }
}

/// Parse lalu jalankan; mengembalikan balasan dan apakah klien minta teks.
async fn respond(app: &AppHandle, line: &str, token: &str) -> (Response, bool) {
    match parse_request(line, token) {
        Ok(req) => (handle(app, &req).await, req.plain),
        Err(e) => (Response::fail(e), false),
    }
}

fn new_token() -> Result<String, String> {
    let mut buf = [0u8; 24];
    getrandom::getrandom(&mut buf).map_err(|e| format!("could not create a token: {}", e))?;
    Ok(buf.iter().map(|b| format!("{:02x}", b)).collect())
}

/// Mulai mendengarkan dan tulis `control.json`. Gagal di sini tidak
/// menghalangi aplikasi; hanya CLI project yang tidak tersedia.
pub fn start(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        if let Err(e) = serve(app).await {
            eprintln!("[control] {}", e);
        }
    });
}

async fn serve(app: AppHandle) -> Result<(), String> {
    let dir = app.path().app_data_dir().map_err(|e| e.to_string())?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let token = new_token()?;
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", 0)).await.map_err(|e| e.to_string())?;
    let port = listener.local_addr().map_err(|e| e.to_string())?.port();
    let info = serde_json::json!({ "port": port, "token": token, "pid": std::process::id() });
    // Token kontrol: hanya pemilik akun yang boleh membacanya (0600 di Unix).
    crate::commands::compose::write_private(&dir.join("control.json"), &info.to_string())?;

    loop {
        let Ok((stream, _)) = listener.accept().await else { continue };
        let app = app.clone();
        let token = token.clone();
        tauri::async_runtime::spawn(async move {
            answer(stream, |line| async move { respond(&app, &line, &token).await }).await;
        });
    }
}

/// Baca satu baris permintaan (dibatasi panjang dan waktunya), balas satu
/// baris JSON (atau teks bila diminta), lalu tutup koneksi.
async fn answer<F, Fut>(stream: tokio::net::TcpStream, respond: F)
where
    F: FnOnce(String) -> Fut,
    Fut: std::future::Future<Output = (Response, bool)>,
{
    let (read, mut write) = stream.into_split();
    let mut line = String::new();
    let mut reader = BufReader::new(read).take(MAX_LINE as u64);
    let got = tokio::time::timeout(Duration::from_secs(5), reader.read_line(&mut line)).await;
    let (response, plain) = match got {
        Ok(Ok(n)) if n > 0 => respond(line).await,
        _ => (Response::fail("empty request".to_string()), false),
    };
    let out = if plain {
        to_plain(&response)
    } else {
        let mut json = serde_json::to_string(&response).unwrap_or_else(|_| "{\"ok\":false}".to_string());
        json.push('\n');
        json
    };
    let _ = write.write_all(out.as_bytes()).await;
    let _ = write.shutdown().await;
}

#[cfg(test)]
mod tests;
