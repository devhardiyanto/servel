use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use tauri::{AppHandle, Manager};

mod models;
pub use models::*;

mod migration;
use migration::{migrate, project_active_selection};

/// Id profil bawaan yang dibuat saat migrasi/instal baru.
const DEFAULT_PROFILE_ID: &str = "default";

/// Skema config terkini. Naikkan saat ada perubahan struktur yang butuh migrasi.
const CURRENT_VERSION: u32 = 7;

impl Default for ConfigState {
    fn default() -> Self {
        Self {
            version: CURRENT_VERSION,
            selected_service_ids: Vec::new(),
            profiles: vec![Profile {
                id: DEFAULT_PROFILE_ID.to_string(),
                name: "Default".to_string(),
                service_ids: Vec::new(),
            }],
            active_profile_id: Some(DEFAULT_PROFILE_ID.to_string()),
            sites: Vec::new(),
            last_php_version: None,
            last_node_version: None,
            watched_path: None,
            auto_start: false,
            auto_start_projects: true,
            remember_session: true,
            minimize_to_tray: true,
            notifications: true,
            ui_scale: 1.0,
            container_runtime: default_runtime(),
            version_provider: default_runtime(),
            projects: Vec::new(),
            groups: Vec::new(),
            active_project_id: None,
            stop_services_on_quit: true,
            onboarded: false,
            service_ports: Default::default(),
            custom_services: Vec::new(),
            service_no_restart: Vec::new(),
        }
    }
}

/// Tulis config ke `path` secara atomik + durable terhadap hard restart PC.
///
/// Urutan: tulis ke `.tmp` → `sync_all()` (fsync isi file ke disk) → `rename` →
/// fsync direktori parent (best-effort) agar entri rename ikut durable.
/// Tanpa fsync file, pada hard power-loss isi bisa belum ter-flush walau rename
/// sudah ter-journal → config.json kosong/truncated.
fn write_config_atomic(path: &Path, json: &str) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("could not create the config folder: {}", e))?;
    }

    // Satu penulis sekaligus: config_write async bisa jalan paralel dan
    // berbagi nama file sementara.
    static WRITE: Mutex<()> = Mutex::new(());
    let _turn = WRITE.lock().unwrap_or_else(|e| e.into_inner());
    let tmp_path = path.with_extension("tmp");
    {
        let mut f = std::fs::File::create(&tmp_path)
            .map_err(|e| format!("could not create config.tmp: {}", e))?;
        f.write_all(json.as_bytes())
            .map_err(|e| format!("could not write config.tmp: {}", e))?;
        f.sync_all()
            .map_err(|e| format!("could not flush config.tmp: {}", e))?;
    }

    std::fs::rename(&tmp_path, path)
        .map_err(|e| format!("could not rename config.tmp to config.json: {}", e))?;

    // fsync folder supaya rename durable; di Windows bisa gagal, diabaikan.
    #[cfg(unix)]
    if let Some(parent) = path.parent() {
        if let Ok(dir) = std::fs::File::open(parent) {
            let _ = dir.sync_all();
        }
    }

    Ok(())
}

/// Baca + migrasi config.json secara sinkron (tanpa sentuh Mutex in-memory).
/// Dipakai command lain (mis. `sites_*`) yang butuh state config terkini.
/// Config absent/corrupt → `ConfigState::default()`; yang corrupt disalin dulu (sama seperti `config_read`).
pub fn load_config(app: &AppHandle) -> Result<ConfigState, String> {
    let path = config_path(app)?;
    if !path.exists() {
        return Ok(ConfigState::default());
    }
    let raw = match std::fs::read_to_string(&path) {
        Ok(s) => s,
        Err(_) => return Ok(ConfigState::default()),
    };
    match serde_json::from_str::<ConfigState>(&raw) {
        Ok(cfg) => Ok(migrate(cfg)),
        Err(_) => {
            keep_corrupt_copy(&path, &raw);
            Ok(ConfigState::default())
        }
    }
}

/// Simpan salinan config.json yang tidak terbaca sebelum default menimpanya
/// pada penulisan berikutnya. Isi yang sama tidak disalin dua kali.
fn keep_corrupt_copy(path: &Path, raw: &str) -> Option<PathBuf> {
    let dir = path.parent()?;
    let exists = std::fs::read_dir(dir).ok()?.flatten().any(|e| {
        e.file_name().to_string_lossy().starts_with("config.json.corrupt-")
            && std::fs::read_to_string(e.path()).is_ok_and(|c| c == raw)
    });
    if exists {
        return None;
    }
    let ts = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let copy = dir.join(format!("config.json.corrupt-{ts}"));
    std::fs::write(&copy, raw).ok()?;
    Some(copy)
}

pub fn config_path(app: &AppHandle) -> Result<PathBuf, String> {
    let config_dir = app
        .path()
        .app_config_dir()
        .map_err(|e| format!("could not find the app config folder: {}", e))?;
    Ok(config_dir.join("config.json"))
}

#[tauri::command]
pub async fn config_read(app: AppHandle) -> Result<ConfigState, String> {
    let path = config_path(&app)?;

    if !path.exists() {
        return Ok(ConfigState::default());
    }

    let raw = std::fs::read_to_string(&path)
        .map_err(|e| format!("could not read config.json: {}", e));

    let raw = match raw {
        Ok(s) => s,
        Err(err) => {
            eprintln!("[config_read] warning: {err}, returning default");
            return Ok(ConfigState::default());
        }
    };

    let cfg: ConfigState = match serde_json::from_str(&raw) {
        Ok(c) => c,
        Err(err) => {
            let copy = keep_corrupt_copy(&path, &raw);
            eprintln!("[config_read] warning: config.json corrupt ({err}), returning default; copy: {copy:?}");
            return Ok(ConfigState::default());
        }
    };

    // Migrasi ke skema terkini. Config lama tetap kebaca lewat serde
    // default lalu dinaikkan; selection lama masuk ke profil "Default".
    let cfg = migrate(cfg);

    crate::runtime::apply_preference(&cfg.container_runtime).await;

    // Sync ke in-memory Mutex agar tray (yang baca Mutex) lihat selection tersimpan
    // tanpa harus menunggu user toggle ulang setelah app boot.
    if let Some(state) = app.try_state::<Mutex<ConfigState>>() {
        if let Ok(mut guard) = state.lock() {
            *guard = cfg.clone();
        }
    }

    Ok(cfg)
}

#[tauri::command]
pub async fn config_write(app: AppHandle, mut config: ConfigState) -> Result<(), String> {
    let path = config_path(&app)?;

    // Invariant: selected_service_ids selalu = profil aktif (proyeksi). Tray dan
    // CLI membaca field ini; frontend cukup update profil, backend proyeksi.
    project_active_selection(&mut config);

    let json = serde_json::to_string_pretty(&config)
        .map_err(|e| format!("could not serialize the config: {}", e))?;

    // Atomic + durable write: tulis ke .tmp, fsync, lalu rename.
    write_config_atomic(&path, &json)?;

    // Preferensi engine bisa berubah dari Settings → resolve ulang sekarang,
    // supaya polling berikutnya langsung memakai engine baru.
    crate::runtime::apply_preference(&config.container_runtime).await;

    // Tray membaca Mutex ini, bukan disk.
    if let Some(state) = app.try_state::<Mutex<ConfigState>>() {
        if let Ok(mut guard) = state.lock() {
            *guard = config.clone();
        }
    }

    // Nama, port, dan daftar project tampil di menu tray.
    crate::tray::refresh(&app);

    Ok(())
}

#[cfg(test)]
mod migration_tests;

#[cfg(test)]
mod tests;
