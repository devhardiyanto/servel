//! Menu tray native (hanya Linux, lihat `NATIVE_MENU`; Windows dan macOS
//! memakai popup tray).
//!
//! Isi dari atas: Open Kova, daftar project dengan status (klik = buka di
//! browser bila berjalan, Start bila berhenti), Start/Stop service, submenu
//! PHP/Node untuk versi global, Quit Kova. Tidak ada baris yang hanya label:
//! menu native menampilkan item non-aktif dalam abu-abu, jadi versi Kova dan
//! jumlah service ada di tooltip dan di teks "Stop all services (N running)".
//!
//! Menu dibangun ulang saat status project berubah (`site-status-changed`),
//! saat jumlah service berjalan berubah (polling status), saat config ditulis,
//! dan setelah daftar versi PHP/Node dibaca. Pembangunan ulang dilewati bila
//! isinya sama dengan menu yang sedang tampil.

use crate::commands::util::LockExt;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

use tauri::menu::{Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Emitter, Listener, Manager};

use crate::commands::config::{load_config, ConfigState, Project, ProjectGroup};
use crate::commands::services::load_services_internal;
use crate::commands::util::emit_log_line;
use crate::sites::process::{SiteRuntime, SiteState};

/// Versi PHP dan Node terakhir yang dibaca: (versi, aktif).
type Versions = Vec<(String, bool)>;
static VERSIONS: Mutex<(Versions, Versions)> = Mutex::new((Vec::new(), Vec::new()));
/// Jumlah service berjalan menurut polling status terakhir.
static SERVICES_RUNNING: AtomicUsize = AtomicUsize::new(0);
/// Ringkasan menu yang sedang tampil, untuk melewati pembangunan ulang yang sama.
static SHOWN: Mutex<String> = Mutex::new(String::new());

mod projects;
use projects::*;

fn build_menu(
    app: &AppHandle,
    projects: &[ProjectEntry],
    groups: &[ProjectGroup],
    running: usize,
    php: &[(String, bool)],
    node: &[(String, bool)],
) -> tauri::Result<Menu<tauri::Wry>> {
    let menu = Menu::new(app)?;
    menu.append(&MenuItem::with_id(app, "show", "Open Kova", true, None::<&str>)?)?;
    menu.append(&MenuItem::with_id(app, "open_db", "Open Kova Database", true, None::<&str>)?)?;
    menu.append(&PredefinedMenuItem::separator(app)?)?;

    if !projects.is_empty() {
        let (shown, rest) = split_projects(projects, PROJECT_LIMIT);
        for p in &shown {
            menu.append(&MenuItem::with_id(app, format!("project:{}", p.id), &p.label, p.enabled, None::<&str>)?)?;
        }
        for (i, (title, items)) in rest_submenus(&rest, groups).into_iter().enumerate() {
            let more = Submenu::with_id(app, format!("projects_more:{i}"), title, true)?;
            for p in &items {
                more.append(&MenuItem::with_id(app, format!("project:{}", p.id), &p.label, p.enabled, None::<&str>)?)?;
            }
            menu.append(&more)?;
        }
        menu.append(&PredefinedMenuItem::separator(app)?)?;
    }

    menu.append(&MenuItem::with_id(app, "start_all", "Start selected services", true, None::<&str>)?)?;
    if let Some(label) = stop_label(running) {
        menu.append(&MenuItem::with_id(app, "stop_all", label, true, None::<&str>)?)?;
    }
    menu.append(&PredefinedMenuItem::separator(app)?)?;

    menu.append(&build_version_submenu(app, "PHP (global)", "php", php)?)?;
    menu.append(&build_version_submenu(app, "Node (global)", "node", node)?)?;
    menu.append(&PredefinedMenuItem::separator(app)?)?;

    menu.append(&MenuItem::with_id(app, "quit", "Quit Kova", true, None::<&str>)?)?;
    Ok(menu)
}

/// Submenu versi: satu item per versi (id `<kind>:<versi>`), versi aktif diberi
/// prefix ●. Kalau kosong → satu item disabled sebagai placeholder.
fn build_version_submenu(
    app: &AppHandle,
    title: &str,
    kind: &str,
    versions: &[(String, bool)],
) -> tauri::Result<Submenu<tauri::Wry>> {
    if versions.is_empty() {
        let empty = MenuItem::with_id(
            app,
            format!("{}_none", kind),
            "No version installed",
            false,
            None::<&str>,
        )?;
        return Submenu::with_items(app, title, true, &[&empty]);
    }

    let mut items = Vec::with_capacity(versions.len());
    for (ver, active) in versions {
        let label = if *active {
            format!("● {}", ver)
        } else {
            format!("   {}", ver)
        };
        items.push(MenuItem::with_id(
            app,
            format!("{}:{}", kind, ver),
            label,
            true,
            None::<&str>,
        )?);
    }
    let refs: Vec<&dyn tauri::menu::IsMenuItem<tauri::Wry>> =
        items.iter().map(|i| i as &dyn tauri::menu::IsMenuItem<tauri::Wry>).collect();
    Submenu::with_items(app, title, true, &refs)
}

