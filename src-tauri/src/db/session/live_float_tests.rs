//! Infinity, NaN, dan urutan export di PostgreSQL sungguhan (syarat server: `live_tests.rs`).
use super::live_tests::session;
use super::*;
use crate::db::commands::{apply_changes, export, rows_page};
use crate::db::types::NonFinite::{Infinity, NaN, NegInfinity};

fn table(name: &str) -> TableRef {
    TableRef { database: "acme_shop".into(), schema: Some("public".into()), name: name.into(), kind: "table".into() }
}
fn query(sort: &str, filter: Option<&str>) -> RowsQuery {
    let filters = filter.map(|v| Filter { column: sort.into(), op: FilterOp::Eq, value: Some(v.into()), float: false }).into_iter().collect();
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

/// CR-147-01 dan CR-147-03 di PostgreSQL: NaN yang sama bukan perbedaan, dan CSV kembali utuh.
#[tokio::test]
#[ignore = "butuh PostgreSQL sementara pada KOVA_TEST_POSTGRES_PORT"]
async fn postgres_compares_and_imports_special_values() {
    use crate::db::{commands::compare_commands::prepared, data_move};
    let s = session(DbKind::Postgres, "KOVA_TEST_POSTGRES_PORT", "SET statement_timeout = '20s'").await.unwrap();
    for name in ["kova_left", "kova_right"] {
        s.execute_raw(&format!("DROP TABLE IF EXISTS {name}")).await.unwrap();
        s.execute_raw(&format!("CREATE TABLE {name} (id int PRIMARY KEY, score float8, n numeric, p numeric(10,2))")).await.unwrap();
        s.execute_raw(&format!("INSERT INTO {name} VALUES (1, 'NaN', 'NaN', 'NaN'), (2, 'Infinity', 'Infinity', 1.50), (3, 'NaN', 1, 2)")).await.unwrap();
    }
    let at = || DatabaseTarget { connection_id: "live".into(), database: "acme_shop".into() };
    let input = DataCompareInput {
        pair: DatabasePair { source: at(), target: at() },
        tables: TablePair { source: table("kova_left"), target: table("kova_right") },
        source_key: "id".into(), target_key: "id".into(),
    };
    let same = data_move::compare(&s, &s, &input, true).await.unwrap();
    assert_eq!((same.result.same, same.result.different, same.statements.len()), (3, 0, 0));
    s.execute_raw("UPDATE kova_right SET score = 5 WHERE id = 3").await.unwrap();
    let one = data_move::compare(&s, &s, &input, true).await.unwrap();
    assert_eq!((one.result.same, one.result.different, one.statements.len()), (2, 1, 1));
    s.transaction(&one.statements).await.unwrap();
    assert_eq!(data_move::compare(&s, &s, &input, true).await.unwrap().result.same, 3);

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("m.csv").to_string_lossy().into_owned();
    let o = ExportOptions { format: ExportFormat::Csv, scope: "all".into(), query: query("id", None), path: path.clone(), marks: None, csv: CsvOptions::default(), columns: None };
    export(&s, &table("kova_left"), &o).await.unwrap();
    s.execute_raw("DELETE FROM kova_right").await.unwrap();
    let opt = || ImportOptions { path: path.clone(), sheet: None, header: true, date_format: "iso".into(), decimal_format: "dot".into(), mapping: vec![] };
    let plan = prepared(&s, table("kova_right"), opt()).await.unwrap();
    assert!(plan.review.issues.is_empty(), "{:?}", plan.review.issues);
    s.transaction(&plan.statements).await.unwrap();
    assert_eq!(data_move::compare(&s, &s, &input, true).await.unwrap().result.same, 3);

    std::fs::write(&path, "id,p\n9,Infinity\n").unwrap();
    let plan = prepared(&s, table("kova_right"), opt()).await.unwrap();
    assert!(plan.review.issues[0].message.contains("precision cannot store Infinity"), "{:?}", plan.review.issues);
    s.execute_raw("DROP TABLE kova_left, kova_right").await.unwrap();
}

/// sqlx menyimpan prepared statement menurut teks SQL: jenis parameter yang berbeda
/// tidak boleh memakai statement yang sama.
#[tokio::test]
#[ignore = "butuh PostgreSQL sementara pada KOVA_TEST_POSTGRES_PORT"]
async fn postgres_edits_with_mixed_number_types_keep_their_value() {
    let s = session(DbKind::Postgres, "KOVA_TEST_POSTGRES_PORT", "SET statement_timeout = '20s'").await.unwrap();
    s.execute_raw("DROP TABLE IF EXISTS kova_mix").await.unwrap();
    s.execute_raw("CREATE TABLE kova_mix (id int PRIMARY KEY, score float8, n numeric)").await.unwrap();
    s.execute_raw("INSERT INTO kova_mix SELECT i, 0, 0 FROM generate_series(1, 4) i").await.unwrap();
    let set = |id: i64, col: &str, v: CellValue| Change::Update { key: map("id", CellValue::Int(id)), values: map(col, v) };
    let changes = [
        set(1, "score", CellValue::Float(1.5)), set(2, "score", CellValue::Int(2)), set(3, "score", CellValue::Float(2.5)), set(4, "score", special(Infinity)),
        set(1, "n", CellValue::Text("1.50".into())), set(2, "n", CellValue::Int(7)), set(3, "n", special(NaN)), set(4, "n", CellValue::Float(0.25)),
    ];
    apply_changes(&s, &table("kova_mix"), &changes).await.unwrap();
    let stmt = crate::db::sql::Stmt { sql: "SELECT score::text || ' ' || n::text FROM kova_mix ORDER BY id".into(), ..Default::default() };
    let got: Vec<_> = s.query_text(&stmt).await.unwrap().into_iter().map(|r| r[0].clone().unwrap()).collect();
    assert_eq!(got, ["1.5 1.50", "2 7", "2.5 NaN", "Infinity 0.25"]);
    s.execute_raw("DROP TABLE kova_mix").await.unwrap();
}

/// CR-147-06: Explain memakai nilai dan jenis binding yang sekarang, bukan milik Explain sebelumnya.
#[tokio::test]
#[ignore = "butuh PostgreSQL sementara pada KOVA_TEST_POSTGRES_PORT"]
async fn postgres_explain_uses_the_current_bindings() {
    use crate::db::commands::project_commands::explain;
    use serde_json::json;
    let s = session(DbKind::Postgres, "KOVA_TEST_POSTGRES_PORT", "SET statement_timeout = '20s'").await.unwrap();
    s.execute_raw("DROP TABLE IF EXISTS kova_plan").await.unwrap();
    s.execute_raw("CREATE TABLE kova_plan (id int PRIMARY KEY, score float8, note text, ok bool, flag int, j jsonb)").await.unwrap();
    // Sisakan satu koneksi fisik, supaya semua Explain memakai cache statement yang sama.
    let Pool::Pg(pool) = &s.pool else { panic!("pool Postgres") };
    let _held = [pool.acquire().await.unwrap(), pool.acquire().await.unwrap(), pool.acquire().await.unwrap()];
    let mut wrong = vec![];
    for sql in ["SELECT * FROM kova_plan WHERE score = ? AND note <> '?' -- ?", "SELECT * FROM kova_plan WHERE score = $1 OR score > $1", "UPDATE kova_plan SET note = 'a' WHERE score = $1::float8"] {
        for (value, shown) in [(json!(1.5), "'1.5'"), (json!(2), "'2'"), (json!("3.5"), "'3.5'"), (json!(-4), "'-4'"), (json!(null), "One-Time Filter"), (json!(6.25), "'6.25'")] {
            match explain(&s, sql, vec![value.clone()]).await {
                Ok(plan) if plan.raw.contains(shown) => {}
                Ok(plan) => wrong.push(format!("{sql} [{value}]: {}", plan.raw.split("Filter").nth(1).unwrap_or(&plan.raw).chars().take(90).collect::<String>())),
                Err(e) => wrong.push(format!("{sql} [{value}]: {}", e.message)),
            }
        }
    }
    // Teks dengan kutip dan garis miring, dan array. Sisanya (CR-147-07) jalan lewat PDO dan
    // gagal bila angkanya diberi tipe int8 atau ditulis tanpa kutip.
    for (sql, value, shown) in [
        ("SELECT * FROM kova_plan WHERE note = $1", json!("it's \\ ok"), "it''s"), ("SELECT * FROM kova_plan WHERE ok = $1", json!(false), "NOT"),
        ("SELECT * FROM kova_plan WHERE id = ANY($1)", json!("{1,2}"), "{1,2}"), ("SELECT * FROM kova_plan WHERE id = 5 -$1", json!(-3), "= 8"),
        ("SELECT * FROM kova_plan WHERE left(note, $1) = 'a'", json!(2), "(kova_plan.note, 2)"), ("SELECT * FROM kova_plan WHERE j -> ? IS NULL", json!(1), "-> '1'::text"),
        ("SELECT * FROM kova_plan WHERE ok = ?", json!(1), "kova_plan.ok"), ("SELECT * FROM kova_plan WHERE flag = ?", json!(true), "flag = 1"),
        ("SELECT * FROM kova_plan WHERE note = ?", json!(5), "note = '5'::text"), ("SELECT * FROM kova_plan WHERE score = 5 / $1", json!(2.0), "score = '2'"),
    ] {
        match explain(&s, sql, vec![value]).await {
            Ok(plan) if plan.raw.contains(shown) => {}
            Ok(plan) => wrong.push(format!("{sql}: {}", plan.raw)),
            Err(e) => wrong.push(format!("{sql}: {}", e.message)),
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    s.execute_raw("DROP TABLE kova_plan").await.unwrap();
}
