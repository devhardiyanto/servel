use super::*;

#[test]
fn explain_memisahkan_parameter_dan_mempertahankan_sql_asli() {
    let sql = "SELECT '?' AS kelurahan, ? -- ?\nWHERE id = ?";
    let statement = explain_statement(Dialect::Postgres, sql, vec![serde_json::json!("value'"), serde_json::json!(37)]).unwrap();
    assert!(statement.sql.ends_with("SELECT '?' AS kelurahan, ('value''') -- ?\nWHERE id = ('37')"), "{}", statement.sql);
    assert!(statement.params.is_empty());
    assert!(explain_statement(Dialect::Sqlite, "SELECT ?; DELETE FROM data", vec![serde_json::json!(1)]).is_err());
}

/// CR-147-06: SQL yang sama dengan jenis binding berbeda tidak boleh berbagi prepared statement.
/// CR-147-07: tanpa tipe, karena server harus menentukannya seperti untuk aplikasi.
#[test]
fn explain_postgres_menulis_nilai_di_sql() {
    use serde_json::json;
    let bound = |sql: &str, values: Vec<serde_json::Value>| {
        let s = explain_statement(Dialect::Postgres, sql, values).unwrap();
        assert!(s.params.is_empty());
        s.sql.trim_start_matches("EXPLAIN (VERBOSE, FORMAT JSON) ").to_string()
    };
    for sql in ["SELECT 1 WHERE a = ?", "SELECT 1 WHERE a = $1"] {
        for (value, literal) in [(json!(1.5), "('1.5')"), (json!(2), "('2')"), (json!(2.0), "('2')"), (json!("2"), "('2')"), (json!(null), "(NULL)"), (json!(true), "('1')"), (json!(-4), "('-4')")] {
            assert_eq!(bound(sql, vec![value]), format!("SELECT 1 WHERE a = {literal}"));
        }
    }
    // Placeholder berulang, cast, string, identifier, dan komentar.
    let sql = r#"SELECT $2, $1::int, $2, '$1', "$2" -- $1"#;
    assert_eq!(bound(sql, vec![json!(7), json!(r"é'\")]), r#"SELECT (E'é''\\'), ('7')::int, (E'é''\\'), '$1', "$2" -- $1"#);
    assert!(explain_statement(Dialect::Postgres, "SELECT $1, $3", vec![json!(1), json!(2)]).is_err());
    assert!(explain_statement(Dialect::Postgres, "SELECT $1", vec![json!(1), json!(2)]).is_err());
    // SQLite dan MySQL mengirim jenisnya di setiap eksekusi.
    assert_eq!(explain_statement(Dialect::Sqlite, "SELECT ?", vec![json!(1)]).unwrap().params.len(), 1);
}

#[test]
fn explain_sql_server_menulis_binding_sebagai_literal() {
    let sql = "SELECT * FROM [invoices] WHERE [status] = ? AND [note] <> '?' AND [id] > ?";
    let statement = explain_statement(Dialect::Mssql, sql, vec![serde_json::json!("o'k"), serde_json::json!(7)]).unwrap();
    assert_eq!(statement.sql, "SELECT * FROM [invoices] WHERE [status] = N'o''k' AND [note] <> '?' AND [id] > 7");
    assert!(statement.params.is_empty());
    assert!(explain_statement(Dialect::Mssql, sql, vec![serde_json::json!(1)]).is_err());
}

#[test]
fn model_ditemukan_dari_nama_tabel_dan_tetap_di_folder_project() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(dir.path().join("app/Models")).unwrap();
    std::fs::write(dir.path().join("app/Models/InvoiceCategory.php"), "<?php").unwrap();
    assert!(model(dir.path(), "invoice_categories").is_some());
    assert!(model(dir.path(), "../../example").is_none());
}
