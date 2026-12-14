use super::migration::project_name_from_path;
use super::*;

#[test]
fn test_migrate_v1_to_v2_builds_default_profile() {
    // Config lama (v1: selectedServiceIds, tanpa profiles) → migrasi buat
    // profil "Default" berisi selection existing + set active_profile_id.
    let json = r#"{
            "version": 1,
            "selectedServiceIds": ["postgres", "redis"],
            "autoStart": false,
            "rememberSession": true,
            "minimizeToTray": false
        }"#;

    let cfg: ConfigState = serde_json::from_str(json).expect("parse gagal");
    let cfg = migrate(cfg);

    assert_eq!(cfg.version, CURRENT_VERSION);
    assert_eq!(cfg.profiles.len(), 1);
    assert_eq!(cfg.profiles[0].id, "default");
    assert_eq!(cfg.profiles[0].name, "Default");
    assert_eq!(cfg.profiles[0].service_ids, vec!["postgres", "redis"]);
    assert_eq!(cfg.active_profile_id.as_deref(), Some("default"));
    // selected_service_ids tetap = proyeksi profil aktif.
    assert_eq!(cfg.selected_service_ids, vec!["postgres", "redis"]);
    assert!(!cfg.minimize_to_tray);
}

#[test]
fn test_migrate_v0_absent_version() {
    // JSON tanpa "version" → serde default 0 → naik ke skema terkini + profil Default.
    let json = r#"{ "selectedServiceIds": ["mysql"] }"#;
    let cfg: ConfigState = serde_json::from_str(json).expect("parse gagal");
    let cfg = migrate(cfg);
    assert_eq!(cfg.version, CURRENT_VERSION);
    assert_eq!(cfg.active_profile_id.as_deref(), Some("default"));
    assert_eq!(cfg.profiles[0].service_ids, vec!["mysql"]);
}

#[test]
fn test_migrate_v7_moves_legacy_sites_into_projects() {
    // Site lama: domain + ip + enabled (+ target). Domain menjadi nama
    // project, port target dipertahankan, folder dan perintah masih kosong.
    let json = r#"{
            "version": 6,
            "profiles": [{ "id": "default", "name": "Default", "serviceIds": [] }],
            "activeProfileId": "default",
            "projects": [{ "id": "p1", "name": "acme-api", "path": "C:\\dev\\acme\\acme-api", "profileId": "default" }],
            "sites": [
                { "id": "s-1", "domain": "myapp.test", "ip": "127.0.0.1", "enabled": true },
                { "id": "s-2", "domain": "shop-api.test", "ip": "127.0.0.1", "enabled": false,
                  "target": { "kind": "port", "value": 8001 } }
            ]
        }"#;

    let cfg = migrate(serde_json::from_str::<ConfigState>(json).expect("parse gagal"));

    assert_eq!(cfg.version, CURRENT_VERSION);
    assert!(cfg.sites.is_empty());
    assert_eq!(cfg.projects.len(), 3);
    // Project lama utuh, tanpa perintah/port.
    assert_eq!(cfg.projects[0].name, "acme-api");
    assert_eq!(cfg.projects[0].profile_id.as_deref(), Some("default"));
    assert_eq!((cfg.projects[0].command.as_str(), cfg.projects[0].port), ("", 0));
    assert_eq!((cfg.projects[1].name.as_str(), cfg.projects[1].port), ("myapp.test", 0));
    assert_eq!((cfg.projects[2].name.as_str(), cfg.projects[2].port), ("shop-api.test", 8001));
    assert!(cfg.projects[1..].iter().all(|p| p.path.is_empty() && p.command.is_empty()));

    // Setelah disimpan dan dibaca lagi, tidak ada duplikasi.
    let saved = serde_json::to_string(&cfg).unwrap();
    let again = migrate(serde_json::from_str::<ConfigState>(&saved).unwrap());
    assert_eq!(again.projects.len(), 3);
}

