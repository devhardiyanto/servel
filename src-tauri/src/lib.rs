mod commands;
mod mise;
mod control;
mod pecl;
mod open_in;
mod autostart;
mod cli_install;
mod php_ext;
mod sites;
mod runtime;
mod updater;
mod tray;
mod tray_popup;
mod shutdown;
mod wsl;
mod port_owner;
mod notify;
mod dumps;
mod speed;
mod doctor;
mod defender;
mod mail;
mod scaffold;
mod debug;
mod profile;
mod editor;
mod heal;
mod deeplink;
mod laravel_log;
mod artisan;
mod laravel_tools;
mod db;

use crate::commands::util::LockExt;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use tauri::{Emitter, Manager};

use commands::config::ConfigState;
use commands::services::ServiceDef;
use commands::util::emit_log_line;

fn format_up_message(def: Option<&ServiceDef>, id: &str) -> String {
    if let Some(d) = def {
        let version = d.image.split(':').nth(1).unwrap_or("").to_string();
        let version_part = if version.is_empty() {
            String::new()
        } else {
            format!(" {}", version)
        };
        format!("{}{} started \u{2192} {}", d.name, version_part, d.container_name)
    } else {
        format!("{} started \u{2192} servel_{}", id, id)
    }
}

fn format_down_message(def: Option<&ServiceDef>, id: &str) -> String {
    match def {
        Some(d) => format!("{} stopped", d.name),
        None => format!("{} stopped", id),
    }
}

/// Matikan dialog error Windows yang diwarisi `docker.exe`/`wsl.exe` saat WSL boot/teardown.
#[cfg(target_os = "windows")]
fn suppress_windows_error_popups() {
    use windows_sys::Win32::System::Diagnostics::Debug::{
        SetErrorMode, SEM_FAILCRITICALERRORS, SEM_NOGPFAULTERRORBOX, SEM_NOOPENFILEERRORBOX,
    };
    unsafe {
        SetErrorMode(SEM_FAILCRITICALERRORS | SEM_NOGPFAULTERRORBOX | SEM_NOOPENFILEERRORBOX);
    }
}

/// Tampilkan jendela utama sekali saja saat start. Setelah itu tidak
/// berpengaruh, supaya jendela yang sengaja disembunyikan ke tray tidak
/// muncul sendiri oleh pengaman batas waktu.
static WINDOW_SHOWN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Tray berhasil dibuat; tanpa tray jendela tidak boleh disembunyikan saat start.
static TRAY_OK: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Dibuka oleh autostart saat login (`--hidden`) dan tray tersedia: tetap di tray.
fn started_hidden() -> bool {
    TRAY_OK.load(std::sync::atomic::Ordering::SeqCst)
        && std::env::args().any(|a| a == autostart::HIDDEN_ARG)
}

fn show_main_window(app: &tauri::AppHandle) {
    use tauri::Manager;
    if started_hidden() {
        return;
    }
    if WINDOW_SHOWN.swap(true, std::sync::atomic::Ordering::SeqCst) {
        return;
    }
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.set_focus();
    }
}

