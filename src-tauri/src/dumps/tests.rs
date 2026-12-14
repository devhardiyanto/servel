use super::*;

#[test]
fn registry_key_matches_prepend() {
    assert_eq!(registry_key("C:\\dev\\Acme-Api\\"), "c:/dev/acme-api");
    assert_eq!(registry_key("/home/dev/shop/"), "/home/dev/shop");
}

#[test]
fn scan_dir_keeps_the_default() {
    let ours = Path::new("/data/dumps/ini");
    let sep = if cfg!(windows) { ';' } else { ':' };
    assert_eq!(scan_dir_value(None, ours), format!("{}/data/dumps/ini", sep));
    assert_eq!(scan_dir_value(Some("/etc/php"), ours), format!("/etc/php{}/data/dumps/ini", sep));
}

#[test]
fn receiver_keeps_count_and_size_limits() {
    let mut r = Receiver::default();
    for i in 0..(KEEP + 5) {
        r.push(serde_json::json!({ "i": i }), 10);
    }
    assert_eq!(r.items.len(), KEEP);
    assert_eq!(r.bytes, KEEP * 10);
    assert_eq!(r.items.front().unwrap().0["i"], 5);
    // Satu dump besar menggusur yang lama, tetapi dump terbaru selalu ada.
    r.push(serde_json::json!({ "big": true }), KEEP_BYTES + 1);
    assert_eq!(r.items.len(), 1);
    assert_eq!(r.bytes, KEEP_BYTES + 1);
}

/// `tree.php` dengan stub kelas VarDumper 7. Dilewati bila `php` tidak ada.
#[test]
fn tree_php_builds_nested_json() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/dumps");
    let run = |mode: &str| -> Option<Value> {
        let out = std::process::Command::new("php")
            .arg(dir.join("testdata/tree_stub.php"))
            .arg(dir.join("tree.php"))
            .arg(mode)
            .output()
            .ok()?;
        assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
        Some(serde_json::from_slice(&out.stdout).unwrap())
    };
    let Some(full) = run("full") else { return };
    assert_eq!(full["t"], "array");
    let user = &full["ch"][1];
    assert_eq!((user["k"].as_str(), user["t"].as_str(), user["c"].as_str()), (Some("user"), Some("object"), Some("App\\User")));
    assert_eq!(user["id"], 12);
    let kinds: Vec<&str> = user["ch"].as_array().unwrap().iter().map(|n| n["kt"].as_str().unwrap()).collect();
    assert_eq!(kinds, ["public", "protected", "private"]);
    assert_eq!(full["ch"][2]["cut"], 3);
    assert_eq!(full["ch"][2]["ch"][1]["cut"], 40);
    assert_eq!(full["ch"][3]["v"], "1.0");
    let small = run("small").unwrap();
    assert_eq!(small["more"], 2);
    let deep = run("deep").unwrap();
    assert_eq!(deep["ch"][1]["deep"], true);
    assert!(deep["ch"][1].get("ch").is_none());
}

/// Semua file PHP milik Kova lolos `php -l`. Dilewati bila `php` tidak ada.
#[test]
fn php_files_have_valid_syntax() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/dumps");
    for f in ["prepend.php", "receiver.php", "tree.php", "inspector.php", "recorder.php"] {
        let Ok(out) = std::process::Command::new("php").arg("-l").arg(dir.join(f)).output() else { return };
        assert!(out.status.success(), "{}: {}", f, String::from_utf8_lossy(&out.stdout));
    }
}

/// prepend.php: env Kova mengisi VAR_DUMPER_FORMAT, dan Inspector hanya
/// menyala bila manifest paket project ada.
#[test]
fn prepend_sets_inspector_env_only_with_a_package_manifest() {
    let base = std::env::temp_dir().join(format!("kova-prepend-{}", std::process::id()));
    let project = base.join("shop");
    std::fs::create_dir_all(project.join("bootstrap/cache")).unwrap();
    let prepend = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/dumps/prepend.php");
    let script = base.join("show.php");
    std::fs::write(
        &script,
        "<?php echo json_encode([$_SERVER['VAR_DUMPER_FORMAT'] ?? null, $_SERVER['APP_PACKAGES_CACHE'] ?? null, $_SERVER['KOVA_INSPECTOR'] ?? null]);",
    )
    .unwrap();
    let run = || -> Option<Value> {
        let out = std::process::Command::new("php")
            .arg("-d")
            .arg(format!("auto_prepend_file={}", prepend.display()))
            .arg(&script)
            .env("KOVA_DUMPS", "tcp://127.0.0.1:9912")
            .env("KOVA_PROJECT", &project)
            .env("KOVA_INSPECTOR_PACKAGES", "/data/p.php")
            .env("KOVA_INSPECTOR_SERVICES", "/data/s.php")
            .env_remove("APP_PACKAGES_CACHE")
            .output()
            .ok()?;
        Some(serde_json::from_slice(&out.stdout).unwrap())
    };
    let Some(without) = run() else {
        let _ = std::fs::remove_dir_all(&base);
        return;
    };
    assert_eq!(without, serde_json::json!(["tcp://127.0.0.1:9912", null, null]));
    std::fs::write(project.join("bootstrap/cache/packages.php"), "<?php return [];").unwrap();
    assert_eq!(run().unwrap(), serde_json::json!(["tcp://127.0.0.1:9912", "/data/p.php", "1"]));
    let _ = std::fs::remove_dir_all(&base);
}

