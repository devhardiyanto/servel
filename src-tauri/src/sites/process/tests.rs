use super::output::no_listen_hint;
#[test]
fn finds_the_printed_port() {
    use super::output::printed_port;
    assert_eq!(printed_port("  ➜  Local:   http://localhost:3000/"), Some(3000));
    assert_eq!(printed_port("INFO  Server running on [http://127.0.0.1:8001]."), Some(8001));
    assert_eq!(printed_port("listening on :8080"), Some(8080));
    assert_eq!(printed_port("Listening on port 4000"), Some(4000));
    assert_eq!(printed_port("Network: http://0.0.0.0:5173/"), Some(5173));
    assert_eq!(printed_port("connected to postgres at localhost:5432 then http://localhost:3001"), Some(3001));
    assert_eq!(printed_port("connected to localhost:5432"), None);
    assert_eq!(printed_port("GET /api 200 in 12ms"), None);
    assert_eq!(printed_port("http://localhost:80/"), None);
}

#[test]
fn unc_folder_runs_through_pushd() {
    use super::{platform::{is_unc, mapped_drive, unc_wrap}, output::output_hint};
    assert!(is_unc(r"\\wsl.localhost\Ubuntu-24.04\home\dev\app"));
    assert!(!is_unc(r"D:\dev\app"));
    assert_eq!(
        unc_wrap(r"\\wsl.localhost\U\app", "go run . & echo x"),
        r#"pushd "\\wsl.localhost\U\app" || exit /b 1 & cd & go run . & echo x"#
    );
    assert_eq!(mapped_drive(r"z:\home\dev\app").as_deref(), Some("Z:"));
    assert_eq!(mapped_drive("listening on :8080"), None);
    assert!(output_hint("Error code: RPC_S_SERVER_UNAVAILABLE").unwrap().contains("wsl --shutdown"));
    assert_eq!(output_hint("ok"), None);
}

#[test]
fn missing_program_gets_a_named_hint() {
    use super::output::not_found_hint;
    assert!(not_found_hint(Some(127), "composer run dev").unwrap().starts_with("composer was not found."));
    assert!(not_found_hint(Some(9009), "pnpm run dev --port 3000").unwrap().contains("corepack"));
    assert!(not_found_hint(Some(9009), "\"my tool\" x").is_some());
    assert_eq!(not_found_hint(Some(1), "composer run dev"), None);
    assert_eq!(not_found_hint(None, "composer run dev"), None);
}

#[test]
fn exit_zero_without_listening_gets_a_hint() {
    let h = no_listen_hint(Some(0), false, 8081).unwrap();
    assert!(h.contains("port 8081") && h.contains("PORT=\":{port}\""));
    assert!(no_listen_hint(Some(0), true, 8081).is_none());
    assert!(no_listen_hint(Some(1), false, 8081).is_none());
    assert!(no_listen_hint(None, false, 8081).is_none());
}

#[test]
fn late_answer_moves_unresponsive_to_running() {
    use super::{readiness::ready_transition, SiteState::*};
    assert_eq!(ready_transition(Starting, false, false), None);
    assert_eq!(ready_transition(Starting, true, false), Some(Running));
    assert_eq!(ready_transition(Starting, false, true), Some(Unresponsive));
    // Tetap dicek setelah batas; jawaban terlambat = running.
    assert_eq!(ready_transition(Unresponsive, false, true), None);
    assert_eq!(ready_transition(Unresponsive, true, true), Some(Running));
    assert_eq!(ready_transition(Exited, true, true), None);
    assert_eq!(ready_transition(Stopped, true, true), None);
}

use super::*;

fn site(path: &str, command: &str, port: u16) -> Project {
    Project {
        id: "s".into(),
        name: "app".into(),
        path: path.into(),
        profile_id: None,
        kind: "node".into(),
        command: command.into(),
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
    }
}

