//! Uji integrasi terhadap SQL Server sungguhan. Diabaikan bila
//! KOVA_MSSQL_PORT tidak diisi, mis. dengan container:
//! `docker run -e ACCEPT_EULA=Y -e MSSQL_SA_PASSWORD=... -p 14330:1433 mcr.microsoft.com/mssql/server:2022-latest`
//! lalu basis data `acme_shop` dari `docs/testing/mssql-seed.sql`.

use crate::db::catalog;
use crate::db::commands::{apply_changes, cell_full, rows_page};
use crate::db::query::{Run, Stop};
use crate::db::session::{self, Session, Target};
use crate::db::store;
use crate::db::types::*;
use std::sync::Arc;

pub(super) async fn open() -> Option<Session> {
    let port: u16 = std::env::var("KOVA_MSSQL_PORT").ok()?.parse().ok()?;
    let input = ConnectionInput {
        project_id: None, id: None, name: "acme".into(), kind: DbKind::Mssql, host: "127.0.0.1".into(), port: Some(port),
        user: "sa".into(), database: "acme_shop".into(), production: false, color: None, group: None, tunnel: None, tls: TlsMode::Off, advanced: None,
    };
    let conn = store::from_input(&input, "it".into(), Source::Saved, None);
    let password = std::env::var("KOVA_MSSQL_PASSWORD").ok();
    let mut steps = Vec::new();
    let s = session::open(Target { conn, password, tunnel_secret: None }, &mut steps).await.unwrap();
    assert!(s.version.starts_with("SQL Server"), "{}", s.version);
    Some(s)
}

fn invoices() -> TableRef {
    TableRef { database: "acme_shop".into(), schema: Some("dbo".into()), name: "invoices".into(), kind: "table".into() }
}

fn q(filters: Vec<Filter>, sort: Vec<Sort>, offset: u64) -> RowsQuery {
    RowsQuery { search: None, offset, limit: 50, sort, filters }
}

#[tokio::test]
#[ignore]
async fn tree_columns_and_stats() {
    let Some(s) = open().await else { return };
    let roots = catalog::tree(&s, &[]).await.unwrap();
    assert_eq!(roots[0].name, "acme_shop");
    let schemas = catalog::tree(&s, &["acme_shop".into()]).await.unwrap();
    assert_eq!(schemas.iter().map(|n| n.name.as_str()).collect::<Vec<_>>(), ["dbo", "sales"]);
    let groups = catalog::tree(&s, &["acme_shop".into(), "dbo".into()]).await.unwrap();
    assert_eq!(groups[0].detail.as_deref(), Some("3"));
    let tables = catalog::tree(&s, &["acme_shop".into(), "dbo".into(), "tables".into()]).await.unwrap();
    let inv = tables.iter().find(|n| n.name == "invoices").unwrap();
    assert!(inv.detail.as_deref().is_some_and(|d| d.starts_with("~25")), "{:?}", inv.detail);
    let cols = catalog::columns(&s, &invoices()).await.unwrap();
    let id = &cols[0];
    assert!(id.primary_key && id.auto_increment);
    assert_eq!(cols.iter().find(|c| c.name == "number").unwrap().full_type, "nvarchar(20)");
    assert_eq!(cols.iter().find(|c| c.name == "amount").unwrap().full_type, "decimal(10,2)");
    let children = catalog::tree(&s, &["acme_shop".into(), "dbo".into(), "tables".into(), "invoices".into()]).await.unwrap();
    assert!(children.iter().any(|n| n.name == "invoices_status_index"));
    let stats = catalog::table_stats(&s, &["acme_shop".into(), "dbo".into()]).await.unwrap();
    let st = stats.iter().find(|t| t.name == "invoices").unwrap();
    assert!(st.bytes.unwrap_or(0) > 0 && st.indexes == 2);
    assert!(catalog::ddl(&s, &invoices()).await.unwrap().contains("[id] bigint IDENTITY(1,1) NOT NULL"));
    assert!(!catalog::search(&s, "invoi").await.unwrap().is_empty());
    assert!(!catalog::completion(&s, "acme_shop").await.unwrap().is_empty());
}

