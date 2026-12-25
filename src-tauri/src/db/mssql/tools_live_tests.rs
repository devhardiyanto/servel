//! Schema diff, data compare, transfer, dan export terhadap SQL Server
//! sungguhan (`KOVA_MSSQL_PORT`, lihat live_tests.rs). Database uji dibuat dan dihapus sendiri.

use super::live_tests::open;
use crate::db::query::Stop;
use crate::db::session::{self, Session, Target};
use crate::db::{catalog, data_move, db_dump, query, query_file, schema_diff, sql::Dialect, store, types::*};
use std::path::Path;
use std::sync::Arc;

const SOURCE: &[&str] = &[
    "CREATE SCHEMA [sa les]",
    "CREATE SEQUENCE dbo.ticket AS int START WITH 10 INCREMENT BY 5",
    "CREATE FUNCTION dbo.tax(@v money) RETURNS money AS BEGIN DECLARE @r money; SET @r = @v * 0.1; RETURN @r; END",
    "CREATE TABLE dbo.people (id int IDENTITY(100,10) PRIMARY KEY, name nvarchar(40) NOT NULL DEFAULT N'it''s', email varchar(60) COLLATE Latin1_General_BIN NULL UNIQUE, born date NULL, active bit NOT NULL CONSTRAINT df_active DEFAULT 1)",
    "CREATE TABLE [sa les].orders (a int NOT NULL, b int NOT NULL, person_id int NULL REFERENCES dbo.people(id) ON DELETE SET NULL, qty int NOT NULL, price money NOT NULL, total AS (qty * price) PERSISTED, note nvarchar(max) NULL, \
       dt datetime NULL, sdt smalldatetime NULL, d2 datetime2(7) NULL, dto datetimeoffset(3) NULL, t time(2) NULL, f float NULL, r real NULL, bin varbinary(8) NULL, g geography NULL, h hierarchyid NULL, x xml NULL, \
       ref uniqueidentifier NOT NULL DEFAULT NEWID(), rv rowversion, no int NOT NULL DEFAULT (NEXT VALUE FOR dbo.ticket), CONSTRAINT pk_orders PRIMARY KEY (b DESC, a), CONSTRAINT ck_qty CHECK (qty > 0))",
    "CREATE INDEX ix_note ON [sa les].orders (person_id DESC) INCLUDE (qty) WHERE person_id IS NOT NULL",
    "CREATE INDEX ix_plain ON [sa les].orders (qty, price)",
    "CREATE VIEW dbo.a_top WITH SCHEMABINDING AS SELECT id, name FROM dbo.z_base",
    "CREATE TRIGGER [sa les].trg ON [sa les].orders AFTER UPDATE AS BEGIN SET NOCOUNT ON; DECLARE @x int; SET @x = 1; END",
    "DISABLE TRIGGER [sa les].trg ON [sa les].orders",
    "CREATE PROC dbo.report @n int AS BEGIN SELECT TOP (@n) * FROM dbo.a_top; SELECT ';'; END",
    "EXEC sys.sp_addextendedproperty @name = N'MS_Description', @value = N'It''s a name', @level0type = N'SCHEMA', @level0name = N'dbo', @level1type = N'TABLE', @level1name = N'people', @level2type = N'COLUMN', @level2name = N'name'",
    "INSERT INTO dbo.people (name, email, born) VALUES (N'Añá', 'a@example.com', '20010203'), (N'O''Neil', 'b@example.com', NULL)",
    "INSERT INTO [sa les].orders (a, b, person_id, qty, price, note, dt, sdt, d2, dto, t, f, r, bin, g, h, x) VALUES \
       (1, 1, 100, 2, 12.3456, N'line; one\nGO\ntwo', '2026-03-04T10:20:30.123', '2026-03-04T10:20:00', '2026-03-04T10:20:30.1234567', '2026-03-04T10:20:30.123+07:00', '10:20:30.12', 1.5e300, 0.1, 0x0102, geography::Point(1,2,4326), '/1/2/', N'<a>1</a>'), \
       (2, 1, NULL, 3, 0.0001, NULL, NULL, NULL, NULL, NULL, NULL, 1e-9, NULL, NULL, NULL, NULL, NULL)",
];

