//! Edit struktur, diagram, dan Explain terhadap SQL Server sungguhan
//! (`#[ignore]`, persiapan sama dengan `live_tests.rs`, jalankan dengan `--test-threads=1`). Tabel `kova_ddl_*` dibuat dan dihapus di sini.

use super::live_tests::open;
use crate::db::session::{Pool, Session};
use crate::db::types::*;
use crate::db::{catalog, query_explain::showplan, schema, schema_catalog};

fn table(name: &str) -> TableRef {
    TableRef { database: "acme_shop".into(), schema: Some("dbo".into()), name: name.into(), kind: "table".into() }
}

async fn apply(s: &Session, t: &TableRef, changes: SchemaChanges) -> DbResult<TableSchema> {
    let base = schema_catalog::structure(s, t).await?;
    let plan = schema::mssql::plan(t, &base, &changes, &schema_catalog::mssql::defaults(s, t).await?)?;
    schema::apply(s, plan).await?;
    schema_catalog::structure(s, t).await
}

fn columns(edits: Vec<(Option<&str>, Option<SchemaColumn>)>) -> SchemaChanges {
    SchemaChanges { columns: edits.into_iter().map(|(o, value)| SchemaEdit { original: o.map(Into::into), value }).collect(), ..Default::default() }
}

#[tokio::test]
#[ignore]
async fn structure_edits_round_trip() {
    let Some(s) = open().await else { return };
    let t = table("kova_ddl_a");
    // Koneksi bersama sengaja berada di database lain.
    s.execute_raw("USE master").await.unwrap();
    s.execute_raw("DROP TABLE IF EXISTS acme_shop.dbo.kova_ddl_a; CREATE TABLE acme_shop.dbo.kova_ddl_a (id int IDENTITY(1,1) PRIMARY KEY, status varchar(10) NOT NULL DEFAULT 'open', \
        customer_id int NULL, made datetime2(3) NOT NULL DEFAULT SYSUTCDATETIME(), total AS id * 2, odd nvarchar(10) COLLATE Latin1_General_BIN NULL)").await.unwrap();
    s.execute_raw("INSERT INTO acme_shop.dbo.kova_ddl_a (status, customer_id) VALUES ('paid', 1)").await.unwrap();
    s.execute_raw("CREATE INDEX kova_inc ON acme_shop.dbo.kova_ddl_a (customer_id) INCLUDE (made)").await.unwrap();

    let base = schema_catalog::structure(&s, &t).await.unwrap();
    let get = |x: &TableSchema, n: &str| x.columns.iter().find(|c| c.name == n).cloned().unwrap();
    let status = get(&base, "status");
    assert_eq!(status.default.as_deref(), Some("'open'"));
    assert_eq!(get(&base, "made").default.as_deref(), Some("sysutcdatetime()"));
    assert!(get(&base, "id").auto_increment && get(&base, "id").primary_key);
    assert!(!get(&base, "total").editable && !get(&base, "odd").editable && status.editable);
    assert!(base.indexes.iter().all(|i| !i.editable));

    let state = SchemaColumn { name: "state ]x".into(), data_type: "nvarchar(20)".into(), nullable: true, comment: "Status faktur, it's".into(), ..status.clone() };
    let note = SchemaColumn { name: "note".into(), data_type: "nvarchar(50)".into(), nullable: false, default: Some("'b''é'".into()), comment: "n".into(), primary_key: false, auto_increment: false, editable: true, generated: false };
    let mut made = get(&base, "made");
    made.default = Some("GETDATE()".into());
    let mut change = columns(vec![(Some("status"), Some(state.clone())), (None, Some(note.clone())), (Some("made"), Some(made))]);
    change.indexes.push(SchemaEdit { original: None, value: Some(SchemaIndex { name: "kova_note".into(), columns: vec!["note".into(), "state ]x".into()], unique: true, editable: true }) });
    change.foreign_keys.push(SchemaEdit { original: None, value: Some(SchemaForeignKey { name: "kova_fk".into(), columns: vec!["customer_id".into()], target_schema: None, target_table: "customers".into(),
        target_columns: vec!["id".into()], on_update: "NO ACTION".into(), on_delete: "SET NULL".into(), editable: true }) });
    let next = apply(&s, &t, change).await.unwrap();
    assert_eq!(get(&next, "state ]x"), state);
    assert_eq!(get(&next, "note"), note);
    assert_eq!(get(&next, "made").default.as_deref(), Some("getdate()"));
    assert!(next.indexes.iter().any(|i| i.name == "kova_note" && i.unique && i.editable && i.columns == ["note", "state ]x"]));
    assert_eq!((next.foreign_keys[0].on_delete.as_str(), next.foreign_keys[0].target_schema.as_deref(), next.foreign_keys[0].editable), ("SET NULL", Some("dbo"), true));

    // Gagal di tengah: tidak ada yang tersimpan.
    let mut bad = columns(vec![(Some("made"), None)]);
    bad.indexes.push(SchemaEdit { original: None, value: Some(SchemaIndex { name: "kova_note2".into(), columns: vec!["odd".into()], unique: false, editable: true }) });
    bad.foreign_keys.push(SchemaEdit { original: None, value: Some(SchemaForeignKey { name: "kova_bad".into(), columns: vec!["customer_id".into()], target_schema: None, target_table: "nope".into(),
        target_columns: vec!["id".into()], on_update: "NO ACTION".into(), on_delete: "NO ACTION".into(), editable: true }) });
    assert!(apply(&s, &t, bad).await.unwrap_err().message.contains("nothing was saved"));
    assert_eq!(schema_catalog::structure(&s, &t).await.unwrap(), next);

    let mut undo = columns(vec![(Some("note"), None), (Some("state ]x"), Some(SchemaColumn { comment: String::new(), default: None, ..state }))]);
    undo.indexes.push(SchemaEdit { original: Some("kova_note".into()), value: None });
    undo.foreign_keys.push(SchemaEdit { original: Some("kova_fk".into()), value: None });
    let last = apply(&s, &t, undo).await.unwrap();
    assert!(last.foreign_keys.is_empty() && last.columns.iter().all(|c| c.name != "note"));
    assert_eq!((get(&last, "state ]x").comment.as_str(), get(&last, "state ]x").default), ("", None));
    s.execute_raw("DROP TABLE acme_shop.dbo.kova_ddl_a").await.unwrap();
}