#[test]
fn line_level_marks_obvious_problems() {
    assert_eq!(line_level("Error: Cannot find module 'dotenv'"), Some("error"));
    assert_eq!(line_level("PHP Fatal error:  Uncaught Exception in /app/x.php:3"), Some("error"));
    assert_eq!(line_level("[nuxt] WARN  Deprecated option"), Some("warn"));
    assert_eq!(line_level("✓ built in 533ms, 0 errors"), None);
    assert_eq!(line_level("[Thu Nov 12] 127.0.0.1:54729 Accepted"), None);
}

#[test]
fn strip_ansi_removes_colors() {
    assert_eq!(strip_ansi("\u{1b}[32m  VITE v5.4.0\u{1b}[39m  ready"), "  VITE v5.4.0  ready");
    assert_eq!(strip_ansi("\u{1b}[2K\u{1b}[1Gdone"), "done");
    assert_eq!(strip_ansi("plain"), "plain");
    assert_eq!(strip_ansi("\u{1b}]0;mise\u{7}installing"), "installing");
}

#[test]
fn validate_rejects_incomplete_sites() {
    let dir = std::env::temp_dir();
    let dir = dir.to_string_lossy();
    assert!(validate(&site("", "npm run dev", 3000)).unwrap_err().contains("folder"));
    assert!(validate(&site("/definitely/not/here", "npm run dev", 3000)).is_err());
    assert!(validate(&site(&dir, "  ", 3000)).unwrap_err().contains("command"));
    assert!(validate(&site(&dir, "npm run dev", 80)).unwrap_err().contains("port"));
    assert!(validate(&site(&dir, "npm run dev", 3000)).is_ok());

    let mut p = site(&dir, "npm run dev", 3000);
    p.env.insert("SSL_CERT_FILE".into(), r"C:\Program Files\Git\usr\ssl\certs\ca-bundle.crt".into());
    assert!(validate(&p).is_ok());
    p.env.insert("port".into(), "1".into());
    assert!(validate(&p).unwrap_err().contains("PORT"));
    assert!(validate_env("A B", "x").is_err());
    assert!(validate_env("A=B", "x").is_err());
    assert!(validate_env("", "x").is_err());
    assert!(validate_env("NODE_OPTIONS", "--max-old-space-size=4096").is_ok());
}

#[tokio::test]
async fn port_checks_see_a_listener() {
    let listener = tokio::net::TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap();
    let port = listener.local_addr().unwrap().port();
    assert!(port_open(port).await);
    assert!(!port_free(port).await);
    drop(listener);

    // Port yang baru dilepas bisa langsung diambil test lain yang berjalan
    // paralel (mis. `start_then_stop_frees_the_port` memilih port lewat
    // bind ke 0), sehingga "tidak ada yang mendengarkan" di port itu tidak
    // bisa dijamin. Untuk kasus tertutup, port dipegang socket yang di-bind
    // tetapi tidak listen (tanpa SO_REUSEADDR): koneksi ditolak dan tidak
    // ada test lain yang bisa memakainya.
    let held = tokio::net::TcpSocket::new_v4().unwrap();
    held.bind(SocketAddr::from((Ipv4Addr::LOCALHOST, 0))).unwrap();
    let held_port = held.local_addr().unwrap().port();
    assert!(!port_open(held_port).await);
    assert!(!port_free(held_port).await);
    drop(held);

    // Kasus bebas: tetap bisa direbut test lain di sela waktu, jadi coba
    // beberapa port baru; gagal hanya bila semuanya bentrok.
    let mut found_free = false;
    for _ in 0..5 {
        let p = std::net::TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap().local_addr().unwrap().port();
        if port_free(p).await {
            found_free = true;
            break;
        }
    }
    assert!(found_free, "port_free harus true untuk port yang tidak dipakai");
}

