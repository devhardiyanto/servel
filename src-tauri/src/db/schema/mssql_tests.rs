use super::*;

fn table() -> TableRef {
    TableRef { database: "acme_shop".into(), schema: Some("dbo".into()), name: "invoices".into(), kind: "table".into() }
}

fn column(name: &str, ty: &str, default: Option<&str>) -> SchemaColumn {
    SchemaColumn { name: name.into(), data_type: ty.into(), nullable: false, default: default.map(Into::into), auto_increment: false,
        primary_key: false, comment: String::new(), editable: true, generated: false }
}

fn edit(before: &SchemaColumn, after: Option<SchemaColumn>) -> SchemaChanges {
    SchemaChanges { columns: vec![SchemaEdit { original: Some(before.name.clone()), value: after }], ..Default::default() }
}

#[test]
fn defaults_lose_only_the_outer_parentheses() {
    for (raw, text) in [("((0))", "0"), ("('open')", "'open'"), ("(N'a)''(b')", "'a)''(b'"), ("(getdate())", "getdate()"), ("((1)+(2))", "(1)+(2)"), ("(NULL)", "NULL")] {
        assert_eq!(default_text(raw), text);
    }
}

#[test]
fn types_need_a_length_and_stay_in_the_allow_list() {
    assert_eq!(data_type("nvarchar(max)").unwrap(), "NVARCHAR(MAX)");
    assert_eq!(data_type("datetime2(3)").unwrap(), "DATETIME2(3)");
    assert!(data_type("varchar").unwrap_err().message.contains("varchar(255)"));
    assert!(data_type("int; DROP TABLE x").is_err());
    assert!(data_type("boolean").is_err());
}

#[test]
fn retyping_keeps_the_original_default_constraint() {
    let a = column("status", "varchar(10)", Some("'open'"));
    let base = TableSchema { columns: vec![a.clone()], ..Default::default() };
    let defaults = Defaults::from([("status".into(), ("DF_status".into(), "('open')".into()))]);
    let b = SchemaColumn { name: "state".into(), data_type: "nvarchar(20)".into(), comment: "it's".into(), ..a.clone() };
    assert_eq!(plan(&table(), &base, &edit(&a, Some(b)), &defaults).unwrap(), [
        "ALTER TABLE [acme_shop].[dbo].[invoices] DROP CONSTRAINT [DF_status]",
        "ALTER TABLE [acme_shop].[dbo].[invoices] ALTER COLUMN [status] NVARCHAR(20) NOT NULL",
        "ALTER TABLE [acme_shop].[dbo].[invoices] ADD CONSTRAINT [DF_status] DEFAULT ('open') FOR [status]",
        "EXEC [acme_shop].sys.sp_rename N'[dbo].[invoices].[status]', N'state', N'COLUMN'",
        "EXEC [acme_shop].sys.sp_addextendedproperty @name = N'MS_Description', @value = N'it''s', @level0type = N'SCHEMA', @level0name = N'dbo', @level1type = N'TABLE', @level1name = N'invoices', @level2type = N'COLUMN', @level2name = N'state'",
    ]);
    let drop = plan(&table(), &base, &edit(&a, None), &defaults).unwrap();
    assert!(drop[0].ends_with("DROP CONSTRAINT [DF_status]") && drop[1].ends_with("DROP COLUMN [status]"));
}

#[test]
fn unsupported_changes_explain_the_alternative() {
    let a = column("id", "int", None);
    let base = TableSchema { columns: vec![a.clone()], ..Default::default() };
    let b = SchemaColumn { auto_increment: true, ..a.clone() };
    assert!(plan(&table(), &base, &edit(&a, Some(b)), &Defaults::new()).unwrap_err().message.contains("Add a new column"));
    let b = SchemaColumn { default: Some("1; DROP TABLE x".into()), ..a.clone() };
    assert!(plan(&table(), &base, &edit(&a, Some(b)), &Defaults::new()).is_err());
    let key = SchemaForeignKey { name: "fk".into(), columns: vec!["id".into()], target_schema: None, target_table: "x".into(), target_columns: vec!["id".into()],
        on_update: "NO ACTION".into(), on_delete: "RESTRICT".into(), editable: true };
    let input = SchemaChanges { foreign_keys: vec![SchemaEdit { original: None, value: Some(key) }], ..Default::default() };
    assert!(plan(&table(), &base, &input, &Defaults::new()).unwrap_err().message.contains("NO ACTION"));
}

#[test]
fn migrations_refuse_types_laravel_would_change() {
    assert_eq!(laravel_column(&column("a", "nvarchar(40)", None)).unwrap().data_type, "VARCHAR(40)");
    assert_eq!(laravel_column(&column("a", "bit", None)).unwrap().data_type, "BOOLEAN");
    assert_eq!(laravel_column(&column("a", "datetime2(3)", Some("getdate()"))).unwrap().default.as_deref(), Some("CURRENT_TIMESTAMP"));
    assert!(laravel_column(&column("a", "varchar(40)", None)).is_err());
    assert!(laravel_column(&column("a", "uniqueidentifier", Some("newid()"))).is_err());
}
