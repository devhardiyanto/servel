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
    let f = rows_page(&s, &users(), &q(vec![Filter { column: "email".into(), op: FilterOp::Starts, value: Some("c,".into()) }], vec![])).await.unwrap();
    assert_eq!(f.total, Some(1));
    let f = rows_page(&s, &users(), &q(vec![Filter { column: "score".into(), op: FilterOp::Ge, value: Some("7".into()) }], vec![])).await.unwrap();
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
    for (fmt, name) in [(ExportFormat::Csv, "u.csv"), (ExportFormat::Json, "u.json"), (ExportFormat::Insert, "u.sql")] {
        let path = dir.join(name).to_string_lossy().to_string();
        let r = export(&s, &users(), &ExportOptions { format: fmt, scope: "all".into(), query: q(vec![], vec![]), path: path.clone() }).await.unwrap();
        assert_eq!(r.rows, 3);
        let text = std::fs::read_to_string(&path).unwrap();
        assert_eq!(r.bytes, text.len() as u64);
        match fmt {
            ExportFormat::Csv => assert!(text.starts_with("id,email,score,avatar,bio\r\n1,a2@acme.test,9.5,AQI=,short\r\n")),
            ExportFormat::Json => assert_eq!(serde_json::from_str::<serde_json::Value>(&text).unwrap()[2]["email"], "d@acme.test"),
            ExportFormat::Insert => assert!(text.contains("VALUES (1, 'a2@acme.test', 9.5, X'0102', 'short');")),
        }
    }
    let path = dir.join("page.csv").to_string_lossy().to_string();
    let mut pq = q(vec![], vec![]);
    pq.limit = 1;
    let r = export(&s, &users(), &ExportOptions { format: ExportFormat::Csv, scope: "page".into(), query: pq, path }).await.unwrap();
    assert_eq!(r.rows, 1);

    s.close().await;
    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test]
async fn sqlite_missing_file_is_not_found() {
    let input = ConnectionInput {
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
    };
    let conn = store::from_input(&input, "x".into(), Source::Saved, None);
    let mut steps = Vec::new();
    let e = session::open(Target { conn, password: None, tunnel_secret: None }, &mut steps).await.err().unwrap();
    assert_eq!(e.kind, DbErrorKind::Network);
    assert_eq!(e.step.as_deref(), Some("connect"));
}

#[tokio::test]
async fn sqlite_structure_and_diagram_round_trip() {
    use super::{schema, schema_catalog};
    let (s, dir) = setup().await;
    s.execute_raw("CREATE TABLE invoices (id INTEGER PRIMARY KEY, customer INTEGER REFERENCES users(id))").await.unwrap();
    let table = users();
    let structure = schema_catalog::structure(&s,&table).await.unwrap();
    assert!(structure.indexes.iter().any(|i| i.name=="users_score" && i.editable));
    assert!(structure.indexes.iter().any(|i| i.unique && !i.editable));
    let input = SchemaChanges {
        columns: vec![SchemaEdit { original: None, value: Some(SchemaColumn { name:"state".into(),
            data_type:"TEXT".into(),nullable:false,default:Some("'active'".into()),auto_increment:false,primary_key:false,comment:String::new(),editable:true }) }],
        indexes: vec![SchemaEdit { original: None, value: Some(SchemaIndex { name:"users_state".into(),columns:vec!["state".into()],unique:false,editable:true }) }],
        ..Default::default()
    };
    schema::apply(&s,schema::plan(s.dialect().unwrap(),&table,&structure,&input).unwrap()).await.unwrap();
    let structure = schema_catalog::structure(&s,&table).await.unwrap();
    assert!(structure.columns.iter().any(|c| c.name=="state" && c.default.as_deref()==Some("'active'")));
    assert!(structure.indexes.iter().any(|i| i.name=="users_state"));
    let diagram=schema_catalog::diagram(&s,"main").await.unwrap();
    let invoices=diagram.iter().find(|t| t.table.name=="invoices").unwrap();
    assert_eq!(invoices.foreign_keys[0].target_table,"users");
    assert_eq!(invoices.foreign_keys[0].target_columns,["id"]);
    s.close().await;
    std::fs::remove_dir_all(dir).unwrap();
}

