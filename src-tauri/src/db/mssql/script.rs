//! Definisi lengkap satu tabel SQL Server dari `sys.*`, untuk schema diff dan
//! export. Yang tidak bisa ditulis ulang disebut di `skipped`, tidak dihilangkan diam-diam.

use crate::db::{catalog, session::Session, sql::{Dialect, Param}, types::*};
use std::sync::LazyLock;

const D: Dialect = Dialect::Mssql;

#[derive(Clone, Default, Debug)]
pub struct TableScript {
    pub create: String,
    pub indexes: Vec<String>,
    /// (nama, ADD CONSTRAINT, sedang aktif)
    pub foreign_keys: Vec<(String, String, bool)>,
    pub checks: Vec<String>,
    pub comments: Vec<String>,
    /// Kolom yang boleh diisi INSERT, dan apakah salah satunya IDENTITY.
    pub writable: Vec<String>,
    pub identity: bool,
    /// Ada constraint yang dimatikan, jadi CHECK CONSTRAINT ALL akan ikut menyalakannya.
    pub disabled: bool,
    pub skipped: Vec<String>,
}

impl TableScript {
    /// Semua statement selain CREATE TABLE, sesuai urutan yang aman.
    pub fn tail(&self) -> impl Iterator<Item = &String> {
        self.indexes.iter().chain(self.foreign_keys.iter().map(|(_, sql, _)| sql)).chain(&self.checks).chain(&self.comments)
    }

    /// Isi untuk dibandingkan: urutan kolom diabaikan.
    pub fn fingerprint(&self) -> String {
        let mut lines: Vec<&str> = self.create.lines().map(|l| l.trim_end_matches(',')).chain(self.tail().map(String::as_str)).chain(self.skipped.iter().map(String::as_str)).collect();
        lines.sort_unstable();
        lines.join("\n")
    }
}

/// Nama constraint buatan server, mis. `PK__customer__3213E83F6C190EBB`. Selalu
/// berbeda antar database, jadi tidak ikut ditulis atau dibandingkan.
pub fn system_named(name: &str) -> bool {
    static NAME: LazyLock<regex::Regex> = LazyLock::new(|| regex::Regex::new(r"^(PK|UQ|FK|DF|CK)__.+__[0-9A-F]{8}([0-9A-F]{8})?$").unwrap());
    NAME.is_match(name)
}

fn constraint(name: &str) -> String {
    if name.is_empty() || system_named(name) { String::new() } else { format!("CONSTRAINT {} ", D.quote(name)) }
}

pub(super) fn text(value: &str) -> String { crate::db::sql::render_literal(D, &Param::Text(value.into())) }
pub(super) fn at(row: &[Option<String>], i: usize) -> &str { row.get(i).and_then(Option::as_deref).unwrap_or("") }

pub(super) fn procedure(database: &str, name: &str) -> String {
    if database.is_empty() { format!("sys.{name}") } else { format!("{}.sys.{name}", D.quote(database)) }
}

