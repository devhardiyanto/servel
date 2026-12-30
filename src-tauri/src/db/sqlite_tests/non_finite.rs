//! Infinity dan NaN di SQLite sungguhan: tampil, edit, key, filter, export, import.
use super::*;
use crate::db::types::NonFinite::{Infinity, NaN, NegInfinity};

fn query(filter: Option<(FilterOp, &str)>) -> RowsQuery {
    let filters = filter.map(|(op, v)| Filter { column: "score".into(), op, value: Some(v.into()), float: true }).into_iter().collect();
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
    assert_eq!(notes(&s, &t, FilterOp::In, r#"[{"float":"Infinity"},"1.5"]"#).await, [text("Infinity"), text("plus")]);
    let mut q = query(None);
    q.filters = vec![Filter { column: "extra".into(), op: FilterOp::Eq, value: Some("inf".into()), float: true }];
    assert_eq!(rows_page(&s, &t, &q).await.unwrap().rows.len(), 1);
    // Kolom teks: kata yang sama tetap teks.
    q.filters = vec![Filter { column: "note".into(), op: FilterOp::Eq, value: Some("Infinity".into()), float: true }];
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

/// CR-147-02: satu kolom bisa berisi teks dan float yang tampil sama.
#[tokio::test]
async fn filters_keep_the_type_of_the_value() {
    let (s, dir) = setup().await;
    for ty in ["REAL", "DECIMAL(10,2)", "NUMERIC", "NUMBER"] {
        s.execute_raw("DROP TABLE IF EXISTS marks").await.unwrap();
        s.execute_raw(&format!("CREATE TABLE marks (id INTEGER PRIMARY KEY, score {ty})")).await.unwrap();
        s.execute_raw("INSERT INTO marks VALUES (1, 'Infinity'), (2, 9e999), (3, '-Infinity'), (4, -9e999), (5, 'NaN'), (6, 1.5)").await.unwrap();
        let t = TableRef { name: "marks".into(), ..users() };
        // Lewat JSON, seperti dari UI.
        let ids = async |filter: serde_json::Value| {
            let q = serde_json::from_value(serde_json::json!({ "offset": 0, "limit": 200, "sort": [], "filters": [filter] })).unwrap();
            let rows = rows_page(&s, &t, &q).await.unwrap().rows;
            rows.into_iter().map(|r| if let CellValue::Int(n) = r[0] { n } else { panic!() }).collect::<Vec<_>>()
        };
        let f = |op: &str, value: &str, float: bool| serde_json::json!({ "column": "score", "op": op, "value": value, "float": float });
        assert_eq!(ids(f("eq", "Infinity", false)).await, [1], "{ty}");
        assert_eq!(ids(f("eq", "Infinity", true)).await, [2], "{ty}");
        assert_eq!(ids(f("eq", "-Infinity", false)).await, [3], "{ty}");
        assert_eq!(ids(f("eq", "-inf", true)).await, [4], "{ty}");
        assert_eq!(ids(f("eq", "NaN", false)).await, [5], "{ty}");
        assert_eq!(ids(f("ne", "Infinity", false)).await, [2, 3, 4, 5, 6], "{ty}");
        assert_eq!(ids(f("ne", "Infinity", true)).await, [1, 3, 4, 5, 6], "{ty}");
        assert_eq!(ids(f("in", r#"["Infinity","1.5"]"#, false)).await, [1, 6], "{ty}");
        assert_eq!(ids(f("in", r#"[{"float":"Infinity"},"NaN"]"#, false)).await, [2, 5], "{ty}");
    }
    let _ = std::fs::remove_dir_all(dir);
}

/// CR-147-03: file yang diekspor bisa diimpor kembali dengan nilai dan tipe yang sama.
#[tokio::test]
async fn exported_csv_imports_back() {
    use crate::db::{commands::compare_commands::prepared, sql::Stmt};
    let (s, dir) = setup().await;
    let make = "CREATE TABLE marks (id INTEGER PRIMARY KEY, a REAL, b DECIMAL(10,2), c NUMERIC, d NUMBER, note TEXT)";
    s.execute_raw(make).await.unwrap();
    s.execute_raw("INSERT INTO marks VALUES (1, 9e999, 9e999, -9e999, 9e999, 'Infinity'), (2, 1.5, 2.5, 3, 4, 'NaN')").await.unwrap();
    let t = TableRef { name: "marks".into(), ..users() };
    let dump = async || {
        let sql = "SELECT id, a, typeof(a), b, typeof(b), c, typeof(c), d, typeof(d), note, typeof(note) FROM marks ORDER BY id";
        s.query_text(&Stmt { sql: sql.into(), ..Default::default() }).await.unwrap()
    };
    let before = dump().await;
    let path = dir.join("m.csv").to_string_lossy().into_owned();
    let mut query = query(None);
    query.sort.clear();
    let o = ExportOptions { format: ExportFormat::Csv, scope: "all".into(), query, path: path.clone(), marks: None, csv: CsvOptions::default(), columns: None };
    export(&s, &t, &o).await.unwrap();
    s.execute_raw("DELETE FROM marks").await.unwrap();
    let opt = |path: String| ImportOptions { path, sheet: None, header: true, date_format: "iso".into(), decimal_format: "dot".into(), mapping: vec![] };
    let plan = prepared(&s, t.clone(), opt(path.clone())).await.unwrap();
    assert!(plan.review.issues.is_empty(), "{:?}", plan.review.issues);
    s.transaction(&plan.statements).await.unwrap();
    assert_eq!(dump().await, before);

    std::fs::write(&path, "id,a,b\n3,NaN,\n4,,nan\n").unwrap();
    let plan = prepared(&s, t, opt(path)).await.unwrap();
    assert_eq!(plan.review.invalid, 2);
    assert!(plan.review.issues.iter().all(|i| i.message.contains("SQLite stores NaN as NULL")));
    let _ = std::fs::remove_dir_all(dir);
}

/// CR-147-04: kolom teks yang namanya memuat DECIMAL tetap menerima kata yang sama sebagai teks.
#[tokio::test]
async fn imported_words_stay_text_in_text_columns() {
    use crate::db::{commands::compare_commands::prepared, sql::Stmt};
    let (s, dir) = setup().await;
    s.execute_raw("CREATE TABLE words (id INTEGER PRIMARY KEY, a DECIMAL TEXT, b VARCHAR(20))").await.unwrap();
    let path = dir.join("w.csv").to_string_lossy().into_owned();
    std::fs::write(&path, "id,a,b\n1,Infinity,NaN\n2,inf,-inf\n").unwrap();
    let t = TableRef { name: "words".into(), ..users() };
    let opt = ImportOptions { path, sheet: None, header: true, date_format: "iso".into(), decimal_format: "dot".into(), mapping: vec![] };
    let plan = prepared(&s, t, opt).await.unwrap();
    assert!(plan.review.issues.is_empty(), "{:?}", plan.review.issues);
    s.transaction(&plan.statements).await.unwrap();
    let stmt = Stmt { sql: "SELECT a, b, typeof(a) || typeof(b) FROM words ORDER BY id".into(), ..Default::default() };
    let row = |v: [&str; 3]| v.map(|x| Some(x.to_string())).to_vec();
    assert_eq!(s.query_text(&stmt).await.unwrap(), [row(["Infinity", "NaN", "texttext"]), row(["inf", "-inf", "texttext"])]);
    let _ = std::fs::remove_dir_all(dir);
}