/// Bangun ulang menu dari keadaan sekarang. Murah: membaca config dari disk dan
/// status project dari memori; tidak menjalankan subprocess.
pub fn refresh(app: &AppHandle) {
    if !NATIVE_MENU {
        return;
    }
    let (projects, groups): (Vec<ProjectEntry>, Vec<ProjectGroup>) = match load_config(app) {
        Ok(cfg) => {
            let runtime = crate::sites::process::snapshot(app);
            let entries = ordered_projects(&cfg.projects, &cfg.groups)
                .into_iter()
                .map(|p| project_entry(p, runtime.iter().find(|r| r.id == p.id)))
                .collect();
            (entries, cfg.groups)
        }
        Err(_) => (Vec::new(), Vec::new()),
    };
    let running = SERVICES_RUNNING.load(Ordering::Relaxed);
    let (php, node) = VERSIONS.lock_or_recover().clone();

    let summary = format!("{:?}|{:?}|{}|{:?}|{:?}", projects, groups, running, php, node);
    {
        let mut shown = SHOWN.lock_or_recover();
        if *shown == summary {
            return;
        }
        *shown = summary;
    }

    match build_menu(app, &projects, &groups, running, &php, &node) {
        Ok(menu) => {
            if let Some(tray) = app.tray_by_id("main") {
                let _ = tray.set_menu(Some(menu));
            }
        }
        Err(e) => emit_log_line(app, "TRAY", &format!("rebuilding the menu failed: {}", e)),
    }
}

/// Baca daftar versi PHP & Node lalu bangun ulang menu. Async karena listing
/// versi menjalankan mise.
///
/// Penanda aktif (●) diambil dari `php_get_active()` / `node_get_active()`,
/// sumber yang sama dengan frontend.
pub(crate) async fn refresh_version_submenus(app: &AppHandle) {
    if !NATIVE_MENU {
        return;
    }
    let php_active = crate::commands::php::php_get_active().await.ok().flatten();
    let php: Versions = crate::commands::php::php_list_installed()
        .await
        .unwrap_or_default()
        .into_iter()
        .map(|v| {
            let active = php_active.as_deref() == Some(v.version.as_str());
            (v.version, active)
        })
        .collect();

    let node_active = crate::commands::node::node_get_active().await.ok().flatten();
    let node: Versions = crate::commands::node::node_list_installed()
        .await
        .unwrap_or_default()
        .into_iter()
        .map(|v| {
            let active = node_active.as_deref() == Some(v.version.as_str());
            (v.version, active)
        })
        .collect();

    *VERSIONS.lock_or_recover() = (php, node);
    refresh(app);
}

/// Klik project: buka di browser. Yang berhenti dinyalakan dulu (Start on
/// open), browser dibuka setelah port menjawab; alasan gagal masuk ke Logs.
fn on_project(app: &AppHandle, id: &str) {
    let Ok(cfg) = load_config(app) else { return };
    let Some(project) = cfg.projects.into_iter().find(|p| p.id == id) else { return };
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let _ = crate::sites::open::start_and_open(&app, &project).await;
    });
}

/// Di Windows dan macOS klik kiri maupun kanan membuka popup (`tray_popup`);
/// menu native hanya dipasang di Linux, karena di sana ikon tray tidak
/// mengirim event klik sehingga popup tidak bisa dibuka.
const NATIVE_MENU: bool = cfg!(target_os = "linux");

fn set_global_version(app: &AppHandle, tool: &'static str, version: &str) {
    let app = app.clone();
    let version = version.to_string();
    tauri::async_runtime::spawn(async move {
        match crate::mise::runtime_set_global(app.clone(), tool.to_string(), version.clone(), None).await {
            Ok(()) => {
                let _ = app.emit("runtime-global-changed", serde_json::json!({ "tool": tool, "version": version }));
                refresh_version_submenus(&app).await;
            }
            Err(e) => emit_log_line(&app, "TRAY", &format!("could not switch {tool} to {version}: {e}")),
        }
    });
}

