//! Pemecah SQL bersama editor dan pembaca skrip. Input diproses per baris.
use super::sql::Dialect;
use super::types::{DbError, DbErrorKind, DbResult, QueryStatement};
use std::io::{BufRead, Read};

pub const MAX_STATEMENT: usize = 8 * 1024 * 1024;

#[derive(Default)]
enum Context {
    #[default]
    Sql,
    Block(u32),
    Quote(u8, bool),
    Dollar(String),
}

fn word(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_' || b >= 128
}

pub struct Splitter {
    dialect: Dialect,
    context: Context,
    delimiter: String,
    pending: String,
    code_line: Option<usize>,
    start: usize,
    line: usize,
    offset: usize,
    prefix: Vec<String>,
    trigger: bool,
    trigger_depth: u32,
    /// SQL Server: isi procedure, function, dan trigger hanya berakhir di `GO`.
    module: bool,
}

impl Splitter {
    pub fn new(dialect: Dialect) -> Self {
        Self {
            dialect, context: Context::Sql, delimiter: ";".into(), pending: String::new(),
            code_line: None, start: 0, line: 1, offset: 0, prefix: vec![],
            trigger: false, trigger_depth: 0, module: false,
        }
    }

    pub fn current_line(&self) -> usize { self.code_line.unwrap_or(self.line) }

    fn flush(&mut self, end: usize) -> Option<QueryStatement> {
        let sql = std::mem::take(&mut self.pending);
        let line = self.code_line.take();
        self.prefix.clear();
        self.trigger = false;
        self.trigger_depth = 0;
        self.module = false;
        let leading = sql.len() - sql.trim_start().len();
        let from = self.start + leading;
        line.map(|line| QueryStatement { sql: sql.trim().into(), from, to: end, line })
    }

    fn append(&mut self, part: &str) -> DbResult<()> {
        if self.pending.len() + part.len() > MAX_STATEMENT {
            return Err(DbError::new(DbErrorKind::Unsupported, format!("A statement near line {} exceeds 8 MB.", self.line)));
        }
        self.pending.push_str(part);
        Ok(())
    }

