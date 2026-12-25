//! Perubahan skema terstruktur. Hanya tipe, opsi, dan literal yang dapat
//! direpresentasikan yang dirender ke DDL; nama selalu dikutip per dialek.
use super::{session::Session, sql::{Dialect, Stmt}, types::*};
use std::collections::BTreeSet;
use std::sync::LazyLock;

pub mod mssql;

pub fn unsupported(message: impl Into<String>) -> DbError { DbError::new(DbErrorKind::Unsupported, message) }
fn invalid(message: impl Into<String>) -> DbError { DbError::new(DbErrorKind::Sql, message) }

pub struct Change<'a, T> { pub before: Option<&'a T>, pub after: Option<&'a T> }

fn edits<'a, T: PartialEq>(current: &'a [T], edits: &'a [SchemaEdit<T>], name: fn(&T) -> &str, editable: fn(&T) -> bool) -> DbResult<Vec<Change<'a,T>>> {
    let mut used = BTreeSet::new();
    let mut names: BTreeSet<_> = current.iter().map(name).collect();
    let mut changes = Vec::new();
    for edit in edits {
        let before = if let Some(original) = edit.original.as_deref() {
            if !used.insert(original) { return Err(invalid("The same item appears twice in the changes.")); }
            names.remove(original);
            let value = current.iter().find(|v| name(v) == original).ok_or_else(|| invalid("This structure has changed. Reload it and review your changes."))?;
            if !editable(value) { return Err(unsupported(format!("{original} uses options that cannot be changed here."))); }
            Some(value)
        } else { None };
        changes.push(Change { before, after: edit.value.as_ref() });
    }
    for change in &changes {
        if let Some(v) = change.after {
            identifier(name(v))?;
            if !names.insert(name(v)) { return Err(invalid(format!("The name {} is already in use.", name(v)))); }
        }
    }
    changes.retain(|ch| ch.before != ch.after);
    Ok(changes)
}

pub struct Changes<'a> {
    pub columns: Vec<Change<'a, SchemaColumn>>,
    pub indexes: Vec<Change<'a, SchemaIndex>>,
    pub foreign_keys: Vec<Change<'a, SchemaForeignKey>>,
    after: &'a std::collections::BTreeMap<String, String>,
}

impl Changes<'_> {
    /// Kolom yang mendahului kolom baru `name`, bila posisinya dipilih.
    pub fn previous(&self, name: &str) -> Option<&str> { self.after.get(name).map(String::as_str) }
}

pub fn changes<'a>(base: &'a TableSchema, input: &'a SchemaChanges) -> DbResult<Changes<'a>> {
    let columns = edits(&base.columns, &input.columns, |c| &c.name, |c| c.editable)?;
    let indexes = edits(&base.indexes, &input.indexes, |i| &i.name, |i| i.editable)?;
    let foreign_keys = edits(&base.foreign_keys, &input.foreign_keys, |f| &f.name, |f| f.editable)?;
    for c in &columns {
        if let Some(after) = c.after {
            if after.primary_key != c.before.is_some_and(|before| before.primary_key) {
                return Err(unsupported("Changing primary keys is unavailable in Structure."));
            }
        } else if c.before.is_some_and(|c| c.primary_key) {
            return Err(unsupported("Primary key columns cannot be dropped in Structure."));
        }
    }
    // Renames cannot reuse another current column name in the same batch.
    for c in &columns {
        if let (Some(before), Some(after)) = (c.before, c.after) {
            if before.name != after.name && base.columns.iter().any(|c| c.name == after.name) {
                return Err(unsupported("Rename columns to unused names before reusing an existing name."));
            }
        }
    }
    let mut names: BTreeSet<_> = base.columns.iter().map(|v| v.name.as_str()).collect();
    for c in &columns {
        if let Some(before) = c.before { names.remove(before.name.as_str()); }
        if let Some(after) = c.after { names.insert(&after.name); }
    }
    for cols in indexes.iter().filter_map(|c| c.after.map(|i| &i.columns))
        .chain(foreign_keys.iter().filter_map(|c| c.after.map(|f| &f.columns))) {
        if cols.is_empty() || cols.iter().any(|c| !names.contains(c.as_str())) {
            return Err(invalid("Index and foreign key columns must exist in the resulting table."));
        }
    }
    // Make dependent drops visible in the preview rather than relying on
    // a database's implicit index/constraint cleanup.
    for column in columns.iter().filter(|c| c.after.is_none()).filter_map(|c| c.before) {
        let indexed = base.indexes.iter().any(|i| i.columns.contains(&column.name) &&
            !indexes.iter().any(|c| c.before.is_some_and(|before| before.name == i.name)));
        let referenced = base.foreign_keys.iter().any(|f| f.columns.contains(&column.name) &&
            !foreign_keys.iter().any(|c| c.before.is_some_and(|before| before.name == f.name)));
        if indexed || referenced { return Err(unsupported("Remove indexes and foreign keys on a column before dropping it.")); }
    }
    for (name, previous) in &input.after {
        if name == previous || !names.contains(previous.as_str()) || !columns.iter().any(|c| c.before.is_none() && c.after.is_some_and(|c| &c.name == name)) {
            return Err(invalid("Choose an existing column for the position of the new column."));
        }
    }
    Ok(Changes { columns, indexes, foreign_keys, after: &input.after })
}

