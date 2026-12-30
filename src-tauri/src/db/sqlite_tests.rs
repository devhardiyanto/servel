//! Uji integrasi terhadap SQLite sungguhan (file sementara).

use super::catalog;
use super::commands::{apply_changes, cell_full, export, rows_page};
use super::session::{self, Session, Target};
use super::store;
use super::types::*;
use sqlx::Executor;

async fn setup() -> (Session, std::path::PathBuf) {
    let dir = std::env::temp_dir().join(format!("kova-db-it-{}", store::new_id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("acme.db");
    let pool = sqlx::sqlite::SqlitePoolOptions::new()
        .connect_with(sqlx::sqlite::SqliteConnectOptions::new().filename(&file).create_if_missing(true))
        .await
        .unwrap();
    pool.execute(
        "CREATE TABLE users (id INTEGER PRIMARY KEY, email TEXT NOT NULL UNIQUE, score REAL, avatar BLOB, bio TEXT);
         CREATE INDEX users_score ON users(score);
         CREATE TABLE logs (msg TEXT);
         CREATE VIEW top_users AS SELECT id, email FROM users WHERE score > 5;
         INSERT INTO users (email, score, avatar, bio) VALUES ('a@acme.test', 9.5, X'0102', 'short'), ('b@acme.test', 3, NULL, NULL), ('c,\"q\"@acme.test', 7, NULL, NULL);",
    )
    .await
    .unwrap();
    pool.execute(sqlx::query("UPDATE users SET bio = ? WHERE id = 2").bind("x".repeat(3000))).await.unwrap();
    pool.close().await;

    let input = ConnectionInput {
        project_id: None,
        id: None,
        name: "acme".into(),
        kind: DbKind::Sqlite,
        host: String::new(),
        port: None,
        user: String::new(),
        database: file.to_string_lossy().to_string(),
        production: false,
        color: None,
        group: None,
        tunnel: None,
        tls: TlsMode::Off,
        advanced: None,
    };
    let conn = store::from_input(&input, "it".into(), Source::Saved, None);
    let mut steps = Vec::new();
    let s = session::open(Target { conn, password: None, tunnel_secret: None }, &mut steps).await.unwrap();
    assert!(s.version.starts_with("SQLite 3."));
    assert_eq!(steps.iter().map(|s| s.step.as_str()).collect::<Vec<_>>(), vec!["connect", "auth", "query"]);
    (s, dir)
}

fn users() -> TableRef {
    TableRef { database: "main".into(), schema: None, name: "users".into(), kind: "table".into() }
}

fn q(filters: Vec<Filter>, sort: Vec<Sort>) -> RowsQuery {
    RowsQuery { search: None, offset: 0, limit: 50, sort, filters }
}

fn key(id: i64) -> Key {
    let mut k = Key::new();
    k.insert("id".into(), CellValue::Int(id));
    k
}

#[tokio::test]
async fn sqlite_end_to_end() {
    let (s, dir) = setup().await;

    // Pohon
    let root = catalog::tree(&s, &[]).await.unwrap();
    assert_eq!(root[0].name, "main");
    let groups = catalog::tree(&s, &["main".into()]).await.unwrap();
    assert_eq!(groups.iter().map(|g| (g.name.clone(), g.detail.clone())).collect::<Vec<_>>()[..2], [("Tables".into(), Some("2".into())), ("Views".into(), Some("1".into()))]);
    let tables = catalog::tree(&s, &["main".into(), "tables".into()]).await.unwrap();
    assert_eq!(tables.iter().map(|t| t.name.as_str()).collect::<Vec<_>>(), vec!["logs", "users"]);
    let kids = catalog::tree(&s, &["main".into(), "tables".into(), "users".into()]).await.unwrap();
    assert!(kids.iter().any(|k| k.kind == NodeKind::Column && k.name == "email"));
    assert!(kids.iter().any(|k| k.kind == NodeKind::Index && k.name == "users_score"));

    // Cari + DDL
    let hits = catalog::search(&s, "mail").await.unwrap();
    assert!(hits.iter().any(|h| h.kind == NodeKind::Column && h.table.name == "users"));
    assert!(hits.iter().any(|h| h.table.name == "top_users"));
    let ddl = catalog::ddl(&s, &users()).await.unwrap();
    assert!(ddl.contains("CREATE TABLE users") && ddl.contains("CREATE INDEX users_score"));

    // Baris: filter, sort, truncate, biner
    let page = rows_page(&s, &users(), &q(vec![], vec![Sort { column: "score".into(), desc: true }])).await.unwrap();
    assert_eq!(page.total, Some(3));
    assert!(page.read_only_reason.is_none());
    assert_eq!(page.rows[0][1], CellValue::Text("a@acme.test".into()));
    assert_eq!(page.rows[0][3], CellValue::Binary { binary: 2 });
    let b = page.rows.iter().find(|r| r[0] == CellValue::Int(2)).unwrap();
    assert!(matches!(&b[4], CellValue::Truncated { length: 3000, .. }));
    assert_eq!(page.rows[0][2], CellValue::Float(9.5));
    let f = rows_page(&s, &users(), &q(vec![Filter { column: "email".into(), op: FilterOp::Starts, value: Some("c,".into()), float: false }], vec![])).await.unwrap();
    assert_eq!(f.total, Some(1));
    let f = rows_page(&s, &users(), &q(vec![Filter { column: "score".into(), op: FilterOp::Ge, value: Some("7".into()), float: false }], vec![])).await.unwrap();
    assert_eq!(f.total, Some(2));
    let logs = rows_page(&s, &TableRef { name: "logs".into(), ..users() }, &q(vec![], vec![])).await.unwrap();
    assert!(logs.read_only_reason.is_some());
    let view = rows_page(&s, &TableRef { name: "top_users".into(), kind: "view".into(), ..users() }, &q(vec![], vec![])).await.unwrap();
    assert_eq!(view.read_only_reason.as_deref(), Some("Views are read-only."));

    // Sel lengkap
    let full = cell_full(&s, &users(), &key(2), "bio").await.unwrap();
    assert_eq!(full.length, 3000);
    let full = cell_full(&s, &users(), &key(1), "avatar").await.unwrap();
    assert_eq!(full.base64.as_deref(), Some("AQI="));

    // Transaksi sukses: update + insert + delete
    let mut vals = Key::new();
    vals.insert("email".into(), CellValue::Text("a2@acme.test".into()));
    let mut ins = Key::new();
    ins.insert("email".into(), CellValue::Text("d@acme.test".into()));
    ins.insert("score".into(), CellValue::Int(1));
    let r = apply_changes(&s, &users(), &[Change::Update { key: key(1), values: vals }, Change::Insert { values: ins }, Change::Delete { key: key(3) }]).await.unwrap();
    assert_eq!((r.affected, r.statements), (3, 3));
    let page = rows_page(&s, &users(), &q(vec![], vec![])).await.unwrap();
    assert_eq!(page.total, Some(3));

    // Gagal di statement kedua (UNIQUE) → rollback semua
    let mut v1 = Key::new();
    v1.insert("score".into(), CellValue::Int(100));
    let mut v2 = Key::new();
    v2.insert("email".into(), CellValue::Text("d@acme.test".into()));
    let e = apply_changes(&s, &users(), &[Change::Update { key: key(1), values: v1.clone() }, Change::Update { key: key(2), values: v2 }]).await.unwrap_err();
    assert_eq!(e.kind, DbErrorKind::Sql);
    assert!(e.message.starts_with("Statement 2 of 2 failed"), "{}", e.message);
    // Baris tidak ditemukan (0 baris) → rollback
    let e = apply_changes(&s, &users(), &[Change::Update { key: key(1), values: v1.clone() }, Change::Delete { key: key(99) }]).await.unwrap_err();
    assert!(e.message.contains("changed 0 rows"), "{}", e.message);
    let full = cell_full(&s, &users(), &key(1), "score").await.unwrap();
    assert_eq!(full.text.as_deref(), Some("9.5"));

    // Export
    for (fmt, name) in [(ExportFormat::Csv, "u.csv"), (ExportFormat::Json, "u.json"), (ExportFormat::Insert, "u.sql"), (ExportFormat::Markdown, "u.md")] {
        let path = dir.join(name).to_string_lossy().to_string();
        let r = export(&s, &users(), &ExportOptions { format: fmt, scope: "all".into(), query: q(vec![], vec![]), path: path.clone(), marks: None, csv: Default::default(), columns: None }).await.unwrap();
        assert_eq!(r.rows, 3);
        let text = std::fs::read_to_string(&path).unwrap();
        assert_eq!(r.bytes, text.len() as u64);
        match fmt {
            ExportFormat::Csv => assert!(text.starts_with("id,email,score,avatar,bio\r\n1,a2@acme.test,9.5,AQI=,short\r\n")),
            ExportFormat::Json => assert_eq!(serde_json::from_str::<serde_json::Value>(&text).unwrap()[2]["email"], "d@acme.test"),
            ExportFormat::Insert => assert!(text.contains("VALUES (1, 'a2@acme.test', 9.5, X'0102', 'short');")),
            ExportFormat::Markdown => assert!(text.starts_with("| id | email | score | avatar | bio |\n| --- | --- | --- | --- | --- |\n| 1 | a2@acme.test | 9.5 | AQI= | short |\n")),
            ExportFormat::Xlsx => unreachable!(),
        }
    }
    let path = dir.join("page.csv").to_string_lossy().to_string();
    let mut pq = q(vec![], vec![]);
    pq.limit = 1;
    let r = export(&s, &users(), &ExportOptions { format: ExportFormat::Csv, scope: "page".into(), query: pq, path, marks: None, csv: Default::default(), columns: None }).await.unwrap();
    assert_eq!(r.rows, 1);
    // Baris terpilih: yang pertama dan ketiga dari halaman berisi tiga baris.
    let marks = rows_page(&s, &users(), &q(vec![], vec![])).await.unwrap().marks;
    let path = dir.join("picked.csv").to_string_lossy().to_string();
    let r = export(&s, &users(), &ExportOptions { format: ExportFormat::Csv, scope: "page".into(), query: q(vec![], vec![]), path: path.clone(), marks: Some(vec![marks[0].clone(), marks[2].clone()]), csv: Default::default(), columns: None }).await.unwrap();
    assert_eq!(r.rows, 2);
    let text = std::fs::read_to_string(&path).unwrap();
    assert_eq!(text.lines().count(), 3, "{text}");
    assert!(text.contains("\r\n1,") && text.contains("\r\n4,"), "{text}");
    let path = dir.join("u.xlsx").to_string_lossy().to_string();
    let r = export(&s, &users(), &ExportOptions { format: ExportFormat::Xlsx, scope: "all".into(), query: q(vec![], vec![]), path: path.clone(), marks: None, csv: Default::default(), columns: None }).await.unwrap();
    assert_eq!(r.rows, 3);
    let mut book: calamine::Xlsx<_> = calamine::open_workbook(&path).unwrap();
    let range = calamine::Reader::worksheet_range(&mut book, "users").unwrap();
    assert_eq!(range.height(), 4);

    s.close().await;
    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test]
async fn sqlite_missing_file_is_not_found() {
    let input = ConnectionInput {
        project_id: None,
        id: None,
        name: "x".into(),
        kind: DbKind::Sqlite,
        host: String::new(),
        port: None,
        user: String::new(),
        database: "/nonexistent/kova/acme.db".into(),
        production: false,
        color: None,
        group: None,
        tunnel: None,
        tls: TlsMode::Off,
        advanced: None,
    };
    let conn = store::from_input(&input, "x".into(), Source::Saved, None);
    let mut steps = Vec::new();
    let e = session::open(Target { conn, password: None, tunnel_secret: None }, &mut steps).await.err().unwrap();
    assert_eq!(e.kind, DbErrorKind::NotFound);
    assert_eq!(e.step.as_deref(), Some("connect"));
    assert!(!steps[0].ok);
}

#[tokio::test]
async fn closed_port_is_network_error() {
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    drop(l);
    let input = ConnectionInput {
        project_id: None,
        id: None,
        name: "x".into(),
        kind: DbKind::Mysql,
        host: "127.0.0.1".into(),
        port: Some(port),
        user: "root".into(),
        database: String::new(),
        production: false,
        color: None,
        group: None,
        tunnel: None,
        tls: TlsMode::Off,
        advanced: None,
    };
    let conn = store::from_input(&input, "x".into(), Source::Saved, None);
    let mut steps = Vec::new();
    let e = session::open(Target { conn, password: None, tunnel_secret: None }, &mut steps).await.err().unwrap();
    assert_eq!(e.kind, DbErrorKind::Network);
    assert_eq!(e.step.as_deref(), Some("connect"));
}

mod export;
mod non_finite;
mod migration;

#[tokio::test]
async fn sqlite_explain_project_menggunakan_binding_tanpa_menjalankan_sql() {
    let (session, dir) = setup().await;
    let plan = super::commands::project_commands::explain(
        &session, "UPDATE users SET score = ? WHERE id = ?",
        vec![serde_json::json!(50.0), serde_json::json!(1)],
    ).await.unwrap();
    assert!(!plan.analyzed);
    assert!(plan.raw.contains("PRIMARY KEY"));
    let rows = rows_page(&session, &users(), &q(vec![], vec![])).await.unwrap();
    assert!(rows.rows.iter().any(|row| row.contains(&CellValue::Float(9.5))));
    drop(session);
    std::fs::remove_dir_all(dir).ok();
}

#[tokio::test]
async fn sqlite_grid_and_database_search() {
    use super::{find_data::{scan, FindRequest, MatchMode}, query::Stop};
    use std::sync::Arc;
    let (mut s, dir) = setup().await;
    let mut query = q(vec![Filter { column: "score".into(), op: FilterOp::Ge, value: Some("7".into()), float: false }], vec![]);
    query.search = Some(RowSearch {
        text: "^a $test, =3, >=7 ^c".into(), columns: vec!["email".into(), "score".into()], key: None,
    });
    let page = rows_page(&s, &users(), &query).await.unwrap();
    assert_eq!(page.total, Some(2));
    assert!(page.sql.contains("LIKE") && page.sql.contains(" AND "));
    let changes: Vec<_> = page.rows.iter().map(|row| {
        let (CellValue::Int(id), CellValue::Text(email)) = (&row[0], &row[1]) else { panic!() };
        let mut values = Key::new();
        values.insert("email".into(), CellValue::Text(email.replace("acme", "shop")));
        Change::Update { key: key(*id), values }
    }).collect();
    let done = apply_changes(&s, &users(), &changes).await.unwrap();
    assert_eq!((done.affected, done.statements), (2, 2));
    s.execute_raw("CREATE TABLE events (created DATE, title TEXT)").await.unwrap();
    s.execute_raw("INSERT INTO events VALUES ('2026-12-05', 'shop')").await.unwrap();
    let events = TableRef { name: "events".into(), ..users() };
    let mut date = q(vec![], vec![]);
    date.search = Some(RowSearch { text: ">=2026-12-01 <2027".into(), columns: vec!["created".into()], key: None });
    assert_eq!(rows_page(&s, &events, &date).await.unwrap().total, Some(1));
    let mut request = FindRequest {
        target: DatabaseTarget { connection_id: "it".into(), database: "main".into() },
        text: "shop".into(), mode: MatchMode::Contains, limit: 1, confirmed: false,
        tables: vec![users(), events, TableRef { name: "logs".into(), ..users() }],
    };
    s.conn.production = true;
    assert_eq!(scan(&s, &request, Arc::default(), |_| Ok(())).await.unwrap_err().kind, DbErrorKind::Locked);
    request.confirmed = true;
    let mut groups = Vec::new();
    scan(&s, &request, Arc::default(), |g| { groups.push(g); Ok(()) }).await.unwrap();
    assert_eq!(groups.len(), 3);
    assert!(groups.iter().all(|g| g.error.is_none()));
    assert!(groups[0].more);
    assert_eq!(groups[0].rows[0].matches[0].column, "email");
    assert_eq!(groups[0].rows[0].key[0].column, "id");
    assert!(groups[1].rows[0].key.is_empty());
    assert!(groups[2].rows.is_empty());
    let stop = Arc::new(Stop::default());
    let mut received = 0;
    let err = scan(&s, &request, stop.clone(), |_| { received += 1; stop.request(); Ok(()) }).await.unwrap_err();
    assert_eq!(received, 1);
    assert_eq!(err.message, "Query canceled.");
    let stmt = super::sql::Stmt { sql: "WITH RECURSIVE t(n) AS (SELECT 1 UNION ALL SELECT n+1 FROM t WHERE n<100000000) SELECT sum(n) FROM t".into(), ..Default::default() };
    let timeout = s.search_read(&stmt, &[], Arc::default(), Some(std::time::Duration::from_millis(20))).await;
    assert_eq!(timeout.err().unwrap().kind, DbErrorKind::Timeout);
    let signal = Arc::new(Stop::default());
    let (result, _) = tokio::join!(s.search_read(&stmt, &[], signal.clone(), None), async {
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        signal.request();
    });
    assert_eq!(result.err().unwrap().message, "Query canceled.");
    drop(s);
    let _ = std::fs::remove_dir_all(dir);
}