    pub fn push(&mut self, line: &str) -> DbResult<Vec<QueryStatement>> {
        if self.dialect == Dialect::Mysql && matches!(self.context, Context::Sql) && self.code_line.is_none() {
            let mut parts = line.split_whitespace();
            if parts.next().is_some_and(|s| s.eq_ignore_ascii_case("DELIMITER")) {
                let delimiter = parts.next().filter(|s| s.is_ascii() && s.len() <= 32 && parts.next().is_none())
                    .ok_or_else(|| DbError::new(DbErrorKind::Sql, format!("Invalid DELIMITER at line {}.", self.line)))?;
                self.delimiter = delimiter.into();
                self.pending.clear();
                self.offset += line.len();
                self.start = self.offset;
                self.line += 1;
                return Ok(vec![]);
            }
        }
        if self.dialect == Dialect::Mssql && matches!(self.context, Context::Sql) {
            let mut parts = line.split_whitespace();
            if parts.next().is_some_and(|s| s.eq_ignore_ascii_case("GO")) {
                match parts.next() {
                    Some(n) if n.parse::<u32>().is_ok() => return Err(DbError::new(DbErrorKind::Unsupported, format!("GO with a repeat count is not supported (line {}).", self.line))),
                    Some(n) if !n.starts_with("--") => {}
                    _ => {
                        let statement = self.flush(self.offset);
                        self.offset += line.len();
                        self.start = self.offset;
                        self.line += 1;
                        return Ok(statement.into_iter().collect());
                    }
                }
            }
        }
        let b = line.as_bytes();
        let mut out = Vec::new();
        let mut segment = 0;
        let mut i = 0;
        while i < b.len() {
            let rest = &b[i..];
            match &mut self.context {
                Context::Block(depth) if rest.starts_with(b"*/") => {
                    *depth -= 1;
                    if *depth == 0 { self.context = Context::Sql; }
                    i += 2;
                }
                Context::Block(depth) if rest.starts_with(b"/*") && self.dialect == Dialect::Postgres => {
                    *depth += 1;
                    i += 2;
                }
                Context::Quote(_, true) if b[i] == b'\\' => i = (i + 2).min(b.len()),
                Context::Quote(q, _) if *q == b[i] => {
                    i += 1;
                    if b.get(i) == Some(q) && *q != b']' { i += 1; } else { self.context = Context::Sql; }
                }
                Context::Dollar(tag) if rest.starts_with(tag.as_bytes()) => {
                    i += tag.len();
                    self.context = Context::Sql;
                }
                Context::Sql if rest.starts_with(self.delimiter.as_bytes()) && self.trigger_depth == 0 && !self.module => {
                    self.append(&line[segment..i])?;
                    i += self.delimiter.len();
                    if let Some(statement) = self.flush(self.offset + i) { out.push(statement); }
                    self.start = self.offset + i;
                    segment = i;
                }
                Context::Sql if rest.starts_with(b"--") && (self.dialect != Dialect::Mysql || rest.get(2).is_none_or(u8::is_ascii_whitespace))
                    || self.dialect == Dialect::Mysql && b[i] == b'#' => break,
                Context::Sql if rest.starts_with(b"/*") => {
                    if self.dialect == Dialect::Mysql && (rest.starts_with(b"/*!") || rest.starts_with(b"/*M!")) {
                        self.code_line.get_or_insert(self.line);
                    }
                    self.context = Context::Block(1);
                    i += 2;
                }
                Context::Sql if matches!(b[i], b'\'' | b'"' | b'`') || matches!(self.dialect, Dialect::Sqlite | Dialect::Mssql) && b[i] == b'[' => {
                    let pg_escape = self.dialect == Dialect::Postgres && b[i] == b'\'' && i > 0
                        && matches!(b[i - 1], b'e' | b'E') && (i == 1 || !word(b[i - 2]));
                    self.context = Context::Quote(if b[i] == b'[' { b']' } else { b[i] }, pg_escape || self.dialect == Dialect::Mysql);
                    self.code_line.get_or_insert(self.line);
                    i += 1;
                }
                Context::Sql if self.dialect == Dialect::Postgres && b[i] == b'$' && (i == 0 || !word(b[i - 1]) && b[i - 1] != b'$') && dollar_tag(rest).is_some() => {
                    let n = dollar_tag(rest).unwrap_or(0);
                    self.context = Context::Dollar(line[i..i + n].into());
                    self.code_line.get_or_insert(self.line);
                    i += n;
                }
                Context::Sql if self.dialect == Dialect::Sqlite && word(b[i]) => {
                    let end = i + rest.iter().position(|b| !word(*b)).unwrap_or(rest.len());
                    let token = line[i..end].to_ascii_uppercase();
                    if self.prefix.len() < 3 {
                        self.prefix.push(token.clone());
                        self.trigger |= matches!(self.prefix.iter().map(String::as_str).collect::<Vec<_>>().as_slice(),
                            ["CREATE", "TRIGGER"] | ["CREATE", "TEMP" | "TEMPORARY", "TRIGGER"]);
                    }
                    if self.trigger {
                        if token == "BEGIN" || token == "CASE" && self.trigger_depth > 0 { self.trigger_depth += 1; }
                        if token == "END" { self.trigger_depth = self.trigger_depth.saturating_sub(1); }
                    }
                    self.code_line.get_or_insert(self.line);
                    i = end;
                }
                Context::Sql if self.dialect == Dialect::Mssql && self.prefix.len() < 4 && word(b[i]) => {
                    let end = i + rest.iter().position(|b| !word(*b)).unwrap_or(rest.len());
                    self.prefix.push(line[i..end].to_ascii_uppercase());
                    self.module |= matches!(self.prefix.iter().map(String::as_str).collect::<Vec<_>>().as_slice(),
                        ["CREATE" | "ALTER", "PROC" | "PROCEDURE" | "FUNCTION" | "TRIGGER"] | ["CREATE", "OR", "ALTER", "PROC" | "PROCEDURE" | "FUNCTION" | "TRIGGER"]);
                    self.code_line.get_or_insert(self.line);
                    i = end;
                }
                Context::Sql => {
                    if !b[i].is_ascii_whitespace() { self.code_line.get_or_insert(self.line); }
                    i += 1;
                }
                _ => i += 1,
            }
        }
        self.append(&line[segment..])?;
        self.offset += line.len();
        self.line += usize::from(line.ends_with('\n'));
        Ok(out)
    }

