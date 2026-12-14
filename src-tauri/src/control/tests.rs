use super::instance::ask_instance;
use super::*;

fn project(id: &str, name: &str) -> Project {
    serde_json::from_value(serde_json::json!({ "id": id, "name": name })).unwrap()
}

#[test]
fn parse_request_checks_token_and_action() {
    let t = "abc123";
    assert_eq!(
        parse_request("abc123 start shop api\n", t),
        Ok(Request { action: Action::Start, target: "shop api".into(), plain: false })
    );
    assert_eq!(
        parse_request("abc123 status", t),
        Ok(Request { action: Action::Status, target: String::new(), plain: false })
    );
    assert_eq!(
        parse_request("abc123 plain up mysql redis", t),
        Ok(Request { action: Action::Up, target: "mysql redis".into(), plain: true })
    );
    assert_eq!(
        parse_request("abc123 plain services", t),
        Ok(Request { action: Action::Services, target: String::new(), plain: true })
    );
    assert_eq!(parse_request("abc123 plain list", t).unwrap().action, Action::Catalog);
    assert_eq!(parse_request("abc123 down", t), Ok(Request { action: Action::Down, target: String::new(), plain: false }));
    // Project bernama "plain" tetap bisa dituju lewat JSON.
    assert_eq!(parse_request("abc123 start plain", t).unwrap().target, "plain");
    assert!(parse_request("abc123 plain", t).unwrap_err().contains("unknown action"));
    assert!(parse_request("abc123 plain stop", t).unwrap_err().contains("project name"));
    assert!(parse_request("abc124 start x", t).unwrap_err().contains("token"));
    assert!(parse_request("abc start x", t).unwrap_err().contains("token"));
    assert!(parse_request("start x", t).unwrap_err().contains("token"));
    assert!(parse_request("abc123 delete x", t).unwrap_err().contains("unknown action"));
    assert!(parse_request("abc123 stop", t).unwrap_err().contains("project name"));
}

#[test]
fn find_project_by_name_or_id() {
    let ps = vec![project("1", "shop-api"), project("2", "Acme"), project("3", "acme")];
    assert_eq!(find_project(&ps, "SHOP-API").unwrap().id, "1");
    assert_eq!(find_project(&ps, "2").unwrap().name, "Acme");
    assert!(find_project(&ps, "acme").unwrap_err().contains("2 projects"));
    assert!(find_project(&ps, "nope").unwrap_err().contains("no project named"));
}

#[test]
fn plain_reply_is_tab_separated_lines() {
    let r = Response {
        ok: true,
        message: "started\nmysql".into(),
        projects: vec![
            ProjectStatus { name: "shop api".into(), state: SiteState::Running, port: 8001, exit_code: None },
            ProjectStatus { name: "lib".into(), state: SiteState::Exited, port: 0, exit_code: Some(1) },
        ],
        services: vec![
            ServiceRow { id: "mysql".into(), state: "running".into(), image: String::new(), ports: String::new() },
            ServiceRow { id: "redis".into(), state: String::new(), image: "redis:7".into(), ports: "6379->6379".into() },
        ],
    };
    assert_eq!(
        to_plain(&r),
        "ok\nstarted mysql\nproject\tshop api\trunning\thttp://localhost:8001\nproject\tlib\texited (1)\t\nservice\tmysql\trunning\ncatalog\tredis\tredis:7\t6379->6379\n"
    );
    assert_eq!(to_plain(&Response::fail("nope".into())), "error\nnope\n");
}

#[test]
fn service_ids_are_validated() {
    let known = vec!["mysql".to_string(), "redis".to_string()];
    assert_eq!(service_ids("MySQL  redis", &known).unwrap(), vec!["mysql", "redis"]);
    assert!(service_ids("", &known).unwrap().is_empty());
    assert!(service_ids("mysql nope", &known).unwrap_err().contains("available: mysql, redis"));
}

#[test]
fn show_is_parsed() {
    assert_eq!(
        parse_request("abc123 show", "abc123"),
        Ok(Request { action: Action::Show, target: String::new(), plain: false })
    );
}

/// Instance kedua: `true` hanya bila penjawabnya menerima token dan membalas ok.
#[test]
fn ask_instance_needs_an_ok_reply() {
    use std::io::{BufRead, Write};
    let listener = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let port = listener.local_addr().unwrap().port();
    let server = std::thread::spawn(move || {
        for _ in 0..2 {
            let (stream, _) = listener.accept().unwrap();
            let mut line = String::new();
            std::io::BufReader::new(&stream).read_line(&mut line).unwrap();
            let ok = parse_request(&line, "tok").map(|r| r.action == Action::Show).unwrap_or(false);
            (&stream).write_all(format!("{{\"ok\":{}}}\n", ok).as_bytes()).unwrap();
        }
    });
    assert!(ask_instance(port, "tok", "show"));
    assert!(!ask_instance(port, "wrong", "show"));
    server.join().unwrap();
    // Tidak ada yang mendengarkan (control.json tertinggal dari sesi yang mati).
    assert!(!ask_instance(port, "tok", "show"));
}

#[test]
fn tokens_are_long_and_differ() {
    let a = new_token().unwrap();
    assert_eq!(a.len(), 48);
    assert_ne!(a, new_token().unwrap());
}

/// Satu koneksi sungguhan: klien menulis satu baris, menerima satu baris JSON.
#[tokio::test]
async fn answers_one_line_over_tcp() {
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let server = tokio::spawn(async move {
        let (stream, _) = listener.accept().await.unwrap();
        answer(stream, |line| async move {
            match parse_request(&line, "tok") {
                Ok(r) => (
                    Response {
                        ok: true,
                        message: format!("{:?} {}", r.action, r.target),
                        projects: vec![ProjectStatus { name: r.target, state: SiteState::Running, port: 8001, exit_code: None }],
                        services: Vec::new(),
                    },
                    r.plain,
                ),
                Err(e) => (Response::fail(e), false),
            }
        })
        .await;
    });
    let mut client = tokio::net::TcpStream::connect(("127.0.0.1", port)).await.unwrap();
    client.write_all(b"tok restart shop-api\n").await.unwrap();
    let mut reply = String::new();
    BufReader::new(&mut client).read_line(&mut reply).await.unwrap();
    server.await.unwrap();
    let v: serde_json::Value = serde_json::from_str(&reply).unwrap();
    assert_eq!(v["ok"], true);
    assert_eq!(v["message"], "Restart shop-api");
    assert_eq!(v["projects"][0]["state"], "running");
    assert_eq!(v["projects"][0]["exitCode"], serde_json::Value::Null);
}