async fn exec(s: &Session, database: &str, sql: &str) {
    s.execute_raw(&super::modules::run_in(database, sql)).await.unwrap_or_else(|e| panic!("{sql}\n{e:?}"));
}

async fn reset(s: &Session, names: &[&str]) {
    for n in names {
        s.execute_raw(&format!("IF DB_ID('{n}') IS NOT NULL BEGIN ALTER DATABASE {n} SET SINGLE_USER WITH ROLLBACK IMMEDIATE; DROP DATABASE {n}; END; CREATE DATABASE {n}")).await.unwrap();
    }
}

async fn drop_all(s: &Session, names: &[&str]) {
    for n in names { s.execute_raw(&format!("ALTER DATABASE {n} SET SINGLE_USER WITH ROLLBACK IMMEDIATE; DROP DATABASE {n}")).await.unwrap(); }
}

/// `a_top` memakai `z_base` supaya urutan abjad saja tidak cukup.
async fn source(s: &Session, database: &str) {
    for sql in SOURCE {
        if sql.contains("a_top WITH") { exec(s, database, "/* base */ CREATE VIEW dbo.old_base WITH SCHEMABINDING AS SELECT id, name FROM dbo.people").await;
            exec(s, database, "EXEC sp_rename 'dbo.old_base', 'z_base'").await; }
        exec(s, database, sql).await;
    }
}

fn pair(a: &str, b: &str) -> DatabasePair {
    let t = |d: &str| DatabaseTarget { connection_id: "it".into(), database: d.into() };
    DatabasePair { source: t(a), target: t(b) }
}

fn table(database: &str, schema: &str, name: &str) -> TableRef {
    TableRef { database: database.into(), schema: Some(schema.into()), name: name.into(), kind: "table".into() }
}

async fn text(s: &Session, sql: &str) -> Vec<Vec<Option<String>>> {
    s.query_text(&catalog::stmt(Dialect::Mssql, sql, vec![])).await.unwrap_or_else(|e| panic!("{sql}\n{e:?}"))
}

async fn differing(s: &Session, p: &DatabasePair) -> Vec<SchemaDifference> {
    schema_diff::compare(s, s, p).await.unwrap().into_iter().filter(|d| d.status != Difference::Same).collect()
}

async fn sync(s: &Session, p: &DatabasePair) -> u64 {
    let ids: Vec<_> = differing(s, p).await.into_iter().inspect(|d| assert_eq!(d.blocked, None, "{:?}", d.object)).map(|d| d.id).collect();
    schema_diff::apply(s, schema_diff::plan(s, s, p, &ids).await.unwrap()).await.unwrap()
}

fn transfer(p: &DatabasePair, schema: &str, name: &str, columns: &[&str], mode: TransferMode) -> TransferTable {
    TransferTable {
        tables: TablePair { source: table(&p.source.database, schema, name), target: table(&p.target.database, schema, name) },
        columns: columns.iter().map(|c| ColumnMapping { source: c.to_string(), target: Some(c.to_string()) }).collect(), mode,
    }
}

async fn copy(s: &Session, p: &DatabasePair, tables: &[TransferTable]) -> DbResult<TransferSummary> {
    let stop = Arc::new(Stop::default());
    let run = data_move::transfer(s, s, p, tables, &stop, || Ok(()), |_| Ok(()));
    tokio::time::timeout(std::time::Duration::from_secs(30), run).await.expect("transfer must not block itself")
}

fn by(p: &DatabasePair, schema: &str, name: &str, key: &str) -> DataCompareInput {
    DataCompareInput { pair: p.clone(), tables: transfer(p, schema, name, &[], TransferMode::Append).tables, source_key: key.into(), target_key: key.into() }
}

const PEOPLE: &[&str] = &["id", "name", "email", "born", "active"];
const ORDERS: &[&str] = &["a", "b", "person_id", "qty", "price", "note", "dt", "sdt", "d2", "dto", "t", "f", "r", "bin", "g", "h", "x", "ref", "no"];
const CHECKSUM: &str = "SELECT CONCAT_WS('|', a, b, person_id, qty, CONVERT(varchar(40), price, 2), note, CONVERT(varchar(40), dt, 126), CONVERT(varchar(40), sdt, 126), d2, dto, t, CONVERT(varchar(40), f, 3), CONVERT(varchar(40), r, 3), \
    CONVERT(varchar(40), bin, 1), g.ToString(), g.STSrid, h.ToString(), CAST(x AS nvarchar(max)), ref, no) FROM";

