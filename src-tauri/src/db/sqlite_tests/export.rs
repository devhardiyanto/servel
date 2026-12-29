//! Export: cakupan kolom, urutan antar halaman, dan kolom bernama sama.
use super::*;
use crate::db::commands::EXPORT_PAGE;

fn opt(format: ExportFormat, dir: &std::path::Path, columns: Option<&[&str]>) -> ExportOptions {
    ExportOptions {
        format, scope: "all".into(), query: q(vec![], vec![]), path: dir.join("out").to_string_lossy().to_string(), marks: None, csv: Default::default(),
        columns: columns.map(|c| c.iter().map(|s| s.to_string()).collect()),
    }
}
fn text(dir: &std::path::Path) -> String {
    std::fs::read_to_string(dir.join("out")).unwrap()
}

#[tokio::test]
async fn only_the_chosen_columns_leave_the_database() {
    let (s, dir) = setup().await;
    for format in [ExportFormat::Csv, ExportFormat::Json, ExportFormat::Markdown, ExportFormat::Insert] {
        // Urutan pilihan dipertahankan, dan filter boleh memakai kolom yang tidak ikut.
        let mut o = opt(format, &dir, Some(&["score", "id"]));
        o.query.filters = vec![Filter { column: "email".into(), op: FilterOp::Starts, value: Some("a@".into()), float: false }];
        assert_eq!(export(&s, &users(), &o).await.unwrap().rows, 1);
        let t = text(&dir);
        assert!(!t.contains("acme.test") && !t.contains("email"), "{t}");
        assert!(t.find("score") < t.find("id"), "{t}");
    }
    let e = export(&s, &users(), &opt(ExportFormat::Csv, &dir, Some(&["id", "gone"]))).await.unwrap_err();
    assert!(e.message.contains("gone"), "{}", e.message);
    assert!(export(&s, &users(), &opt(ExportFormat::Csv, &dir, Some(&[]))).await.is_err());
    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test]
async fn pages_sorted_on_equal_values_do_not_repeat_or_skip_rows() {
    let (s, dir) = setup().await;
    let n = EXPORT_PAGE * 2 + 10;
    s.execute_raw("CREATE TABLE big (id INTEGER PRIMARY KEY, status TEXT)").await.unwrap();
    s.execute_raw("CREATE TABLE loose (n INTEGER, status TEXT)").await.unwrap();
    s.execute_raw(&format!("WITH RECURSIVE c(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM c WHERE i < {n}) INSERT INTO big SELECT i, CASE i % 2 WHEN 0 THEN 'open' ELSE 'paid' END FROM c")).await.unwrap();
    s.execute_raw("INSERT INTO loose SELECT id, status FROM big").await.unwrap();
    for name in ["big", "loose"] {
        let mut o = opt(ExportFormat::Csv, &dir, None);
        o.query.sort = vec![Sort { column: "status".into(), desc: true }];
        let r = export(&s, &TableRef { name: name.into(), ..users() }, &o).await.unwrap();
        assert_eq!((r.rows, r.stable), (n, true), "{name}");
        let ids: std::collections::BTreeSet<String> = text(&dir).lines().skip(1).map(|l| l.split(',').next().unwrap().to_string()).collect();
        assert_eq!(ids.len() as u64, n, "{name}");
    }
    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test]
async fn a_large_table_without_a_key_is_reported() {
    let (s, dir) = setup().await;
    let n = crate::db::commands::EXPORT_UNKEYED + 1;
    s.execute_raw("CREATE TABLE loose (n INTEGER)").await.unwrap();
    s.execute_raw(&format!("WITH RECURSIVE c(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM c WHERE i < {n}) INSERT INTO loose SELECT i FROM c")).await.unwrap();
    let r = export(&s, &TableRef { name: "loose".into(), ..users() }, &opt(ExportFormat::Csv, &dir, None)).await.unwrap();
    assert_eq!((r.rows, r.stable), (n, false));
    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test]