pub fn identifier(name: &str) -> DbResult<&str> {
    if name.trim().is_empty() || name.contains(['\0', '\\']) || name.len() > 255 {
        return Err(invalid("Use a non-empty identifier of at most 255 bytes."));
    }
    Ok(name)
}

pub fn data_type(value: &str) -> DbResult<String> {
    static TYPE: LazyLock<regex::Regex> = LazyLock::new(|| regex::Regex::new(
        r"(?i)^(smallint|tinyint|mediumint|integer|int|bigint|real|double(?: precision)?|float|decimal|numeric|char|character varying|varchar|text|tinytext|mediumtext|longtext|bool|boolean|date|timestamp(?: with(?:out)? time zone)?|datetime|time(?: with(?:out)? time zone)?|blob|tinyblob|mediumblob|longblob|binary|varbinary|bytea|jsonb?|uuid|any)(\(\d{1,5}(?:,\s*\d{1,5})?\))?( unsigned)?$"
    ).unwrap());
    let value = value.trim();
    if !TYPE.is_match(value) { return Err(unsupported("This column type cannot be generated. Use a supported built-in type.")); }
    Ok(value.to_ascii_uppercase())
}

pub enum DefaultValue { Null, Bool(bool), Number(String), Text(String), CurrentTimestamp }

pub fn default_value(value: &str) -> DbResult<DefaultValue> {
    static NUMBER: LazyLock<regex::Regex> = LazyLock::new(|| regex::Regex::new(r"^[+-]?(?:\d+(?:\.\d*)?|\.\d+)(?:[eE][+-]?\d+)?$").unwrap());
    static STRING: LazyLock<regex::Regex> = LazyLock::new(|| regex::Regex::new(r"^'((?:[^']|'')*)'(?:\:\:(?:text|character varying|varchar))?$").unwrap());
    let value = value.trim();
    match value.to_ascii_uppercase().as_str() {
        "NULL" => Ok(DefaultValue::Null), "TRUE" => Ok(DefaultValue::Bool(true)), "FALSE" => Ok(DefaultValue::Bool(false)),
        "CURRENT_TIMESTAMP" | "CURRENT_TIMESTAMP()" => Ok(DefaultValue::CurrentTimestamp),
        _ if NUMBER.is_match(value) => Ok(DefaultValue::Number(value.into())),
        _ => STRING.captures(value).map(|m| DefaultValue::Text(m[1].replace("''", "'")))
            .ok_or_else(|| unsupported("Use NULL, TRUE, FALSE, a number, a single-quoted string, or CURRENT_TIMESTAMP for the default.")),
    }
}

// DEFAULT and COMMENT positions in DDL do not accept bind parameters.
// Reject NUL and mode-dependent escapes, and double each literal quote.
fn literal(d: Dialect, s: &str) -> DbResult<String> {
    if s.contains('\0') || d == Dialect::Mysql && s.contains('\\') {
        return Err(unsupported("This text cannot be used in DDL because it contains an unsupported escape."));
    }
    let body = s.replace('\'', "''");
    if d == Dialect::Postgres && body.contains('\\') { return Ok(format!("E'{}'", body.replace('\\', "\\\\"))); }
    Ok(format!("'{body}'"))
}

