use super::*;

#[test]
fn explain_memisahkan_parameter_dan_mempertahankan_sql_asli() {
    let statement = explain_statement(
        Dialect::Postgres,
        "SELECT '?' AS kelurahan, ? -- ?\nWHERE id = ?",
        vec![serde_json::json!("value'"), serde_json::json!(37)],
    )
    .unwrap();
    assert!(statement
        .sql
        .ends_with("SELECT '?' AS kelurahan, $1 -- ?\nWHERE id = $2"));
    assert!(!statement.sql.contains("value'"));
    assert_eq!(statement.params.len(), 2);
    assert!(explain_statement(
        Dialect::Sqlite,
        "SELECT ?; DELETE FROM data",
        vec![serde_json::json!(1)]
    )
    .is_err());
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