/// `t` = tabel yang dibaca; hasilnya ditulis untuk database `into` (kosong = database yang sedang dipakai).
pub async fn table(s: &Session, t: &TableRef, into: &str) -> DbResult<TableScript> {
    let sys = format!("{}.sys", D.quote(&t.database));
    let database = t.database.replace('\'', "''");
    let to = TableRef { database: into.into(), ..t.clone() };
    let name = D.table(&to);
    let read = |sql: String| async move { s.query_text(&catalog::stmt(D, &sql, vec![Param::Text(D.table(t))])).await };
    let mut out = TableScript::default();
    let mut lines = Vec::new();

    let ty = catalog::mssql::type_name("COALESCE(b.name, ty.name)");
    let columns = read(format!(
        "SELECT c.name, {ty}, CASE WHEN c.is_nullable = 1 THEN 'NULL' ELSE 'NOT NULL' END, \
         CAST(ic.seed_value AS nvarchar(40)), CAST(ic.increment_value AS nvarchar(40)), dc.name, dc.definition, cc.definition, \
         CASE WHEN cc.is_persisted = 1 THEN '1' END, CASE WHEN c.is_rowguidcol = 1 THEN '1' END, \
         CASE WHEN c.collation_name <> CONVERT(sysname, DATABASEPROPERTYEX(N'{database}', 'Collation')) THEN c.collation_name END, \
         CASE WHEN ty.is_user_defined = 1 AND ty.is_assembly_type = 0 THEN ty.name END, CASE WHEN c.is_sparse = 1 OR c.xml_collection_id <> 0 THEN '1' END \
         FROM {sys}.columns c JOIN {sys}.types ty ON ty.user_type_id = c.user_type_id LEFT JOIN {sys}.types b ON b.user_type_id = c.system_type_id \
         LEFT JOIN {sys}.identity_columns ic ON ic.object_id = c.object_id AND ic.column_id = c.column_id \
         LEFT JOIN {sys}.default_constraints dc ON dc.object_id = c.default_object_id \
         LEFT JOIN {sys}.computed_columns cc ON cc.object_id = c.object_id AND cc.column_id = c.column_id \
         WHERE c.object_id = OBJECT_ID(?) ORDER BY c.column_id")).await?;
    if columns.is_empty() { return Err(DbError::new(DbErrorKind::NotFound, "This table has no visible columns.")); }
    for c in &columns {
        let column = D.quote(at(c, 0));
        if !at(c, 7).is_empty() {
            lines.push(format!("  {column} AS {}{}", at(c, 7), if at(c, 8).is_empty() { "" } else { " PERSISTED" }));
            continue;
        }
        if !matches!(at(c, 1), "timestamp" | "rowversion") { out.writable.push(at(c, 0).into()); }
        let mut line = format!("  {column} {}", at(c, 1));
        if !at(c, 10).is_empty() { line.push_str(&format!(" COLLATE {}", at(c, 10))); }
        if !at(c, 3).is_empty() {
            out.identity = true;
            line.push_str(&format!(" IDENTITY({},{})", at(c, 3), at(c, 4)));
        }
        if !at(c, 9).is_empty() { line.push_str(" ROWGUIDCOL"); }
        line.push_str(&format!(" {}", at(c, 2)));
        if !at(c, 6).is_empty() { line.push_str(&format!(" {}DEFAULT {}", constraint(at(c, 5)), at(c, 6))); }
        lines.push(line);
        if !at(c, 11).is_empty() { out.skipped.push(format!("{}: the user type {} is written as {}", at(c, 0), at(c, 11), at(c, 1))); }
        if !at(c, 12).is_empty() { out.skipped.push(format!("{}: sparse or XML schema options", at(c, 0))); }
    }

    // Kolom katalog ini belum ada sebelum SQL Server 2016; VALUES memberi nilai cadangannya.
    let options = read(format!(
        "SELECT x.a, x.b, x.c FROM (VALUES (0, 0)) d(temporal_type, is_memory_optimized) CROSS APPLY (SELECT CASE WHEN temporal_type = 2 THEN '1' END AS a, \
         CASE WHEN is_memory_optimized = 1 THEN '1' END AS b, CASE WHEN EXISTS (SELECT 1 FROM {sys}.partitions p WHERE p.object_id = t.object_id AND p.partition_number > 1) THEN '1' END AS c \
         FROM {sys}.tables t WHERE t.object_id = OBJECT_ID(?)) x")).await?;
    if let Some(row) = options.first() {
        for (i, what) in ["system versioning", "memory optimization", "partitioning"].iter().enumerate() {
            if !at(row, i).is_empty() { out.skipped.push(what.to_string()); }
        }
    }

    let indexes = read(format!(
        "SELECT i.name, CAST(i.type AS varchar(3)), CASE WHEN i.is_primary_key = 1 THEN 'PRIMARY KEY' WHEN i.is_unique_constraint = 1 THEN 'UNIQUE' END, \
         CASE WHEN i.is_unique = 1 THEN 'UNIQUE ' END, i.filter_definition, CASE WHEN i.is_disabled = 1 THEN '1' END, \
         CASE WHEN i.ignore_dup_key = 1 THEN '1' END, CAST(NULLIF(i.fill_factor, 0) AS varchar(3)), \
         c.name, CASE WHEN ic.is_descending_key = 1 THEN ' DESC' END, CASE WHEN ic.is_included_column = 1 THEN '1' END \
         FROM {sys}.indexes i JOIN {sys}.index_columns ic ON ic.object_id = i.object_id AND ic.index_id = i.index_id \
         JOIN {sys}.columns c ON c.object_id = ic.object_id AND c.column_id = ic.column_id \
         WHERE i.object_id = OBJECT_ID(?) AND i.type > 0 AND i.is_hypothetical = 0 AND (ic.key_ordinal > 0 OR ic.is_included_column = 1 OR i.type > 2) \
         ORDER BY i.index_id, ic.is_included_column, ic.key_ordinal, ic.index_column_id")).await?;
    for group in indexes.chunk_by(|a, b| at(a, 0) == at(b, 0)) {
        let head = &group[0];
        let clustered = match at(head, 1) { "1" => "CLUSTERED", "2" => "NONCLUSTERED", _ => {
            out.skipped.push(format!("index {} (columnstore, XML, or spatial)", at(head, 0)));
            continue;
        } };
        if !at(head, 5).is_empty() { out.skipped.push(format!("index {} is disabled", at(head, 0))); continue; }
        let list = |included: bool| group.iter().filter(|r| at(r, 10).is_empty() != included)
            .map(|r| format!("{}{}", D.quote(at(r, 8)), at(r, 9))).collect::<Vec<_>>().join(", ");
        let mut with = Vec::new();
        if !at(head, 6).is_empty() { with.push("IGNORE_DUP_KEY = ON".to_string()); }
        if !at(head, 7).is_empty() { with.push(format!("FILLFACTOR = {}", at(head, 7))); }
        let with = if with.is_empty() { String::new() } else { format!(" WITH ({})", with.join(", ")) };
        if !at(head, 2).is_empty() {
            lines.push(format!("  {}{} {clustered} ({}){with}", constraint(at(head, 0)), at(head, 2), list(false)));
            continue;
        }
        let included = list(true);
        let include = if included.is_empty() { String::new() } else { format!(" INCLUDE ({included})") };
        let filter = if at(head, 4).is_empty() { String::new() } else { format!(" WHERE {}", at(head, 4)) };
        out.indexes.push(format!("CREATE {}{clustered} INDEX {} ON {name} ({}){include}{filter}{with}", at(head, 3), D.quote(at(head, 0)), list(false)));
    }
    out.create = format!("CREATE TABLE {name} (\n{}\n)", lines.join(",\n"));

    let keys = read(format!(
        "SELECT f.name, a.name, ts.name, tt.name, b.name, REPLACE(f.delete_referential_action_desc, '_', ' '), REPLACE(f.update_referential_action_desc, '_', ' '), \
         CASE WHEN f.is_disabled = 1 THEN '1' END, CASE WHEN f.is_not_trusted = 1 THEN '1' END \
         FROM {sys}.foreign_keys f JOIN {sys}.foreign_key_columns k ON k.constraint_object_id = f.object_id \
         JOIN {sys}.columns a ON a.object_id = k.parent_object_id AND a.column_id = k.parent_column_id \
         JOIN {sys}.columns b ON b.object_id = k.referenced_object_id AND b.column_id = k.referenced_column_id \
         JOIN {sys}.tables tt ON tt.object_id = f.referenced_object_id JOIN {sys}.schemas ts ON ts.schema_id = tt.schema_id \
         WHERE f.parent_object_id = OBJECT_ID(?) ORDER BY f.name, k.constraint_column_id")).await?;
    for group in keys.chunk_by(|a, b| at(a, 0) == at(b, 0)) {
        let head = &group[0];
        let names = |i| group.iter().map(|r| D.quote(at(r, i))).collect::<Vec<_>>().join(", ");
        let other = TableRef { database: into.into(), schema: Some(at(head, 2).into()), name: at(head, 3).into(), kind: "table".into() };
        let check = if at(head, 8).is_empty() { "" } else { "WITH NOCHECK " };
        out.foreign_keys.push((at(head, 0).into(), format!("ALTER TABLE {name} {check}ADD {}FOREIGN KEY ({}) REFERENCES {} ({}) ON DELETE {} ON UPDATE {}",
            constraint(at(head, 0)), names(1), D.table(&other), names(4), at(head, 5), at(head, 6)), at(head, 7).is_empty()));
        out.disabled |= !at(head, 7).is_empty();
        if !at(head, 7).is_empty() { out.skipped.push(format!("foreign key {} is disabled in the source and enabled here", at(head, 0))); }
    }

    let checks = read(format!(
        "SELECT k.name, k.definition, CASE WHEN k.is_not_trusted = 1 THEN '1' END, CASE WHEN k.is_disabled = 1 THEN '1' END \
         FROM {sys}.check_constraints k WHERE k.parent_object_id = OBJECT_ID(?) ORDER BY k.name, k.definition")).await?;
    for c in &checks {
        out.disabled |= !at(c, 3).is_empty();
        if !at(c, 3).is_empty() { out.skipped.push(format!("check constraint {} is disabled", at(c, 0))); continue; }
        let check = if at(c, 2).is_empty() { "" } else { "WITH NOCHECK " };
        out.checks.push(format!("ALTER TABLE {name} {check}ADD {}CHECK {}", constraint(at(c, 0)), at(c, 1)));
    }

    let comments = read(format!(
        "SELECT CAST(p.value AS nvarchar(3750)), c.name FROM {sys}.extended_properties p LEFT JOIN {sys}.columns c ON c.object_id = p.major_id AND c.column_id = p.minor_id \
         WHERE p.class = 1 AND p.major_id = OBJECT_ID(?) AND p.name = N'MS_Description' AND (p.minor_id = 0 OR c.name IS NOT NULL) ORDER BY p.minor_id")).await?;
    for c in &comments {
        let column = if at(c, 1).is_empty() { String::new() } else { format!(", @level2type = N'COLUMN', @level2name = {}", text(at(c, 1))) };
        out.comments.push(format!("EXEC {} @name = N'MS_Description', @value = {}, @level0type = N'SCHEMA', @level0name = {}, @level1type = N'TABLE', @level1name = {}{column}",
            procedure(into, "sp_addextendedproperty"), text(at(c, 0)), text(t.schema.as_deref().unwrap_or("dbo")), text(&t.name)));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generated_names_are_left_out() {
        assert!(system_named("PK__customer__3213E83F6C190EBB") && system_named("FK__invoices__custom__3B75D760"));
        assert!(!system_named("PK_customers") && !system_named("FK__mine"));
        assert_eq!(constraint("DF__invoices__status__3C69FB99"), "");
        assert_eq!(constraint("ck]x"), "CONSTRAINT [ck]]x] ");
    }
}