fn render_default(d: Dialect, value: &str) -> DbResult<String> {
    Ok(match default_value(value)? {
        DefaultValue::Null => "NULL".into(),
        DefaultValue::Bool(v) => if v { "TRUE".into() } else { "FALSE".into() },
        DefaultValue::Number(n) => n,
        DefaultValue::Text(s) => literal(d,&s)?,
        DefaultValue::CurrentTimestamp => "CURRENT_TIMESTAMP".into(),
    })
}

pub(super) fn action(value: &str) -> DbResult<&str> {
    match value { "NO ACTION"|"RESTRICT"|"CASCADE"|"SET NULL"|"SET DEFAULT" => Ok(value), _ => Err(invalid("Choose a foreign key action.")) }
}

pub(super) fn names(d: Dialect, names: &[String]) -> DbResult<String> {
    if names.is_empty() { return Err(invalid("Choose at least one column.")); }
    names.iter().map(|name| identifier(name).map(|name| d.quote(name))).collect::<DbResult<Vec<_>>>().map(|names| names.join(", "))
}

pub(super) fn column_definition(d: Dialect, c: &SchemaColumn) -> DbResult<String> {
    let mut sql = format!("{} {}", d.quote(identifier(&c.name)?), data_type(&c.data_type)?);
    if c.auto_increment && c.default.is_some() { return Err(invalid("An auto-increment column cannot have a default.")); }
    if c.auto_increment && d == Dialect::Postgres { sql.push_str(" GENERATED BY DEFAULT AS IDENTITY"); }
    if !c.nullable { sql.push_str(" NOT NULL"); }
    if let Some(v) = &c.default { sql.push_str(&format!(" DEFAULT {}", render_default(d,v)?)); }
    if c.auto_increment && d == Dialect::Mysql { sql.push_str(" AUTO_INCREMENT"); }
    if !c.comment.is_empty() && d == Dialect::Mysql { sql.push_str(&format!(" COMMENT {}", literal(d,&c.comment)?)); }
    Ok(sql)
}

