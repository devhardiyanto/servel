use super::*;

pub fn col(d: Dialect, name: &str, base: &str, pk: bool) -> ColumnMeta {
    ColumnMeta {
        name: name.into(),
        full_type: base.into(),
        base: base.into(),
        nullable: !pk,
        primary_key: pk,
        auto_increment: pk,
        default: None,
        class: classify_type(d, base, base),
    }
}

fn tref(db: &str, schema: Option<&str>, name: &str) -> TableRef {
    TableRef { database: db.into(), schema: schema.map(Into::into), name: name.into(), kind: "table".into() }
}

fn f(column: &str, op: FilterOp, value: Option<&str>) -> Filter {
    Filter { column: column.into(), op, value: value.map(Into::into), float: false }
}

#[test]
fn quoting_per_dialect() {
    assert_eq!(Dialect::Mysql.quote("we`ird"), "`we``ird`");
    assert_eq!(Dialect::Postgres.quote("we\"ird"), "\"we\"\"ird\"");
    assert_eq!(Dialect::Sqlite.quote("order"), "\"order\"");
    assert_eq!(Dialect::Mysql.table(&tref("acme_shop", None, "orders")), "`acme_shop`.`orders`");
    assert_eq!(Dialect::Postgres.table(&tref("acme", Some("billing"), "invoices")), "\"billing\".\"invoices\"");
    assert_eq!(Dialect::Postgres.table(&tref("acme", None, "invoices")), "\"public\".\"invoices\"");
    assert_eq!(Dialect::Sqlite.table(&tref("main", None, "users")), "\"users\"");
}

#[test]
fn literals_are_escaped_for_display() {
    assert_eq!(render_literal(Dialect::Mysql, &Param::Text("it's a \\ test".into())), "'it''s a \\\\ test'");
    assert_eq!(render_literal(Dialect::Postgres, &Param::Text("it's".into())), "'it''s'");
    assert_eq!(render_literal(Dialect::Sqlite, &Param::Bool(true)), "1");
    assert_eq!(render_literal(Dialect::Postgres, &Param::Bool(false)), "FALSE");
    assert_eq!(render_literal(Dialect::Mysql, &Param::Bytes(vec![0xde, 0xad])), "X'dead'");
    assert_eq!(render_literal(Dialect::Postgres, &Param::Bytes(vec![1])), "'\\x01'::bytea");
}

#[test]
fn rows_query_mysql() {
    let d = Dialect::Mysql;
    let cols = vec![col(d, "id", "int", true), col(d, "email", "varchar", false), col(d, "created_at", "datetime", false)];
    let q = RowsQuery {
        search: None,
        offset: 100,
        limit: 50,
        sort: vec![Sort { column: "created_at".into(), desc: true }, Sort { column: "id".into(), desc: false }],
        filters: vec![f("email", FilterOp::Contains, Some("50%_off")), f("id", FilterOp::Gt, Some("10"))],
    };
    let (s, disp) = select_rows(d, &tref("acme_shop", None, "users"), &cols, &q, 50, 100).unwrap();
    assert_eq!(
        s.sql,
        "SELECT t.`id`, t.`email`, CAST(t.`created_at` AS CHAR) AS `created_at` FROM `acme_shop`.`users` AS t WHERE t.`email` LIKE ? AND t.`id` > ? ORDER BY t.`created_at` DESC, t.`id` ASC LIMIT 50 OFFSET 100"
    );
    assert_eq!(s.params, vec![Param::Text("%50\\%\\_off%".into()), Param::Text("10".into())]);
    assert_eq!(disp, "SELECT * FROM `acme_shop`.`users` WHERE `email` LIKE '%50\\\\%\\\\_off%' AND `id` > '10' ORDER BY `created_at` DESC, `id` ASC LIMIT 50 OFFSET 100");
}

#[test]
fn rows_query_postgres_casts_params() {
    let d = Dialect::Postgres;
    let mut created = col(d, "created_at", "timestamp", false);
    created.full_type = "timestamp without time zone".into();
    let cols = vec![col(d, "id", "int8", true), col(d, "name", "text", false), created];
    let q = RowsQuery {
        search: None,
        offset: 0,
        limit: 10,
        sort: vec![],
        filters: vec![
            f("created_at", FilterOp::Ge, Some("2026-01-01")),
            f("name", FilterOp::Starts, Some("ac")),
            f("id", FilterOp::In, Some("[\"1\",\"2\",\"3\"]")),
            f("name", FilterOp::NotNull, None),
        ],
    };
    let (s, _) = select_rows(d, &tref("acme", Some("public"), "users"), &cols, &q, 10, 0).unwrap();
    assert_eq!(
        s.sql,
        "SELECT t.\"id\", t.\"name\", CAST(t.\"created_at\" AS text) AS \"created_at\" FROM \"public\".\"users\" AS t WHERE t.\"created_at\" >= CAST($1 AS timestamp without time zone) AND CAST(t.\"name\" AS text) ILIKE $2 ESCAPE '\\' AND t.\"id\" IN (CAST($3 AS int8), CAST($4 AS int8), CAST($5 AS int8)) AND t.\"name\" IS NOT NULL ORDER BY t.\"id\" ASC LIMIT 10 OFFSET 0"
    );
    assert_eq!(s.params.len(), 5);
    assert_eq!(s.params[1], Param::Text("ac%".into()));
}

