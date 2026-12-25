use super::*;

#[tokio::test]
async fn sqlite_structure_and_diagram_round_trip() {
    use crate::db::{schema, schema_catalog};
    let (s, dir) = setup().await;
    s.execute_raw("CREATE TABLE invoices (id INTEGER PRIMARY KEY, customer INTEGER REFERENCES users(id))").await.unwrap();
    let table = users();
    let structure = schema_catalog::structure(&s,&table).await.unwrap();
    assert!(structure.indexes.iter().any(|i| i.name=="users_score" && i.editable));
    assert!(structure.indexes.iter().any(|i| i.unique && !i.editable));
    let input = SchemaChanges {
        columns: vec![SchemaEdit { original: None, value: Some(SchemaColumn { name:"state".into(),
            data_type:"TEXT".into(),nullable:false,default:Some("'active'".into()),auto_increment:false,primary_key:false,comment:String::new(),editable:true, generated: false }) }],
        indexes: vec![SchemaEdit { original: None, value: Some(SchemaIndex { name:"users_state".into(),columns:vec!["state".into()],unique:false,editable:true }) }],
        ..Default::default()
    };
    schema::apply(&s,schema::plan(s.dialect().unwrap(),&table,&structure,&input).unwrap()).await.unwrap();
    let structure = schema_catalog::structure(&s,&table).await.unwrap();
    assert!(structure.columns.iter().any(|c| c.name=="state" && c.default.as_deref()==Some("'active'")));
    assert!(structure.indexes.iter().any(|i| i.name=="users_state"));
    let diagram=schema_catalog::diagram(&s,"main").await.unwrap();
    let invoices=diagram.iter().find(|t| t.table.name=="invoices").unwrap();
    assert_eq!(invoices.foreign_keys[0].target_table,"users");
    assert_eq!(invoices.foreign_keys[0].target_columns,["id"]);
    let info = schema_catalog::info(&s, &table).await.unwrap();
    assert_eq!(info.referenced_by, [TableReference { table: "invoices".into(), columns: vec!["customer".into()], on_delete: "NO ACTION".into() }]);
    s.close().await;
    std::fs::remove_dir_all(dir).unwrap();
}

#[tokio::test]
async fn sqlite_membandingkan_dan_menyinkronkan_skema_dan_data() {
    use crate::db::{data_move, schema_diff};
    let (source, src_dir) = setup().await;
    let (target, dst_dir) = setup().await;
    let pair = DatabasePair {
        source: DatabaseTarget { connection_id: "sumber".into(), database: "main".into() },
        target: DatabaseTarget { connection_id: "tujuan".into(), database: "main".into() },
    };
    source.execute_raw("CREATE TABLE clients (id INTEGER PRIMARY KEY, name TEXT NOT NULL)").await.unwrap();
    source.execute_raw("ALTER TABLE users ADD COLUMN display_name TEXT").await.unwrap();
    target.execute_raw("CREATE TABLE legacy (id INTEGER PRIMARY KEY)").await.unwrap();
    let differences = schema_diff::compare(&source, &target, &pair).await.unwrap();
    assert!(differences.iter().any(|d| d.object.name == "legacy" && d.status == Difference::Removed));
    let selected = differences.iter().filter(|d| d.status == Difference::Added || d.status == Difference::Changed)
        .map(|d| d.id.clone()).collect::<Vec<_>>();
    let preview = schema_diff::plan(&source, &target, &pair, &selected).await.unwrap();
    assert!(preview.statements.iter().any(|s| s.contains("clients")));
    assert!(preview.statements.iter().any(|s| s.contains("display_name")));
    assert!(preview.statements.iter().all(|s| !s.contains("legacy")));
    schema_diff::apply(&target, preview).await.unwrap();

    source.execute_raw("UPDATE users SET score = 12 WHERE id = 1").await.unwrap();
    target.execute_raw("DELETE FROM users WHERE id = 2").await.unwrap();
    target.execute_raw("INSERT INTO users (id, email) VALUES (4, 'target@acme.test')").await.unwrap();
    let input = DataCompareInput {
        pair: pair.clone(), tables: TablePair { source: users(), target: users() },
        source_key: "id".into(), target_key: "id".into(),
    };
    let compare = data_move::compare(&source, &target, &input, false).await.unwrap();
    assert_eq!((compare.result.source_only, compare.result.target_only, compare.result.different, compare.result.same), (1, 1, 1, 1));
    let review = data_move::review(&compare.statements);
    assert_eq!(review.statements.len(), 2);
    assert!(review.statements.iter().all(|s| !s.starts_with("DELETE")));
    target.transaction(&compare.statements).await.unwrap();
    let compare = data_move::compare(&source, &target, &input, true).await.unwrap();
    assert_eq!(compare.result.same, 3);
    assert_eq!(compare.statements.len(), 1);
    assert!(data_move::review(&compare.statements).statements[0].starts_with("DELETE"));
    target.transaction(&compare.statements).await.unwrap();

    source.execute_raw("INSERT INTO clients VALUES (1, 'Nina'), (2, 'Adi')").await.unwrap();
    let clients = TableRef { name: "clients".into(), ..users() };
    let transfer = TransferTable {
        tables: TablePair { source: clients.clone(), target: clients },
        columns: ["id", "name"].into_iter().map(|c| ColumnMapping { source: c.into(), target: Some(c.into()) }).collect(),
        mode: TransferMode::SkipExisting,
    };
    target.execute_raw("INSERT INTO clients VALUES (1, 'Nama lama')").await.unwrap();
    let stop = std::sync::Arc::new(crate::db::query::Stop::default());
    let progress = std::sync::Mutex::new(Vec::new());
    let result = data_move::transfer(&source, &target, &pair, &[transfer.clone()], &stop, || Ok(()), |entry| {
        progress.lock().unwrap().push((entry.processed, entry.state)); Ok(())
    }).await.unwrap();
    assert_eq!((result.tables, result.rows, result.stopped), (1, 2, false));
    assert_eq!(*progress.lock().unwrap(), vec![(0, "running".into()), (2, "done".into())]);
    let r = target.query_text(&catalog::stmt(crate::db::sql::Dialect::Sqlite, "SELECT name FROM clients ORDER BY id", vec![])).await.unwrap();
    assert_eq!(r, vec![vec![Some("Nama lama".into())], vec![Some("Adi".into())]]);

    // Stop setelah tabel yang sedang disalin melaporkan bahwa proses dimulai.
    let stopped = data_move::transfer(&source, &target, &pair, &[transfer], &stop, || Ok(()), |_| {
        stop.request(); Ok(())
    }).await.unwrap();
    assert!(stopped.stopped);
    assert_eq!(stopped.tables, 0);
    drop((source, target));
    std::fs::remove_dir_all(src_dir).ok();
    std::fs::remove_dir_all(dst_dir).ok();
}