/// "Also show dumps in the page": dump dikirim ke Kova dan tetap ditulis lokal.
#[test]
fn echo_handler_sends_and_prints() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/dumps");
    let Ok(out) = std::process::Command::new("php")
        .arg(dir.join("testdata/echo_stub.php"))
        .arg(dir.join("inspector.php"))
        .output()
    else {
        return;
    };
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains("CLI:{\"a\":1}"), "{}", text);
    assert!(text.contains("server:{\"a\":1}:tcp://127.0.0.1:9"), "{}", text);
    assert!(text.contains("providers:cli,source"), "{}", text);
}

/// inspector.php dengan stub Laravel: satu batch per request, terkirim sekali.
#[test]
fn inspector_php_records_a_request() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/dumps");
    let Ok(out) = std::process::Command::new("php")
        .arg(dir.join("testdata/inspector_stub.php"))
        .arg(dir.join("inspector.php"))
        .output()
    else {
        return;
    };
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let sent: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(sent.as_array().unwrap().len(), 1, "terkirim sekali walau shutdown juga flush");
    assert_eq!(sent[0]["context"]["kova"]["inspector"], 1);
    let b = &sent[0]["batch"];
    assert_eq!(b["request"]["uri"], "/users?page=2");
    assert_eq!(b["status"], 500);
    let types: Vec<&str> = b["events"].as_array().unwrap().iter().map(|e| e["type"].as_str().unwrap()).collect();
    assert_eq!(types, ["route", "view", "query", "query", "query", "log", "exception"]);
    assert_eq!(b["events"][4]["bindings"][0], 3);
    // NB1-NB3: controller, view dengan datanya, dan baris app yang menjalankan query.
    assert_eq!(b["events"][0]["action"], "UserController@index");
    assert_eq!(b["request"]["action"], "UserController@index");
    assert_eq!(b["events"][1]["name"], "users.index");
    assert_eq!(b["events"][1]["file"], "resources/views/users/index.blade.php");
    assert_eq!(b["events"][1]["data"]["users"], "ArrayObject(2)");
    assert_eq!(b["events"][1]["data"]["title"], "'Users'");
    assert!(b["events"][1]["data"].get("__env").is_none());
    assert_eq!(b["events"][2]["file"], "inspector_stub.php");
    assert!(b["events"][2]["line"].as_u64().unwrap() > 0);
}

#[test]
fn laravel_cache_paths() {
    assert_eq!(
        laravel_cache_env(Path::new("/home/dev/shop"), Path::new("/data/kova/dumps/laravel/ab/packages.php")).as_deref(),
        Some("/data/kova/dumps/laravel/ab/packages.php")
    );
    assert_eq!(
        relative(Path::new("/home/dev/shop"), Path::new("/home/dev/.local/kova/p.php")).as_deref(),
        Some("../.local/kova/p.php")
    );
    assert_eq!(relative(Path::new("/a/b/c"), Path::new("/a/x.php")).as_deref(), Some("../../x.php"));
}

/// Wrapper manifest dijalankan PHP sungguhan: paket project tetap ada,
/// provider Inspector ditambahkan. Dilewati bila `php` tidak ada.
#[test]
fn packages_wrapper_keeps_project_packages() {
    let dir = std::env::temp_dir().join(format!("kova-wrapper-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let real = dir.join("it's packages.php");
    std::fs::write(&real, "<?php return ['laravel/sanctum' => ['providers' => ['Laravel\\\\Sanctum\\\\SanctumServiceProvider']]];").unwrap();
    let wrapper = dir.join("wrapper.php");
    std::fs::write(&wrapper, packages_wrapper(&real.to_string_lossy())).unwrap();
    let out = std::process::Command::new("php")
        .args(["-r", &format!("echo json_encode(include {:?});", wrapper.to_string_lossy())])
        .output();
    let _ = std::fs::remove_dir_all(&dir);
    let Ok(out) = out else { return };
    let v: Value = serde_json::from_slice(&out.stdout).unwrap_or_else(|_| panic!("{}", String::from_utf8_lossy(&out.stderr)));
    assert_eq!(v["laravel/sanctum"]["providers"][0], "Laravel\\Sanctum\\SanctumServiceProvider");
    assert_eq!(v["kova/inspector"]["providers"][0], "Kova\\Inspector\\InspectorServiceProvider");
}

#[test]
fn install_writes_an_ini_that_points_at_prepend() {
    let base = std::env::temp_dir().join(format!("kova-dumps-test-{}", std::process::id()));
    let (ini_dir, receiver) = install(&base).unwrap();
    let ini = std::fs::read_to_string(ini_dir.join("kova-dumps.ini")).unwrap();
    assert!(ini.contains("auto_prepend_file=\""));
    assert!(ini.contains("prepend.php\""));
    assert!(!ini.contains('\\'));
    assert!(receiver.is_file());
    assert_eq!(std::fs::read_to_string(base.join("recorder.php")).unwrap(), include_str!("recorder.php"));
    update_registry(&base, "/home/dev/Shop", Some(serde_json::json!({ "target": "tcp://127.0.0.1:9" })));
    let reg = std::fs::read_to_string(base.join("projects.json")).unwrap();
    assert!(reg.contains("\"/home/dev/shop\":{\"target\":\"tcp://127.0.0.1:9\"}"));
    update_registry(&base, "/home/dev/Shop", None);
    assert_eq!(std::fs::read_to_string(base.join("projects.json")).unwrap(), "{}");
    let _ = std::fs::remove_dir_all(&base);
}
