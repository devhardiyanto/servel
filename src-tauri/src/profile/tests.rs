use super::*;

const RUN: &str = include_str!("testdata/run.json");

fn edges_of(v: Value) -> Vec<(Option<String>, String, Edge)> {
    parse_edges(v.as_object().unwrap())
}

#[test]
fn probe_reads_build_and_extension() {
    let out = "8.4.14\nC:\\php\\php.exe\next\n\n8.4\n0\n8\n\n";
    let p = parse_probe(out, |f| f.ends_with("php_xhprof.dll")).unwrap();
    assert_eq!(p.version, "8.4.14");
    assert_eq!(p.build, Some(crate::pecl::PhpBuild { minor: "8.4".into(), thread_safe: false, x64: true }));
    assert!(p.file.is_some());
    assert_eq!(p.loaded, None);
    assert_eq!(p.prepend, None);
    let out = "8.3.6\n/usr/bin/php\n/usr/lib/php/20230831\n2.3.10\n8.3\n1\n8\n/srv/acme-shop/prepend.php\n";
    let p = parse_probe(out, |_| false).unwrap();
    assert_eq!(p.ext_dir, PathBuf::from("/usr/lib/php/20230831"));
    assert_eq!(p.loaded.as_deref(), Some("2.3.10"));
    assert!(p.build.unwrap().thread_safe);
    assert_eq!(p.prepend.as_deref(), Some("/srv/acme-shop/prepend.php"));
    assert!(parse_probe("PHP Warning: x\n", |_| true).is_none());
    assert!(parse_probe("", |_| true).is_none());
}

#[test]
fn stub_and_ini() {
    assert_eq!(php_str("C:\\a\\it's"), "'C:\\\\a\\\\it\\'s'");
    let stub = stub_text(Path::new("/data/profile/profile.php"), Path::new("/data/profile/p1"), Some("/data/dumps/prepend.php"));
    assert!(stub.starts_with("<?php\n"));
    assert!(stub.contains("(require '/data/profile/profile.php')('/data/profile/p1');"));
    assert!(stub.contains("require_once '/data/dumps/prepend.php';"));
    assert!(!stub_text(Path::new("/a"), Path::new("/b"), None).contains("require_once"));
    let ini = ini_text(Some(Path::new("C:\\php\\ext\\php_xhprof.dll")), Path::new("C:\\data\\p1\\prepend.php"));
    assert!(ini.contains("extension=\"C:/php/ext/php_xhprof.dll\""));
    assert!(ini.contains("auto_prepend_file=\"C:/data/p1/prepend.php\""));
    assert!(!ini_text(None, Path::new("/x")).contains("extension="));
}

#[test]
fn edge_names() {
    assert_eq!(split_edge("main()==>foo"), (Some("main()"), "foo"));
    assert_eq!(split_edge("main()"), (None, "main()"));
    assert_eq!(base_name("foo@2"), "foo");
    assert_eq!(base_name("App\\A::b@12"), "App\\A::b");
    assert_eq!(base_name("user@example"), "user@example");
    assert_eq!(base_name("@1"), "@1");
}

#[test]
fn functions_inclusive_exclusive_and_recursion() {
    let e = edges_of(serde_json::json!({
        "main()": {"ct": 1, "wt": 1000},
        "main()==>a": {"ct": 1, "wt": 600},
        "main()==>b": {"ct": 2, "wt": 300},
        "a==>b": {"ct": 3, "wt": 200},
        "b==>b@1": {"ct": 1, "wt": 50},
        "a==>PDOStatement::execute": {"ct": 4, "wt": "250"},
    }));
    let f = functions(&e);
    let get = |n: &str| f.iter().find(|x| x.0 == n).cloned().unwrap();
    assert_eq!(f[0].0, "main()");
    assert_eq!(get("main()"), ("main()".into(), 1, 1000, 100));
    assert_eq!(get("a"), ("a".into(), 1, 600, 150));
    // b: 2 + 3 panggilan + 1 rekursi; inclusive dari level terluar saja
    // (300 + 200); exclusive = (500 - 50) + 50.
    assert_eq!(get("b"), ("b".into(), 6, 500, 500));
    assert_eq!(get("PDOStatement::execute"), ("PDOStatement::execute".into(), 4, 250, 250));
    assert!(!f.iter().any(|x| x.0.contains('@')));
}