#[tokio::test]
#[ignore]
async fn schema_diff_copies_and_updates() {
    let Some(s) = open().await else { return };
    let (a, b) = ("kova_diff_a", "kova_diff_b");
    reset(&s, &[a, b]).await;
    for d in [a, b] { exec(&s, d, SOURCE[1]).await; }
    for sql in SOURCE.iter().filter(|q| !q.contains("SEQUENCE")) {
        if sql.contains("a_top WITH") { exec(&s, a, "CREATE VIEW dbo.z_base WITH SCHEMABINDING AS SELECT id, name FROM dbo.people").await; }
        exec(&s, a, sql).await;
    }
    let p = pair(a, b);
    assert!(sync(&s, &p).await > 10);
    assert_eq!(differing(&s, &p).await.iter().map(|d| (&d.object.name, &d.details)).collect::<Vec<_>>(), vec![]);

    for sql in ["ALTER TABLE dbo.people ADD phone varchar(20) NULL", "ALTER TABLE dbo.people ALTER COLUMN born datetime2(0) NULL", "CREATE INDEX ix_born ON dbo.people (born)",
        "CREATE TABLE dbo.extra (id int PRIMARY KEY, person int CONSTRAINT fk_person REFERENCES dbo.people(id))", "ALTER PROC dbo.report @n int AS SELECT @n AS n"] { exec(&s, a, sql).await; }
    for sql in ["CREATE TABLE dbo.gone (id int PRIMARY KEY, person int REFERENCES dbo.people(id))", "CREATE VIEW dbo.gone_view AS SELECT id FROM dbo.gone"] { exec(&s, b, sql).await; }
    let diff = differing(&s, &p).await;
    assert_eq!(diff.len(), 5, "{diff:#?}");
    sync(&s, &p).await;
    assert!(differing(&s, &p).await.is_empty());

    // Yang tidak bisa diwakili rencana struktur diblokir, bukan disamakan sebagian.
    exec(&s, a, "ALTER TABLE dbo.extra ADD CONSTRAINT ck_id CHECK (id > 0)").await;
    exec(&s, a, "CREATE INDEX ix_part ON dbo.people (phone) WHERE phone IS NOT NULL").await;
    exec(&s, a, "CREATE VIEW dbo.secret WITH ENCRYPTION AS SELECT 1 AS x").await;
    let diff = differing(&s, &p).await;
    assert_eq!(diff.iter().filter(|d| d.blocked.is_some()).count(), 3, "{diff:#?}");
    drop_all(&s, &[a, b]).await;
}