#[test]
fn rows_query_sqlite_and_unknown_column() {
    let d = Dialect::Sqlite;
    let cols = vec![col(d, "id", "INTEGER", true), col(d, "note", "TEXT", false)];
    let q = RowsQuery { search: None, offset: 0, limit: 20, sort: vec![], filters: vec![f("note", FilterOp::Ends, Some("x")), f("note", FilterOp::Null, None)] };
    let (s, _) = select_rows(d, &tref("main", None, "notes"), &cols, &q, 20, 0).unwrap();
    assert_eq!(s.sql, "SELECT t.\"id\", t.\"note\" FROM \"notes\" AS t WHERE t.\"note\" LIKE ? ESCAPE '\\' AND t.\"note\" IS NULL ORDER BY t.\"id\" ASC LIMIT 20 OFFSET 0");
    let bad = RowsQuery { search: None, offset: 0, limit: 20, sort: vec![Sort { column: "id; DROP TABLE x".into(), desc: false }], filters: vec![] };
    assert!(select_rows(d, &tref("main", None, "notes"), &cols, &bad, 20, 0).is_err());
    let empty_in = RowsQuery { search: None, offset: 0, limit: 20, sort: vec![], filters: vec![f("id", FilterOp::In, Some("[]"))] };
    let commas = RowsQuery { search: None, offset: 0, limit: 20, sort: vec![], filters: vec![f("note", FilterOp::In, Some("a, b"))] };
    let (s, _) = select_rows(d, &tref("main", None, "notes"), &cols, &commas, 20, 0).unwrap();
    assert_eq!(s.params, vec![Param::Text("a".into()), Param::Text("b".into())]);
    let c = count_rows_capped(d, &tref("main", None, "notes"), &cols, &empty_in).unwrap();
    assert_eq!(c.sql, "SELECT COUNT(*) FROM (SELECT 1 FROM \"notes\" AS t WHERE 1 = 0 LIMIT 1000001) AS c");
}

#[test]
fn changes_render_statements() {
    let d = Dialect::Mysql;
    let cols = vec![col(d, "id", "int", true), col(d, "email", "varchar", false), col(d, "active", "tinyint", false)];
    let t = tref("acme_shop", None, "users");
    let mut key = Key::new();
    key.insert("id".into(), CellValue::Int(7));
    let mut values = Key::new();
    values.insert("email".into(), CellValue::Text("o'neil@acme.test".into()));
    values.insert("active".into(), CellValue::Bool(true));
    let s = change_stmt(d, &t, &cols, &Change::Update { key: key.clone(), values: values.clone() }).unwrap();
    assert_eq!(s.sql, "UPDATE `acme_shop`.`users` SET `active` = ?, `email` = ? WHERE `id` = ?");
    assert_eq!(s.display, "UPDATE `acme_shop`.`users` SET `active` = 1, `email` = 'o''neil@acme.test' WHERE `id` = 7");
    let s = change_stmt(d, &t, &cols, &Change::Insert { values }).unwrap();
    assert_eq!(s.sql, "INSERT INTO `acme_shop`.`users` (`active`, `email`) VALUES (?, ?)");
    let s = change_stmt(d, &t, &cols, &Change::Delete { key }).unwrap();
    assert_eq!(s.display, "DELETE FROM `acme_shop`.`users` WHERE `id` = 7");
    assert!(change_stmt(d, &t, &cols, &Change::Delete { key: Key::new() }).is_err());
    let s = change_stmt(d, &t, &cols, &Change::Insert { values: Key::new() }).unwrap();
    assert_eq!(s.sql, "INSERT INTO `acme_shop`.`users` () VALUES ()");
}

