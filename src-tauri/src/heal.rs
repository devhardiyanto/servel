//! Self-healing: dev server project atau container service yang berhenti
//! sendiri dinyalakan lagi otomatis, paling banyak [`MAX_RESTARTS`] kali dalam
//! [`WINDOW`]. Lewat batas itu Kova berhenti mencoba supaya tidak berputar
//! terus, dan memberi tahu pengguna. Hitungan direset saat pengguna sendiri
//! menekan Start.
//!
//! Kunci: `project:<id>` atau `service:<id>`.

use serde::Serialize;
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};
use tauri::{Emitter, Runtime};

use crate::commands::util::LockExt;

pub const MAX_RESTARTS: usize = 3;
pub const WINDOW: Duration = Duration::from_secs(300);
/// Jeda sebelum menyalakan lagi: memberi waktu port dan file lock dilepas.
pub const DELAY: Duration = Duration::from_secs(2);

fn crashes() -> &'static Mutex<HashMap<String, Vec<Instant>>> {
    static CRASHES: OnceLock<Mutex<HashMap<String, Vec<Instant>>>> = OnceLock::new();
    CRASHES.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Hasil satu crash.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Decision {
    /// Nyalakan lagi; isinya restart ke-berapa dalam jendela waktu (1-based).
    Restart(usize),
    /// Sudah [`MAX_RESTARTS`] kali; jumlah crash dalam jendela waktu.
    GiveUp(usize),
}

/// Catat crash pada `now` dan putuskan. Crash yang lebih tua dari [`WINDOW`]
/// dibuang dulu.
pub fn decide(times: &mut Vec<Instant>, now: Instant) -> Decision {
    times.retain(|t| now.duration_since(*t) < WINDOW);
    times.push(now);
    if times.len() > MAX_RESTARTS {
        Decision::GiveUp(times.len())
    } else {
        Decision::Restart(times.len())
    }
}

pub fn record(key: &str) -> Decision {
    let mut map = crashes().lock_or_recover();
    decide(map.entry(key.to_string()).or_default(), Instant::now())
}

/// Pengguna menyalakan sendiri: mulai hitungan dari nol.
pub fn reset(key: &str) {
    crashes().lock_or_recover().remove(key);
}

pub fn project_key(id: &str) -> String {
    format!("project:{id}")
}

pub fn service_key(id: &str) -> String {
    format!("service:{id}")
}

/// Event `auto-restart` untuk toast di UI.
#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct AutoRestart {
    /// `project` atau `service`.
    pub kind: &'static str,
    pub id: String,
    pub name: String,
    /// Restart ke-berapa (1-based); 0 bila menyerah.
    pub attempt: usize,
    pub max: usize,
    pub gave_up: bool,
    /// UX-09: restart otomatis yang sudah dicoba dalam jendela ini.
    pub attempts: usize,
    /// Container dihapus dari luar Kova, bukan mati sendiri.
    pub removed: bool,
    /// Penyebab terakhir yang aman ditampilkan (bukan keluaran proses).
    pub last_error: Option<String>,
}

/// Jumlah restart otomatis yang sudah dicoba saat keputusan `d` diambil.
pub fn attempts(d: Decision) -> usize {
    match d {
        Decision::Restart(n) => n.saturating_sub(1),
        Decision::GiveUp(n) => n.saturating_sub(1),
    }
}

/// Kalimat penyebab dari kode keluar; tidak menyalin keluaran proses.
pub fn exit_cause(code: Option<i32>) -> Option<String> {
    code.map(|c| format!("the process exited with code {c}"))
}

pub fn emit<R: Runtime>(app: &tauri::AppHandle<R>, ev: AutoRestart) {
    let _ = app.emit("auto-restart", ev);
}

/// Baris log `[kova]` untuk keputusan ini.
pub fn log_line(d: Decision) -> String {
    match d {
        Decision::Restart(n) => format!(
            "[kova] crash detected, restarting automatically ({n} of {MAX_RESTARTS} in {} min)",
            WINDOW.as_secs() / 60
        ),
        Decision::GiveUp(n) => format!(
            "[kova] crashed {n} times in {} min, not restarting. Start it yourself to try again.",
            WINDOW.as_secs() / 60
        ),
    }
}

/// Baris log `[kova]` untuk service; container yang hilang tidak disebut crash.
fn service_log_line(d: Decision, removed: bool) -> String {
    match d {
        Decision::Restart(_) if removed => "[kova] the container was removed outside Kova; creating it again".into(),
        _ => log_line(d),
    }
}

