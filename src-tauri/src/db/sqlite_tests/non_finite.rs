//! Infinity dan NaN di SQLite sungguhan: tampil, edit, key, filter, export, import.
use super::*;
use crate::db::types::NonFinite::{Infinity, NaN, NegInfinity};

fn query(filter: Option<(FilterOp, &str)>) -> RowsQuery {
    let filters = filter.map(|(op, v)| Filter { column: "score".into(), op, value: Some(v.into()) }).into_iter().collect();
    RowsQuery { offset: 0, limit: 200, sort: vec![Sort { column: "score".into(), desc: false }], filters, search: None }
}

fn float(float: NonFinite) -> CellValue {
    CellValue::NonFinite { float }
}

/// `score` menjadi primary key, supaya baris Infinity juga harus dikenali lewat nilainya.
async fn table() -> (Session, TableRef, std::path::PathBuf) {
    let (s, dir) = setup().await;
    s.execute_raw("CREATE TABLE marks (score REAL PRIMARY KEY, note TEXT, extra DECIMAL(10,2))").await.unwrap();
    s.execute_raw("INSERT INTO marks VALUES (9e999, 'plus', NULL), (-9e999, 'minus', 9e999), (1.5, 'Infinity', 2), (NULL, 'none', NULL)").await.unwrap();
    (s, TableRef { name: "marks".into(), ..users() }, dir)
}

async fn notes(s: &Session, t: &TableRef, op: FilterOp, v: &str) -> Vec<CellValue> {
    rows_page(s, t, &query(Some((op, v)))).await.unwrap().rows.into_iter().map(|r| r[1].clone()).collect()
}
fn text(s: &str) -> CellValue {
    CellValue::Text(s.into())
}
fn map(k: &str, v: CellValue) -> std::collections::BTreeMap<String, CellValue> {
    [(k.to_string(), v)].into_iter().collect()
}

#[tokio::test]
async fn grid_and_filters_tell_them_apart() {
    let (s, t, dir) = table().await;
    let rows = rows_page(&s, &t, &query(None)).await.unwrap().rows;
    let scores: Vec<_> = rows.iter().map(|r| r[0].clone()).collect();
    assert_eq!(scores, [CellValue::Null, float(NegInfinity), CellValue::Float(1.5), float(Infinity)]);
    assert_eq!(rows[1][2], float(Infinity), "kolom DECIMAL juga menyimpan float");

    assert_eq!(notes(&s, &t, FilterOp::Eq, "Infinity").await, [text("plus")]);
    assert_eq!(notes(&s, &t, FilterOp::Eq, "-inf").await, [text("minus")]);
    assert_eq!(notes(&s, &t, FilterOp::Lt, "Infinity").await, [text("minus"), text("Infinity")]);
    assert_eq!(notes(&s, &t, FilterOp::In, r#"["Infinity","1.5"]"#).await, [text("Infinity"), text("plus")]);
    let mut q = query(None);
    q.filters = vec![Filter { column: "extra".into(), op: FilterOp::Eq, value: Some("inf".into()) }];
    assert_eq!(rows_page(&s, &t, &q).await.unwrap().rows.len(), 1);
    // Kolom teks: kata yang sama tetap teks.
    q.filters = vec![Filter { column: "note".into(), op: FilterOp::Eq, value: Some("Infinity".into()) }];
    assert_eq!(rows_page(&s, &t, &q).await.unwrap().rows[0][0], CellValue::Float(1.5));
    let e = rows_page(&s, &t, &query(Some((FilterOp::Eq, "NaN")))).await.unwrap_err();
    assert!(e.message.contains("SQLite stores NaN as NULL"), "{}", e.message);
    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test]
async fn edits_use_the_value_as_key_and_never_write_null_or_text() {
    let (s, t, dir) = table().await;
    let ch = [
        Change::Update { key: map("score", float(Infinity)), values: map("note", text("found")) },
        Change::Update { key: map("score", CellValue::Float(1.5)), values: map("extra", float(NegInfinity)) },
        Change::Delete { key: map("score", float(NegInfinity)) },
    ];
    apply_changes(&s, &t, &ch).await.unwrap();
    let stmt = crate::db::sql::Stmt { sql: "SELECT note, typeof(score), typeof(extra), extra < -1e308 FROM marks WHERE score IS NOT NULL ORDER BY score".into(), ..Default::default() };
    let rows = s.query_text(&stmt).await.unwrap();
    let cell = |v: &str| Some(v.to_string());
    assert_eq!(rows, [vec![cell("Infinity"), cell("real"), cell("real"), cell("1")], vec![cell("found"), cell("real"), cell("null"), None]]);

    let nan = [Change::Update { key: map("score", float(Infinity)), values: map("extra", float(NaN)) }];
    let e = apply_changes(&s, &t, &nan).await.unwrap_err();
    assert!(e.message.contains("extra: SQLite stores NaN as NULL"), "{}", e.message);
    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test]
async fn exported_insert_and_csv_bring_the_same_values_back() {
    let (s, t, dir) = table().await;
    let file = |name: &str| dir.join(name).to_string_lossy().into_owned();
    let mut o = ExportOptions { format: ExportFormat::Insert, scope: "all".into(), query: query(None), path: file("m.sql"), marks: None, csv: CsvOptions::default(), columns: None };
    export(&s, &t, &o).await.unwrap();
    let sql = std::fs::read_to_string(file("m.sql")).unwrap();
    assert!(sql.contains("(-9e999, 'minus', 9e999)"), "{sql}");
    s.execute_raw("DELETE FROM marks").await.unwrap();
    for line in sql.lines() {
        s.execute_raw(line).await.unwrap();
    }
    let rows = rows_page(&s, &t, &query(None)).await.unwrap().rows;
    assert_eq!((&rows[1][0], &rows[1][2], &rows[3][0]), (&float(NegInfinity), &float(Infinity), &float(Infinity)));

    (o.format, o.path) = (ExportFormat::Csv, file("m.csv"));
    export(&s, &t, &o).await.unwrap();
    assert!(std::fs::read_to_string(file("m.csv")).unwrap().contains("-Infinity,minus,Infinity"));
    (o.format, o.path) = (ExportFormat::Json, file("m.json"));
    export(&s, &t, &o).await.unwrap();
    assert!(std::fs::read_to_string(file("m.json")).unwrap().contains(r#"{"score":"-Infinity","note":"minus","extra":"Infinity"}"#));
    let _ = std::fs::remove_dir_all(dir);
}