#[test]
fn changes_postgres_null_and_cast() {
    let d = Dialect::Postgres;
    let mut uid = col(d, "id", "uuid", true);
    uid.full_type = "uuid".into();
    let cols = vec![uid, col(d, "note", "text", false)];
    let t = tref("acme", Some("public"), "notes");
    let mut key = Key::new();
    key.insert("id".into(), CellValue::Text("0b4c".into()));
    let mut values = Key::new();
    values.insert("note".into(), CellValue::Null);
    let s = change_stmt(d, &t, &cols, &Change::Update { key, values }).unwrap();
    assert_eq!(s.sql, "UPDATE \"public\".\"notes\" SET \"note\" = NULL WHERE \"id\" = CAST($1 AS uuid)");
    assert_eq!(s.display, "UPDATE \"public\".\"notes\" SET \"note\" = NULL WHERE \"id\" = CAST('0b4c' AS uuid)");
    let mut bad = Key::new();
    bad.insert("note".into(), CellValue::Truncated { truncated: "x".into(), length: 9000 });
    assert!(change_stmt(d, &t, &cols, &Change::Delete { key: bad }).is_err());
}

#[test]
fn classify_types() {
    assert_eq!(classify_type(Dialect::Mysql, "int", "int(10) unsigned"), ValueClass::UInt);
    assert_eq!(classify_type(Dialect::Mysql, "datetime", "datetime"), ValueClass::CastText);
    assert_eq!(classify_type(Dialect::Mysql, "decimal", "decimal(10,2)"), ValueClass::Text);
    assert_eq!(classify_type(Dialect::Postgres, "jsonb", "jsonb"), ValueClass::CastText);
    assert_eq!(classify_type(Dialect::Postgres, "bool", "boolean"), ValueClass::Bool);
    assert_eq!(classify_type(Dialect::Sqlite, "VARCHAR(20)", "VARCHAR(20)"), ValueClass::Text);
    assert_eq!(classify_type(Dialect::Sqlite, "BIGINT", "BIGINT"), ValueClass::Int);
    assert_eq!(classify_type(Dialect::Sqlite, "", ""), ValueClass::Binary);
}

#[test]
fn order_always_ends_with_the_whole_primary_key() {
    let d = Dialect::Mysql;
    let mut cols = vec![col(d, "shop", "int", true), col(d, "id", "int", true), col(d, "status", "varchar", false)];
    let order = |cols: &[ColumnMeta], sort: &[(&str, bool)]| {
        let q = RowsQuery { search: None, offset: 0, limit: 10, filters: vec![], sort: sort.iter().map(|(c, desc)| Sort { column: c.to_string(), desc: *desc }).collect() };
        let (s, _) = select_rows(d, &tref("a", None, "t"), cols, &q, 10, 0).unwrap();
        s.sql.split(" ORDER BY ").nth(1).map(|x| x.split(" LIMIT").next().unwrap().replace("t.", "").replace('`', "")).unwrap_or_default()
    };
    assert_eq!(order(&cols, &[]), "shop ASC, id ASC");
    assert_eq!(order(&cols, &[("status", false)]), "status ASC, shop ASC, id ASC");
    // Arah mengikuti sort terakhir, dan kolom PK yang sudah dipakai tidak diulang (SQL Server menolaknya).
    assert_eq!(order(&cols, &[("id", false), ("status", true)]), "id ASC, status DESC, shop DESC");
    for c in &mut cols { c.primary_key = false; }
    assert_eq!(order(&cols, &[("status", false)]), "status ASC");
    assert_eq!(order(&cols, &[]), "");
}

#[test]
fn projection_reads_only_the_chosen_columns() {
    let d = Dialect::Sqlite;
    let cols = vec![col(d, "id", "integer", true), col(d, "email", "text", false), col(d, "token", "text", false)];
    let q = RowsQuery { search: None, offset: 0, limit: 10, filters: vec![f("token", FilterOp::NotNull, None)], sort: vec![Sort { column: "token".into(), desc: false }] };
    let (s, _) = select_columns(d, &tref("main", None, "users"), &cols, &cols[1..2], &q, 10, 0).unwrap();
    assert_eq!(s.sql, "SELECT t.\"email\" FROM \"users\" AS t WHERE t.\"token\" IS NOT NULL ORDER BY t.\"token\" ASC, t.\"id\" ASC LIMIT 10 OFFSET 0");
}

/// sqlx memakai ulang prepared statement menurut teks SQL, jadi jenis berbeda harus berbeda teksnya.
#[test]
fn postgres_sql_names_the_type_of_every_parameter() {
    let col = ColumnMeta { name: "score".into(), full_type: "double precision".into(), base: "float8".into(), nullable: true, primary_key: false, auto_increment: false, default: None, class: ValueClass::Float };
    let sql = |p: Param| {
        let mut b = SqlBuf::new(Dialect::Postgres);
        value_param(&mut b, Dialect::Postgres, &col, p).unwrap();
        b.finish()
    };
    assert_eq!(sql(Param::Int(2)).sql, "$1::int8");
    assert_eq!(sql(Param::Float(1.5)).sql, "$1::float8");
    assert_eq!(sql(Param::Float(1.5)).display, "1.5");
    assert_eq!(sql(Param::Text("2".into())).sql, "CAST($1 AS double precision)");
}
