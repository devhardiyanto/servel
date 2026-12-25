//! SQL dump batches are written to a temporary file and published atomically.
use super::{
    catalog, data_move,
    export::Exporter,
    query, query_script, schema, schema_diff,
    session::Session,
    sql::{Dialect, Param},
    types::*,
};
use sqlparser::ast::{Statement, TableConstraint};
use std::io::{BufWriter, Write};
use std::path::Path;

mod mssql;

fn write_statement(file: &mut impl Write, sql: &str) -> DbResult<()> {
    if !sql.trim().is_empty() {
        writeln!(file, "{};\n", sql.trim().trim_end_matches(';')).map_err(query::io)?;
    }
    Ok(())
}

async fn pg_sequences(s: &Session, table: &TableRef) -> DbResult<Vec<(String, String)>> {
    let d = Dialect::Postgres;
    let q=catalog::stmt(d,
        "SELECT a.attname::text,pg_get_serial_sequence(format('%I.%I',n.nspname,c.relname),a.attname::text) \
         FROM pg_attribute a JOIN pg_class c ON c.oid=a.attrelid JOIN pg_namespace n ON n.oid=c.relnamespace \
         WHERE n.nspname=? AND c.relname=? AND a.attnum>0 AND NOT a.attisdropped",
        vec![Param::Text(table.schema.clone().unwrap_or_else(|| "public".into())),Param::Text(table.name.clone())]);
    let rows = s.query_text(&q).await?;
    Ok(rows
        .into_iter()
        .filter_map(|row| Some((row.first()?.clone()?, row.get(1)?.clone()?)))
        .collect())
}

fn split_postgres_create(sql: &str) -> DbResult<(String, Vec<String>)> {
    let mut parsed =
        sqlparser::parser::Parser::parse_sql(&sqlparser::dialect::PostgreSqlDialect {}, sql)
            .map_err(|_| {
                schema::unsupported("This PostgreSQL table definition needs a native dump.")
            })?;
    let Some(Statement::CreateTable(mut table)) = parsed.pop() else {
        return Err(schema::unsupported(
            "This PostgreSQL table definition needs a native dump.",
        ));
    };
    if !parsed.is_empty() {
        return Err(schema::unsupported(
            "Expected a single CREATE TABLE statement.",
        ));
    }
    let mut tail = Vec::new();
    table.constraints.retain(|constraint| {
        if matches!(constraint, TableConstraint::ForeignKey(_)) {
            tail.push(format!("ALTER TABLE {} ADD {constraint}", table.name));
            false
        } else {
            true
        }
    });
    Ok((table.to_string(), tail))
}

