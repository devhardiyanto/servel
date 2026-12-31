use super::*;

/// Migrasikan config lama ke skema terkini (`CURRENT_VERSION`).
///
/// - v0 → v1: `version` absent (serde default 0) → bump ke 1.
/// - v1 → v2: config flat (`selected_service_ids`, tanpa `profiles`) → buat
///   profil "Default" berisi selection existing, set `active_profile_id`.
/// - v2 → v3: perkenalkan `sites`. Config lama tanpa field
///   ini di-isi `[]` oleh serde default; cukup bump versi.
/// - v3 → v4: perkenalkan `Site.target`. Site lama tak
///   punya makna proxy, jadi sengaja **tidak** diberi target default; serde
///   mengisinya `None` dan site tetap hosts-only. Cukup bump versi.
/// - v4 → v5: perkenalkan `container_runtime` (WSL containers). Serde
///   default `auto` → install lama di Windows yang masih punya Docker tetap di
///   Docker; pindah ke WSLC dilakukan user lewat Settings.
/// - v5 → v6: perkenalkan `projects`, `active_project_id`, `version_provider`
///   (mise). `watched_path` lama (bila ada) dijadikan project pertama.
/// - v6 → v7: project bisa dijalankan di `localhost:port` dan fitur
///   domain `.test` dihapus. Site lama dipindah ke `projects`: domain menjadi
///   nama, port target menjadi port, folder masih kosong. File hosts tidak
///   disentuh di sini.
///
/// Aman dipanggil berulang; invariant diperbaiki di setiap baca.
pub(super) fn migrate(mut cfg: ConfigState) -> ConfigState {
    // Pengguna lama yang sudah memakai Kova tidak perlu onboarding lagi.
    if !cfg.onboarded && (!cfg.projects.is_empty() || cfg.profiles.iter().any(|p| !p.service_ids.is_empty())) {
        cfg.onboarded = true;
    }
    if cfg.version == 0 {
        cfg.version = 1;
    }

    // v1 → v2: perkenalkan profiles. Config lama tak punya profil sama sekali.
    if cfg.profiles.is_empty() {
        cfg.profiles = vec![Profile {
            id: DEFAULT_PROFILE_ID.to_string(),
            name: "Default".to_string(),
            service_ids: cfg.selected_service_ids.clone(),
        }];
        cfg.active_profile_id = Some(DEFAULT_PROFILE_ID.to_string());
    }

    // Jaga invariant: active_profile_id harus menunjuk profil yang ada.
    let active_valid = cfg
        .active_profile_id
        .as_ref()
        .is_some_and(|id| cfg.profiles.iter().any(|p| &p.id == id));
    if !active_valid {
        cfg.active_profile_id = cfg.profiles.first().map(|p| p.id.clone());
    }

    // v5 → v6: folder yang dulu di-watch menjadi project pertama.
    if cfg.version < 6 && cfg.projects.is_empty() {
        if let Some(path) = cfg.watched_path.clone().filter(|p| !p.trim().is_empty()) {
            cfg.projects.push(Project {
                id: "watched".to_string(),
                name: project_name_from_path(&path),
                path,
                profile_id: None,
                kind: String::new(),
                command: String::new(),
                port: 0,
                auto_start: false,
                env: Default::default(),
                envs: Vec::new(),
                active_env: None,
                start_services: false,
                group_id: None,
                workspace_file: None,
                wsl: false,
                run_mode: Default::default(),
                container: None,
                processes: Vec::new(),
                dumps: None,
                dumps_echo: false,
                fast_php: None,
                restart_on_crash: None,
                health_on_lock_change: None,
                mail: None,
                debug: false,
                profiler: false,
            });
        }
    }
    // v6 → v7: site lama menjadi project (folder belum dipilih).
    for site in std::mem::take(&mut cfg.sites) {
        if cfg.projects.iter().any(|p| p.id == site.id) {
            continue;
        }
        let port = match site.target {
            Some(SiteTarget::Port { value }) => value,
            None => 0,
        };
        cfg.projects.push(Project {
            id: site.id,
            name: site.domain,
            path: String::new(),
            profile_id: None,
            kind: String::new(),
            command: String::new(),
            port,
            auto_start: false,
            env: Default::default(),
            envs: Vec::new(),
            active_env: None,
            start_services: false,
            group_id: None,
            workspace_file: None,
            wsl: false,
            run_mode: Default::default(),
            container: None,
            processes: Vec::new(),
            dumps: None,
            dumps_echo: false,
            fast_php: None,
            restart_on_crash: None,
            health_on_lock_change: None,
            mail: None,
            debug: false,
            profiler: false,
        });
    }

    // Service yang dihapus dari services.json dibuang dari profil, supaya Start
    // tidak mencoba service yang sudah tidak ada. Idempotent.
    for p in cfg.profiles.iter_mut() {
        p.service_ids.retain(|id| !REMOVED_SERVICE_IDS.contains(&id.as_str()));
    }
    cfg.selected_service_ids
        .retain(|id| !REMOVED_SERVICE_IDS.contains(&id.as_str()));

    // Invariant: profil yang ditautkan ke project harus ada.
    let profile_ids: Vec<String> = cfg.profiles.iter().map(|p| p.id.clone()).collect();
    for p in cfg.projects.iter_mut() {
        if p.profile_id.as_ref().is_some_and(|id| !profile_ids.contains(id)) {
            p.profile_id = None;
        }
    }

    // Invariant: kelompok project harus ada; yang sudah dihapus = Ungrouped.
    for p in cfg.projects.iter_mut() {
        if p.group_id.as_ref().is_some_and(|id| !cfg.groups.iter().any(|g| &g.id == id)) {
            p.group_id = None;
        }
    }

    // Invariant: active_project_id menunjuk project yang ada (atau None).
    if let Some(id) = cfg.active_project_id.clone() {
        if !cfg.projects.iter().any(|p| p.id == id) {
            cfg.active_project_id = None;
        }
    }

    cfg.version = CURRENT_VERSION;
    project_active_selection(&mut cfg);
    cfg
}

/// Nama tampilan project = nama folder terakhir.
pub(super) fn project_name_from_path(path: &str) -> String {
    path.trim_end_matches(['/', '\\'])
        .rsplit(['/', '\\'])
        .next()
        .filter(|s| !s.is_empty())
        .unwrap_or(path)
        .to_string()
}

/// Sinkronkan `selected_service_ids` = `service_ids` profil aktif. Menjamin tray
/// dan CLI `kova up` (yang membaca `selected_service_ids`) selalu match profil aktif.
pub(super) fn project_active_selection(cfg: &mut ConfigState) {
    if let Some(active_id) = cfg.active_profile_id.clone() {
        if let Some(p) = cfg.profiles.iter().find(|p| p.id == active_id) {
            cfg.selected_service_ids = p.service_ids.clone();
        }
    }
}

/// Service yang pernah ada lalu dihapus dari services.json.
/// - `sqlserver`: dihapus (image ~1.5 GB, jarang dipakai).
const REMOVED_SERVICE_IDS: &[&str] = &["sqlserver"];
