use super::*;

/// Batas menunggu port menerima koneksi sebelum status menjadi `unresponsive`.
const READY_TIMEOUT: Duration = Duration::from_secs(90);
const READY_INTERVAL: Duration = Duration::from_millis(500);
/// Setelah batas lewat, port tetap dicek (lebih jarang) supaya start
/// yang lambat (mis. `composer run dev` di Windows) naik ke `running` begitu
/// server akhirnya menjawab, bukan macet di `unresponsive`.
const LATE_INTERVAL: Duration = Duration::from_secs(2);

/// Status berikutnya dari pengecekan port. `None` = tidak berubah.
pub(super) fn ready_transition(state: SiteState, open: bool, timed_out: bool) -> Option<SiteState> {
    match (state, open, timed_out) {
        (SiteState::Starting | SiteState::Unresponsive, true, _) => Some(SiteState::Running),
        (SiteState::Starting, false, true) => Some(SiteState::Unresponsive),
        _ => None,
    }
}

/// Ada yang menerima koneksi di port ini (IPv4 atau IPv6 loopback)? Vite di
/// Node baru bisa hanya mendengarkan `::1`, jadi keduanya dicek.
pub async fn port_open(port: u16) -> bool {
    let addrs = [
        SocketAddr::from((Ipv4Addr::LOCALHOST, port)),
        SocketAddr::from((Ipv6Addr::LOCALHOST, port)),
    ];
    for addr in addrs {
        let attempt = tokio::time::timeout(Duration::from_millis(400), tokio::net::TcpStream::connect(addr)).await;
        if matches!(attempt, Ok(Ok(_))) {
            return true;
        }
    }
    false
}

/// Port bisa dipakai: tidak ada yang mendengarkan dan bind berhasil.
pub async fn port_free(port: u16) -> bool {
    if port_open(port).await {
        return false;
    }
    std::net::TcpListener::bind((Ipv4Addr::LOCALHOST, port)).is_ok()
}

/// Versi sinkron untuk `pick_port` (hanya bind; cukup untuk usulan port).
pub fn port_bindable(port: u16) -> bool {
    std::net::TcpListener::bind((Ipv4Addr::LOCALHOST, port)).is_ok()
}

pub(super) fn watch<R: Runtime>(app: &AppHandle<R>, site: &Project, generation: u64) {
    // Tunggu port menerima koneksi.
    let ready_app = app.clone();
    let ready_id = site.id.clone();
    let port = site.port;
    tauri::async_runtime::spawn(async move {
        let deadline = tokio::time::Instant::now() + READY_TIMEOUT;
        loop {
            let timed_out = tokio::time::Instant::now() >= deadline;
            tokio::time::sleep(if timed_out { LATE_INTERVAL } else { READY_INTERVAL }).await;
            let procs = ready_app.state::<SiteProcs>();
            let current = procs
                .entries
                .lock_or_recover()
                .get(&ready_id)
                .filter(|e| e.generation == generation)
                .map(|e| e.state);
            // Berhenti bila proses sudah diganti, dihentikan, atau keluar.
            let Some(current) = current.filter(|s| matches!(s, SiteState::Starting | SiteState::Unresponsive)) else {
                return;
            };
            let open = port_open(port).await;
            let timed_out = tokio::time::Instant::now() >= deadline;
            let Some(next) = ready_transition(current, open, timed_out) else {
                continue;
            };
            let changed = {
                let mut map = procs.entries.lock_or_recover();
                match map.get_mut(&ready_id) {
                    Some(e) if e.generation == generation && e.state == current => {
                        e.state = next;
                        true
                    }
                    _ => false,
                }
            };
            if changed {
                emit_status(&ready_app);
            }
            if next == SiteState::Running {
                return;
            }
        }
    });
}