pub async fn dump(
    s: &Session,
    database: &str,
    path: &Path,
    mode: DumpMode,
) -> DbResult<DumpResult> {
    let d = s.dialect()?;
    if d == Dialect::Sqlite {
        let input = std::fs::canonicalize(&s.conn.database).ok();
        if input.is_some() && input == std::fs::canonicalize(path).ok() {
            return Err(schema::unsupported(
                "Choose an export path other than the open SQLite database.",
            ));
        }
    }
    let tables = schema_diff::objects(s, database, &["tables"]).await?;
    let structure = matches!(mode, DumpMode::Structure | DumpMode::Both);
    let data = matches!(mode, DumpMode::Data | DumpMode::Both);
    let mut result = DumpResult {
        tables: tables.len(),
        rows: 0,
        skipped: vec![],
    };
    let parent = path
        .parent()
        .ok_or_else(|| query::io("Choose a destination folder."))?;
    let mut temp = tempfile::NamedTempFile::new_in(parent).map_err(query::io)?;
    if d == Dialect::Mssql {
        let mut file = BufWriter::new(temp.as_file_mut());
        writeln!(file, "-- Kova Database SQL export\n").map_err(query::io)?;
        mssql::write(s, database, &tables, &mut file, mode, &mut result).await?;
        file.flush().map_err(query::io)?;
        drop(file);
        temp.persist(path).map_err(query::io)?;
        return Ok(result);
    }
    {
        let mut file = BufWriter::new(temp.as_file_mut());
        writeln!(file, "-- Kova Database SQL export\n").map_err(query::io)?;
        if d == Dialect::Mysql {
            write_statement(&mut file, "SET @kova_fk_checks = @@FOREIGN_KEY_CHECKS")?;
            write_statement(&mut file, "SET FOREIGN_KEY_CHECKS = 0")?;
        }
        if d == Dialect::Sqlite {
            write_statement(&mut file, "PRAGMA foreign_keys = OFF")?;
        }
        if structure && d == Dialect::Postgres {
            let schemas: std::collections::BTreeSet<_> =
                tables.iter().filter_map(|t| t.schema.as_deref()).collect();
            for name in schemas {
                write_statement(
                    &mut file,
                    &format!("CREATE SCHEMA IF NOT EXISTS {}", d.quote(name)),
                )?;
            }
        }
        let mut deferred = Vec::new();
        let mut sequences = Vec::new();
        if structure {
            for table in &tables {
                let ddl = catalog::ddl(s, table).await?;
                if d == Dialect::Postgres {
                    for (column, sequence) in pg_sequences(s, table).await? {
                        // pg_get_serial_sequence returns a server-quoted qualified identifier.
                        write_statement(
                            &mut file,
                            &format!("CREATE SEQUENCE IF NOT EXISTS {sequence}"),
                        )?;
                        sequences.push((table.clone(), column, sequence));
                    }
                }
                for stmt in query_script::split(&ddl, d)? {
                    let keyword = query::keyword(&stmt.sql);
                    if d == Dialect::Postgres
                        && stmt
                            .sql
                            .trim_start()
                            .to_ascii_uppercase()
                            .starts_with("CREATE TABLE ")
                    {
                        let (root, tail) = split_postgres_create(&stmt.sql)?;
                        write_statement(&mut file, &root)?;
                        deferred.extend(tail);
                    } else if keyword == "CREATE"
                        && stmt
                            .sql
                            .trim_start()
                            .to_ascii_uppercase()
                            .starts_with("CREATE TRIGGER ")
                    {
                        deferred.push(stmt.sql);
                    } else {
                        write_statement(&mut file, &stmt.sql)?;
                    }
                }
            }
            for (table, column, seq) in &sequences {
                write_statement(
                    &mut file,
                    &format!(
                        "ALTER SEQUENCE {seq} OWNED BY {}.{}",
                        d.table(table),
                        d.quote(column)
                    ),
                )?;
            }
        }
        if data {
            for table in &tables {
                let mut columns = data_move::columns(s, table).await?;
                let model = super::schema_catalog::structure(s, table).await?;
                columns.retain(|c| {
                    model
                        .columns
                        .iter()
                        .find(|m| m.name == c.name)
                        .is_none_or(|m| m.editable)
                        || c.auto_increment
                });
                if columns.is_empty() {
                    return Err(schema::unsupported(
                        "A table has no columns available for data export.",
                    ));
                }
                let mut target = table.clone();
                // The dump is restored into the database selected in Kova.
                if d == Dialect::Mysql {
                    target.database.clear();
                }
                let mut writer = Exporter::new(
                    &mut file,
                    ExportFormat::Insert,
                    d,
                    d.table(&target),
                    columns.iter().map(|c| c.name.clone()).collect(),
                    &CsvOptions::default(),
                )
                .map_err(query::io)?;
                let stmt = data_move::select(d, table, &columns);
                let values = columns.iter().map(|c| c.class).collect::<Vec<_>>();
                s.scan(&stmt, &values, |row| {
                    std::future::ready(writer.row(&row).map_err(query::io))
                })
                .await?;
                result.rows += writer.finish().map_err(query::io)?.0;
            }
            if d == Dialect::Postgres {
                if !structure {
                    for table in &tables {
                        for (column, sequence) in pg_sequences(s, table).await? {
                            sequences.push((table.clone(), column, sequence));
                        }
                    }
                }
                for (table, column, seq) in sequences {
                    let rel = d.table(&table);
                    let col = d.quote(&column);
                    let seq = super::sql::render_literal(d, &Param::Text(seq));
                    write_statement(&mut file,&format!("SELECT setval({seq}::regclass, COALESCE(MAX({col}), 1), COUNT(*) > 0) FROM {rel}"))?;
                }
            }
        }
        for sql in deferred {
            write_statement(&mut file, &sql)?;
        }
        if structure {
            for view in schema_diff::objects(s, database, &["views"]).await? {
                write_statement(&mut file, &catalog::ddl(s, &view).await?)?;
            }
        }
        if d == Dialect::Mysql {
            write_statement(&mut file, "SET FOREIGN_KEY_CHECKS = @kova_fk_checks")?;
        }
        if d == Dialect::Sqlite {
            write_statement(&mut file, "PRAGMA foreign_keys = ON")?;
        }
        file.flush().map_err(query::io)?;
    }
    temp.persist(path).map_err(query::io)?;
    Ok(result)
}