#[test]
fn test_migrate_v4_to_v5_defaults_runtime_auto() {
    // Config skema v4 belum punya `containerRuntime` → `auto`, sisanya utuh.
    let json = r#"{
            "version": 4,
            "profiles": [{ "id": "default", "name": "Default", "serviceIds": ["mysql"] }],
            "activeProfileId": "default",
            "autoStart": true
        }"#;
    let cfg = migrate(serde_json::from_str::<ConfigState>(json).expect("parse gagal"));
    assert_eq!(cfg.version, CURRENT_VERSION);
    assert_eq!(cfg.container_runtime, "auto");
    assert!(cfg.auto_start);
    assert_eq!(cfg.selected_service_ids, vec!["mysql".to_string()]);
}

#[test]
fn test_migrate_v5_to_v6_watched_path_becomes_project() {
    let json = r#"{
            "version": 5,
            "profiles": [{ "id": "default", "name": "Default", "serviceIds": [] }],
            "activeProfileId": "default",
            "watchedPath": "C:\\dev\\acme\\",
            "containerRuntime": "wslc"
        }"#;
    let cfg = migrate(serde_json::from_str::<ConfigState>(json).expect("parse gagal"));
    assert_eq!(cfg.version, CURRENT_VERSION);
    assert_eq!(cfg.version_provider, "auto");
    assert_eq!(cfg.projects.len(), 1);
    assert_eq!(cfg.projects[0].name, "acme");
    assert_eq!(cfg.projects[0].path, r"C:\dev\acme\");
    assert!(cfg.active_project_id.is_none());
    assert_eq!(cfg.container_runtime, "wslc");
}

#[test]
fn test_migrate_drops_removed_services() {
    let json = r#"{
            "version": 6,
            "selectedServiceIds": ["mysql", "sqlserver"],
            "profiles": [{ "id": "default", "name": "Default", "serviceIds": ["sqlserver", "redis"] }],
            "activeProfileId": "default"
        }"#;
    let cfg = migrate(serde_json::from_str::<ConfigState>(json).unwrap());
    assert_eq!(cfg.profiles[0].service_ids, vec!["redis".to_string()]);
    // selected diproyeksikan ulang dari profil aktif.
    assert_eq!(cfg.selected_service_ids, vec!["redis".to_string()]);
}

#[test]
fn test_migrate_drops_dangling_project_profile() {
    let json = r#"{
            "version": 6,
            "profiles": [{ "id": "default", "name": "Default", "serviceIds": [] }],
            "activeProfileId": "default",
            "projects": [
                { "id": "a", "name": "a", "path": "/a", "profileId": "default" },
                { "id": "b", "name": "b", "path": "/b", "profileId": "deleted" }
            ]
        }"#;
    let cfg = migrate(serde_json::from_str::<ConfigState>(json).unwrap());
    assert_eq!(cfg.projects[0].profile_id.as_deref(), Some("default"));
    assert_eq!(cfg.projects[1].profile_id, None);
}

#[test]
fn groups_load_from_old_configs_and_dangling_group_ids_become_ungrouped() {
    let old: ConfigState = serde_json::from_str(r#"{"version":7,"projects":[{"id":"a","name":"acme-api"}]}"#).unwrap();
    assert!(old.groups.is_empty());
    assert_eq!(old.projects[0].group_id, None);

    let json = r#"{
            "version": 7,
            "groups": [{ "id": "g1", "name": "Acme" }, { "id": "g2", "name": "Shop", "collapsed": true }],
            "projects": [
                { "id": "a", "name": "acme-api", "groupId": "g1" },
                { "id": "b", "name": "shop-web", "groupId": "gone" }
            ]
        }"#;
    let cfg = migrate(serde_json::from_str::<ConfigState>(json).unwrap());
    assert_eq!(cfg.groups.len(), 2);
    assert!(!cfg.groups[0].collapsed && cfg.groups[1].collapsed);
    assert_eq!(cfg.projects[0].group_id.as_deref(), Some("g1"));
    assert_eq!(cfg.projects[1].group_id, None);
    let v = serde_json::to_value(&cfg).unwrap();
    assert_eq!(v["projects"][0]["groupId"], "g1");
    assert_eq!(v["groups"][1]["collapsed"], true);
}

