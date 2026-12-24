//! Struktur Laravel memakai Blueprint. File dibuat eksklusif dan dijaga
//! tetap berada di direktori migrations milik project terdaftar.
use super::{schema::{self, Change, DefaultValue}, sql::Dialect, types::*};
use std::io::Write;
use std::path::{Path, PathBuf};

fn php(s: &str) -> String { format!("'{}'", s.replace('\\', "\\\\").replace('\'', "\\'")) }
fn array(cols: &[String]) -> String { format!("[{}]",cols.iter().map(|c| php(c)).collect::<Vec<_>>().join(", ")) }

fn column(d: Dialect, c: &SchemaColumn, change: bool) -> DbResult<String> {
    let mapped;
    let c = if d == Dialect::Mssql { mapped = schema::mssql::laravel_column(c)?; &mapped } else { c };
    let dt = schema::data_type(&c.data_type)?;
    let (base, args) = dt.split_once('(').map(|(a,b)| (a,b.split(')').next().unwrap_or(""))).unwrap_or((&dt,""));
    let base = base.trim_end_matches(" UNSIGNED");
    let method = match base {
        "TINYINT" => "tinyInteger", "SMALLINT" => "smallInteger", "MEDIUMINT" => "mediumInteger",
        "INT"|"INTEGER" => "integer", "BIGINT" => "bigInteger",
        "FLOAT"|"REAL" => "float", "DOUBLE"|"DOUBLE PRECISION" => "double", "DECIMAL"|"NUMERIC" => "decimal",
        "VARCHAR"|"CHARACTER VARYING" => "string", "CHAR" => "char", "TEXT"|"TINYTEXT" => "text",
        "MEDIUMTEXT" => "mediumText", "LONGTEXT" => "longText", "BOOL"|"BOOLEAN" => "boolean",
        "DATE" => "date", "DATETIME" => "dateTime", "TIMESTAMP"|"TIMESTAMP WITHOUT TIME ZONE" => "timestamp",
        "TIMESTAMP WITH TIME ZONE" => "timestampTz", "TIME"|"TIME WITHOUT TIME ZONE" => "time", "TIME WITH TIME ZONE" => "timeTz",
        "BLOB"|"BYTEA" => "binary", "JSON" => "json", "JSONB" => "jsonb", "UUID" => "uuid",
        _ => return Err(schema::unsupported(format!("Laravel Blueprint cannot represent the type {} here.",c.data_type))),
    };
    if !args.is_empty() && !matches!(method,"string"|"char"|"decimal"|"timestamp"|"timestampTz"|"time"|"timeTz"|"dateTime") {
        // MySQL integer display width doesn't describe stored data.
        if !matches!(method,"tinyInteger"|"smallInteger"|"mediumInteger"|"integer"|"bigInteger") {
            return Err(schema::unsupported("Laravel Blueprint cannot preserve this type's options."));
        }
    }
    let has_args = !args.is_empty() && matches!(method,"string"|"char"|"decimal"|"timestamp"|"timestampTz"|"time"|"timeTz"|"dateTime");
    let mut sql = format!("$table->{method}({}{})",php(&c.name),if has_args { format!(", {args}") } else { String::new() });
    if dt.ends_with(" UNSIGNED") { sql.push_str("->unsigned()"); }
    if c.nullable { sql.push_str("->nullable()"); }
    if c.auto_increment { sql.push_str("->autoIncrement()"); }
    if !c.comment.is_empty() { sql.push_str(&format!("->comment({})",php(&c.comment))); }
    if let Some(default) = &c.default {
        sql.push_str(&match schema::default_value(default)? {
            DefaultValue::Null => "->default(null)".into(),
            DefaultValue::Bool(v) => format!("->default({v})"),
            DefaultValue::Number(n) => format!("->default({})",php(&n)),
            DefaultValue::Text(s) => format!("->default({})",php(&s)),
            DefaultValue::CurrentTimestamp => "->useCurrent()".into(),
        });
    }
    if change { sql.push_str("->change()"); }
    Ok(sql)
}