async fn query_results_keep_columns_with_the_same_name() {
    let (s, dir) = setup().await;
    let run = crate::db::query::Run {
        database: "main", sql: "SELECT 1 AS id, 2 AS id, 3 AS secret", read_only: true, transaction: false, expected: None, rollback: false, retain: true, page_size: 200,
    };
    let out = s.execute_query(run, &Default::default()).await.unwrap();
    let path = dir.join("out");
    let go = |format, columns: Option<Vec<usize>>| out.export(&path, format, "query_result", &None, &Default::default(), &columns);
    go(ExportFormat::Json, Some(vec![0, 1])).unwrap();
    assert_eq!(text(&dir), "[\n  {\"id\":1,\"id_2\":2}\n]\n");
    go(ExportFormat::Csv, Some(vec![1])).unwrap();
    assert_eq!(text(&dir), "id\r\n2\r\n");
    assert!(go(ExportFormat::Csv, Some(vec![])).is_err());
    assert!(go(ExportFormat::Csv, Some(vec![3])).is_err());
    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test]
async fn page_and_selected_rows_follow_the_grid_not_an_index() {
    let (s, dir) = setup().await;
    s.execute_raw("CREATE TABLE loose (code TEXT, note TEXT)").await.unwrap();
    s.execute_raw("CREATE INDEX ix ON loose(code)").await.unwrap();
    s.execute_raw("INSERT INTO loose VALUES ('Z','first'),('A','second'),('M','third')").await.unwrap();
    let t = TableRef { name: "loose".into(), ..users() };
    let mut o = opt(ExportFormat::Csv, &dir, Some(&["code"]));
    o.scope = "page".into();
    export(&s, &t, &o).await.unwrap();
    assert_eq!(text(&dir), "code\r\nZ\r\nA\r\nM\r\n");
    let marks = rows_page(&s, &t, &o.query).await.unwrap().marks;
    o.marks = Some(vec![marks[2].clone(), marks[0].clone()]);
    export(&s, &t, &o).await.unwrap();
    assert_eq!(text(&dir), "code\r\nM\r\nZ\r\n");

    // Baris bergeser: tetap baris yang dipilih.
    s.execute_raw("DELETE FROM loose WHERE code = 'A'").await.unwrap();
    export(&s, &t, &o).await.unwrap();
    assert_eq!(text(&dir), "code\r\nM\r\nZ\r\n");
    // Baris berubah di kolom yang tidak diekspor: ditolak, dan file lama utuh.
    s.execute_raw("UPDATE loose SET note = 'changed' WHERE code = 'Z'").await.unwrap();
    let e = export(&s, &t, &o).await.unwrap_err();
    assert!(e.message.contains("Refresh the grid"), "{}", e.message);
    assert_eq!(text(&dir), "code\r\nM\r\nZ\r\n");
    // Baris kembar persis dihitung satu per satu.
    s.execute_raw("INSERT INTO loose VALUES ('D','x'),('D','x')").await.unwrap();
    let marks = rows_page(&s, &t, &o.query).await.unwrap().marks;
    let twin = marks.iter().find(|m| marks.iter().filter(|x| x == m).count() == 2).unwrap().clone();
    o.marks = Some(vec![twin.clone(), twin.clone()]);
    assert_eq!(export(&s, &t, &o).await.unwrap().rows, 2);
    o.marks = Some(vec![twin.clone(), twin.clone(), twin]);
    assert!(export(&s, &t, &o).await.is_err());
    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test]
async fn selected_row_that_changed_from_infinity_is_refused() {
    let (s, dir) = setup().await;
    s.execute_raw("CREATE TABLE loose (code TEXT, score REAL)").await.unwrap();
    s.execute_raw("INSERT INTO loose VALUES ('Z', 1e999)").await.unwrap();
    let t = TableRef { name: "loose".into(), ..users() };
    let mut o = opt(ExportFormat::Csv, &dir, Some(&["code"]));
    o.scope = "page".into();
    o.marks = Some(rows_page(&s, &t, &o.query).await.unwrap().marks);
    assert_eq!(export(&s, &t, &o).await.unwrap().rows, 1);
    s.execute_raw("UPDATE loose SET score = -1e999").await.unwrap();
    assert!(export(&s, &t, &o).await.is_err());
    let _ = std::fs::remove_dir_all(dir);
}