pub fn init(app: &AppHandle) -> tauri::Result<()> {
    // Menu awal tanpa versi PHP/Node; diisi setelah listing selesai.
    let menu = build_menu(app, &[], &[], 0, &[], &[])?;

    let icon = app
        .default_window_icon()
        .cloned()
        .ok_or(tauri::Error::AssetNotFound("default window icon".into()))?;

    let mut builder = TrayIconBuilder::with_id("main")
        .icon(icon)
        .tooltip(tooltip_text(&app.package_info().version.to_string(), 0));
    if NATIVE_MENU {
        builder = builder.menu(&menu).show_menu_on_left_click(true);
    }
    builder
        .on_tray_icon_event(|tray, event| {
            if let tauri::tray::TrayIconEvent::Click {
                button: tauri::tray::MouseButton::Left | tauri::tray::MouseButton::Right,
                button_state: tauri::tray::MouseButtonState::Up,
                rect,
                ..
            } = event
            {
                crate::tray_popup::toggle(tray.app_handle(), &rect);
            }
        })
        .on_menu_event(|app, event| {
            let id = event.id.as_ref();
            if let Some(pid) = id.strip_prefix("project:") {
                on_project(app, pid);
                return;
            }
            // Versi global: id `php:<ver>` / `node:<ver>`, dijalankan langsung
            // (`mise use -g`) seperti di Runtimes dan popup tray.
            for tool in ["php", "node"] {
                if let Some(ver) = id.strip_prefix(&format!("{tool}:")) {
                    set_global_version(app, tool, ver);
                    return;
                }
            }
            match id {
            "show" => {
                if let Some(w) = app.get_webview_window("main") {
                    let _ = w.show();
                    let _ = w.unminimize();
                    let _ = w.set_focus();
                }
            }
            "open_db" => {
                let app = app.clone();
                tauri::async_runtime::spawn(async move {
                    if let Err(e) = crate::db::window::db_open_window(app, None).await {
                        eprintln!("[database] {e}");
                    }
                });
            }
            "start_all" => {
                let app = app.clone();
                tauri::async_runtime::spawn(async move {
                    let selected_ids = {
                        let state = app.state::<Mutex<ConfigState>>();
                        let cfg = state.lock_or_recover();
                        cfg.selected_service_ids.clone()
                    };

                    if selected_ids.is_empty() {
                        emit_log_line(&app, "TRAY", "no selected services");
                        return;
                    }

                    let _ = app.emit(
                        "services-action",
                        serde_json::json!({
                            "action": "start",
                            "services": selected_ids.clone()
                        }),
                    );

                    if let Err(e) = tray_services_start(&app, selected_ids).await {
                        emit_log_line(&app, "TRAY", &format!("start_all error: {}", e));
                    }
                });
            }
            "stop_all" => {
                let app = app.clone();
                tauri::async_runtime::spawn(async move {
                    let selected_ids = {
                        let state = app.state::<Mutex<ConfigState>>();
                        let cfg = state.lock_or_recover();
                        cfg.selected_service_ids.clone()
                    };

                    let _ = app.emit(
                        "services-action",
                        serde_json::json!({
                            "action": "stop_all",
                            "services": selected_ids
                        }),
                    );

                    if let Err(e) = tray_services_stop_all(&app).await {
                        emit_log_line(&app, "TRAY", &format!("stop_all error: {}", e));
                    }
                });
            }
            "quit" => {
                // Hentikan dev server dan service dulu, baru keluar.
                crate::shutdown::begin(app);
            }
            _ => {}
            }
        })
        .build(app)?;

    // Status project berubah → baris project ikut berubah.
    let h = app.clone();
    app.listen_any("site-status-changed", move |_| refresh(&h));

    // Isi daftar project sekarang, lalu versi PHP/Node secara async.
    refresh(app);
    let refresh_handle = app.clone();
    tauri::async_runtime::spawn(async move {
        refresh_version_submenus(&refresh_handle).await;
    });

    Ok(())
}

/// Update tooltip dan baris service berdasarkan jumlah container running.
/// Dipanggil setiap putaran polling status.
pub fn update_tooltip(app: &AppHandle, running_count: usize) {
    if crate::shutdown::in_progress() {
        return;
    }
    if let Some(tray) = app.tray_by_id("main") {
        let text = tooltip_text(&app.package_info().version.to_string(), running_count);
        let _ = tray.set_tooltip(Some(&text));
    }
    if SERVICES_RUNNING.swap(running_count, Ordering::Relaxed) != running_count {
        refresh(app);
    }
}

async fn tray_services_start(app: &AppHandle, services: Vec<String>) -> Result<(), String> {
    let defs = load_services_internal(app).await?;
    crate::runtime::start(app, &defs, &services).await
}

async fn tray_services_stop_all(app: &AppHandle) -> Result<(), String> {
    let defs = load_services_internal(app).await?;
    crate::runtime::stop_all(app, &defs).await
}

#[cfg(test)]
mod tests;