fn migration_lines<'a>(
    d: Dialect, previous: impl Fn(&str) -> Option<&'a str>,
    columns: impl Iterator<Item = Change<'a,SchemaColumn>>, indexes: impl Iterator<Item = Change<'a,SchemaIndex>>,
    keys: impl Iterator<Item = Change<'a,SchemaForeignKey>>,
) -> DbResult<Vec<String>> {
    let indexes: Vec<_> = indexes.collect();
    let keys: Vec<_> = keys.collect();
    let mut lines = Vec::new();
    for key in keys.iter().filter_map(|c| c.before) { lines.push(format!("$table->dropForeign({})",php(&key.name))); }
    for idx in indexes.iter().filter_map(|c| c.before) {
        let method = if idx.unique { "dropUnique" } else { "dropIndex" };
        lines.push(format!("$table->{method}({})",php(&idx.name)));
    }
    for edit in columns {
        match (edit.before,edit.after) {
            (Some(a),None) => lines.push(format!("$table->dropColumn({})",php(&a.name))),
            (None,Some(b)) => {
                let position = previous(&b.name).map(|name| format!("->after({})",php(name))).unwrap_or_default();
                lines.push(column(d,b,false)? + &position);
            }
            (Some(a),Some(b)) => {
                if a.name != b.name { lines.push(format!("$table->renameColumn({}, {})",php(&a.name),php(&b.name))); }
                let mut renamed = a.clone();
                renamed.name.clone_from(&b.name);
                if &renamed != b { lines.push(column(d,b,true)?); }
            }
            _ => {}
        }
    }
    for idx in indexes.iter().filter_map(|c| c.after) {
        let method = if idx.unique { "unique" } else { "index" };
        lines.push(format!("$table->{method}({}, {})",array(&idx.columns),php(&idx.name)));
    }
    for fk in keys.iter().filter_map(|c| c.after) {
        if fk.target_columns.is_empty() || fk.columns.len() != fk.target_columns.len() ||
            ![&fk.on_delete,&fk.on_update].iter().all(|rule| matches!(rule.as_str(),"CASCADE"|"RESTRICT"|"NO ACTION"|"SET NULL"|"SET DEFAULT")) {
            return Err(schema::unsupported("This foreign key cannot be represented as a migration."));
        }
        let target = fk.target_schema.as_ref().map(|s| format!("{s}.{}",fk.target_table)).unwrap_or_else(|| fk.target_table.clone());
        lines.push(format!("$table->foreign({}, {})->references({})->on({})->onDelete({})->onUpdate({})",
            array(&fk.columns),php(&fk.name),array(&fk.target_columns),php(&target),php(&fk.on_delete.to_ascii_lowercase()),php(&fk.on_update.to_ascii_lowercase())));
    }
    Ok(lines)
}

pub fn generate(d: Dialect, table: &TableRef, base: &TableSchema, input: &SchemaChanges) -> DbResult<String> {
    let ch = schema::changes(base,input)?;
    let forward = |(before,after)| Change { before, after };
    let reverse = |(before,after)| Change { before: after, after: before };
    let cols = || ch.columns.iter().map(|c| (c.before,c.after));
    let idxs = || ch.indexes.iter().map(|c| (c.before,c.after));
    let keys = || ch.foreign_keys.iter().map(|c| (c.before,c.after));
    let up = migration_lines(d, |name| ch.previous(name), cols().map(forward),idxs().map(|(before,after)| Change {before,after}),keys().map(|(before,after)| Change {before,after}))?;
    let down = migration_lines(d, |_| None, cols().rev().map(reverse),idxs().map(|(before,after)| Change {before: after,after: before}),
        keys().map(|(before,after)| Change {before: after,after: before}))?;
    if up.is_empty() { return Err(schema::unsupported("There are no structure changes to migrate.")); }
    let table_name = table.schema.as_ref().map(|s| format!("{s}.{}",table.name)).unwrap_or_else(|| table.name.clone());
    let function = |name, lines: Vec<String>| {
        let body = lines.iter().map(|line| format!("            {line};\n")).collect::<String>();
        format!("    public function {name}(): void\n    {{\n        Schema::table({}, function (Blueprint $table): void {{\n{body}        }});\n    }}\n",php(&table_name))
    };
    Ok(format!("<?php\n\nuse Illuminate\\Database\\Migrations\\Migration;\nuse Illuminate\\Database\\Schema\\Blueprint;\nuse Illuminate\\Support\\Facades\\Schema;\n\nreturn new class extends Migration\n{{\n{}\n{}}};\n",function("up",up),function("down",down)))
}

