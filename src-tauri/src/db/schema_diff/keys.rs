//! Perbedaan index dan foreign key untuk panel detail (KD-S3).
use super::ddl::edits;
use crate::db::types::*;

fn status<T>(edit: &SchemaEdit<T>) -> Difference {
    match (&edit.original, &edit.value) {
        (None, _) => Difference::Added,
        (_, None) => Difference::Removed,
        _ => Difference::Changed,
    }
}

fn index(i: &SchemaIndex) -> String {
    format!("({}){}", i.columns.join(", "), if i.unique { " unique" } else { "" })
}

fn foreign_key(f: &SchemaForeignKey) -> String {
    let mut text = format!("({}) to {} ({})", f.columns.join(", "), f.target_table, f.target_columns.join(", "));
    for (event, action) in [("on delete", &f.on_delete), ("on update", &f.on_update)] {
        if !action.is_empty() && !action.eq_ignore_ascii_case("NO ACTION") {
            text.push_str(&format!(", {event} {}", action.to_ascii_lowercase()));
        }
    }
    text
}

fn list<T: Clone + PartialEq>(kind: &str, a: &[T], b: &[T], name: fn(&T) -> &str, text: fn(&T) -> String) -> Vec<KeyDifference> {
    edits(a, b, name).into_iter().map(|edit| {
        let key = edit.original.as_deref().or(edit.value.as_ref().map(name)).unwrap_or("").to_string();
        let find = |keys: &[T]| keys.iter().find(|k| name(k) == key).map(text);
        KeyDifference { kind: kind.into(), source: find(a), target: find(b), status: status(&edit), name: key }
    }).collect()
}

/// `foreign_keys`: FK sumber yang sudah disesuaikan ke dialek target.
pub(super) fn differences(source: &TableSchema, target: &TableSchema, foreign_keys: &[SchemaForeignKey]) -> Vec<KeyDifference> {
    let mut out = list("index", &source.indexes, &target.indexes, |i| &i.name, index);
    out.extend(list("foreignKey", foreign_keys, &target.foreign_keys, |f| &f.name, foreign_key));
    out
}

pub(super) fn detail(key: &KeyDifference) -> String {
    let kind = if key.kind == "index" { "Index" } else { "Foreign key" };
    let action = match key.status {
        Difference::Added => "add",
        Difference::Removed => "drop",
        Difference::Changed => "change",
        Difference::Same => "same",
    };
    format!("{kind} {}: {action}", key.name)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn index(name: &str, columns: &[&str], unique: bool) -> SchemaIndex {
        SchemaIndex { name: name.into(), columns: columns.iter().map(|c| c.to_string()).collect(), unique, editable: true }
    }

    #[test]
    fn indexes_and_foreign_keys_name_both_sides() {
        let fk = SchemaForeignKey {
            name: "invoices_customer_id_foreign".into(), columns: vec!["customer_id".into()], target_schema: None,
            target_table: "customers".into(), target_columns: vec!["id".into()], on_update: "NO ACTION".into(),
            on_delete: "SET NULL".into(), editable: true,
        };
        let a = TableSchema { indexes: vec![index("due", &["status", "due_at"], false), index("same", &["id"], true)], ..Default::default() };
        let b = TableSchema { indexes: vec![index("due", &["status"], false), index("same", &["id"], true), index("old", &["a"], false)], ..Default::default() };
        let out = differences(&a, &b, std::slice::from_ref(&fk));
        assert_eq!(out.iter().map(detail).collect::<Vec<_>>(), ["Index due: change", "Index old: drop", "Foreign key invoices_customer_id_foreign: add"]);
        assert_eq!((out[0].source.as_deref(), out[0].target.as_deref()), (Some("(status, due_at)"), Some("(status)")));
        assert_eq!((out[2].source.as_deref(), out[2].target.as_deref()), (Some("(customer_id) to customers (id), on delete set null"), None));
    }
}
