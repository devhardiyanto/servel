//! Export SQL Server. Setiap bagian ditutup `GO`, supaya file-nya juga bisa
//! dijalankan di sqlcmd dan SSMS. Nama ditulis tanpa database: hasilnya masuk
//! ke database yang sedang dipilih.
use crate::db::{
    data_move, export::Exporter, mssql::{modules, script}, query, session::Session,
    sql::Dialect, types::*,
};
use std::collections::BTreeSet;
use std::io::Write;

const D: Dialect = Dialect::Mssql;
/// Baris per batch; satu batch untuk seluruh tabel besar bisa menghabiskan memori server.
const BATCH: u64 = 500;

fn line(file: &mut impl Write, sql: &str) -> DbResult<()> {
    writeln!(file, "{};", sql.trim().trim_end_matches(';')).map_err(query::io)
}

fn go(file: &mut impl Write) -> DbResult<()> { writeln!(file, "GO\n").map_err(query::io) }

fn module(file: &mut impl Write, m: &modules::Module, sql: &str) -> DbResult<()> {
    if !m.quoted_identifier { line(file, "SET QUOTED_IDENTIFIER OFF")?; go(file)?; }
    writeln!(file, "{}", sql.trim()).map_err(query::io)?;
    go(file)?;
    if !m.quoted_identifier { line(file, "SET QUOTED_IDENTIFIER ON")?; go(file)?; }
    if let Some(table) = &m.disabled_on {
        let local = |t: &TableRef| D.table(&TableRef { database: String::new(), ..t.clone() });
        line(file, &format!("DISABLE TRIGGER {} ON {}", local(&m.object), local(table)))?;
        go(file)?;
    }
    Ok(())
}

pub(super) async fn write(s: &Session, database: &str, tables: &[TableRef], file: &mut (impl Write + Send), mode: DumpMode, result: &mut DumpResult) -> DbResult<()> {
    let structure = matches!(mode, DumpMode::Structure | DumpMode::Both);
    let data = matches!(mode, DumpMode::Data | DumpMode::Both);
    let mut scripts = Vec::with_capacity(tables.len());
    for t in tables { scripts.push((t, script::table(s, t, "").await?)); }
    let modules = if structure { modules::list(s, database).await? } else { vec![] };
    let label = |t: &TableRef| format!("{}.{}", t.schema.as_deref().unwrap_or("dbo"), t.name);

    line(file, "SET QUOTED_IDENTIFIER ON")?;
    line(file, "SET ANSI_NULLS ON")?;
    go(file)?;
    if structure {
        let schemas: BTreeSet<_> = tables.iter().chain(modules.iter().map(|m| &m.object)).filter_map(|t| t.schema.as_deref()).filter(|n| *n != "dbo").collect();
        for name in schemas {
            let literal = |v: &str| crate::db::sql::render_literal(D, &crate::db::sql::Param::Text(v.into()));
            line(file, &format!("IF SCHEMA_ID({}) IS NULL EXEC({})", literal(name), literal(&format!("CREATE SCHEMA {}", D.quote(name)))))?;
            go(file)?;
        }
        for sql in modules::sequences(s, database).await? { line(file, &sql)?; go(file)?; }
        for (t, script) in &scripts {
            line(file, &script.create)?;
            go(file)?;
            result.skipped.extend(script.skipped.iter().map(|why| format!("{}: {why}", label(t))));
        }
        result.skipped.extend(modules::unsupported(s, database).await?);
    }
    // Tabelnya sudah punya foreign key: dilepas dulu, lalu diperiksa lagi di akhir.
    let mut keys: Vec<(String, String)> = Vec::new();
    for (t, script) in scripts.iter().filter(|(_, script)| !structure && !script.foreign_keys.is_empty()) {
        let table = D.table(&TableRef { database: String::new(), ..(*t).clone() });
        // Nama buatan server berbeda di database tujuan, jadi ALL dipakai selama aman.
        if !script.disabled { keys.push((table, "ALL".into())); continue; }
        for (name, _, _) in script.foreign_keys.iter().filter(|k| k.2) {
            if script::system_named(name) {
                result.skipped.push(format!("{}: foreign key {name} stays on while the data loads", label(t)));
            } else {
                keys.push((table.clone(), D.quote(name)));
            }
        }
    }
    for (table, key) in &keys { line(file, &format!("ALTER TABLE {table} NOCHECK CONSTRAINT {key}"))?; }
    if !keys.is_empty() { go(file)?; }
    if data {
        for (t, script) in &scripts {
            let mut columns = data_move::columns(s, t).await?;
            for c in columns.iter().filter(|c| c.base.eq_ignore_ascii_case("sql_variant")) {
                result.skipped.push(format!("{}.{}: sql_variant values are written as text", label(t), c.name));
            }
            columns.retain(|c| script.writable.contains(&c.name));
            if columns.is_empty() { continue; }
            let name = D.table(&TableRef { database: String::new(), ..(*t).clone() });
            if script.identity { line(file, &format!("SET IDENTITY_INSERT {name} ON"))?; go(file)?; }
            let mut writer = Exporter::new(&mut *file, ExportFormat::Insert, D, name.clone(),
                columns.iter().map(|c| c.name.clone()).collect(), &CsvOptions::default()).map_err(query::io)?;
            let mut rows = 0;
            s.scan(&data_move::select(D, t, &columns), &columns.iter().map(|c| c.class).collect::<Vec<_>>(), |row| {
                rows += 1;
                std::future::ready(writer.row(&row).and_then(|()| if rows % BATCH == 0 { writer.put("GO\n") } else { Ok(()) }).map_err(query::io))
            }).await?;
            result.rows += writer.finish().map_err(query::io)?.0;
            go(file)?;
            if script.identity { line(file, &format!("SET IDENTITY_INSERT {name} OFF"))?; go(file)?; }
        }
    }
    if structure {
        for (_, script) in &scripts { for sql in &script.indexes { line(file, sql)?; } }
        for (_, script) in &scripts { for (_, sql, _) in &script.foreign_keys { line(file, sql)?; } }
        go(file)?;
        for trigger in [false, true] {
            for m in modules.iter().filter(|m| (m.object.kind == "trigger") == trigger) {
                match &m.definition {
                    Some(sql) => module(file, m, sql)?,
                    None => result.skipped.push(format!("{} {}: the definition is encrypted or uses CLR", m.object.kind, label(&m.object))),
                }
            }
            if !trigger {
                for (_, script) in &scripts { for sql in script.checks.iter().chain(&script.comments) { line(file, sql)?; } }
                go(file)?;
            }
        }
    }
    for (table, key) in &keys { line(file, &format!("ALTER TABLE {table} WITH CHECK CHECK CONSTRAINT {key}"))?; }
    if !keys.is_empty() { go(file)?; }
    for why in &result.skipped { writeln!(file, "-- Not exported: {}", why.replace(['\r', '\n'], " ")).map_err(query::io)?; }
    Ok(())
}
