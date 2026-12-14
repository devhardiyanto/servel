//! UX-08 · langkah pertama Open: service profil project.
//!
//! Start biasa menyalakan service profil di latar belakang dan tidak menunggu.
//! Open berbeda: browser hanya dibuka bila semua langkah berhasil, jadi service
//! dinyalakan dan ditunggu lebih dulu. Port service yang dipakai program lain
//! dilaporkan beserta port bebas terdekat (diperiksa saat itu), tetapi Kova
//! tidak mengubah port atau env sendiri; pengguna memilih lewat Change port.
//! Pesan galat tidak menyalin keluaran engine (bisa memuat env atau perintah).

use std::collections::HashSet;

use serde::Serialize;
use tauri::AppHandle;

use super::process::port_bindable;
use crate::commands::config::{load_config, Project};
use crate::commands::services::{load_services_internal, probe_host_port, services_status_internal, ServiceDef};

/// Service yang menghentikan Open. Kontrak sama dengan `OpenServiceFailure` di
/// `src/utils/openOutcome.ts`.
#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ServiceFailure {
    pub service_id: String,
    pub service_name: String,
    /// Port di PC yang bentrok; `None` bila gagal karena hal lain.
    pub port: Option<u16>,
    /// Port bebas terdekat, diperiksa saat Open gagal.
    pub suggestion: Option<u16>,
    /// Kalimat aman untuk UI.
    pub cause: String,
}

fn host_port(def: &ServiceDef) -> Option<u16> {
    def.ports.first().and_then(|p| p.host.parse().ok())
}

/// Port service pertama yang dipakai program lain. Service yang sudah running
/// memegang port-nya sendiri, jadi dilewati.
pub fn first_conflict(
    defs: &[ServiceDef],
    ids: &[String],
    running: &HashSet<String>,
    busy: impl Fn(u16) -> bool,
    bindable: impl Fn(u16) -> bool,
) -> Option<ServiceFailure> {
    let taken: HashSet<u16> = defs.iter().filter_map(host_port).collect();
    for id in ids.iter().filter(|id| !running.contains(*id)) {
        let Some(def) = defs.iter().find(|d| &d.id == id) else { continue };
        let Some(port) = host_port(def) else { continue };
        if busy(port) {
            let suggestion = super::detect::pick_port(port.saturating_add(1).max(1024), &taken, &bindable);
            return Some(ServiceFailure {
                service_id: def.id.clone(),
                service_name: def.name.clone(),
                port: Some(port),
                suggestion,
                cause: format!("{} could not start. Port {} is in use.", def.name, port),
            });
        }
    }
    None
}

/// Kalimat aman untuk kegagalan engine selain bentrok port.
pub fn start_failure(def_name: &str, service_id: &str, engine_error: &str) -> ServiceFailure {
    let lower = engine_error.to_lowercase();
    let port_hint = lower.contains("address already in use") || lower.contains("port is already allocated");
    let cause = if port_hint {
        format!("{} could not start. Its port is in use.", def_name)
    } else {
        format!("{} could not start. View log shows what the container engine reported.", def_name)
    };
    ServiceFailure { service_id: service_id.to_string(), service_name: def_name.to_string(), port: None, suggestion: None, cause }
}

/// Nyalakan service profil `project` dan tunggu engine selesai. `None` = siap
/// atau tidak ada service; `Some` = langkah service gagal, dev server dilewati.
pub async fn prepare(app: &AppHandle, project: &Project) -> Option<ServiceFailure> {
    let cfg = load_config(app).ok()?;
    let ids = super::services_for(project, &cfg.profiles);
    if ids.is_empty() {
        return None;
    }
    let defs = match load_services_internal(app).await {
        Ok(d) => d,
        Err(_) => return Some(start_failure("Services", &ids[0], "")),
    };
    let running: HashSet<String> = services_status_internal()
        .await
        .unwrap_or_default()
        .into_iter()
        .filter(|s| s.running)
        .map(|s| s.id)
        .collect();
    if let Some(conflict) = first_conflict(&defs, &ids, &running, probe_host_port, port_bindable) {
        crate::commands::util::emit_log_line(app, &project.name, &format!("[kova] {}", conflict.cause));
        return Some(conflict);
    }
    let missing: Vec<String> = ids.iter().filter(|id| !running.contains(*id)).cloned().collect();
    if missing.is_empty() {
        return None;
    }
    for id in &missing {
        crate::heal::reset(&crate::heal::service_key(id));
    }
    // Yang sudah berjalan ikut dikirim supaya --remove-orphans tidak menghapusnya.
    let payload: Vec<String> = running.iter().cloned().chain(missing.iter().cloned()).collect();
    if let Err(e) = crate::runtime::start(app, &defs, &payload).await {
        let name = defs.iter().find(|d| d.id == missing[0]).map(|d| d.name.clone()).unwrap_or_else(|| missing[0].clone());
        crate::commands::util::emit_log_line(app, &project.name, &format!("[kova] {} could not start: {}", name, e));
        return Some(start_failure(&name, &missing[0], &e));
    }
    None
}

/// Jendela utama: langkah service sebelum dev server dinyalakan.
#[tauri::command]
pub async fn site_open_services(app: AppHandle, project: Project) -> Option<ServiceFailure> {
    prepare(&app, &project).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::services::PortMap;

    fn def(id: &str, name: &str, port: &str) -> ServiceDef {
        serde_json::from_value(serde_json::json!({
            "id": id, "name": name, "category": "database", "image": "x", "containerName": format!("servel_{id}"),
            "ports": [PortMap { host: port.into(), container: port.into() }], "ramEstimateMb": 1
        }))
        .unwrap()
    }

    #[test]
    fn bentrok_port_menawarkan_port_bebas_berikutnya() {
        let defs = vec![def("mysql", "MySQL", "3306"), def("redis", "Redis", "6379")];
        let ids = vec!["redis".to_string(), "mysql".to_string()];
        let f = first_conflict(&defs, &ids, &HashSet::new(), |p| p == 3306, |p| p != 3307 && p != 3308).unwrap();
        assert_eq!(f.service_id, "mysql");
        assert_eq!(f.port, Some(3306));
        assert_eq!(f.suggestion, Some(3309), "port yang tidak bisa di-bind dilewati");
        assert_eq!(f.cause, "MySQL could not start. Port 3306 is in use.");
    }

    #[test]
    fn service_yang_running_memegang_port_sendiri() {
        let defs = vec![def("mysql", "MySQL", "3306")];
        let running: HashSet<String> = ["mysql".to_string()].into();
        assert!(first_conflict(&defs, &["mysql".into()], &running, |_| true, |_| true).is_none());
    }

    #[test]
    fn pesan_engine_tidak_disalin_ke_ui() {
        let f = start_failure("MySQL", "mysql", "MYSQL_ROOT_PASSWORD=hunter2 exited 1");
        assert!(!f.cause.contains("hunter2"));
        assert!(start_failure("MySQL", "mysql", "Bind: address already in use").cause.contains("port is in use"));
    }
}
