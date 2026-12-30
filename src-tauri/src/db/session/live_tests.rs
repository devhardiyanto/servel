//! Advanced dan kunci schema diff dengan server sungguhan. Butuh database
//! kosong `acme_shop` dan user `dev` tanpa password.
use super::*;

pub(super) async fn session(kind: DbKind, port: &str, init: &str) -> DbResult<Session> {
    let port = std::env::var(port).expect("port server uji").parse().unwrap();
    let input = ConnectionInput {
        project_id: None, id: None, name: "acme-shop".into(), kind, host: "127.0.0.1".into(), port: Some(port), user: "dev".into(),
        database: "acme_shop".into(), production: false, color: None, group: None, tunnel: None, tls: TlsMode::Off,
        advanced: Some(Advanced { timeout_secs: Some(20), charset: None, init_sql: Some(init.into()), ..Default::default() }),
    };
    let conn = crate::db::store::from_input(&input, "live".into(), Source::Saved, None);
    open(Target { conn, password: None, tunnel_secret: None }, &mut vec![]).await
}

#[tokio::test]
#[ignore = "butuh MySQL atau MariaDB sementara pada KOVA_TEST_MYSQL_PORT"]
async fn mysql_menjalankan_perintah_awal_dan_membedakan_index() {
    let s = session(DbKind::Mysql, "KOVA_TEST_MYSQL_PORT", "SET time_zone = '+07:00';\nSET SESSION wait_timeout = 77").await.unwrap();
    let Pool::My(pool) = &s.pool else { panic!("pool MySQL") };
    // Pool membuka koneksi baru untuk peminjam bersamaan; semuanya harus sama.
    let mut conns = vec![pool.acquire().await.unwrap(), pool.acquire().await.unwrap(), pool.acquire().await.unwrap()];
    for conn in &mut conns {
        let row: (String, i64) = sqlx::query_as("SELECT @@session.time_zone, CAST(@@session.wait_timeout AS SIGNED)").fetch_one(&mut **conn).await.unwrap();
        assert_eq!(row, ("+07:00".into(), 77));
    }
    drop(conns);

    let started = Instant::now();
    let error = session(DbKind::Mysql, "KOVA_TEST_MYSQL_PORT", "SET SESSION no_such_setting = 1").await.err().unwrap();
    assert!(error.message.starts_with("A startup command from Advanced failed."), "{}", error.message);
    assert_eq!(error.step.as_deref(), Some("auth"));
    assert!(started.elapsed() < Duration::from_secs(5), "tidak menunggu batas waktu pool");

    for sql in ["DROP DATABASE IF EXISTS acme_copy", "CREATE DATABASE acme_copy", "DROP TABLE IF EXISTS acme_shop.invoices",
        "CREATE TABLE acme_shop.invoices (id BIGINT PRIMARY KEY, status VARCHAR(20) NULL DEFAULT 'open', note VARCHAR(9), KEY by_status (status))",
        "CREATE TABLE acme_copy.invoices (id BIGINT PRIMARY KEY, status VARCHAR(10))"] {
        s.execute_raw(sql).await.unwrap();
    }
    let at = |database: &str| DatabaseTarget { connection_id: "live".into(), database: database.into() };
    let pair = DatabasePair { source: at("acme_shop"), target: at("acme_copy") };
    let diff = crate::db::schema_diff::compare(&s, &s, &pair).await.unwrap();
    assert_eq!(diff.len(), 1);
    assert_eq!(diff[0].keys, [KeyDifference { kind: "index".into(), name: "by_status".into(), source: Some("(status)".into()), target: None, status: Difference::Added }]);
    let ids = [diff[0].id.clone()];
    let plan = crate::db::schema_diff::plan(&s, &s, &pair, &ids).await.unwrap();
    crate::db::schema_diff::apply(&s, plan).await.unwrap();
    let after = crate::db::schema_diff::compare(&s, &s, &pair).await.unwrap();
    assert_eq!(after[0].status, Difference::Same, "{:?}", after[0]);
}

#[tokio::test]
#[ignore = "butuh PostgreSQL sementara pada KOVA_TEST_POSTGRES_PORT"]
async fn postgres_menjalankan_perintah_awal() {
    let s = session(DbKind::Postgres, "KOVA_TEST_POSTGRES_PORT", "SET statement_timeout = '7s'").await.unwrap();
    let Pool::Pg(pool) = &s.pool else { panic!("pool Postgres") };
    let mut conns = vec![pool.acquire().await.unwrap(), pool.acquire().await.unwrap()];
    for conn in &mut conns {
        let value: String = sqlx::query_scalar("SHOW statement_timeout").fetch_one(&mut **conn).await.unwrap();
        assert_eq!(value, "7s");
    }
    let error = session(DbKind::Postgres, "KOVA_TEST_POSTGRES_PORT", "SET no_such_setting = 1").await.err().unwrap();
    assert!(error.message.starts_with("A startup command from Advanced failed."), "{}", error.message);
}

async fn table_info(s: &Session, schema: Option<&str>) -> TableInfo {
    let q = |sql: &'static str| s.execute_raw(sql);
    q("DROP TABLE IF EXISTS kova_item").await.unwrap();
    q("DROP TABLE IF EXISTS kova_order").await.unwrap();
    q("CREATE TABLE kova_order (id INT PRIMARY KEY)").await.unwrap();
    q("CREATE TABLE kova_item (id INT PRIMARY KEY, order_id INT, CONSTRAINT kova_fk FOREIGN KEY (order_id) REFERENCES kova_order (id) ON DELETE CASCADE)").await.unwrap();
    let t = TableRef { database: "acme_shop".into(), schema: schema.map(Into::into), name: "kova_order".into(), kind: "table".into() };
    let info = crate::db::schema_catalog::info(s, &t).await.unwrap();
    assert_eq!(info.referenced_by, [TableReference { table: "kova_item".into(), columns: vec!["order_id".into()], on_delete: "CASCADE".into() }]);
    q("DROP TABLE kova_item").await.unwrap();
    q("DROP TABLE kova_order").await.unwrap();
    info
}

#[tokio::test]
#[ignore = "butuh MySQL atau MariaDB sementara pada KOVA_TEST_MYSQL_PORT"]
async fn mysql_menyebut_engine_dan_tabel_yang_menunjuk() {
    let s = session(DbKind::Mysql, "KOVA_TEST_MYSQL_PORT", "SET SESSION wait_timeout = 77").await.unwrap();
    let info = table_info(&s, None).await;
    assert_eq!(info.engine.as_deref(), Some("InnoDB"));
    assert!(info.collation.is_some() && info.rows == Some(0));
}

#[tokio::test]
#[ignore = "butuh PostgreSQL sementara pada KOVA_TEST_POSTGRES_PORT"]
async fn postgres_menyebut_tabel_yang_menunjuk() {
    let s = session(DbKind::Postgres, "KOVA_TEST_POSTGRES_PORT", "SET statement_timeout = '7s'").await.unwrap();
    assert_eq!(table_info(&s, Some("public")).await.engine, None);
}