pub fn plan(d: Dialect, t: &TableRef, base: &TableSchema, input: &SchemaChanges) -> DbResult<Vec<String>> {
    if t.kind != "table" { return Err(unsupported("Structure changes require a table.")); }
    identifier(&t.name)?;
    let ch = changes(base,input)?;
    let table = d.table(t);
    let schema_name = t.schema.as_deref().unwrap_or("public");
    let mut alter = Vec::new();
    let mut statements = Vec::new();
    let mut indexes = Vec::new();
    if d == Dialect::Sqlite && !ch.foreign_keys.is_empty() {
        return Err(unsupported("SQLite foreign key changes require rebuilding the table. Use a migration to preserve its constraints and triggers."));
    }
    for fk in ch.foreign_keys.iter().filter_map(|c| c.before) {
        let kind = if d == Dialect::Mysql { "FOREIGN KEY" } else { "CONSTRAINT" };
        alter.push(format!("DROP {kind} {}", d.quote(&fk.name)));
    }
    for idx in ch.indexes.iter().filter_map(|c| c.before) {
        let name = d.quote(&idx.name);
        match d {
            Dialect::Mysql => alter.push(format!("DROP INDEX {name}")),
            Dialect::Postgres => statements.push(format!("DROP INDEX {}.{name}", d.quote(schema_name))),
            Dialect::Sqlite => statements.push(format!("DROP INDEX {name}")),
            Dialect::Mssql => return Err(unsupported("Schema tools are not available for SQL Server yet.")),
        }
    }
    for c in &ch.columns {
        match (c.before,c.after) {
            (Some(before),None) => alter.push(format!("DROP COLUMN {}", d.quote(&before.name))),
            (None,Some(after)) => {
                if d == Dialect::Sqlite && (after.auto_increment || !after.comment.is_empty() ||
                    after.default.as_deref().is_some_and(|v| matches!(default_value(v),Ok(DefaultValue::CurrentTimestamp)))) {
                    return Err(unsupported("SQLite cannot add an identity, comment, or CURRENT_TIMESTAMP default with ALTER TABLE."));
                }
                let position = match ch.previous(&after.name) {
                    Some(_) if d != Dialect::Mysql => return Err(unsupported("This database adds new columns at the end of the table.")),
                    Some(previous) => format!(" AFTER {}", d.quote(previous)),
                    None => String::new(),
                };
                alter.push(format!("ADD COLUMN {}{position}", column_definition(d,after)?));
            }
            (Some(a),Some(b)) => {
                let old = d.quote(&a.name);
                if d == Dialect::Mysql {
                    if a.auto_increment && b.auto_increment && b.default == a.default && b.default.is_some() {
                        return Err(unsupported("This auto-increment column has a custom default."));
                    }
                    if a.name != b.name && a.data_type == b.data_type && a.nullable == b.nullable &&
                            a.default == b.default && a.auto_increment == b.auto_increment && a.comment == b.comment {
                        alter.push(format!("RENAME COLUMN {old} TO {}", d.quote(&b.name)));
                    } else {
                        alter.push(format!("CHANGE COLUMN {old} {}", column_definition(d,b)?));
                    }
                } else if d == Dialect::Sqlite {
                    let mut renamed = a.clone();
                    renamed.name.clone_from(&b.name);
                    if &renamed != b { return Err(unsupported("SQLite supports column rename, add and drop here. Other changes require rebuilding the table.")); }
                    alter.push(format!("RENAME COLUMN {old} TO {}", d.quote(&b.name)));
                } else {
                    if a.auto_increment != b.auto_increment && a.default.as_deref().is_some_and(|s| s.starts_with("nextval(")) {
                        return Err(unsupported("This serial column uses a separate sequence. Change it in a migration."));
                    }
                    if a.data_type != b.data_type { alter.push(format!("ALTER COLUMN {old} TYPE {}", data_type(&b.data_type)?)); }
                    if a.nullable != b.nullable {
                        let op = if b.nullable { "DROP" } else { "SET" };
                        alter.push(format!("ALTER COLUMN {old} {op} NOT NULL"));
                    }
                    if a.default != b.default {
                        let op = match &b.default {
                            Some(v) => format!("SET DEFAULT {}", render_default(d,v)?), None => "DROP DEFAULT".into(),
                        };
                        alter.push(format!("ALTER COLUMN {old} {op}"));
                    }
                    if a.auto_increment != b.auto_increment {
                        let op = if b.auto_increment { "ADD GENERATED BY DEFAULT AS IDENTITY" } else { "DROP IDENTITY" };
                        alter.push(format!("ALTER COLUMN {old} {op}"));
                    }
                    if a.name != b.name { alter.push(format!("RENAME COLUMN {old} TO {}", d.quote(&b.name))); }
                }
            }
            _ => {}
        }
    }
    for idx in ch.indexes.iter().filter_map(|c| c.after) {
        let key = d.quote(&idx.name);
        let columns = names(d,&idx.columns)?;
        let unique = if idx.unique { "UNIQUE " } else { "" };
        if d == Dialect::Mysql { alter.push(format!("ADD {unique}INDEX {key} ({columns})")); }
        else { indexes.push(format!("CREATE {unique}INDEX {key} ON {table} ({columns})")); }
    }
    for fk in ch.foreign_keys.iter().filter_map(|c| c.after) {
        if fk.columns.len() != fk.target_columns.len() { return Err(invalid("Local and referenced column counts must match.")); }
        identifier(&fk.target_table)?;
        let target = TableRef { database: fk.target_schema.as_deref().unwrap_or(&t.database).into(),
            schema: fk.target_schema.clone().or_else(|| t.schema.clone()), name: fk.target_table.clone(), kind: "table".into() };
        alter.push(format!("ADD CONSTRAINT {} FOREIGN KEY ({}) REFERENCES {} ({}) ON DELETE {} ON UPDATE {}",
            d.quote(&fk.name), names(d,&fk.columns)?, d.table(&target), names(d,&fk.target_columns)?,
            action(&fk.on_delete)?, action(&fk.on_update)?));
    }
    if d == Dialect::Mysql && !alter.is_empty() {
        // RENAME cannot be relied on in mixed MySQL/MariaDB batches.
        if alter.len() > 1 && alter.iter().any(|op| op.starts_with("RENAME COLUMN ")) {
            return Err(unsupported("Apply column renames separately on MySQL or MariaDB."));
        }
        statements.push(format!("ALTER TABLE {table}\n  {}", alter.join(",\n  ")));
    } else {
        statements.extend(alter.into_iter().map(|step| format!("ALTER TABLE {table} {step}")));
    }
    statements.extend(indexes);
    if d == Dialect::Postgres {
        for c in ch.columns.iter().filter(|c| c.before.map(|b| b.comment.as_str()).unwrap_or("") != c.after.map(|a| a.comment.as_str()).unwrap_or(""))
            .filter_map(|c| c.after) {
            let comment = if c.comment.is_empty() { "NULL".into() } else { literal(d,&c.comment)? };
            statements.push(format!("COMMENT ON COLUMN {table}.{} IS {comment}", d.quote(&c.name)));
        }
    }
    Ok(statements)
}

