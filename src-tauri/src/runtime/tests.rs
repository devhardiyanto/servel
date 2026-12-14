#[test]
fn log_line_ready_check() {
    let logs = "starting\n2026-11-24 ready to accept connections tcp\n";
    assert!(super::log_has(logs, "ready to accept connections"));
    assert!(super::log_has(logs, "  ready to accept connections  "));
    assert!(!super::log_has(logs, "listening on"));
    assert!(!super::log_has(logs, "   "));
    let check: crate::commands::services::ReadyCheck = serde_json::from_str(r#"{"kind":"log","text":"ready"}"#).unwrap();
    assert_eq!(check, crate::commands::services::ReadyCheck::Log { text: "ready".into() });
}

use super::*;

/// Antrean melayani sesuai urutan datang: stop yang datang selagi start
/// berjalan baru jalan setelah start selesai.
#[tokio::test]
async fn ops_queue_keeps_arrival_order() {
    use std::sync::{Arc, Mutex as StdMutex};
    let log = Arc::new(StdMutex::new(Vec::<&str>::new()));
    let first = OPS.lock().await; // "start" sedang berjalan
    let l = log.clone();
    let stop = tokio::spawn(async move {
        let _t = OPS.lock().await;
        l.lock().unwrap().push("stop");
    });
    tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    log.lock().unwrap().push("start done");
    drop(first);
    stop.await.unwrap();
    assert_eq!(*log.lock().unwrap(), vec!["start done", "stop"]);
}

#[test]
fn non_windows_always_docker() {
    for pref in [RuntimePreference::Auto, RuntimePreference::Docker, RuntimePreference::Wslc] {
        assert_eq!(resolve(pref, false, true, false, None), RuntimeKind::Docker);
    }
}

#[test]
fn explicit_preference_wins_on_windows() {
    assert_eq!(resolve(RuntimePreference::Wslc, true, false, true, Some(true)), RuntimeKind::Wslc);
    assert_eq!(resolve(RuntimePreference::Docker, true, true, false, None), RuntimeKind::Docker);
}

#[test]
fn auto_v2_prefers_wslc_but_protects_docker_data() {
    use RuntimePreference::Auto;
    // Hanya wslc → WSLC.
    assert_eq!(resolve(Auto, true, true, false, None), RuntimeKind::Wslc);
    // Keduanya ada, Docker kosong / daemon mati (sisa docker.exe) → WSLC.
    assert_eq!(resolve(Auto, true, true, true, Some(false)), RuntimeKind::Wslc);
    assert_eq!(resolve(Auto, true, true, true, None), RuntimeKind::Wslc);
    // Docker masih menyimpan container Kova → tetap Docker.
    assert_eq!(resolve(Auto, true, true, true, Some(true)), RuntimeKind::Docker);
    // Tanpa wslc → Docker (onboarding menampilkan cara install).
    assert_eq!(resolve(Auto, true, false, true, Some(false)), RuntimeKind::Docker);
    assert_eq!(resolve(Auto, true, false, false, None), RuntimeKind::Docker);
}

#[test]
fn parse_preference_is_lenient() {
    assert_eq!(RuntimePreference::parse("WSLC"), RuntimePreference::Wslc);
    assert_eq!(RuntimePreference::parse(" docker "), RuntimePreference::Docker);
    assert_eq!(RuntimePreference::parse("auto"), RuntimePreference::Auto);
    assert_eq!(RuntimePreference::parse(""), RuntimePreference::Auto);
    assert_eq!(RuntimePreference::parse("podman"), RuntimePreference::Auto);
}