#[tokio::test]
#[ignore]
async fn info_reports_rows_and_references() {
    let Some(s) = open().await else { return };
    let info = schema_catalog::info(&s, &table("customers")).await.unwrap();
    assert_eq!((info.rows, info.collation.as_deref()), (Some(3), Some("SQL_Latin1_General_CP1_CI_AS")));
    assert_eq!((info.referenced_by[0].table.as_str(), info.referenced_by[0].columns[0].as_str(), info.referenced_by[0].on_delete.as_str()), ("invoices", "customer_id", "NO ACTION"));
}

#[tokio::test]
#[ignore]
async fn diagram_covers_every_schema() {
    let Some(s) = open().await else { return };
    let tables = schema_catalog::diagram(&s, "acme_shop").await.unwrap();
    assert!(tables.iter().any(|t| t.table.schema.as_deref() == Some("sales") && t.table.name == "orders"));
    let invoices = tables.iter().find(|t| t.table.name == "invoices").unwrap();
    assert_eq!((invoices.foreign_keys[0].target_table.as_str(), invoices.foreign_keys[0].target_columns[0].as_str()), ("customers", "id"));
}

#[tokio::test]
#[ignore]
async fn explain_never_writes() {
    let Some(s) = open().await else { return };
    let Pool::Ms(pool) = &s.pool else { panic!("mssql pool") };
    let count = || async { s.query_text(&catalog::stmt(crate::db::sql::Dialect::Mssql, "SELECT COUNT(*), SUM(CASE WHEN status = 'gone' THEN 1 ELSE 0 END) FROM acme_shop.dbo.invoices", vec![])).await.unwrap() };
    let before = count().await;
    let sql = "SELECT c.name, SUM(i.amount) AS t FROM dbo.invoices i JOIN dbo.customers c ON c.id = i.customer_id WHERE i.due_at > '2026-02-01' GROUP BY c.name ORDER BY t";
    for analyze in [false, true] {
        let plan = showplan::parse(&pool.showplan("acme_shop", sql, analyze).await.unwrap(), 1, analyze).unwrap();
        fn all(n: &[PlanNode]) -> Vec<&PlanNode> { n.iter().flat_map(|n| std::iter::once(n).chain(all(&n.children))).collect() }
        let nodes = all(&plan.nodes);
        let scan = nodes.iter().find(|n| n.relation.as_deref() == Some("invoices")).unwrap();
        assert!(scan.full_scan && scan.schema.as_deref() == Some("dbo"));
        assert_eq!(scan.actual_rows.is_some(), analyze);
        for write in ["UPDATE dbo.invoices SET status = 'gone' WHERE id < 50", "DELETE FROM dbo.invoices WHERE id > 200"] {
            let plan = showplan::parse(&pool.showplan("acme_shop", write, analyze).await.unwrap(), 1, analyze).unwrap();
            assert!(!plan.nodes.is_empty());
        }
    }
    assert_eq!(count().await, before);
    let one = showplan::parse(&pool.showplan("acme_shop", "SELECT 1 AS x", false).await.unwrap(), 1, false).unwrap();
    assert_eq!(one.nodes[0].operation, "No table access");
    assert!(pool.showplan("acme_shop", "SELECT nope FROM dbo.invoices", false).await.unwrap_err().message.contains("Invalid column"));
}