pub async fn apply(s: &Session, statements: Vec<String>) -> DbResult<()> {
    if s.dialect()? == Dialect::Mysql {
        if let Some(sql) = statements.first() { s.execute_raw(sql).await?; }
    } else {
        let statements: Vec<_> = statements.into_iter().map(|sql| (Stmt { display: sql.clone(), sql, params: vec![] },false)).collect();
        s.transaction(&statements).await?;
    }
    Ok(())
}

#[cfg(test)]
pub(in crate::db) mod tests {
    use super::*;

    pub(in crate::db) fn table() -> TableRef {
        TableRef { database: "main".into(), schema: None, name: "customers".into(), kind: "table".into() }
    }

    pub(in crate::db) fn text_column(name: &str) -> SchemaColumn {
        SchemaColumn { name: name.into(), data_type: "varchar(40)".into(), nullable: false,
            default: Some("'new''s'".into()), auto_increment: false, primary_key: false, comment: String::new(), editable: true, generated: false }
    }

    #[test]
    fn generates_ddl_for_quoted_defaults_and_indexes() {
        let input = SchemaChanges {
            columns: vec![SchemaEdit { original: None, value: Some(text_column("state")) }],
            indexes: vec![SchemaEdit { original: None, value: Some(SchemaIndex { name: "customer_state".into(), columns: vec!["state".into()], unique: true, editable: true }) }],
            ..Default::default()
        };
        let base = TableSchema::default();
        let mysql = plan(Dialect::Mysql,&table(),&base,&input).unwrap();
        assert_eq!(mysql, ["ALTER TABLE `main`.`customers`\n  ADD COLUMN `state` VARCHAR(40) NOT NULL DEFAULT 'new''s',\n  ADD UNIQUE INDEX `customer_state` (`state`)"]);
        let pg = plan(Dialect::Postgres,&table(),&base,&input).unwrap();
        assert_eq!(pg, ["ALTER TABLE \"public\".\"customers\" ADD COLUMN \"state\" VARCHAR(40) NOT NULL DEFAULT 'new''s'",
            "CREATE UNIQUE INDEX \"customer_state\" ON \"public\".\"customers\" (\"state\")"]);
        let lite = plan(Dialect::Sqlite,&table(),&base,&input).unwrap();
        assert_eq!(lite, ["ALTER TABLE \"customers\" ADD COLUMN \"state\" VARCHAR(40) NOT NULL DEFAULT 'new''s'",
            "CREATE UNIQUE INDEX \"customer_state\" ON \"customers\" (\"state\")"]);
    }

    #[test]
    fn places_new_columns_only_on_mysql() {
        let base = TableSchema { columns: vec![text_column("due_at"), text_column("created_at")], ..Default::default() };
        let input = |previous: &str| SchemaChanges {
            columns: vec![SchemaEdit { original: None, value: Some(text_column("paid_at")) }],
            after: [("paid_at".to_string(), previous.to_string())].into(), ..Default::default()
        };
        let sql = plan(Dialect::Mysql,&table(),&base,&input("due_at")).unwrap();
        assert!(sql[0].ends_with(" DEFAULT 'new''s' AFTER `due_at`"), "{sql:?}");
        assert!(plan(Dialect::Postgres,&table(),&base,&input("due_at")).is_err());
        assert!(plan(Dialect::Mysql,&table(),&base,&input("missing")).is_err());
        assert!(plan(Dialect::Mysql,&table(),&base,&input("paid_at")).is_err());
    }

    #[test]
    fn rejects_unsupported_alter_and_invalid_fragments() {
        let original = text_column("state");
        let base = TableSchema { columns: vec![original.clone()], ..Default::default() };
        let mut changed = original;
        changed.data_type = "text".into();
        let input = SchemaChanges { columns: vec![SchemaEdit { original: Some("state".into()), value: Some(changed) }], ..Default::default() };
        assert!(plan(Dialect::Sqlite,&table(),&base,&input).unwrap_err().message.contains("rebuilding"));
        assert!(data_type("TEXT, DROP COLUMN id").is_err());
        assert!(default_value("'text' || 'more'").is_err());
        assert!(default_value("1; DROP TABLE customers").is_err());
    }
}