pub fn write(root: &Path, table: &str, body: &str) -> DbResult<PathBuf> {
    let io = |e: std::io::Error| DbError::new(DbErrorKind::Other,"Could not write the migration file.").with_detail(e.to_string());
    let root = root.canonicalize().map_err(io)?;
    let database = root.join("database").canonicalize().map_err(io)?;
    if !database.starts_with(&root) { return Err(schema::unsupported("The database folder must be inside the project.")); }
    let dir = database.join("migrations");
    match std::fs::create_dir(&dir) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
        Err(e) => return Err(io(e)),
    }
    let dir = dir.canonicalize().map_err(io)?;
    if !dir.starts_with(&database) || !dir.is_dir() { return Err(schema::unsupported("The migrations folder must be inside the project's database folder.")); }
    let table = table.chars().map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '_' }).take(60).collect::<String>();
    let now = time::OffsetDateTime::now_utc();
    let name = format!("{:04}_{:02}_{:02}_{:02}{:02}{:02}_change_{table}_table.php",
        now.year(),u8::from(now.month()),now.day(),now.hour(),now.minute(),now.second());
    let path = dir.join(name);
    let mut temporary = tempfile::NamedTempFile::new_in(&dir).map_err(io)?;
    temporary.write_all(body.as_bytes()).map_err(io)?;
    temporary.persist_noclobber(&path).map_err(|e| io(e.error))?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::schema::tests::{table,text_column};

    #[test]
    fn migration_covers_columns_indexes_and_foreign_keys() {
        let column = text_column("state");
        let previous = TableSchema { columns: vec![text_column("country")], ..Default::default() };
        let input = SchemaChanges {
            columns: vec![SchemaEdit { original: None, value: Some(column) }],
            indexes: vec![SchemaEdit { original: None, value: Some(SchemaIndex {
                name:"idx_state".into(),columns:vec!["state".into()],unique:false,editable:true,
            }) }],
            foreign_keys: vec![SchemaEdit { original: None, value: Some(SchemaForeignKey {
                name:"fk_country".into(),columns:vec!["country".into()],target_schema:None,target_table:"countries".into(),
                target_columns:vec!["code".into()],on_update:"NO ACTION".into(),on_delete:"RESTRICT".into(),editable:true,
            }) }],
            after: [("state".to_string(), "country".to_string())].into(),
        };
        let php=generate(Dialect::Mysql, &table(),&previous,&input).unwrap();
        assert!(php.contains("Schema::table('customers'"));
        assert!(php.contains("$table->string('state', 40)->default('new\\'s')->after('country');"));
        assert!(php.contains("$table->index(['state'], 'idx_state');"));
        assert!(php.contains("$table->foreign(['country'], 'fk_country')->references(['code'])->on('countries')"));
        let down=php.split("public function down").nth(1).unwrap();
        assert!(down.contains("$table->dropForeign('fk_country');"));
        assert!(down.contains("$table->dropIndex('idx_state');"));
        assert!(down.contains("$table->dropColumn('state');"));
    }
}