#[test]
fn flame_splits_children_by_share() {
    let e = edges_of(serde_json::json!({
        "main()": {"ct": 1, "wt": 1000},
        "main()==>a": {"ct": 1, "wt": 600},
        "main()==>b": {"ct": 1, "wt": 200},
        "a==>b": {"ct": 1, "wt": 200},
        "b==>c": {"ct": 2, "wt": 400},
    }));
    let (names, rects) = flame(&e);
    let at = |n: &str, d: usize| rects.iter().filter(|r| names[r.n] == n && r.d == d).cloned().collect::<Vec<_>>();
    assert_eq!(at("main()", 0), vec![Rect { n: 0, d: 0, x: 0.0, w: 1000.0 }]);
    assert_eq!(at("a", 1)[0].w, 600.0);
    assert_eq!(at("b", 1)[0].x, 600.0);
    // b (400 total) punya c 400; dipanggil 200 dari main → c selebar 200.
    assert_eq!(at("c", 2)[0].w, 200.0);
    assert_eq!(at("c", 3)[0].w, 200.0);
    // Kotak anak tidak melebihi induknya.
    for r in &rects {
        assert!(r.x >= 0.0 && r.x + r.w <= 1000.0 + 1e-6);
    }
    assert_eq!(flame(&[]).1.len(), 0);
}

#[test]
fn flame_survives_cycles() {
    // Data rusak dengan siklus tetap berhenti.
    let e = edges_of(serde_json::json!({
        "main()": {"ct": 1, "wt": 100},
        "main()==>a": {"ct": 1, "wt": 100},
        "a==>b": {"ct": 1, "wt": 100},
        "b==>a": {"ct": 1, "wt": 100},
    }));
    let (_, rects) = flame(&e);
    assert!(rects.len() < 10);
}

#[test]
fn parse_real_run() {
    let p = parse_run(RUN, "C:\\dev\\acme-shop").unwrap();
    assert_eq!(p.method, "GET");
    assert_eq!(p.uri, "/invoices?page=2");
    assert_eq!(p.status, 200);
    assert_eq!(p.id, "1765280000000");
    assert_eq!(p.total, 690_000);
    assert_eq!(p.functions[0].name, "main()");
    let ctrl = p.functions.iter().find(|f| f.name == "App\\Http\\Controllers\\InvoiceController::index").unwrap();
    assert_eq!(ctrl.line, Some(14));
    assert!(ctrl.own);
    let vendor = p.functions.iter().find(|f| f.name.starts_with("Illuminate\\Database\\Connection::select")).unwrap();
    assert!(vendor.file.is_some() && !vendor.own);
    let pdo = p.functions.iter().find(|f| f.name == "PDOStatement::execute").unwrap();
    assert_eq!((pdo.calls, pdo.incl, pdo.excl), (27, 261_000, 261_000));
    assert!(pdo.file.is_none());
    assert!(!p.flame.is_empty());
    assert_eq!(p.function_count, p.functions.len());
}