#[tokio::test]
#[ignore]
async fn explain_without_permission_names_it() {
    let Some(s) = open().await else { return };
    s.execute_raw("IF SUSER_ID('kova_low') IS NULL CREATE LOGIN kova_low WITH PASSWORD = 'Kova-low-1433'").await.unwrap();
    s.execute_raw("USE acme_shop; IF USER_ID('kova_low') IS NULL CREATE USER kova_low; GRANT SELECT ON dbo.invoices TO kova_low").await.unwrap();
    let mut conn = s.conn.clone();
    conn.user = "kova_low".into();
    let low = crate::db::session::open(crate::db::session::Target { conn, password: Some("Kova-low-1433".into()), tunnel_secret: None }, &mut Vec::new()).await.unwrap();
    let Pool::Ms(pool) = &low.pool else { panic!("mssql pool") };
    let e = pool.showplan("acme_shop", "SELECT id FROM dbo.invoices", false).await.unwrap_err();
    assert!(e.message.contains("SHOWPLAN permission"), "{e:?}");
    s.execute_raw("USE acme_shop; DROP USER kova_low").await.unwrap();
}

#[tokio::test]
#[ignore]
async fn csv_import_converts_and_keeps_unicode() {
    use crate::db::sql::Dialect;
    let Some(s) = open().await else { return };
    s.execute_raw("DROP TABLE IF EXISTS acme_shop.dbo.kova_ddl_csv; CREATE TABLE acme_shop.dbo.kova_ddl_csv (id int IDENTITY(1,1) PRIMARY KEY, name nvarchar(6) NOT NULL, \
        amount decimal(10,2) NULL, paid bit NULL, due date NULL, made datetime2(3) NULL, ref uniqueidentifier NULL)").await.unwrap();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.csv");
    std::fs::write(&path, "id,name,amount,paid,due,made,ref\n9,Budé,1.50,1,2026-12-01,2026-12-01 10:11:12,6F9619FF-8B86-D011-B42D-00C04FC964FF\n8,terlalu panjang,1,0,2026-12-01,,\n7,Ana,x,0,,,\n").unwrap();
    let options = ImportOptions { path: path.to_string_lossy().into(), sheet: None, header: true, date_format: "iso".into(), decimal_format: "dot".into(), mapping: vec![] };
    let ready = crate::db::commands::compare_commands::prepared(&s, table("kova_ddl_csv"), options).await.unwrap();
    assert_eq!((ready.review.valid, ready.review.invalid), (1, 2), "{:?}", ready.review.issues);
    assert_eq!(s.transaction(&ready.statements).await.unwrap(), 1);
    let rows = s.query_text(&catalog::stmt(Dialect::Mssql, "SELECT name, CAST(amount AS varchar(20)), CAST(paid AS int), CONVERT(varchar(10), due, 23) FROM acme_shop.dbo.kova_ddl_csv", vec![])).await.unwrap();
    assert_eq!(rows[0].iter().map(|v| v.as_deref().unwrap_or("")).collect::<Vec<_>>(), ["Budé", "1.50", "1", "2026-12-01"]);
    s.execute_raw("DROP TABLE acme_shop.dbo.kova_ddl_csv").await.unwrap();
}
