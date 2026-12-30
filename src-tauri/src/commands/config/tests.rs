#[test]
fn corrupt_config_is_copied_once() {
    let dir = std::env::temp_dir().join(format!("kova-cfg-corrupt-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("config.json");
    std::fs::write(&path, "{ broken").unwrap();
    let copy = super::keep_corrupt_copy(&path, "{ broken").expect("copy");
    assert_eq!(std::fs::read_to_string(copy).unwrap(), "{ broken");
    assert!(super::keep_corrupt_copy(&path, "{ broken").is_none());
    let _ = std::fs::remove_dir_all(&dir);
}

use super::*;

#[test]
fn effective_env_layers_active_environment_over_default() {
    let mut p = Project {
        id: "p".into(),
        name: "billing-worker".into(),
        env: [("APP_ENV".to_string(), "local".to_string()), ("DATABASE_URL".to_string(), "local_db".to_string())].into(),
        envs: vec![ProjectEnv {
            name: "tenant-acme".into(),
            vars: [("DATABASE_URL".to_string(), "acme_db".to_string()), ("TENANT_ID".to_string(), "acme".to_string())].into(),
        }],
        ..Default::default()
    };
    assert_eq!(p.effective_env(), p.env);
    p.active_env = Some("tenant-acme".into());
    let e = p.effective_env();
    assert_eq!(e["APP_ENV"], "local");
    assert_eq!(e["DATABASE_URL"], "acme_db");
    assert_eq!(e["TENANT_ID"], "acme");
    // Environment yang sudah dihapus = Default.
    p.active_env = Some("gone".into());
    assert_eq!(p.effective_env(), p.env);
    assert!(p.active_env_entry().is_none());
}

#[test]
fn project_without_envs_serializes_like_before() {
    let p = Project { id: "p".into(), name: "x".into(), ..Default::default() };
    let v = serde_json::to_value(&p).unwrap();
    assert!(v.get("envs").is_none() && v.get("activeEnv").is_none() && v.get("groupId").is_none());
    let back: Project = serde_json::from_value(serde_json::json!({ "id": "p", "name": "x", "activeEnv": "t", "envs": [{ "name": "t", "vars": { "A": "1" } }] })).unwrap();
    assert_eq!(back.envs[0].vars["A"], "1");
    assert_eq!(back.active_env.as_deref(), Some("t"));
}

#[test]
fn existing_users_count_as_onboarded() {
    let fresh = migrate(ConfigState::default());
    assert!(!fresh.onboarded, "a brand-new install still sees onboarding");
    assert!(fresh.stop_services_on_quit);
    let mut used = ConfigState::default();
    used.profiles[0].service_ids = vec!["mysql".into()];
    assert!(migrate(used).onboarded);
    // Field lama tidak ada di JSON: default dipakai.
    let old: ConfigState = serde_json::from_str(r#"{"version":7}"#).unwrap();
    assert!(old.stop_services_on_quit && !old.onboarded);
}

#[test]
fn test_default_config_shape() {
    let cfg = ConfigState::default();
    assert_eq!(cfg.version, CURRENT_VERSION);
    assert!(cfg.sites.is_empty());
    assert!(!cfg.auto_start);
    assert!(cfg.remember_session);
    assert!(cfg.minimize_to_tray);
    assert!(cfg.selected_service_ids.is_empty());
    assert!(cfg.last_php_version.is_none());
    assert!(cfg.last_node_version.is_none());
    assert!(cfg.watched_path.is_none());
    // Instal baru: tepat 1 profil "Default" yang aktif.
    assert_eq!(cfg.profiles.len(), 1);
    assert_eq!(cfg.profiles[0].id, "default");
    assert_eq!(cfg.profiles[0].name, "Default");
    assert_eq!(cfg.active_profile_id.as_deref(), Some("default"));
}

#[test]
fn test_serialize_deserialize_roundtrip() {
    let original = ConfigState {
        version: 2,
        selected_service_ids: vec!["mysql".to_string(), "redis".to_string()],
        profiles: vec![Profile {
            id: "default".to_string(),
            name: "Default".to_string(),
            service_ids: vec!["mysql".to_string(), "redis".to_string()],
        }],
        active_profile_id: Some("default".to_string()),
        sites: Vec::new(),
        last_php_version: Some("8.3".to_string()),
        last_node_version: Some("20.0.0".to_string()),
        watched_path: Some("/home/user/project".to_string()),
        auto_start: true,
        auto_start_projects: true,
        remember_session: false,
        minimize_to_tray: true,
        notifications: true,
        ui_scale: 1.0,
        container_runtime: "auto".to_string(),
        version_provider: "auto".to_string(),
        projects: Vec::new(),
        groups: Vec::new(),
        active_project_id: None,
        stop_services_on_quit: true,
        onboarded: false,
        service_ports: Default::default(),
        custom_services: Vec::new(),
        service_no_restart: Vec::new(),
    };

    let json = serde_json::to_string(&original).expect("serialize gagal");

    // Verifikasi camelCase keys ada di JSON output
    assert!(json.contains("selectedServiceIds"));
    assert!(json.contains("lastPhpVersion"));
    assert!(json.contains("lastNodeVersion"));
    assert!(json.contains("watchedPath"));
    assert!(json.contains("autoStart"));
    assert!(json.contains("rememberSession"));
    assert!(json.contains("minimizeToTray"));
    assert!(json.contains("profiles"));
    assert!(json.contains("activeProfileId"));
    assert!(json.contains("serviceIds"));

    let restored: ConfigState = serde_json::from_str(&json).expect("deserialize gagal");
    assert_eq!(restored.version, original.version);
    assert_eq!(restored.selected_service_ids, original.selected_service_ids);
    assert_eq!(restored.profiles.len(), 1);
    assert_eq!(restored.profiles[0].service_ids, original.profiles[0].service_ids);
    assert_eq!(restored.active_profile_id, original.active_profile_id);
    // Site lama tidak pernah ditulis lagi.
    assert!(!json.contains("\"sites\""));
    assert_eq!(restored.last_php_version, original.last_php_version);
    assert_eq!(restored.last_node_version, original.last_node_version);
    assert_eq!(restored.watched_path, original.watched_path);
    assert_eq!(restored.auto_start, original.auto_start);
    assert_eq!(restored.remember_session, original.remember_session);
    assert_eq!(restored.minimize_to_tray, original.minimize_to_tray);
}

#[test]
fn test_parse_with_unknown_field() {
    // Field tak dikenal dilewati, bukan error.
    let json = r#"{
            "version": 1,
            "selectedServiceIds": ["mysql"],
            "autoStart": false,
            "rememberSession": true,
            "minimizeToTray": true,
            "unknownFutureField": "some_value",
            "anotherUnknown": 42
        }"#;

    let cfg: ConfigState = serde_json::from_str(json).expect("harus berhasil parse");
    assert_eq!(cfg.version, 1);
    assert_eq!(cfg.selected_service_ids, vec!["mysql"]);
    assert!(!cfg.auto_start);
    assert!(cfg.remember_session);
    assert!(cfg.minimize_to_tray);
}

#[test]
fn test_write_config_atomic_roundtrip() {
    // Tulis ke tempdir lalu baca ulang & verifikasi isi durable + benar.
    let mut dir = std::env::temp_dir();
    dir.push(format!("servel_test_{}", std::process::id()));
    let path = dir.join("config.json");

    let cfg = ConfigState {
        version: 2,
        selected_service_ids: vec!["mysql".to_string(), "minio".to_string()],
        profiles: vec![Profile {
            id: "default".to_string(),
            name: "Default".to_string(),
            service_ids: vec!["mysql".to_string(), "minio".to_string()],
        }],
        active_profile_id: Some("default".to_string()),
        sites: Vec::new(),
        last_php_version: Some("8.3".to_string()),
        last_node_version: None,
        watched_path: Some("/tmp/proj".to_string()),
        auto_start: true,
        auto_start_projects: true,
        remember_session: true,
        minimize_to_tray: false,
        notifications: true,
        ui_scale: 1.0,
        container_runtime: "wslc".to_string(),
        version_provider: "mise".to_string(),
        projects: vec![Project {
            id: "p1".into(),
            name: "acme-api".into(),
            path: r"C:\dev\acme\acme-api".into(),
            profile_id: Some("default".into()),
            kind: "laravel".into(),
            command: "php artisan serve --host=127.0.0.1 --port={port}".into(),
            port: 8001,
            auto_start: true,
            env: [("SSL_CERT_FILE".to_string(), r"C:\ca.crt".to_string())].into(),
            envs: Vec::new(),
            active_env: None,
            start_services: true,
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
        }],
        groups: Vec::new(),
        active_project_id: Some("p1".into()),
        stop_services_on_quit: true,
        onboarded: true,
        service_ports: Default::default(),
        custom_services: Vec::new(),
        service_no_restart: Vec::new(),
    };
    let json = serde_json::to_string_pretty(&cfg).expect("serialize");

    write_config_atomic(&path, &json).expect("write_config_atomic gagal");

    let raw = std::fs::read_to_string(&path).expect("baca ulang gagal");
    let restored: ConfigState = serde_json::from_str(&raw).expect("parse ulang gagal");
    assert_eq!(restored.selected_service_ids, cfg.selected_service_ids);
    assert_eq!(restored.last_php_version, cfg.last_php_version);
    assert_eq!(restored.watched_path, cfg.watched_path);
    assert!(restored.auto_start);
    assert!(!restored.minimize_to_tray);

    // tmp tidak boleh tersisa setelah rename.
    assert!(!path.with_extension("tmp").exists());

    let _ = std::fs::remove_dir_all(&dir);
}