#[tokio::test]
#[ignore]
async fn transfer_and_compare_keep_every_value() {
    let Some(s) = open().await else { return };
    let (a, b) = ("kova_move_a", "kova_move_b");
    reset(&s, &[a, b]).await;
    source(&s, a).await;
    source(&s, b).await;
    for d in ["DELETE FROM [sa les].orders", "DELETE FROM dbo.people"] { exec(&s, b, d).await; }
    let p = pair(a, b);
    let done = copy(&s, &p, &[transfer(&p, "dbo", "people", PEOPLE, TransferMode::Append), transfer(&p, "sa les", "orders", ORDERS, TransferMode::Append)]).await.unwrap();
    assert_eq!((done.tables, done.rows), (2, 4));
    let all = |d: &str| format!("{CHECKSUM} {d}.[sa les].orders ORDER BY a");
    let first = text(&s, &all(a)).await;
    assert_eq!(first, text(&s, &all(b)).await);
    assert!(first[0][0].as_deref().unwrap().contains("12.3456") && first[0][0].as_deref().unwrap().contains("10:20:30.123"));
    assert_eq!(text(&s, &format!("SELECT id, name FROM {a}.dbo.people")).await, text(&s, &format!("SELECT id, name FROM {b}.dbo.people")).await);

    let e = copy(&s, &p, &[transfer(&p, "sa les", "orders", &["a", "b", "qty", "price", "total"], TransferMode::Append)]).await.unwrap_err();
    assert!(e.message.contains("total"), "{e:?}");
    // Skip membiarkan baris lama; Update mengubahnya dan menambah yang belum ada.
    exec(&s, b, "UPDATE dbo.people SET name = N'old' WHERE id = 100").await;
    exec(&s, a, "INSERT INTO dbo.people (name) VALUES (N'New')").await;
    copy(&s, &p, &[transfer(&p, "dbo", "people", PEOPLE, TransferMode::SkipExisting)]).await.unwrap();
    assert_eq!(text(&s, &format!("SELECT COUNT(*), MAX(CASE WHEN id = 100 THEN name END) FROM {b}.dbo.people")).await[0], [Some("3".into()), Some("old".into())]);
    exec(&s, b, "DELETE FROM dbo.people WHERE id = 120").await;
    copy(&s, &p, &[transfer(&p, "dbo", "people", PEOPLE, TransferMode::UpdateByKey)]).await.unwrap();
    copy(&s, &p, &[transfer(&p, "sa les", "orders", ORDERS, TransferMode::Replace)]).await.unwrap();
    for (schema, name, key) in [("dbo", "people", "id"), ("sa les", "orders", "a")] {
        let r = data_move::compare(&s, &s, &by(&p, schema, name, key), true).await.unwrap().result;
        assert_eq!((r.different, r.source_only, r.target_only), (0, 0, 0), "{:?}", r.rows);
    }

    exec(&s, b, "UPDATE dbo.people SET name = N'x', email = 'x@example.com' WHERE id = 110; DELETE FROM dbo.people WHERE id = 120; SET IDENTITY_INSERT dbo.people ON; INSERT INTO dbo.people (id, name, email) VALUES (7, N'extra', 'e@example.com')").await;
    exec(&s, b, "UPDATE [sa les].orders SET dt = '2026-04-03T10:20:30.120' WHERE a = 1").await;
    for (schema, name, key, expect) in [("dbo", "people", "id", (1, 1, 1)), ("sa les", "orders", "a", (1, 0, 0))] {
        let plan = data_move::compare(&s, &s, &by(&p, schema, name, key), true).await.unwrap();
        assert_eq!((plan.result.different, plan.result.source_only, plan.result.target_only), expect);
        // Login berbahasa lain membaca 'YYYY-MM-DD hh:mm' sebagai hari-bulan.
        s.execute_raw("SET LANGUAGE British").await.unwrap();
        s.transaction(&plan.statements).await.unwrap();
        s.execute_raw("SET LANGUAGE us_english").await.unwrap();
        assert!(data_move::compare(&s, &s, &by(&p, schema, name, key), true).await.unwrap().statements.is_empty());
    }
    assert_eq!(first, text(&s, &all(b)).await);
    drop_all(&s, &[a, b]).await;
}

async fn run_file(s: &Session, database: &str, path: &Path) {
    let mut conn = s.query_connection(database).await.unwrap();
    let mut errors = Vec::new();
    let done = query_file::run(query_file::Script::open(path, Dialect::Mssql).unwrap(), &mut conn, &Arc::new(Stop::default()), 1, true, || Ok(()),
        |entry: QueryFileProgress, _, _, _, _: &DbResult<query::StoredResult>| { if let Some(e) = entry.error { errors.push(format!("{}: {} {e}", entry.line, entry.sql)); } Ok(()) }).await.unwrap();
    assert!(errors.is_empty() && !done.stopped, "{errors:?}");
}