#[tokio::test]
async fn sqlite_membandingkan_dan_menyinkronkan_skema_dan_data() {
    use super::{data_move, schema_diff};
    let (source, src_dir) = setup().await;
    let (target, dst_dir) = setup().await;
    let pair = DatabasePair {
        source: DatabaseTarget { connection_id: "sumber".into(), database: "main".into() },
        target: DatabaseTarget { connection_id: "tujuan".into(), database: "main".into() },
    };
    source.execute_raw("CREATE TABLE clients (id INTEGER PRIMARY KEY, name TEXT NOT NULL)").await.unwrap();
    source.execute_raw("ALTER TABLE users ADD COLUMN display_name TEXT").await.unwrap();
    target.execute_raw("CREATE TABLE legacy (id INTEGER PRIMARY KEY)").await.unwrap();
    let differences = schema_diff::compare(&source, &target, &pair).await.unwrap();
    assert!(differences.iter().any(|d| d.object.name == "legacy" && d.status == Difference::Removed));
    let selected = differences.iter().filter(|d| d.status == Difference::Added || d.status == Difference::Changed)
        .map(|d| d.id.clone()).collect::<Vec<_>>();
    let preview = schema_diff::plan(&source, &target, &pair, &selected).await.unwrap();
    assert!(preview.statements.iter().any(|s| s.contains("clients")));
    assert!(preview.statements.iter().any(|s| s.contains("display_name")));
    assert!(preview.statements.iter().all(|s| !s.contains("legacy")));
    schema_diff::apply(&target, preview).await.unwrap();

    source.execute_raw("UPDATE users SET score = 12 WHERE id = 1").await.unwrap();
    target.execute_raw("DELETE FROM users WHERE id = 2").await.unwrap();
    target.execute_raw("INSERT INTO users (id, email) VALUES (4, 'target@acme.test')").await.unwrap();
    let input = DataCompareInput {
        pair: pair.clone(), tables: TablePair { source: users(), target: users() },
        source_key: "id".into(), target_key: "id".into(),
    };
    let compare = data_move::compare(&source, &target, &input, false).await.unwrap();
    assert_eq!((compare.result.source_only, compare.result.target_only, compare.result.different, compare.result.same), (1, 1, 1, 1));
    let review = data_move::review(&compare.statements);
    assert_eq!(review.statements.len(), 2);
    assert!(review.statements.iter().all(|s| !s.starts_with("DELETE")));
    target.transaction(&compare.statements).await.unwrap();
    let compare = data_move::compare(&source, &target, &input, true).await.unwrap();
    assert_eq!(compare.result.same, 3);
    assert_eq!(compare.statements.len(), 1);
    assert!(data_move::review(&compare.statements).statements[0].starts_with("DELETE"));
    target.transaction(&compare.statements).await.unwrap();

    source.execute_raw("INSERT INTO clients VALUES (1, 'Nina'), (2, 'Adi')").await.unwrap();
    let clients = TableRef { name: "clients".into(), ..users() };
    let transfer = TransferTable {
        tables: TablePair { source: clients.clone(), target: clients },
        columns: ["id", "name"].into_iter().map(|c| ColumnMapping { source: c.into(), target: Some(c.into()) }).collect(),
        mode: TransferMode::SkipExisting,
    };
    target.execute_raw("INSERT INTO clients VALUES (1, 'Nama lama')").await.unwrap();
    let stop = std::sync::Arc::new(super::query::Stop::default());
    let progress = std::sync::Mutex::new(Vec::new());
    let result = data_move::transfer(&source, &target, &pair, &[transfer.clone()], &stop, || Ok(()), |entry| {
        progress.lock().unwrap().push((entry.processed, entry.state)); Ok(())
    }).await.unwrap();
    assert_eq!((result.tables, result.rows, result.stopped), (1, 2, false));
    assert_eq!(*progress.lock().unwrap(), vec![(0, "running".into()), (2, "done".into())]);
    let r = target.query_text(&catalog::stmt(super::sql::Dialect::Sqlite, "SELECT name FROM clients ORDER BY id", vec![])).await.unwrap();
    assert_eq!(r, vec![vec![Some("Nama lama".into())], vec![Some("Adi".into())]]);

    // Stop setelah tabel yang sedang disalin melaporkan bahwa proses dimulai.
    let stopped = data_move::transfer(&source, &target, &pair, &[transfer], &stop, || Ok(()), |_| {
        stop.request(); Ok(())
    }).await.unwrap();
    assert!(stopped.stopped);
    assert_eq!(stopped.tables, 0);
    drop((source, target));
    std::fs::remove_dir_all(src_dir).ok();
    std::fs::remove_dir_all(dst_dir).ok();
}