#[test]
fn test_migrate_drops_dangling_active_project() {
    let json = r#"{ "version": 6, "projects": [], "activeProjectId": "gone" }"#;
    let cfg = migrate(serde_json::from_str::<ConfigState>(json).unwrap());
    assert!(cfg.active_project_id.is_none());
}

#[test]
fn test_project_name_from_path() {
    assert_eq!(project_name_from_path(r"C:\dev\acme\acme-web"), "acme-web");
    assert_eq!(project_name_from_path("/home/u/shop/"), "shop");
}

#[test]
fn test_container_runtime_roundtrip_camel_case() {
    let cfg = ConfigState {
        container_runtime: "wslc".to_string(),
        ..Default::default()
    };
    let json = serde_json::to_string(&cfg).unwrap();
    assert!(json.contains("\"containerRuntime\":\"wslc\""));
    let back: ConfigState = serde_json::from_str(&json).unwrap();
    assert_eq!(back.container_runtime, "wslc");
}

#[test]
fn test_migrate_v2_idempotent() {
    // Config v2 dgn profil custom aktif tidak boleh diubah/ditimpa.
    let original = ConfigState {
        version: 2,
        selected_service_ids: vec!["mongodb".to_string()],
        profiles: vec![
            Profile {
                id: "p-abc".to_string(),
                name: "Kerja".to_string(),
                service_ids: vec!["mongodb".to_string()],
            },
            Profile {
                id: "p-xyz".to_string(),
                name: "Sampingan".to_string(),
                service_ids: vec!["mysql".to_string(), "minio".to_string()],
            },
        ],
        active_profile_id: Some("p-abc".to_string()),
        ..Default::default()
    };

    let migrated = migrate(original.clone());
    assert_eq!(migrated.version, CURRENT_VERSION);
    assert_eq!(migrated.profiles.len(), 2);
    assert_eq!(migrated.active_profile_id.as_deref(), Some("p-abc"));
    assert_eq!(migrated.selected_service_ids, vec!["mongodb"]);
}

#[test]
fn test_migrate_invalid_active_falls_back_to_first() {
    // active_profile_id menunjuk profil yang tak ada → fallback ke profil pertama.
    let cfg = ConfigState {
        version: 2,
        profiles: vec![Profile {
            id: "p-1".to_string(),
            name: "Satu".to_string(),
            service_ids: vec!["redis".to_string()],
        }],
        active_profile_id: Some("hilang".to_string()),
        ..Default::default()
    };
    let cfg = migrate(cfg);
    assert_eq!(cfg.active_profile_id.as_deref(), Some("p-1"));
    assert_eq!(cfg.selected_service_ids, vec!["redis"]);
}

#[test]
fn test_migrate_v2_to_v3_adds_empty_sites() {
    // Config v2 (punya profiles, tanpa field `sites`) → migrasi isi sites=[]
    // via serde default + bump versi ke 3. Profil existing tak berubah.
    let json = r#"{
            "version": 2,
            "selectedServiceIds": ["mysql"],
            "profiles": [{ "id": "default", "name": "Default", "serviceIds": ["mysql"] }],
            "activeProfileId": "default",
            "autoStart": false,
            "rememberSession": true,
            "minimizeToTray": true
        }"#;
    let cfg: ConfigState = serde_json::from_str(json).expect("parse gagal");
    assert!(cfg.sites.is_empty());
    let cfg = migrate(cfg);
    assert_eq!(cfg.version, CURRENT_VERSION);
    assert!(cfg.sites.is_empty());
    // Profil existing dipertahankan (migrasi v2→v3 tak menyentuh profiles).
    assert_eq!(cfg.profiles.len(), 1);
    assert_eq!(cfg.active_profile_id.as_deref(), Some("default"));
}

#[test]
fn test_empty_config_gets_default_profile() {
    // Config kosong total → default 1 profil aktif.
    let cfg: ConfigState = serde_json::from_str("{}").expect("parse gagal");
    let cfg = migrate(cfg);
    assert_eq!(cfg.profiles.len(), 1);
    assert_eq!(cfg.active_profile_id.as_deref(), Some("default"));
}