#[tokio::test]
#[ignore]
async fn grid_pages_filters_and_edits() {
    let Some(s) = open().await else { return };
    let reset = "DELETE FROM dbo.invoices WHERE number = N'INV-9999'; UPDATE dbo.invoices SET status = 'open', paid = 1 WHERE id = 3";
    s.execute_raw(reset).await.unwrap();
    let page = rows_page(&s, &invoices(), &q(vec![], vec![Sort { column: "amount".into(), desc: true }], 0)).await.unwrap();
    assert_eq!(page.total, Some(250));
    assert_eq!(page.rows.len(), 50);
    assert!(matches!(&page.rows[0][4], CellValue::Text(t) if t == "3125.00"));
    let second = rows_page(&s, &invoices(), &q(vec![], vec![], 50)).await.unwrap();
    assert!(matches!(second.rows[0][0], CellValue::Int(51)));
    let f = rows_page(&s, &invoices(), &q(vec![Filter { column: "number".into(), op: FilterOp::Starts, value: Some("INV-00".into()), float: false }], vec![], 0)).await.unwrap();
    assert_eq!(f.total, Some(99));
    let mut found = q(vec![], vec![], 0);
    found.search = Some(RowSearch { text: "INV-012".into(), columns: vec![], key: None });
    assert_eq!(rows_page(&s, &invoices(), &found).await.unwrap().total, Some(10));
    let view = rows_page(&s, &TableRef { name: "open_invoices".into(), kind: "view".into(), ..invoices() }, &q(vec![], vec![], 0)).await.unwrap();
    assert_eq!(view.total, Some(83));

    let key = |id: i64| [("id".to_string(), CellValue::Int(id))].into_iter().collect::<Key>();
    let values = [("status".to_string(), CellValue::Text("void".into())), ("paid".to_string(), CellValue::Bool(true))].into_iter().collect();
    let insert = [("number".to_string(), CellValue::Text("INV-9999".into())), ("amount".to_string(), CellValue::Text("1.50".into()))].into_iter().collect();
    let r = apply_changes(&s, &invoices(), &[Change::Update { key: key(3), values }, Change::Insert { values: insert }]).await.unwrap();
    assert_eq!(r.affected, 2);
    let cell = cell_full(&s, &invoices(), &key(3), "status").await.unwrap();
    assert_eq!(cell.text.as_deref(), Some("void"));
    let missing = apply_changes(&s, &invoices(), &[Change::Delete { key: key(999_999) }]).await;
    assert!(missing.is_err());
    s.execute_raw(reset).await.unwrap();
}

#[tokio::test]
#[ignore]
async fn query_editor_reads_and_writes() {
    let Some(s) = open().await else { return };
    let run = |sql: &'static str, read_only: bool| Run {
        database: "acme_shop", sql, read_only, transaction: !read_only, expected: None, rollback: false, retain: true, page_size: 200,
    };
    let r = s.execute_query(run("SELECT TOP 3 id, number, due_at, created_at, ref FROM dbo.invoices ORDER BY id", true), &Arc::new(Stop::default())).await.unwrap();
    assert_eq!(r.result.columns.len(), 5);
    assert_eq!(r.result.count, 3);
    assert!(matches!(&r.result.rows[0][2], CellValue::Text(t) if t == "2026-01-02"));
    let r = s.execute_query(run("UPDATE dbo.logs SET line = N'x' WHERE 1 = 0", false), &Arc::new(Stop::default())).await.unwrap();
    assert_eq!(r.result.affected, 0);
    let bad = s.execute_query(run("SELECT nope FROM dbo.invoices", true), &Arc::new(Stop::default())).await.err().unwrap();
    assert!(bad.message.contains("Invalid column name"), "{}", bad.message);
}
