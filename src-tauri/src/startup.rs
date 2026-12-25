//! Inisialisasi jendela dan pemantauan proses selama aplikasi berjalan.
use super::*;

pub(super) fn setup(
    app: &mut tauri::App,
    link: Option<String>,
    daemon_ready: Arc<AtomicBool>,
    shutting_down: Arc<AtomicBool>,
) -> Result<(), Box<dyn std::error::Error>> {
    if let Ok(dir) = app.path().app_config_dir() {
        if updater::reopen::take(&dir, std::time::SystemTime::now()) {
            SHOW_AFTER_UPDATE.store(true, std::sync::atomic::Ordering::SeqCst);
        }
    }
    // Start saat login menunjuk ke program ini (nama/lokasi bisa berubah setelah update).
    std::thread::spawn(autostart::refresh_if_enabled);

    // Tray non-fatal: kalau gagal (mis. Linux tanpa appindicator) log warning lalu lanjut.
    match tray::init(app.handle()) {
        Ok(_) => TRAY_OK.store(true, std::sync::atomic::Ordering::SeqCst),
        Err(e) => eprintln!("[tray] init failed, skipping tray: {}", e),
    }

    if db::commands::env_commands::prepare_upgrade(app.handle()).is_err() {
        eprintln!("[database] could not prepare connection migration");
    }
    runtime::init(app.handle());
    mise::init(app.handle());
    sites::autostart(app.handle());
    control::start(app.handle());
    tauri::async_runtime::spawn(deeplink::register());
    // Kova belum berjalan saat link diklik: buka link setelah jendela siap.
    if let Some(url) = link.clone() {
        let handle = app.handle().clone();
        tauri::async_runtime::spawn(async move {
            tokio::time::sleep(std::time::Duration::from_millis(1500)).await;
            let _ = deeplink::handle(&handle, &url).await;
        });
    }

    // Jendela mulai tersembunyi dan ditampilkan frontend lewat
    // `app_ready` setelah UI ter-mount (tanpa kilatan putih). Pengaman:
    // kalau UI gagal dimuat, jendela tetap muncul setelah batas waktu.
    let fallback = app.handle().clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_secs(8)).await;
        show_main_window(&fallback);
    });

    let app_handle = app.handle().clone();
    let status_daemon_ready = daemon_ready.clone();
    let status_shutting_down = shutting_down.clone();
    tauri::async_runtime::spawn(async move {
        // Resolve engine (Docker / WSLC) dari config SEBELUM polling pertama,
        // supaya tick awal tidak memanggil engine yang salah.
        let engine = runtime::ensure_resolved().await;
        emit_log_line(
            &app_handle,
            "KOVA",
            &format!("container engine: {}", engine.label()),
        );

        // Definisi service (bawaan + custom + port) dibaca sekali saat loop dimulai.
        let service_defs: Vec<ServiceDef> =
            match commands::services::load_services_internal(&app_handle).await {
                Ok(defs) => defs,
                Err(err) => {
                    emit_log_line(
                        &app_handle,
                        "KOVA",
                        &format!("[polling] could not load services.json: {}", err),
                    );
                    Vec::new()
                }
            };

        // Backoff scheduling: 3s normal, 10s/30s saat engine (daemon Docker /
        // sesi WSLC) tidak merespons.
        // Hindari spam log + retry agresif yang bikin CPU/IO sia-sia.
        let base_delay = tokio::time::Duration::from_secs(3);
        #[allow(unused_assignments)]
        let mut current_delay = base_delay;
        let mut consecutive_failures: u32 = 0;
        let mut last_daemon_ok: Option<bool> = None;
        let mut is_first_tick = true;
        // Readiness: "running" ke UI = container running DAN service
        // siap menerima koneksi. UI menahan "starting" sampai true.
        let mut readiness = runtime::readiness::Tracker::default();

        loop {
            if status_shutting_down.load(Ordering::Relaxed) {
                break;
            }

            let status_result = commands::services::services_status_internal().await;

            let current = match status_result {
                Ok(statuses) => {
                    status_daemon_ready.store(true, Ordering::Relaxed);
                    // Recovery transition: false -> true.
                    if last_daemon_ok == Some(false) {
                        let _ = app_handle.emit(
                            "docker-daemon-status",
                            serde_json::json!({ "running": true, "error": null }),
                        );
                        emit_log_line(
                            &app_handle,
                            "KOVA",
                            &format!("[polling] {} recovered", runtime::active().label()),
                        );
                    }
                    last_daemon_ok = Some(true);
                    consecutive_failures = 0;
                    current_delay = base_delay;

                    let running_ids: std::collections::HashSet<String> = statuses
                        .iter()
                        .filter(|s| s.running)
                        .map(|s| s.id.clone())
                        .collect();
                    readiness.retain_running(&running_ids);
                    runtime::follow::retain_running(&running_ids);
                    for s in statuses.iter().filter(|s| s.running) {
                        runtime::follow::start(&app_handle, &s.id, &s.container_name);
                    }
                    for s in statuses.iter().filter(|s| s.running) {
                        use runtime::readiness::Decision;
                        match readiness.decide(&s.id, std::time::Instant::now()) {
                            Decision::Ready => {}
                            Decision::TimedOut => emit_log_line(
                                &app_handle,
                                &s.id.to_uppercase(),
                                "readiness check has not passed after 120 s; treated as ready (check the credentials and the service's logs)",
                            ),
                            Decision::Probe => {
                                // Custom service: cek dari PC sesuai definisinya.
                                let custom = app_handle
                                    .try_state::<std::sync::Mutex<commands::config::ConfigState>>()
                                    .and_then(|st| st.lock().ok().map(|c| (c.custom_services.clone(), c.service_ports.clone())))
                                    .and_then(|(list, ports)| {
                                        let d = list.into_iter().find(|d| d.id == s.id)?;
                                        // Tanpa port (0): cek Log line tetap jalan; Port/HTTP dianggap siap.
                                        let port = ports.get(&d.id).copied().or_else(|| d.ports.first()?.host.parse().ok()).unwrap_or(0);
                                        Some((d.ready, port))
                                    });
                                let outcome = match custom {
                                    Some((Some(check), port)) => runtime::probe_custom(&check, port, &s.container_name).await,
                                    Some((None, _)) => runtime::readiness::ProbeOutcome::Ready,
                                    None => runtime::probe(&s.id, &s.container_name).await,
                                };
                                readiness.record(&s.id, outcome);
                            }
                        }
                    }

                    statuses
                        .into_iter()
                        .map(|s| {
                            let up = s.running && readiness.is_ready(&s.id);
                            (s.id, up)
                        })
                        .collect::<HashMap<String, bool>>()
                }
                Err(err) => {
                    status_daemon_ready.store(false, Ordering::Relaxed);
                    consecutive_failures = consecutive_failures.saturating_add(1);
                    // Mapping backoff: 1-2 fail -> 10s, 3-5 -> 30s, >5 -> cap 30s.
                    current_delay = match consecutive_failures {
                        1..=2 => tokio::time::Duration::from_secs(10),
                        _ => tokio::time::Duration::from_secs(30),
                    };

                    // Emit event hanya saat transition None/true -> false.
                    if last_daemon_ok != Some(false) {
                        let stripped = err.trim().to_string();
                        let _ = app_handle.emit(
                            "docker-daemon-status",
                            serde_json::json!({
                                "running": false,
                                "error": stripped,
                            }),
                        );
                        emit_log_line(
                            &app_handle,
                            "KOVA",
                            &format!(
                                "[polling] {} not reachable \u{2014} backing off",
                                runtime::active().label()
                            ),
                        );
                    }
                    last_daemon_ok = Some(false);

                    tokio::time::sleep(current_delay).await;
                    continue;
                }
            };

            let running_count;
            {
            let state = app_handle.state::<Mutex<HashMap<String, bool>>>();
            let mut prev = state.lock_or_recover();

            for (id, running) in &current {
                let prev_running = prev.get(id).copied();
                if prev_running != Some(*running) {
                    let _ = app_handle.emit(
                        "container-status-changed",
                        serde_json::json!({ "service": id, "running": running }),
                    );

                    if !is_first_tick {
                        let def = service_defs.iter().find(|d| d.id == *id);
                        if *running {
                            emit_log_line(
                                &app_handle,
                                "UP",
                                &format_up_message(def, id),
                            );
                        } else {
                            emit_log_line(
                                &app_handle,
                                "DOWN",
                                &format_down_message(def, id),
                            );
                            if prev_running == Some(true) && !runtime::take_stop_request(id) {
                                heal::service_down(&app_handle, id, def.map(|d| d.name.as_str()).unwrap_or(id), false);
                            }
                        }
                    }
                }
            }

            for id in prev.keys() {
                if !current.contains_key(id) {
                    let _ = app_handle.emit(
                        "container-status-changed",
                        serde_json::json!({ "service": id, "running": false }),
                    );

                    if !is_first_tick {
                        let def = service_defs.iter().find(|d| d.id == *id);
                        emit_log_line(
                            &app_handle,
                            "DOWN",
                            &format_down_message(def, id),
                        );
                        if prev.get(id) == Some(&true) && !runtime::take_stop_request(id) {
                            heal::service_down(&app_handle, id, def.map(|d| d.name.as_str()).unwrap_or(id), true);
                        }
                    }
                }
            }

            running_count = current.values().filter(|&&r| r).count();
            // Snapshot penuh tiap putaran: event per perubahan di
            // atas terlewat bila start lalu stop terjadi di antara dua
            // putaran, dan UI tertahan di "starting"/"stopping".
            let _ = app_handle.emit("container-status-snapshot", &current);
            *prev = current;
            is_first_tick = false;
            }

            tray::update_tooltip(&app_handle, running_count);

            tokio::time::sleep(current_delay).await;
        }
    });

    // Polling RAM tiap 2 detik selama jendela terlihat. Container yang gagal dibaca
    // diberi jeda 10 s lalu 30 s tanpa emit error; polling status sudah melaporkannya.
    let stats_handle = app.handle().clone();
    let stats_daemon_ready = daemon_ready.clone();
    let stats_shutting_down = shutting_down.clone();
    tauri::async_runtime::spawn(async move {
        use commands::stats::{interval_for, mode, sleep_or_mode_change, RamStats};
        let down_delay = tokio::time::Duration::from_secs(30);
        let mut consecutive_failures: u32 = 0;
        let mut containers_at = tokio::time::Instant::now();
        let mut services_mb: Option<u64> = None;
        let mut sys = Some(sysinfo::System::new());

        loop {
            if stats_shutting_down.load(Ordering::Relaxed) {
                break;
            }

            // Jendela tersembunyi: tidak ada yang melihat angkanya.
            let Some(base_delay) = interval_for(mode()) else {
                sleep_or_mode_change(down_delay).await;
                continue;
            };

            let roots = sites::process::running_pids(&stats_handle);
            let lsp_roots = editor::lsp::running_pids(&stats_handle);
            let mut s = sys.take().unwrap_or_default();
            let ((projects_mb, language_servers_mb, kova_mb), s) = tauri::async_runtime::spawn_blocking(move || {
                let r = commands::stats::measure_processes(&mut s, &roots, &lsp_roots);
                (r, s)
            })
            .await
            .unwrap_or_else(|_| ((0, 0, 0), sysinfo::System::new()));
            sys = Some(s);

            // Jangan spawn `docker stats` saat daemon down: itu yang memicu
            // popup loader-error docker.exe/wsl.exe.
            if !stats_daemon_ready.load(Ordering::Relaxed) {
                services_mb = None;
            } else if tokio::time::Instant::now() >= containers_at {
                match commands::stats::fetch_container_stats().await {
                    Ok(stats) => {
                        consecutive_failures = 0;
                        services_mb = Some(stats.iter().map(|c| c.mem_mb).sum());
                        // Snapshot kosong juga dikirim, supaya nilai lama
                        // terhapus setelah semua service berhenti.
                        let _ = stats_handle.emit("container-stats-changed", &stats);
                    }
                    Err(_) => {
                        consecutive_failures = consecutive_failures.saturating_add(1);
                        services_mb = None;
                        containers_at = tokio::time::Instant::now()
                            + match consecutive_failures {
                                1..=2 => tokio::time::Duration::from_secs(10),
                                _ => tokio::time::Duration::from_secs(30),
                            };
                    }
                }
            }

            let measured_at = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_millis() as u64)
                .unwrap_or(0);
            let _ = stats_handle.emit(
                "ram-stats-changed",
                &RamStats { services_mb, projects_mb, kova_mb, language_servers_mb, measured_at },
            );

            sleep_or_mode_change(base_delay).await;
        }
    });

    Ok(())
}
