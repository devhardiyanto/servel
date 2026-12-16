//! Bentuk SELECT dari AST statement pengguna, dengan predikat aslinya.
//! Konstruksi hanya memakai fragmen SQL pengguna dan identifier terkutip.
use super::{query, sql::Dialect};
use sqlparser::ast::{AssignmentTarget, Expr, FromTable, ObjectName, Statement, TableFactor, TableWithJoins};
use sqlparser::dialect::{MsSqlDialect, MySqlDialect, PostgreSqlDialect, SQLiteDialect};
use sqlparser::parser::Parser;
use sqlparser::tokenizer::{Token, Tokenizer};

pub struct PreviewSql {
    pub sql: String,
    pub table: String,
    pub schema: Option<String>,
    pub updated: Vec<String>,
    pub deleted: bool,
}

pub fn parser_dialect(d: Dialect) -> &'static dyn sqlparser::dialect::Dialect {
    match d {
        Dialect::Mysql => &MySqlDialect {},
        Dialect::Postgres => &PostgreSqlDialect {},
        Dialect::Sqlite => &SQLiteDialect {},
        Dialect::Mssql => &MsSqlDialect {},
    }
}

pub fn confirm_write(d: Dialect, sql: &str) -> bool {
    if d == Dialect::Mysql && (sql.contains("/*!") || sql.contains("/*M!")) &&
        sql.split(|c: char| !c.is_ascii_alphanumeric() && c != '_').any(|word|
            word.eq_ignore_ascii_case("UPDATE") || word.eq_ignore_ascii_case("DELETE")) {
        return true;
    }
    match query::keyword(sql).as_str() {
        "UPDATE" | "DELETE" => true,
        "WITH" => Tokenizer::new(parser_dialect(d), sql).tokenize().map_or(true, |tokens| tokens.iter().any(|token| matches!(token,
            Token::Word(w) if w.quote_style.is_none() &&
                (w.value.eq_ignore_ascii_case("UPDATE") || w.value.eq_ignore_ascii_case("DELETE"))))),
        _ => false,
    }
}

fn target(table: &TableWithJoins) -> Result<&ObjectName, &'static str> {
    if table.joins.is_empty() {
        if let TableFactor::Table { name, args: None, alias: _, sample: None, version: None, .. } = &table.relation {
            return Ok(name);
        }
    }
    Err("Preview supports one target table without joins.")
}

fn where_sql(selection: Option<&Expr>) -> String {
    selection.map(|expr| format!(" WHERE {expr}")).unwrap_or_default()
}

fn parts(name: &ObjectName, d: Dialect) -> Option<(Option<String>, String)> {
    let ident = |part: &sqlparser::ast::ObjectNamePart| part.as_ident().map(|id|
        if d == Dialect::Postgres && id.quote_style.is_none() { id.value.to_ascii_lowercase() } else { id.value.clone() });
    match name.0.as_slice() {
        [table] => Some((None, ident(table)?)),
        [schema, table] => Some((Some(ident(schema)?), ident(table)?)),
        _ => None,
    }
}

pub fn convert(d: Dialect, sql: &str) -> Result<PreviewSql, &'static str> {
    if query::keyword(sql) == "WITH" { return Err("Statements with a write CTE require confirmation without a preview."); }
    if d == Dialect::Mysql && (sql.contains('\\') || sql.contains("/*!") || sql.contains("/*M!")) {
        return Err("Preview cannot preserve driver-specific escapes or executable comments in this statement.");
    }
    let mut parsed = Parser::parse_sql(parser_dialect(d), sql).map_err(|_| "Kova could not parse this statement for preview.")?;
    if parsed.len() != 1 { return Err("Preview supports one UPDATE or DELETE statement."); }
    let (sql, name, updated, deleted) = match parsed.pop() {
        Some(Statement::Update(update)) => {
            let name = target(&update.table)?.clone();
            if update.from.is_some() || update.limit.is_some() || update.or.is_some() {
                return Err("UPDATE with FROM, LIMIT, or a conflict clause requires confirmation without a preview.");
            }
            let mut updated = Vec::new();
            let mut expressions = String::new();
            for (i, assignment) in update.assignments.iter().enumerate() {
                let AssignmentTarget::ColumnName(column) = &assignment.target else {
                    return Err("Tuple assignments require confirmation without a preview.");
                };
                let (_, column) = parts(column, d).ok_or("Kova could not identify the updated column.")?;
                if assignment.value.to_string().eq_ignore_ascii_case("DEFAULT") {
                    return Err("DEFAULT assignments require confirmation without a preview.");
                }
                let expression = assignment.value.to_string();
                if d == Dialect::Mysql && !updated.is_empty() &&
                    Tokenizer::new(parser_dialect(d), &expression).tokenize().map_or(true, |tokens| tokens.iter().any(|token|
                        matches!(token, Token::Word(word) if updated.iter().any(|name: &String| name.eq_ignore_ascii_case(&word.value))))) {
                    return Err("MySQL evaluates dependent assignments in order. This UPDATE requires confirmation without a preview.");
                }
                updated.push(column);
                expressions.push_str(&format!(", ({expression}) AS {}", d.quote(&format!("__kova_new_{i}"))));
            }
            (format!("SELECT *{expressions} FROM {}{}", update.table, where_sql(update.selection.as_ref())), name, updated, false)
        }
        Some(Statement::Delete(delete)) => {
            let FromTable::WithFromKeyword(tables) = delete.from else { return Err("DELETE must have a FROM table."); };
            let [table] = tables.as_slice() else { return Err("Preview supports one target table."); };
            let name = target(table)?.clone();
            if !delete.tables.is_empty() || delete.using.is_some() || !delete.order_by.is_empty() || delete.limit.is_some() {
                return Err("DELETE with USING, ORDER BY, LIMIT, or multiple tables requires confirmation without a preview.");
            }
            (format!("SELECT * FROM {table}{}", where_sql(delete.selection.as_ref())), name, vec![], true)
        }
        _ => return Err("Preview requires an UPDATE or DELETE statement."),
    };
    let (schema, table) = parts(&name, d).ok_or("Kova could not identify the target table.")?;
    Ok(PreviewSql { sql, table, schema, updated, deleted })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn update_and_delete_keep_predicate_and_values() {
        let update = convert(Dialect::Postgres, "UPDATE public.customers AS c SET score = score + 2, state = 'closed;now' WHERE c.id IN (1, 2)").unwrap();
        assert_eq!(update.sql, "SELECT *, (score + 2) AS \"__kova_new_0\", ('closed;now') AS \"__kova_new_1\" FROM public.customers AS c WHERE c.id IN (1, 2)");
        assert_eq!(update.updated, ["score", "state"]);
        let delete = convert(Dialect::Sqlite, "DELETE FROM customers WHERE state = 'it''s open'").unwrap();
        assert!(delete.deleted);
        assert_eq!(delete.sql, "SELECT * FROM customers WHERE state = 'it''s open'");
    }

    #[test]
    fn complex_writes_require_confirmation() {
        assert!(convert(Dialect::Mysql, "UPDATE a JOIN b ON a.id = b.id SET a.score = 1").is_err());
        assert!(convert(Dialect::Mysql, "UPDATE a SET score = 1, value = score").is_err());
        assert!(confirm_write(Dialect::Postgres, "WITH gone AS (DELETE FROM a RETURNING id) SELECT id FROM gone"));
        assert!(!confirm_write(Dialect::Postgres, "WITH tally AS (SELECT 'delete') SELECT * FROM tally"));
    }
}