    pub fn finish(mut self) -> DbResult<Option<QueryStatement>> {
        if !matches!(self.context, Context::Sql) || self.trigger_depth != 0 {
            return Err(DbError::new(DbErrorKind::Sql, format!("Unterminated SQL near line {}.", self.line)));
        }
        Ok(self.flush(self.offset))
    }
}

fn dollar_tag(bytes: &[u8]) -> Option<usize> {
    if bytes.get(1) == Some(&b'$') { return Some(2); }
    if !bytes.get(1).is_some_and(|b| b.is_ascii_alphabetic() || *b == b'_') { return None; }
    let n = 1 + bytes[1..].iter().position(|b| !word(*b))?;
    (bytes[n] == b'$').then_some(n + 1)
}

pub fn split(sql: &str, dialect: Dialect) -> DbResult<Vec<QueryStatement>> {
    let mut splitter = Splitter::new(dialect);
    let mut statements = Vec::new();
    for line in sql.split_inclusive('\n') {
        statements.extend(splitter.push(line)?);
    }
    statements.extend(splitter.finish()?);
    Ok(statements)
}

pub fn read_line(reader: &mut impl BufRead, line: &mut String) -> DbResult<usize> {
    line.clear();
    let n = reader.take(MAX_STATEMENT as u64 + 1).read_line(line)
        .map_err(|e| DbError::new(DbErrorKind::Other, "Could not read the SQL file as UTF-8.").with_detail(e.to_string()))?;
    if n > MAX_STATEMENT {
        return Err(DbError::new(DbErrorKind::Unsupported, "A line in the SQL file exceeds 8 MB."));
    }
    Ok(n)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn postgres_strings_and_comments() {
        let sql = "/* a /* ; */ b */ SELECT E'a\\';b', 'it''s;', $$x;y$$, $tag$m;n$tag$;\n-- ;\nSELECT 2;";
        let s = split(sql, Dialect::Postgres).unwrap();
        assert_eq!(s.len(), 2);
        assert!(s[0].sql.ends_with("$tag$"));
        assert_eq!(s[1].sql, "-- ;\nSELECT 2");
        assert_eq!(s[1].line, 3);
        assert_eq!(&sql[s[1].from..s[1].to], "-- ;\nSELECT 2;");
    }

    #[test]
    fn mysql_delimiter_and_comments() {
        let sql = "# header\nDELIMITER $$\nCREATE PROCEDURE p() BEGIN SELECT ';'; END$$\nDELIMITER ;\nSELECT `a;b`;";
        let s = split(sql, Dialect::Mysql).unwrap();
        assert_eq!(s.len(), 2);
        assert!(s[0].sql.ends_with("END"));
        assert_eq!(s[0].line, 3);
        assert_eq!(s[1].sql, "SELECT `a;b`");
    }

    #[test]
    fn mssql_batches_end_at_go() {
        let sql = "CREATE TABLE a (go int); SELECT 1\nGO\nCREATE OR ALTER PROC p AS BEGIN SELECT 1; SELECT 'x\nGO\n'; END;\ngo -- done\nSELECT 2;\nSELECT\n  go FROM a\n";
        let s = split(sql, Dialect::Mssql).unwrap();
        let text: Vec<_> = s.iter().map(|s| s.sql.as_str()).collect();
        assert_eq!(text, ["CREATE TABLE a (go int)", "SELECT 1", "CREATE OR ALTER PROC p AS BEGIN SELECT 1; SELECT 'x\nGO\n'; END;", "SELECT 2", "SELECT\n  go FROM a"]);
        assert_eq!((s[2].line, s[3].line), (3, 7));
        assert_eq!(&sql[s[3].from..s[3].to], "SELECT 2;");
        assert!(split("SELECT 1\nGO 5\n", Dialect::Mssql).is_err());
    }

    #[test]
    fn sqlite_trigger() {
        let s = split("CREATE TRIGGER t AFTER INSERT ON a BEGIN INSERT INTO b VALUES (CASE WHEN 1 THEN 2 END); DELETE FROM c; END; SELECT 2;", Dialect::Sqlite).unwrap();
        assert_eq!(s.len(), 2);
        assert!(s[0].sql.ends_with("END"));
        assert!(split("SELECT 'unfinished", Dialect::Sqlite).is_err());
        assert!(split("-- comment\n;", Dialect::Sqlite).unwrap().is_empty());
    }
}
