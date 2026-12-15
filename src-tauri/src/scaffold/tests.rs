use super::*;

#[test]
fn proxy_skips_the_online_check() {
    assert!(proxy_configured(|k| (k == "https_proxy").then(|| "http://proxy.local:3128".to_string())));
    assert!(!proxy_configured(|k| (k == "HTTPS_PROXY").then(|| "  ".to_string())));
    assert!(!proxy_configured(|_| None));
}

fn plan_t(template: Template, name: &str, version: Option<&str>, uv: bool) -> Vec<Step> {
    plan(template, StarterKit::None, name, version, uv)
}

#[test]
fn laravel_starter_kit_uses_the_official_repo_and_builds_assets() {
    let s = plan(Template::Laravel, StarterKit::React, "acme-shop", None, false);
    assert_eq!(s[0].label(), "composer create-project laravel/react-starter-kit acme-shop --no-interaction --prefer-dist");
    assert_eq!(s[1].label(), "npm install");
    assert_eq!(s[2].label(), "npm run build");
    assert_eq!(plan(Template::Laravel, StarterKit::None, "x", None, false).len(), 1);
    let k: StarterKit = serde_json::from_str("\"livewire\"").unwrap();
    assert_eq!(k, StarterKit::Livewire);
}

#[test]
fn database_names_and_commands() {
    assert_eq!(db_name("shop-api"), "shop_api");
    assert_eq!(db_name("Shop.Api_v2"), "shop_api_v2");
    assert_eq!(db_name("2fa"), "_2fa");
    let m = create_db_command("mysql", "shop_api").unwrap();
    assert!(m.contains("CREATE DATABASE IF NOT EXISTS `shop_api`"));
    let p = create_db_command("postgres", "shop_api").unwrap();
    assert!(p.contains("datname='shop_api'") && p.contains(r#"CREATE DATABASE "shop_api""#));
    assert!(create_db_command("redis", "x").is_none());
}

#[test]
fn env_lines_are_replaced_in_place() {
    let laravel11 = "APP_NAME=Laravel\nDB_CONNECTION=sqlite\n# DB_HOST=127.0.0.1\n# DB_PORT=3306\nCACHE_STORE=database\n";
    let pairs = vec![
        ("DB_CONNECTION".to_string(), "mysql".to_string()),
        ("DB_HOST".to_string(), "127.0.0.1".to_string()),
        ("DB_PORT".to_string(), "3307".to_string()),
        ("REDIS_HOST".to_string(), "127.0.0.1".to_string()),
    ];
    assert_eq!(
        set_env(laravel11, &pairs),
        "APP_NAME=Laravel\nDB_CONNECTION=mysql\nDB_HOST=127.0.0.1\nDB_PORT=3307\nCACHE_STORE=database\nREDIS_HOST=127.0.0.1\n"
    );
    // Kunci yang mirip (DB_HOST_X) tidak ikut diganti.
    assert_eq!(set_env("DB_HOST_X=1\n", &[("DB_HOST".into(), "h".into())]), "DB_HOST_X=1\nDB_HOST=h\n");
    let kept = keep_known_cache_key(laravel11, vec![("CACHE_STORE".into(), "redis".into()), ("CACHE_DRIVER".into(), "redis".into())]);
    assert_eq!(kept, vec![("CACHE_STORE".to_string(), "redis".to_string())]);
}

#[test]
fn env_pairs_follow_service_ports() {
    let defs: Vec<crate::commands::services::ServiceDef> =
        serde_json::from_str(include_str!("../../../assets/services/services.json")).unwrap();
    let c = Connect { database: Some("postgres".into()), cache: Some("redis".into()), mail: true, migrate: false };
    let pairs: HashMap<String, String> = env_pairs(&c, &defs, "shop_api", false).into_iter().collect();
    assert_eq!(pairs["DB_CONNECTION"], "pgsql");
    assert_eq!(pairs["DB_PORT"], "5432");
    assert_eq!(pairs["DB_DATABASE"], "shop_api");
    assert_eq!(pairs["REDIS_PORT"], "6379");
    assert_eq!(pairs["MAIL_PORT"], "1025");
    assert!(!pairs.contains_key("CACHE_STORE"));
}

#[test]
fn connect_options_are_checked() {
    let c = Connect { database: Some("mysql".into()), migrate: true, ..Default::default() };
    assert!(c.validate(Template::Laravel).is_ok());
    assert!(c.validate(Template::Vue).is_err());
    assert!(Connect { database: Some("sqlite".into()), ..Default::default() }.validate(Template::Laravel).is_err());
    assert!(Connect { migrate: true, ..Default::default() }.validate(Template::Laravel).is_err());
    assert!(Connect::default().validate(Template::Go).is_ok());
}

#[test]
fn names_are_strict() {
    assert!(validate_name("shop-api", Template::Vue).is_ok());
    assert!(validate_name("Shop_Api.v2", Template::Laravel).is_ok());
    assert!(validate_name("ShopApi", Template::Vue).is_err());
    for bad in ["", ".hidden", "-x", "a b", "a&b", "a;rm", "x.", "con", "CON.txt", "lpt1", "../x", "a/b", "a\\b", "é"] {
        assert!(validate_name(bad, Template::Laravel).is_err(), "{bad:?}");
    }
    assert!(validate_name(&"a".repeat(65), Template::Go).is_err());
}

#[test]
fn plans_use_official_commands() {
    let l = plan_t(Template::Laravel, "shop-api", None, false);
    assert_eq!(l[0].label(), "composer create-project laravel/laravel shop-api --no-interaction --prefer-dist");
    let v = plan_t(Template::Vue, "docs-site", Some("22"), false);
    assert_eq!(v[0].label(), "npm create --yes vite@latest docs-site -- --template vue-ts --no-interactive");
    assert_eq!(v[1], Step::run("npm", &["install"], true));
    assert_eq!(v.last().unwrap().label(), "mise use node@22");
    assert!(plan_t(Template::Nuxt, "web", None, false)[0].label().starts_with("npx --yes nuxi@latest init web"));
    let g = plan_t(Template::Go, "Billing-Worker", None, false);
    assert_eq!(g[0], Step::Mkdir);
    assert_eq!(g[1].label(), "go mod init billing-worker");
    assert!(matches!(g[2], Step::Write { file: "main.go", .. }));
    assert_eq!(plan_t(Template::Python, "api", None, true)[0].label(), "uv init api --app --no-workspace");
    let venv = plan_t(Template::Python, "api", Some("3.12"), false);
    assert_eq!(venv[0], Step::Mkdir);
    assert!(venv[1].label().ends_with("-m venv .venv"));
    assert_eq!(venv.last().unwrap().label(), "mise use python@3.12");
}

#[test]
fn generated_files_are_detected() {
    let dir = std::env::temp_dir().join(format!("kova-scaffold-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("go")).unwrap();
    std::fs::write(dir.join("go/go.mod"), "module x\n").unwrap();
    std::fs::write(dir.join("go/main.go"), GO_MAIN).unwrap();
    assert_eq!(detect::detect(&dir.join("go")).command, "go run .");
    std::fs::create_dir_all(dir.join("py")).unwrap();
    std::fs::write(dir.join("py/main.py"), PY_MAIN).unwrap();
    let d = detect::detect(&dir.join("py"));
    assert_eq!(d.kind, "python");
    assert!(d.command.ends_with("main.py"));
    let _ = std::fs::remove_dir_all(&dir);
}

/// CR-02: cancel yang tiba sebelum `run` dimulai tidak dihapus; folder tidak dibuat.
#[tokio::test]
async fn cancel_before_run_is_honoured() {
    let app = tauri::test::mock_app();
    app.manage(Jobs::default());
    let h = app.handle().clone();
    let parent = std::env::temp_dir().join(format!("kova-scaffold-cancel-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&parent);
    std::fs::create_dir_all(&parent).unwrap();
    lock(&h.state::<Jobs>().cancelled).insert("early".into());
    let r = run(&h, "early".into(), Template::Go, StarterKit::None, parent.to_string_lossy().into_owned(), "billing-worker".into(), None, vec![]).await;
    assert_eq!(r.err().as_deref(), Some("Cancelled."));
    assert!(!parent.join("billing-worker").exists());
    assert!(!lock(&h.state::<Jobs>().cancelled).contains("early"), "penanda dipakai sekali");
    let _ = std::fs::remove_dir_all(&parent);
}

/// Jalankan template Go dan Python sungguhan bila tool-nya ada (tanpa jaringan).
#[tokio::test]
async fn go_and_python_templates_run_end_to_end() {
    let app = tauri::test::mock_app();
    app.manage(Jobs::default());
    let h = app.handle().clone();
    let parent = std::env::temp_dir().join(format!("kova-scaffold-run-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&parent);
    std::fs::create_dir_all(&parent).unwrap();
    let p = parent.to_string_lossy().into_owned();
    if resolve("go", None).is_some() {
        let c = run(&h, "j1".into(), Template::Go, StarterKit::None, p.clone(), "billing-worker".into(), None, vec![]).await.unwrap();
        assert_eq!(c.suggestion.detection.kind, "go");
        assert!(parent.join("billing-worker/go.mod").is_file());
        // Folder yang sudah ada ditolak, tidak ditimpa.
        assert!(run(&h, "j2".into(), Template::Go, StarterKit::None, p.clone(), "billing-worker".into(), None, vec![]).await.is_err());
    }
    if resolve(if cfg!(windows) { "python" } else { "python3" }, None).is_some() || resolve("uv", None).is_some() {
        let c = run(&h, "j3".into(), Template::Python, StarterKit::None, p.clone(), "docs-site".into(), None, vec![]).await.unwrap();
        assert_eq!(c.suggestion.detection.kind, "python");
        assert!(c.suggestion.port >= 8000);
    }
    let _ = std::fs::remove_dir_all(&parent);
}

#[test]
fn resolve_finds_programs_on_the_given_path() {
    let dir = std::env::temp_dir().join(format!("kova-resolve-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let name = if cfg!(windows) { "fakeprog.cmd" } else { "fakeprog" };
    std::fs::write(dir.join(name), "").unwrap();
    let path = dir.to_string_lossy().into_owned();
    assert_eq!(resolve("fakeprog", Some(&path)), Some(dir.join(name)));
    assert_eq!(resolve("nope-not-here", Some(&path)), None);
    let _ = std::fs::remove_dir_all(&dir);
}