/// Uji ujung ke ujung di Unix: jalankan server sungguhan lewat shell,
/// tunggu port menjawab, lalu Stop harus mematikan seluruh pohon proses
/// (induk `sh` + anak) dan membebaskan port.
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn start_then_stop_frees_the_port() {
    if std::process::Command::new("python3").arg("--version").output().is_err() {
        eprintln!("python3 tidak ada; uji dilewati");
        return;
    }
    let app = tauri::test::mock_app();
    app.manage(SiteProcs::default());
    let handle = app.handle().clone();

    let port = {
        let l = std::net::TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        l.local_addr().unwrap().port()
    };
    let dir = std::env::temp_dir();
    // `sh -c "<cmd> & wait"` membuat anak terpisah dari shell, seperti
    // npm → node: Stop harus mematikan keduanya. Port dari SERVER_PORT
    // seperti `php artisan serve` di dalam `composer run dev`.
    let mut p = site(&dir.to_string_lossy(), "python3 -m http.server $SERVER_PORT --bind $SERVER_HOST & wait", port);
    p.id = "e2e".into();

    start(&handle, &p).await.expect("start gagal");
    assert!(start(&handle, &p).await.is_err(), "start kedua harus ditolak");

    let mut state = SiteState::Starting;
    for _ in 0..60 {
        tokio::time::sleep(Duration::from_millis(250)).await;
        state = snapshot(&handle).iter().find(|r| r.id == "e2e").map(|r| r.state).unwrap();
        if state != SiteState::Starting {
            break;
        }
    }
    assert_eq!(state, SiteState::Running);
    assert!(port_open(port).await);

    stop(&handle, "e2e").await.unwrap();
    let mut stopped = false;
    for _ in 0..40 {
        tokio::time::sleep(Duration::from_millis(250)).await;
        let st = snapshot(&handle).iter().find(|r| r.id == "e2e").map(|r| r.state).unwrap();
        if st == SiteState::Stopped && port_free(port).await {
            stopped = true;
            break;
        }
    }
    assert!(stopped, "setelah Stop, status harus stopped dan port bebas");

    // Restart dari keadaan berhenti = start; dari keadaan jalan = stop + start.
    restart(&handle, &p).await.expect("restart (dari berhenti) gagal");
    restart(&handle, &p).await.expect("restart (dari jalan) gagal");
    let mut running = false;
    for _ in 0..60 {
        tokio::time::sleep(Duration::from_millis(250)).await;
        let st = snapshot(&handle).iter().find(|r| r.id == "e2e").map(|r| r.state).unwrap();
        if st == SiteState::Running {
            running = true;
            break;
        }
    }
    assert!(running && port_open(port).await, "setelah Restart, server harus jalan lagi");
    stop(&handle, "e2e").await.unwrap();
}

/// App yang membaca stdin (mis. Go dengan `fmt.Scanln()` sebagai penahan)
/// tidak boleh langsung keluar: stdin-nya tetap terbuka sampai Stop.
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn stdin_stays_open_until_stop() {
    let app = tauri::test::mock_app();
    app.manage(SiteProcs::default());
    let handle = app.handle().clone();
    let port = {
        let l = std::net::TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        l.local_addr().unwrap().port()
    };
    let dir = std::env::temp_dir();
    let mut p = site(&dir.to_string_lossy(), "echo started; read x; echo eof", port);
    p.id = "stdin".into();
    start(&handle, &p).await.expect("start gagal");
    tokio::time::sleep(Duration::from_millis(800)).await;
    let st = snapshot(&handle).into_iter().find(|r| r.id == "stdin").unwrap();
    assert_ne!(st.state, SiteState::Exited, "proses keluar karena stdin EOF");
    stop(&handle, "stdin").await.unwrap();
}