#[tokio::test]
async fn sqlite_memvalidasi_impor_csv_dan_memulihkan_dump() {
    use super::{data_move, db_dump, query_script, sql::Dialect, tabular};
    let (s, dir) = setup().await;
    let csv = dir.join("impor.csv");
    std::fs::write(&csv, "alamat,score\nd@acme.test,\"7,5\"\ne@acme.test,keliru\n").unwrap();
    let columns = data_move::columns(&s, &users()).await.unwrap();
    let options = ImportOptions {
        path: csv.to_string_lossy().into(), sheet: None, header: true, date_format: "dmy".into(), decimal_format: "comma".into(),
        mapping: vec![Some("email".into()), Some("score".into())],
    };
    let prepared = tabular::prepare(&users(), &columns, Dialect::Sqlite, &options).unwrap();
    assert_eq!((prepared.review.valid, prepared.review.invalid), (1, 1));
    assert_eq!(prepared.review.issues[0].row, 3);
    let failures = dir.join("baris-gagal.csv");
    tabular::rejected_csv(&failures, &prepared).unwrap();
    assert!(std::fs::read_to_string(&failures).unwrap().contains("keliru"));
    assert_eq!(s.transaction(&prepared.statements).await.unwrap(), 1);

    for (name, mode, writes_data, writes_structure) in [
        ("data.sql", DumpMode::Data, true, false),
        ("structure.sql", DumpMode::Structure, false, true),
        ("both.sql", DumpMode::Both, true, true),
    ] {
        let dump = dir.join(name);
        let count = db_dump::dump(&s, "main", &dump, mode).await.unwrap();
        let sql = std::fs::read_to_string(&dump).unwrap();
        assert_eq!(count.rows, if writes_data { 4 } else { 0 });
        assert_eq!(sql.contains("CREATE TABLE"), writes_structure);
        assert_eq!(sql.contains("INSERT INTO"), writes_data);
        if writes_data && writes_structure {
            let restore = sqlx::sqlite::SqlitePoolOptions::new().max_connections(1).connect("sqlite::memory:").await.unwrap();
            for part in query_script::split(&sql, Dialect::Sqlite).unwrap() {
                restore.execute(part.sql.as_str()).await.unwrap();
            }
            let restored: (f64, Vec<u8>) = sqlx::query_as("SELECT score, (SELECT avatar FROM users WHERE id = 1) FROM top_users JOIN users USING (id, email) WHERE email = 'd@acme.test'")
                .fetch_one(&restore).await.unwrap();
            assert_eq!(restored, (7.5, vec![1, 2]));
            restore.close().await;
        }
    }
    drop(s);
    std::fs::remove_dir_all(dir).ok();
}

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
    let mut query = q(vec![Filter { column: "score".into(), op: FilterOp::Ge, value: Some("7".into()) }], vec![]);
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
