use super::Dialect;

pub fn leading_sql(mut sql: &str) -> &str {
    loop {
        sql = sql.trim_start();
        if let Some(rest) = sql.strip_prefix("--") {
            sql = rest.split_once('\n').map_or("", |(_, rest)| rest);
        } else if sql.starts_with("/*") && !sql.starts_with("/*!") && !sql.starts_with("/*M!") {
            let mut depth = 1;
            let mut end = None;
            let mut i = 2;
            while i + 1 < sql.len() {
                match &sql.as_bytes()[i..i + 2] {
                    b"/*" => depth += 1,
                    b"*/" => {
                        depth -= 1;
                        if depth == 0 { end = Some(i + 2); break; }
                    }
                    _ => { i += 1; continue; }
                }
                i += 2;
            }
            if let Some(end) = end { sql = &sql[end..]; } else { return sql; }
        } else {
            return sql;
        }
    }
}

pub fn keyword(sql: &str) -> String {
    leading_sql(sql).split(|c: char| !c.is_ascii_alphanumeric() && c != '_').next().unwrap_or("").to_ascii_uppercase()
}

pub fn read_candidate(dialect: Dialect, sql: &str) -> bool {
    use sqlparser::tokenizer::{Token, Tokenizer};
    let first = keyword(sql);
    if !matches!(first.as_str(), "SELECT" | "WITH") ||
        dialect == Dialect::Mysql && (sql.contains("/*!") || sql.contains("/*M!")) {
        return false;
    }
    Tokenizer::new(crate::db::query_preview::parser_dialect(dialect), sql).tokenize().is_ok_and(|tokens| {
        !tokens.iter().any(|token| match token {
            Token::Word(w) => {
                let word = w.value.to_ascii_uppercase();
                matches!(word.as_str(), "LOAD_FILE" | "LOAD_EXTENSION" | "GET_LOCK" | "RELEASE_LOCK" | "RELEASE_ALL_LOCKS") ||
                    w.quote_style.is_none() && (matches!(word.as_str(), "INTO" | "OUTFILE" | "DUMPFILE") ||
                        first == "WITH" && matches!(word.as_str(), "INSERT" | "UPDATE" | "DELETE" | "MERGE" | "REPLACE" | "CALL"))
            }
            _ => false,
        })
    })
}
