//! Schema diff antara dua database SQL Server. Definisi diambil apa adanya
//! dari server, jadi yang tidak dikenal editor struktur tetap ikut dibandingkan.
use super::{ddl, keys, snapshot::Object, Entry};
use crate::db::{
    mssql::{modules, script::{system_named, TableScript}},
    schema::{self, unsupported},
    sql::Dialect,
    types::*,
};

const D: Dialect = Dialect::Mssql;

/// Constraint tanpa nama mendapat nama acak dari server. Yang isinya sama
/// diberi nama target, supaya tidak terbaca sebagai "drop lalu add".
fn align(source: &TableSchema, target: &TableSchema) -> TableSchema {
    let mut out = source.clone();
    let mut used: Vec<String> = Vec::new();
    for i in out.indexes.iter_mut().filter(|i| system_named(&i.name)) {
        if let Some(t) = target.indexes.iter().find(|t| system_named(&t.name) && !used.contains(&t.name)
            && (&t.columns, t.unique, t.editable) == (&i.columns, i.unique, i.editable)) {
            i.name.clone_from(&t.name);
            used.push(t.name.clone());
        }
    }
    for f in out.foreign_keys.iter_mut().filter(|f| system_named(&f.name)) {
        if let Some(t) = target.foreign_keys.iter().find(|t| system_named(&t.name) && !used.contains(&t.name)
            && SchemaForeignKey { name: f.name.clone(), ..(*t).clone() } == *f) {
            f.name.clone_from(&t.name);
            used.push(t.name.clone());
        }
    }
    out
}

fn manual(script: &TableScript) -> DbResult<()> {
    if script.skipped.is_empty() { return Ok(()); }
    Err(unsupported(format!("Create this table manually. Kova cannot reproduce: {}.", script.skipped.join("; "))))
}

pub(super) fn entry(id: String, object: TableRef, a: Option<&Object>, b: Option<&Object>) -> Entry {
    let mut out = Entry {
        diff: SchemaDifference {
            id, status: Difference::Same, details: vec![], keys: vec![], blocked: None,
            columns: ddl::columns(a.and_then(|v| v.schema.as_ref()), b.and_then(|v| v.schema.as_ref()), D, D),
            object: object.clone(),
        },
        creates: vec![], changes: vec![], drops: vec![],
    };
    let result = match (a, b) {
        (Some(src), None) => {
            out.diff.status = Difference::Added;
            added(src, &object, &mut out)
        }
        (None, Some(dst)) => {
            out.diff.status = Difference::Removed;
            removed(dst, &object, &mut out)
        }
        (Some(src), Some(dst)) => match (&src.schema, &dst.schema) {
            (Some(x), Some(y)) => changed(src, dst, (x, y), &object, &mut out),
            _ => module(src, dst, &object, &mut out),
        },
        _ => Ok(()),
    };
    out.diff.blocked = result.err().map(|e| e.message);
    out
}

fn unreadable() -> DbError { unsupported("This definition is encrypted or uses CLR. Compare it manually.") }

fn added(src: &Object, t: &TableRef, out: &mut Entry) -> DbResult<()> {
    let Some(script) = &src.script else {
        let sql = modules::create(&src.definition, t).ok_or_else(unreadable)?;
        out.changes.push(modules::run_in(&t.database, &sql));
        return Ok(());
    };
    manual(script)?;
    out.creates.push(script.create.clone());
    out.changes.extend(script.tail().cloned());
    Ok(())
}

fn removed(dst: &Object, t: &TableRef, out: &mut Entry) -> DbResult<()> {
    match t.kind.as_str() {
        "table" => {
            for key in dst.schema.iter().flat_map(|s| &s.foreign_keys) {
                out.changes.push(format!("ALTER TABLE {} DROP CONSTRAINT {}", D.table(t), D.quote(&key.name)));
            }
            out.drops.push(format!("DROP TABLE {}", D.table(t)));
        }
        "view" => {
            let local = D.table(&TableRef { database: String::new(), ..t.clone() });
            out.drops.push(modules::run_in(&t.database, &format!("DROP VIEW {local}")));
        }
        _ => return Err(unsupported("Routine removal needs manual review.")),
    }
    Ok(())
}

fn changed(src: &Object, dst: &Object, (x, y): (&TableSchema, &TableSchema), t: &TableRef, out: &mut Entry) -> DbResult<()> {
    let x = align(x, y);
    out.diff.keys = keys::differences(&x, y, &x.foreign_keys);
    out.diff.details.extend(out.diff.keys.iter().map(keys::detail));
    let columns = out.diff.columns.iter().any(|c| c.status != Difference::Same);
    if columns || !out.diff.keys.is_empty() {
        out.diff.status = Difference::Changed;
        if out.diff.columns.iter().any(|c| c.status != Difference::Same && c.source.as_ref().is_some_and(|c| !c.editable)) {
            return Err(unsupported("The source uses computed columns or column options that need a manual migration."));
        }
        // Rencana struktur hanya mengenal index dan foreign key biasa.
        let special = |k: &KeyDifference| x.indexes.iter().any(|i| k.kind == "index" && i.name == k.name && !i.editable)
            || x.foreign_keys.iter().any(|f| k.kind == "foreignKey" && f.name == k.name && !f.editable);
        if let Some(key) = out.diff.keys.iter().find(|k| k.status != Difference::Removed && special(k)) {
            return Err(unsupported(format!("Create {} manually. It uses options that Structure does not support.", key.name)));
        }
        out.changes = schema::mssql::plan(t, y, &ddl::edits_between(&x, y, D, D, t)?, &dst.defaults)?;
        return Ok(());
    }
    let print = |o: &Object| o.script.as_ref().map(TableScript::fingerprint);
    if print(src) != print(dst) {
        out.diff.status = Difference::Changed;
        out.diff.details.push("Check constraints, computed columns, identity, comments, or index options differ.".into());
        return Err(unsupported("Compare the two definitions and change this table manually."));
    }
    Ok(())
}

fn module(src: &Object, dst: &Object, t: &TableRef, out: &mut Entry) -> DbResult<()> {
    if src.definition == dst.definition && !src.definition.is_empty() { return Ok(()); }
    out.diff.status = Difference::Changed;
    if src.definition.is_empty() || dst.definition.is_empty() { return Err(unreadable()); }
    out.diff.details.push(if t.kind == "view" { "View definition changed." } else { "Routine definition changed." }.into());
    // ALTER mempertahankan izin yang sudah diberikan pada objeknya.
    out.changes.push(modules::run_in(&t.database, &modules::alter(&src.definition, t).ok_or_else(unreadable)?));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unnamed_constraints_match_by_content() {
        let index = |name: &str, column: &str| SchemaIndex { name: name.into(), columns: vec![column.into()], unique: true, editable: false };
        let a = TableSchema { indexes: vec![index("PK__a__3213E83F6C190EBB", "id"), index("UQ__a__AB6E61649C1F6DE1", "email"), index("mine", "x")], ..Default::default() };
        let b = TableSchema { indexes: vec![index("PK__a__0000000000000001", "id"), index("UQ__a__0000000000000002", "phone")], ..Default::default() };
        let names: Vec<_> = align(&a, &b).indexes.into_iter().map(|i| i.name).collect();
        assert_eq!(names, ["PK__a__0000000000000001", "UQ__a__AB6E61649C1F6DE1", "mine"]);
    }
}