#[test]
fn empty_and_broken_runs() {
    let p = parse_run(r#"{"id":"1","method":"GET","uri":"/","data":{}}"#, "/srv/acme").unwrap();
    assert!(p.functions.is_empty() && p.flame.is_empty());
    assert_eq!(p.total, 0);
    assert!(parse_run("{not json", "/srv").unwrap_err().contains("could not be read"));
    let p = parse_run(r#"{"id":12,"data":[]}"#, "/srv").unwrap();
    assert_eq!(p.id, "12");
}

#[test]
fn own_files_exclude_vendor() {
    assert!(under("C:\\dev\\Acme-Shop\\app\\X.php", "c:/dev/acme-shop"));
    assert!(!under("C:\\dev\\acme-shop\\vendor\\x.php", "C:\\dev\\acme-shop"));
    assert!(!under("/srv/acme-shop-2/app/x.php", "/srv/acme-shop"));
    assert!(!under("/srv/x.php", ""));
}

#[test]
fn paths_and_ids() {
    assert_eq!(clean_path("").unwrap(), "");
    assert_eq!(clean_path(" invoices* ").unwrap(), "/invoices*");
    assert!(clean_path("/a b").is_err());
    assert!(valid_id("1765280000000"));
    assert!(!valid_id("../x"));
    assert!(!valid_id(""));
}

#[test]
fn runs_are_listed_newest_first_and_pruned() {
    let dir = std::env::temp_dir().join(format!("kova-profile-runs-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    for i in 0..12u64 {
        std::fs::write(dir.join(format!("{}.json", 1000 + i)), "{}").unwrap();
    }
    std::fs::write(dir.join("999.json"), "{}").unwrap();
    std::fs::write(dir.join("x.tmp"), "").unwrap();
    std::fs::write(dir.join("bad.json"), "").unwrap();
    let ids = list_run_ids(&dir);
    assert_eq!(ids.len(), KEEP_RUNS);
    assert_eq!(ids[0], "1011");
    assert!(!dir.join("999.json").exists());
    assert!(dir.join("bad.json").exists());
    let s = summary_of(&dir.join("1011.json")).unwrap();
    assert_eq!((s.id.as_str(), s.method.as_str()), ("1011", "GET"));
    let _ = std::fs::remove_dir_all(&dir);
}

fn http_get(port: u16, path: &str) -> String {
    use std::io::{Read, Write};
    // `php -S` bisa menerima koneksi sebelum siap melayani (respons
    // kosong di runner CI yang lambat): ulangi sampai ada respons HTTP.
    let mut last = String::new();
    for _ in 0..50 {
        if let Ok(mut c) = std::net::TcpStream::connect(("127.0.0.1", port)) {
            let _ = c.set_read_timeout(Some(std::time::Duration::from_secs(5)));
            let _ = write!(c, "GET {} HTTP/1.0\r\nHost: localhost\r\n\r\n", path);
            let mut s = String::new();
            let _ = c.read_to_string(&mut s);
            if s.starts_with("HTTP/") {
                return s;
            }
            last = s;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    last
}

/// PHP sungguhan (server bawaan `php -S`) dengan xhprof tiruan: prepend
/// Kova hanya merekam request yang cocok, sekali saja, dan hasilnya
/// terbaca parser. Dilewati bila php tidak ada.
#[test]
fn real_php_records_one_matching_request() {
    if std::process::Command::new("php").arg("-v").output().map(|o| !o.status.success()).unwrap_or(true) {
        return;
    }
    let dir = std::env::temp_dir().join(format!("kova-profile-php-{}", std::process::id()));
    let root = dir.join("www");
    std::fs::create_dir_all(&root).unwrap();
    let profile_php = dir.join("profile.php");
    std::fs::write(&profile_php, PROFILE_PHP).unwrap();
    // xhprof tiruan bila ekstensi asli tidak ada, lalu stub Kova.
    let fake = "if (!function_exists('xhprof_enable')) { function xhprof_enable($f = 0) {} \
                function xhprof_disable() { return ['main()' => ['ct' => 1, 'wt' => 900], 'main()==>acme_work' => ['ct' => 2, 'wt' => 700]]; } }\n";
    let stub = stub_text(&profile_php, &dir, None).replacen("<?php\n", &format!("<?php\n{}", fake), 1);
    std::fs::write(dir.join("prepend.php"), stub).unwrap();
    std::fs::write(root.join("index.php"), "<?php function acme_work() { return 1; } acme_work(); acme_work(); echo 'ok';").unwrap();
    let armed = Armed { id: "42".into(), path: "/invoices".into(), skip_assets: true, expires: now_secs() + 60 };
    std::fs::write(dir.join("armed.json"), serde_json::to_string(&armed).unwrap()).unwrap();
    let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let mut server = std::process::Command::new("php")
        .arg("-d")
        .arg(format!("auto_prepend_file={}", dir.join("prepend.php").display()))
        .args(["-S", &format!("127.0.0.1:{}", port), "-t"])
        .arg(&root)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    // Tidak cocok: path lain dan aset.
    let first = http_get(port, "/");
    assert!(first.contains("ok"), "unexpected response from php -S: {:?}", first);
    http_get(port, "/invoices/app.css");
    assert!(dir.join("armed.json").exists());
    assert!(http_get(port, "/invoices?page=2").contains("ok"));
    http_get(port, "/invoices");
    let run = dir.join("runs").join("42.json");
    for _ in 0..30 {
        if run.exists() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    let _ = server.kill();
    let _ = server.wait();
    assert!(!dir.join("armed.json").exists());
    let ids = list_run_ids(&dir.join("runs"));
    let text = std::fs::read_to_string(&run).unwrap_or_default();
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(ids, vec!["42".to_string()]);
    let p = parse_run(&text, "/srv/acme-shop").unwrap();
    assert_eq!(p.uri, "/invoices?page=2");
    assert_eq!(p.total, 900);
    let work = p.functions.iter().find(|f| f.name == "acme_work").unwrap();
    assert_eq!((work.calls, work.incl), (2, 700));
    assert!(work.file.as_deref().is_some_and(|f| f.ends_with("index.php")));
    assert_eq!(work.line, Some(1));
}