#[tokio::test]
#[ignore]
async fn export_runs_again_in_an_empty_database() {
    let Some(s) = open().await else { return };
    let (a, b) = ("kova_dump_a", "kova_dump_b");
    reset(&s, &[a, b]).await;
    source(&s, a).await;
    exec(&s, a, "CREATE SYNONYM dbo.other FOR dbo.people").await;
    exec(&s, a, "ALTER TABLE dbo.people ADD CONSTRAINT ck_tax CHECK (dbo.tax(1) > 0)").await;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.sql");
    let done = db_dump::dump(&s, a, &path, DumpMode::Both).await.unwrap();
    assert_eq!((done.tables, done.rows), (2, 4));
    assert_eq!(done.skipped, ["synonym dbo.other"]);
    if let Ok(keep) = std::env::var("KOVA_MSSQL_DUMP") { std::fs::copy(&path, keep).unwrap(); }
    run_file(&s, b, &path).await;
    let p = pair(a, b);
    assert_eq!(differing(&s, &p).await.iter().map(|d| (&d.object.name, &d.details)).collect::<Vec<_>>(), vec![]);
    let all = |d: &str| format!("{CHECKSUM} {d}.[sa les].orders ORDER BY a");
    assert_eq!(text(&s, &all(a)).await, text(&s, &all(b)).await);
    assert_eq!(text(&s, &format!("SELECT name, CAST(is_disabled AS int) FROM {b}.sys.triggers")).await[0], [Some("trg".into()), Some("1".into())]);

    // Data saja: urutan tabel tidak boleh terhalang foreign key, dan foreign key tetap dipercaya.
    db_dump::dump(&s, a, &path, DumpMode::Data).await.unwrap();
    for d in ["DELETE FROM [sa les].orders", "DELETE FROM dbo.people"] { exec(&s, b, d).await; }
    run_file(&s, b, &path).await;
    assert_eq!(text(&s, &all(a)).await, text(&s, &all(b)).await);
    assert_eq!(text(&s, &format!("SELECT COUNT(*) FROM {b}.sys.foreign_keys WHERE is_not_trusted = 1 OR is_disabled = 1")).await[0][0].as_deref(), Some("0"));
    drop_all(&s, &[a, b]).await;
}

#[tokio::test]
#[ignore]
async fn other_databases_transfer_into_mssql() {
    let Some(s) = open().await else { return };
    let b = "kova_cross_b";
    reset(&s, &[b]).await;
    exec(&s, b, "CREATE TABLE dbo.items (id int PRIMARY KEY, name nvarchar(40) NULL, made datetime NULL, at datetime2(3) NULL, ok bit NULL, ref uniqueidentifier NULL)").await;
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("a.db");
    std::fs::write(&file, "").unwrap();
    let input = ConnectionInput { kind: DbKind::Sqlite, database: file.to_string_lossy().into(), host: String::new(), port: None, user: String::new(), name: "lite".into(),
        project_id: None, id: None, production: false, color: None, group: None, tunnel: None, tls: TlsMode::Off, advanced: None };
    let lite = session::open(Target { conn: store::from_input(&input, "lite".into(), Source::Saved, None), password: None, tunnel_secret: None }, &mut Vec::new()).await.unwrap();
    lite.execute_raw("CREATE TABLE items (id INTEGER PRIMARY KEY, name TEXT, made TEXT, at TEXT, ok INTEGER, ref TEXT)").await.unwrap();
    lite.execute_raw("INSERT INTO items VALUES (1, 'Añá', '2026-03-04 10:20:30', '2026-03-04 10:20:30', 1, '6f9619ff-8b86-d011-b42d-00c04fc964ff'), (2, NULL, '2026-12-01', NULL, 0, NULL)").await.unwrap();
    let from = TableRef { database: "main".into(), schema: None, name: "items".into(), kind: "table".into() };
    let p = pair("main", b);
    let tables = TablePair { source: from, target: table(b, "dbo", "items") };
    let columns = ["id", "name", "made", "at", "ok", "ref"].map(|c| ColumnMapping { source: c.into(), target: Some(c.into()) }).to_vec();
    s.execute_raw("SET LANGUAGE British").await.unwrap();
    data_move::transfer(&lite, &s, &p, &[TransferTable { tables: tables.clone(), columns, mode: TransferMode::Append }], &Arc::new(Stop::default()), || Ok(()), |_| Ok(())).await.unwrap();
    assert_eq!(text(&s, &format!("SELECT CONVERT(varchar(30), made, 126) FROM {b}.dbo.items ORDER BY id")).await, [[Some("2026-03-04T10:20:30".to_string())], [Some("2026-12-01T00:00:00".to_string())]]);
    let r = data_move::compare(&lite, &s, &DataCompareInput { pair: p.clone(), tables, source_key: "id".into(), target_key: "id".into() }, false).await.unwrap().result;
    // Baris kedua: tanggal tanpa jam memang berbeda dari datetime.
    assert_eq!((r.same, r.different), (1, 1), "{:?}", r.rows);
    assert!(schema_diff::compare(&lite, &s, &p).await.unwrap_err().message.contains("SQL Server"));
    drop_all(&s, &[b]).await;
}