/// Exit 0 tanpa port pernah menjawab → petunjuk soal PORT jadi baris terakhir.
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn clean_exit_without_listening_shows_the_hint() {
    let app = tauri::test::mock_app();
    app.manage(SiteProcs::default());
    let handle = app.handle().clone();
    let port = {
        let l = std::net::TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        l.local_addr().unwrap().port()
    };
    let dir = std::env::temp_dir();
    let mut p = site(&dir.to_string_lossy(), "echo \"Server started on $PORT\"", port);
    p.id = "nolisten".into();
    start(&handle, &p).await.expect("start gagal");
    let mut info = None;
    for _ in 0..40 {
        tokio::time::sleep(Duration::from_millis(100)).await;
        info = snapshot(&handle).into_iter().find(|r| r.id == "nolisten");
        if info.as_ref().is_some_and(|r| r.state == SiteState::Exited) {
            break;
        }
    }
    let info = info.unwrap();
    assert_eq!((info.state, info.exit_code), (SiteState::Exited, Some(0)));
    let last = info.last_line.unwrap_or_default();
    assert!(last.contains("without listening on port"), "last line: {last}");
}

/// Proses yang berhenti sendiri dilaporkan `exited` dengan exit code dan
/// baris output terakhirnya.
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn crash_is_reported_with_code_and_last_line() {
    let app = tauri::test::mock_app();
    app.manage(SiteProcs::default());
    let handle = app.handle().clone();
    let port = {
        let l = std::net::TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        l.local_addr().unwrap().port()
    };
    let dir = std::env::temp_dir();
    let mut p = site(&dir.to_string_lossy(), "echo \"V=$SERVEL_TEST_VAR\"; exit 3", port);
    p.id = "crash".into();
    p.env.insert("SERVEL_TEST_VAR".into(), "dari-project".into());
    start(&handle, &p).await.expect("start gagal");

    let mut info = None;
    for _ in 0..40 {
        tokio::time::sleep(Duration::from_millis(100)).await;
        info = snapshot(&handle).into_iter().find(|r| r.id == "crash");
        if info.as_ref().is_some_and(|r| r.state == SiteState::Exited) {
            break;
        }
    }
    let info = info.unwrap();
    assert_eq!(info.state, SiteState::Exited);
    assert_eq!(info.exit_code, Some(3));
    // Environment milik project sampai ke proses.
    assert_eq!(info.last_line.as_deref(), Some("V=dari-project"));
}

/// Sisa sesi sebelumnya: proses yang masih hidup dengan waktu mulai yang
/// cocok dimatikan; catatan dengan waktu mulai berbeda (PID dipakai ulang)
/// dibiarkan.
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn leftovers_are_killed_only_when_start_time_matches() {
    use std::os::unix::process::CommandExt;
    let app = tauri::test::mock_app();
    app.manage(SiteProcs::default());
    let handle = app.handle().clone();
    let path = std::env::temp_dir().join(format!("servel-records-{}.json", std::process::id()));
    init_records(&handle, path.clone());

    // "Sisa" dev server: proses dengan group sendiri, seperti yang dibuat start().
    let mut orphan = std::process::Command::new("sleep").arg("60").process_group(0).spawn().unwrap();
    let mut other = std::process::Command::new("sleep").arg("60").process_group(0).spawn().unwrap();
    let started = process_started(orphan.id()).await.unwrap();
    let records: HashMap<String, Record> = [
        ("a".to_string(), Record { pid: orphan.id(), started }),
        ("b".to_string(), Record { pid: other.id(), started: "Thu Jan  1 00:00:00 1970".into() }),
    ]
    .into();
    std::fs::write(&path, serde_json::to_string(&records).unwrap()).unwrap();

    assert_eq!(cleanup_leftovers(&handle).await, 1);
    let status = tokio::task::spawn_blocking(move || orphan.wait()).await.unwrap().unwrap();
    assert!(!status.success(), "proses sisa harus dimatikan");
    assert!(other.try_wait().unwrap().is_none(), "PID dengan waktu mulai berbeda tidak boleh disentuh");
    assert!(!path.exists(), "catatan dihapus setelah dibersihkan");
    let _ = other.kill();
    let _ = other.wait();
}