/// Dipanggil frontend setelah UI ter-mount.
#[tauri::command]
fn app_ready(app: tauri::AppHandle) {
    show_main_window(&app);
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    #[cfg(target_os = "windows")]
    suppress_windows_error_popups();

    // Satu Kova saja: bila sudah ada yang berjalan, minta ia menampilkan
    // jendelanya lalu keluar. Tanpa ini tiap klik ikon membuat proses, ikon
    // tray, dan dev server kedua.
    // Link kova:// dari browser: teruskan ke Kova yang sudah berjalan.
    let link = deeplink::url_from_args(std::env::args());
    if let Some(url) = &link {
        if control::forward_url(url) {
            return;
        }
    }
    if link.is_none() && control::hand_off_to_running_instance(std::env::args().any(|a| a == autostart::HIDDEN_ARG)) {
        return;
    }

    // Dishare antar loop polling + shutdown callback.
    let daemon_ready = Arc::new(AtomicBool::new(false));
    let shutting_down = Arc::new(AtomicBool::new(false));

    // Clone untuk callback `app.run` SEBELUM `shutting_down` di-move ke setup closure.
    let run_shutting_down = shutting_down.clone();

    let builder = tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(Mutex::new(HashMap::<String, bool>::new()))
        .manage(Mutex::new(ConfigState::default()))
        .manage(sites::process::SiteProcs::default())
        .manage(sites::workers::Workers::default())
        .manage(dumps::Dumps::default())
        .manage(artisan::ArtisanCache::default())
        .manage(doctor::Doctor::default())
        .manage(scaffold::Jobs::default())
        .manage(editor::EditorRoots::default())
        .manage(editor::lsp::LspSessions::default())
        .manage(editor::term::Terminals::default())
        .manage(editor::watch::Watchers::default())
        .manage(editor::search::Searches::default())
        .manage(editor::tinker::Tinkers::default())
        .manage(db::commands::DbState::default())
        .invoke_handler(tauri::generate_handler![
            db::window::db_open_window,
            db::commands::env_commands::db_env_projects,
            db::commands::env_commands::db_env_sources,
            db::commands::env_commands::db_env_preview,
            db::commands::env_commands::db_env_guess,
            db::commands::env_commands::db_env_test,
            db::commands::env_commands::db_env_save,
            db::commands::env_commands::db_env_migrate,
            db::commands::db_connections,
            db::commands::db_connection_save,
            db::commands::db_connection_delete,
            db::commands::db_connection_duplicate,
            db::commands::db_connection_test,
            db::commands::db_connect,
            db::commands::db_disconnect,
            db::commands::db_import_scan,
            db::commands::db_import_apply,
            db::commands::db_tree,
            db::commands::db_search_objects,
            db::commands::db_ddl,
            db::commands::db_truncate,
            db::commands::db_drop,
            db::commands::db_rows,
            db::find_data::db_find_data,
            db::commands::db_cell,
            db::commands::db_preview_changes,
            db::commands::db_apply_changes,
            db::commands::db_export,
            db::commands::query_commands::db_query_split,
            db::commands::query_commands::db_schema_completion,
            db::commands::query_commands::db_query_execute,
            db::commands::query_commands::db_query_cancel,
            db::commands::query_commands::db_query_page,
            db::commands::query_commands::db_query_export,
            db::commands::query_commands::db_query_release,
            db::commands::query_commands::db_query_history,
            db::commands::query_commands::db_query_history_clear,
            db::commands::query_commands::db_query_preferences,
            db::commands::query_commands::db_query_preferences_save,
            db::commands::query_commands::db_query_explain,
            db::commands::query_commands::db_query_preview,
            db::commands::query_commands::db_query_preview_release,
            db::commands::query_commands::db_query_file_run,
            db::commands::query_commands::db_query_file_open,
            db::commands::query_commands::db_query_file_save,
            db::commands::structure_commands::db_structure,
            db::commands::structure_commands::db_structure_preview,
            db::commands::structure_commands::db_structure_apply,
            db::commands::structure_commands::db_migration_projects,
            db::commands::structure_commands::db_structure_migration,
            db::commands::structure_commands::db_schema_diagram,
            db::commands::structure_commands::db_diagram_positions,
            db::commands::structure_commands::db_diagram_positions_save,
            db::commands::structure_commands::db_diagram_png,
            db::commands::compare_commands::db_database_tables,
            db::commands::compare_commands::db_schema_diff,
            db::commands::compare_commands::db_schema_sync_preview,
            db::commands::compare_commands::db_schema_sync_apply,
            db::commands::compare_commands::db_data_compare,
            db::commands::compare_commands::db_data_sync_preview,
            db::commands::compare_commands::db_data_sync_apply,
            db::commands::compare_commands::db_transfer,
            db::commands::compare_commands::db_tabular_preview,
            db::commands::compare_commands::db_tabular_apply,
            db::commands::compare_commands::db_tabular_errors,
            db::commands::compare_commands::db_database_dump,
            db::commands::nosql_commands::db_redis_scan,
            db::commands::nosql_commands::db_redis_value,
            db::commands::nosql_commands::db_redis_expiry,
            db::commands::nosql_commands::db_redis_delete,
            db::commands::nosql_commands::db_redis_console,
            db::commands::nosql_commands::db_mongo_validate,
            db::commands::nosql_commands::db_mongo_format,
            db::commands::project_commands::db_project_database_prepare,
            db::commands::project_commands::db_project_query_draft,
            db::commands::project_commands::db_project_database_unlock,
            db::commands::project_commands::db_project_database_close,
            db::commands::project_commands::db_project_database_window,
            db::commands::project_commands::db_project_database_model,
            db::commands::project_commands::db_project_database_explain,
            db::commands::nosql_commands::db_mongo_find,
            db::commands::nosql_commands::db_mongo_get,
            db::commands::nosql_commands::db_mongo_save,
            db::commands::nosql_commands::db_mongo_delete,
            db::commands::nosql_commands::db_mongo_indexes,
            db::commands::nosql_commands::db_mongo_create_index,
            db::commands::nosql_commands::db_mongo_drop_index,
            db::commands::nosql_commands::db_mongo_validation,
            db::commands::db_lock_state,
            db::commands::db_unlock,
            db::commands::db_lock,
            dumps::dumps_enabled,
            dumps::dumps_set_enabled,
            dumps::dumps_status,
            dumps::dumps_list,
            dumps::dumps_clear,
            dumps::dumps_inspect_list,
            dumps::replay::inspector_replay,
            dumps::dumps_open_source,
            mail::mail_status,
            mail::mail_list,
            mail::mail_message,
            mail::mail_clear,
            scaffold::scaffold_runtimes,
            scaffold::scaffold_check,
            scaffold::scaffold_run,
            scaffold::scaffold_cancel,
            scaffold::scaffold_online,
            debug::debug_status,
            speed::speed_status,
            doctor::doctor_check,
            doctor::doctor_lock_stamp,
            laravel_log::laravel_log,
            artisan::artisan_list,
            artisan::artisan_run,
            laravel_tools::routes::laravel_routes,
            laravel_tools::routes::laravel_route_source,
            laravel_tools::queue::laravel_queue_failed,
            laravel_tools::queue::laravel_queue_retry,
            laravel_tools::queue::laravel_queue_forget,
            laravel_tools::queue::laravel_schedule_list,
            laravel_tools::queue::laravel_schedule_run,
            doctor::doctor_fix,
            defender::defender_status,
            defender::defender_exclude,
            debug::debug_create_launch,
            profile::profile_supported,
            profile::profile_status,
            profile::profile_install,
            profile::profile_arm,
            profile::profile_cancel,
            profile::profile_get,
            profile::profile_delete,
            updater::update_check,
            commands::stats::stats_set_mode,
            updater::update_install,
            updater::update_download,
            updater::update_apply,
            updater::update_install_on_quit,
            commands::prereq::check_prerequisites,
            commands::prereq::start_engine,
            commands::prereq::get_platform,
            commands::php::php_list_installed,
            commands::php::php_get_active,
            commands::php::php_switch,
            commands::php::php_install,
            commands::node::node_list_installed,
            commands::node::node_get_active,
            commands::node::node_switch,
            commands::node::node_install,
            commands::services::load_services,
            commands::services::services_status,
            commands::services::check_port_conflicts,
            commands::services::services_start,
            commands::services::services_stop,
            commands::services::services_stop_all,
            commands::services::services_restore,
            commands::compose::get_compose_path,
            commands::config::config_read,
            commands::config::config_write,
            mise::mise_context,
            mise::mise_project_tools,
            wsl::wsl_project_tools,
            wsl::wsl_path_tools,
            wsl::wsl_path_versions,
            wsl::wsl_php_ini_dir,
            wsl::wsl_path_info,
            port_owner::port_owner,
            port_owner::port_owner_stop,
            commands::service_actions::service_shell,
            commands::service_actions::service_delete_data,
            commands::service_actions::service_remove,
            sites::container::project_container_info,
            sites::container::project_compose_ps,
            sites::container::project_image_info,
            mise::wsl_distros,
            mise::wsl_mise_version,
            mise::wsl_mise_install,
            mise::mise_install_winget,
            mise::runtime_versions,
            mise::runtime_install,
            mise::runtime_use,
            mise::runtime_overview,
            mise::runtime_install_version,
            mise::runtime_install_cancel,
            mise::runtime_set_global,
            mise::runtime_use_in,
            mise::runtime_uninstall,
            open_in::project_open_in,
            autostart::autostart_get,
            autostart::autostart_set,
            cli_install::cli_status,
            cli_install::cli_install,
            cli_install::cli_windows_status,
            cli_install::cli_windows_reinstall,
            mise::mise_trust,
            mise::mise_repair,
            app_ready,
            tray_popup::tray_popup_resize,
            tray_popup::tray_popup_hide,
            tray_popup::app_open_main,
            tray_popup::app_quit,
            php_ext::php_ext_status,
            php_ext::php_ext_set,
            php_ext::php_ext_install,
            php_ext::php_ext_fix_https,
            sites::project_detect,
            sites::project_scripts,
            sites::project_port_check,
            sites::sites_runtime,
            sites::site_start,
            sites::site_stop,
            sites::workers_runtime,
            sites::worker_start,
            sites::worker_stop,
            sites::worker_restart,
            sites::project_process_suggestions,
            sites::site_restart,
            sites::site_forget,
            sites::open::site_open,
            sites::open::site_open_cancel,
            sites::open::sites_opening,
            editor::editor_open,
            editor::editor_root,
            editor::editor_workspace,
            editor::editor_open_workspace,
            editor::recent::editor_recent,
            editor::recent::editor_recent_remove,
            editor::recent::editor_open_windows,
            editor::wsettings::editor_applied_settings,
            editor::wsettings::editor_code_workspace_settings,
            editor::recent::editor_not_in_kova,
            editor::recent::editor_add_to_kova,
            editor::recent::editor_make_workspace,
            editor::recent::editor_close_folder,
            editor::kova::editor_kova_groups,
            editor::kova::editor_tasks,
            editor::kova::editor_read_code_workspace,
            editor::editor_show_main,
            editor::editor_show_laravel_log,
            editor::fs::editor_list_dir,
            editor::fs::editor_index,
            editor::fs::editor_read,
            editor::fs::editor_write,
            editor::fs::editor_stat,
            editor::lsp::lsp_start,
            editor::lsp::lsp_send,
            editor::lsp::lsp_stop,
            editor::term::term_open,
            editor::term::term_write,
            editor::term::term_resize,
            editor::term::term_close,
            editor::backup::editor_backup_put,
            editor::backup::editor_backup_drop,
            editor::backup::editor_backup_list,
            editor::editor_info,
            editor::ops::editor_create,
            editor::ops::editor_rename,
            editor::ops::editor_entry_info,
            editor::ops::editor_keep_both_path,
            editor::ops::editor_copy,
            editor::ops::editor_trash,
            editor::ops::editor_untrash,
            editor::watch::editor_watch,
            editor::search::editor_search,
            editor::search::editor_search_cancel,
            editor::tinker::tinker_check,
            editor::tinker::tinker_run,
            editor::tinker::tinker_stop,
            editor::format::editor_format_file,
            editor::format::editor_php_formatter,
            editor::git::editor_git_status,
        ])
        .on_window_event(|window, event| {
            if window.label() == tray_popup::LABEL {
                tray_popup::on_window_event(window, event);
                return;
            }
            // Jendela editor ditutup biasa; cabang di bawah hanya untuk jendela utama.
            if editor::is_editor(window.label()) {
                editor::on_window_event(window, event);
                return;
            }
            if window.label() != "main" {
                return;
            }
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                let should_minimize = {
                    let state = window.app_handle().state::<Mutex<ConfigState>>();
                    let val = state.lock_or_recover().minimize_to_tray;
                    val
                };
                api.prevent_close();
                if should_minimize {
                    let _ = window.hide();
                } else {
                    // Popup tray tersembunyi tetap terhitung jendela, jadi
                    // menutup jendela utama tidak memicu keluar dengan
                    // sendirinya. Keluar lewat jalur Quit.
                    shutdown::begin(window.app_handle());
                }
            }
        })
        .setup(move |app| {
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
                                        heal::service_crashed(&app_handle, id, def.map(|d| d.name.as_str()).unwrap_or(id));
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
                                    heal::service_crashed(&app_handle, id, def.map(|d| d.name.as_str()).unwrap_or(id));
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

            // Polling kedua: RAM untuk status bar dan layar Services, tiap 2 detik
            // selama jendela terlihat. Tiap putaran mengukur proses (Kova, WebView,
            // dev server) dan, bila engine siap, container. Container yang gagal
            // dibaca diberi jeda sendiri (10 s, lalu 30 s) tanpa emit error, karena
            // daemon mati sudah dilaporkan polling status; angka proses tetap jalan.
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
        });

    let app = builder
        .build(tauri::generate_context!())
        .expect("error while building tauri application");

    // Set flag shutdown saat app exit / Windows session-end → kedua loop polling
    // break di awal iterasi berikutnya, hindari spawn docker.exe saat teardown.
    app.run(move |handle, event| {
        // Keluar lewat jendela terakhir (Minimize to tray mati) juga
        // menghentikan service dulu. Ditunda sekali; shutdown::begin memanggil
        // app.exit(0) lagi setelah selesai.
        if let tauri::RunEvent::ExitRequested { api, .. } = &event {
            if !shutdown::is_done() {
                api.prevent_exit();
                run_shutting_down.store(true, Ordering::Relaxed);
                shutdown::begin(handle);
                return;
            }
        }
        if let tauri::RunEvent::ExitRequested { .. } | tauri::RunEvent::Exit = event {
            run_shutting_down.store(true, Ordering::Relaxed);

            // Dev server tiap project adalah child-process yang memegang port.
            // Tanpa stop eksplisit, port bisa nyangkut setelah Kova ditutup.
            let handle = handle.clone();
            tauri::async_runtime::block_on(async move {
                sites::process::stop_all(&handle).await;
            });
        }
    });
}
