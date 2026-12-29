//! Infinity, NaN, dan urutan export di PostgreSQL sungguhan (syarat server: `live_tests.rs`).
use super::live_tests::session;
use super::*;
use crate::db::commands::{apply_changes, export, rows_page};
use crate::db::types::NonFinite::{Infinity, NaN, NegInfinity};

fn table(name: &str) -> TableRef {
    TableRef { database: "acme_shop".into(), schema: Some("public".into()), name: name.into(), kind: "table".into() }
}
fn query(sort: &str, filter: Option<&str>) -> RowsQuery {
    let filters = filter.map(|v| Filter { column: sort.into(), op: FilterOp::Eq, value: Some(v.into()) }).into_iter().collect();
    RowsQuery { offset: 0, limit: 200, sort: vec![Sort { column: sort.into(), desc: false }], filters, search: None }
}
fn special(float: NonFinite) -> CellValue {
    CellValue::NonFinite { float }
}
fn map(k: &str, v: CellValue) -> std::collections::BTreeMap<String, CellValue> {
    [(k.to_string(), v)].into_iter().collect()
}

#[tokio::test]
#[ignore = "butuh PostgreSQL sementara pada KOVA_TEST_POSTGRES_PORT"]
async fn postgres_keeps_infinity_and_nan() {
    let s = session(DbKind::Postgres, "KOVA_TEST_POSTGRES_PORT", "SET statement_timeout = '20s'").await.unwrap();
    s.execute_raw("DROP TABLE IF EXISTS kova_marks").await.unwrap();
    s.execute_raw("CREATE TABLE kova_marks (k float8 PRIMARY KEY, r float4, n numeric, note text)").await.unwrap();
    s.execute_raw("INSERT INTO kova_marks VALUES ('Infinity', '-Infinity', 'NaN', 'a'), ('NaN', 'NaN', 1, 'Infinity'), (1.5, 2, 3, 'c')").await.unwrap();
    let t = table("kova_marks");
    let rows = rows_page(&s, &t, &query("k", None)).await.unwrap().rows;
    let keys: Vec<_> = rows.iter().map(|r| r[0].clone()).collect();
    assert_eq!(keys, [CellValue::Float(1.5), special(Infinity), special(NaN)]);
    assert_eq!((&rows[1][1], &rows[2][1]), (&special(NegInfinity), &special(NaN)));

    for (column, value, note) in [("k", "NaN", "Infinity"), ("k", "inf", "a"), ("r", "-Infinity", "a"), ("n", "NaN", "a")] {
        let found = rows_page(&s, &t, &query(column, Some(value))).await.unwrap().rows;
        assert_eq!(found.iter().map(|r| r[3].clone()).collect::<Vec<_>>(), [CellValue::Text(note.into())], "{column} = {value}");
    }
    let changes = [
        Change::Update { key: map("k", special(NaN)), values: map("r", special(Infinity)) },
        Change::Update { key: map("k", CellValue::Float(1.5)), values: map("n", special(NaN)) },
        Change::Update { key: map("k", special(Infinity)), values: map("k", special(NegInfinity)) },
    ];
    apply_changes(&s, &t, &changes).await.unwrap();

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("m.sql").to_string_lossy().into_owned();
    let o = ExportOptions { format: ExportFormat::Insert, scope: "all".into(), query: query("k", None), path: path.clone(), marks: None, csv: CsvOptions::default(), columns: None };
    export(&s, &t, &o).await.unwrap();
    s.execute_raw("DELETE FROM kova_marks").await.unwrap();
    for line in std::fs::read_to_string(&path).unwrap().lines() {
        s.execute_raw(line).await.unwrap();
    }
    let stmt = crate::db::sql::Stmt { sql: "SELECT k::text, r::text, n::text FROM kova_marks ORDER BY k".into(), ..Default::default() };
    let text = |v: [&str; 3]| v.map(|x| Some(x.to_string())).to_vec();
    assert_eq!(s.query_text(&stmt).await.unwrap(), [text(["-Infinity", "-Infinity", "NaN"]), text(["1.5", "2", "NaN"]), text(["NaN", "Infinity", "1"])]);
    s.execute_raw("DROP TABLE kova_marks").await.unwrap();
}

/// TC-DS7: urutan menurut kolom yang nilainya kembar tidak mengulang atau melewatkan baris.
#[tokio::test]
#[ignore = "butuh PostgreSQL sementara pada KOVA_TEST_POSTGRES_PORT"]
async fn postgres_exports_every_row_once() {
    let s = session(DbKind::Postgres, "KOVA_TEST_POSTGRES_PORT", "SET statement_timeout = '20s'").await.unwrap();
    s.execute_raw("DROP TABLE IF EXISTS kova_orders").await.unwrap();
    s.execute_raw("CREATE TABLE kova_orders (id int PRIMARY KEY, status text)").await.unwrap();
    s.execute_raw("INSERT INTO kova_orders SELECT i, 's' || i % 3 FROM generate_series(1, 9001) i ORDER BY random()").await.unwrap();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("o.csv").to_string_lossy().into_owned();
    let o = ExportOptions { format: ExportFormat::Csv, scope: "all".into(), query: query("status", None), path: path.clone(), marks: None, csv: CsvOptions::default(), columns: Some(vec!["id".into()]) };
    let r = export(&s, &table("kova_orders"), &o).await.unwrap();
    let ids: std::collections::HashSet<String> = std::fs::read_to_string(&path).unwrap().lines().skip(1).map(Into::into).collect();
    assert_eq!((r.rows, ids.len(), r.stable), (9001, 9001, true));
    s.execute_raw("DROP TABLE kova_orders").await.unwrap();
}