/// Service berhenti tanpa diminta: nyalakan lagi bila diizinkan. Dipanggil
/// dari loop status service; restart berjalan di task sendiri. `removed` =
/// container-nya tidak ada lagi (mis. dihapus lewat terminal).
pub fn service_down(app: &tauri::AppHandle, id: &str, name: &str, removed: bool) {
    let enabled = {
        use tauri::Manager;
        app.try_state::<Mutex<crate::commands::config::ConfigState>>()
            .and_then(|s| s.lock().ok().map(|c| !c.service_no_restart.iter().any(|x| x == id)))
            .unwrap_or(true)
    };
    if !enabled {
        crate::notify::service_stopped(app, name);
        return;
    }
    let d = record(&service_key(id));
    // Sumber log service = id huruf besar (sama dengan `runtime::follow`),
    // supaya baris [kova] muncul di tab service itu di Logs.
    let source = id.to_uppercase();
    crate::commands::util::emit_log_line(app, &source, &service_log_line(d, removed));
    match d {
        Decision::GiveUp(_) => {
            crate::notify::gave_up(app, name);
            emit(app, AutoRestart { kind: "service", id: id.into(), name: name.into(), attempt: 0, max: MAX_RESTARTS, gave_up: true, attempts: attempts(d), removed, last_error: Some(if removed { "the container was removed" } else { "the container stopped" }.into()) });
        }
        Decision::Restart(n) => {
            if removed {
                crate::notify::recreated(app, name);
            } else {
                crate::notify::restarted(app, name, n);
            }
            emit(app, AutoRestart { kind: "service", id: id.into(), name: name.into(), attempt: n, max: MAX_RESTARTS, gave_up: false, attempts: attempts(d), removed, last_error: None });
            let app = app.clone();
            let id = id.to_string();
            tauri::async_runtime::spawn(async move {
                tokio::time::sleep(DELAY).await;
                let started = Instant::now();
                let result = match crate::commands::services::load_services_internal(&app).await {
                    Ok(defs) => crate::runtime::start(&app, &defs, std::slice::from_ref(&id)).await,
                    Err(e) => Err(e),
                };
                let msg = match result {
                    Ok(()) => format!("[kova] back up after {:.1} s", (started.elapsed() + DELAY).as_secs_f32()),
                    Err(e) => format!("[kova] could not restart: {e}"),
                };
                crate::commands::util::emit_log_line(&app, &id.to_uppercase(), &msg);
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn three_restarts_then_give_up() {
        let t0 = Instant::now();
        let mut v = Vec::new();
        assert_eq!(decide(&mut v, t0), Decision::Restart(1));
        assert_eq!(decide(&mut v, t0 + Duration::from_secs(10)), Decision::Restart(2));
        assert_eq!(decide(&mut v, t0 + Duration::from_secs(20)), Decision::Restart(3));
        assert_eq!(decide(&mut v, t0 + Duration::from_secs(30)), Decision::GiveUp(4));
    }

    #[test]
    fn old_crashes_fall_out_of_the_window() {
        let t0 = Instant::now();
        let mut v = Vec::new();
        for i in 0..3 {
            decide(&mut v, t0 + Duration::from_secs(i));
        }
        assert_eq!(decide(&mut v, t0 + WINDOW + Duration::from_secs(5)), Decision::Restart(1));
    }

    #[test]
    fn reset_starts_over() {
        let k = project_key("heal-test");
        for _ in 0..MAX_RESTARTS {
            record(&k);
        }
        assert!(matches!(record(&k), Decision::GiveUp(_)));
        reset(&k);
        assert_eq!(record(&k), Decision::Restart(1));
    }

    #[test]
    fn attempts_counts_restarts_not_crashes() {
        assert_eq!(attempts(Decision::Restart(1)), 0);
        assert_eq!(attempts(Decision::GiveUp(MAX_RESTARTS + 1)), MAX_RESTARTS);
        assert_eq!(exit_cause(Some(1)).as_deref(), Some("the process exited with code 1"));
        assert_eq!(exit_cause(None), None);
    }

    #[test]
    fn a_removed_container_is_not_called_a_crash() {
        assert!(!service_log_line(Decision::Restart(1), true).contains("crash"));
        assert_eq!(service_log_line(Decision::Restart(1), false), log_line(Decision::Restart(1)));
        assert_eq!(service_log_line(Decision::GiveUp(4), true), log_line(Decision::GiveUp(4)));
    }

    #[test]
    fn log_line_names_the_count() {
        assert_eq!(log_line(Decision::Restart(1)), "[kova] crash detected, restarting automatically (1 of 3 in 5 min)");
        assert!(log_line(Decision::GiveUp(4)).starts_with("[kova] crashed 4 times in 5 min"));
    }
}