#[tokio::test]
async fn sqlite_memvalidasi_impor_csv_dan_memulihkan_dump() {
    use crate::db::{data_move, db_dump, query_script, sql::Dialect, tabular};
    let (s, dir) = setup().await;
    let csv = dir.join("impor.csv");
    std::fs::write(&csv, "alamat,score\nd@acme.test,\"7,5\"\ne@acme.test,keliru\n").unwrap();
    let columns = data_move::columns(&s, &users()).await.unwrap();
    let options = ImportOptions {
        path: csv.to_string_lossy().into(), sheet: None, header: true, date_format: "dmy".into(), decimal_format: "comma".into(),
        mapping: vec![Some("email".into()), Some("score".into())],
    };
    let prepared = tabular::prepare(&users(), &columns, Dialect::Sqlite, &options).unwrap();
    assert_eq!((prepared.review.valid, prepared.review.invalid), (1, 1));
    assert_eq!(prepared.review.issues[0].row, 3);
    let failures = dir.join("baris-gagal.csv");
    tabular::rejected_csv(&failures, &prepared).unwrap();
    assert!(std::fs::read_to_string(&failures).unwrap().contains("keliru"));
    assert_eq!(s.transaction(&prepared.statements).await.unwrap(), 1);

    for (name, mode, writes_data, writes_structure) in [
        ("data.sql", DumpMode::Data, true, false),
        ("structure.sql", DumpMode::Structure, false, true),
        ("both.sql", DumpMode::Both, true, true),
    ] {
        let dump = dir.join(name);
        let count = db_dump::dump(&s, "main", &dump, mode).await.unwrap();
        let sql = std::fs::read_to_string(&dump).unwrap();
        assert_eq!(count.rows, if writes_data { 4 } else { 0 });
        assert_eq!(sql.contains("CREATE TABLE"), writes_structure);
        assert_eq!(sql.contains("INSERT INTO"), writes_data);
        if writes_data && writes_structure {
            let restore = sqlx::sqlite::SqlitePoolOptions::new().max_connections(1).connect("sqlite::memory:").await.unwrap();
            for part in query_script::split(&sql, Dialect::Sqlite).unwrap() {
                restore.execute(part.sql.as_str()).await.unwrap();
            }
            let restored: (f64, Vec<u8>) = sqlx::query_as("SELECT score, (SELECT avatar FROM users WHERE id = 1) FROM top_users JOIN users USING (id, email) WHERE email = 'd@acme.test'")
                .fetch_one(&restore).await.unwrap();
            assert_eq!(restored, (7.5, vec![1, 2]));
            restore.close().await;
        }
    }
    drop(s);
    std::fs::remove_dir_all(dir).ok();
}
