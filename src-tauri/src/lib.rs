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
mod ipc;
mod startup;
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
mod tls_provider;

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

/// Dijalankan ulang setelah Restart now pada update: jendela selalu tampil.
static SHOW_AFTER_UPDATE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Dibuka oleh autostart saat login (`--hidden`) dan tray tersedia: tetap di tray.
fn started_hidden() -> bool {
    TRAY_OK.load(std::sync::atomic::Ordering::SeqCst)
        && !SHOW_AFTER_UPDATE.load(std::sync::atomic::Ordering::SeqCst)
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
    tls_provider::install();
    #[cfg(target_os = "windows")]
    suppress_windows_error_popups();

    // Satu instance saja: instance kedua (dan link kova://) diteruskan ke yang berjalan.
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
        .manage(db::commands::DbState::default());

    let builder = ipc::register(builder)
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
        .setup(move |app| startup::setup(app, link, daemon_ready, shutting_down));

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
