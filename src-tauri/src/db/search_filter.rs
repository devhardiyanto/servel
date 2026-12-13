//! Parser pencarian grid. Koma memisahkan grup OR, spasi memisahkan syarat AND.
use super::sql::{ColumnMeta, Dialect, Param, SqlBuf, ValueClass};
use super::types::*;
use time::{Date, Duration, OffsetDateTime};

fn invalid(pos: usize, message: &str) -> DbError {
    DbError::new(DbErrorKind::Sql, format!("Search at character {pos}: {message}"))
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Op {
    Contains, Starts, Ends, Excludes, Eq, Ne, Gt, Ge, Lt, Le, Null, NotNull, Empty,
}

#[derive(Debug)]
pub struct Token {
    pub op: Op,
    pub text: String,
    range: Option<(Date, Date)>,
    database_search: bool,
}

fn month(year: i32, number: u8) -> Option<Date> {
    Date::from_calendar_date(year, number.try_into().ok()?, 1).ok()
}

fn range(text: &str, today: Date) -> Option<(Date, Date)> {
    let year = today.year();
    let m = today.month() as u8;
    let day = |d: Date| Some((d, d.next_day()?));
    match text {
        "TODAY" => day(today),
        "YESTERDAY" => day(today.previous_day()?),
        "THIS WEEK" => {
            let start = today - Duration::days(today.weekday().number_days_from_monday() as i64);
            Some((start, start + Duration::days(7)))
        }
        "LAST MONTH" => Some((if m == 1 { month(year - 1, 12)? } else { month(year, m - 1)? }, month(year, m)?)),
        "THIS YEAR" => Some((month(year, 1)?, month(year + 1, 1)?)),
        _ => {
            let mut parts = text.split('-');
            let y = parts.next()?;
            if y.len() != 4 || !y.bytes().all(|b| b.is_ascii_digit()) { return None; }
            let y = y.parse().ok()?;
            let Some(m) = parts.next() else { return Some((month(y, 1)?, month(y + 1, 1)?)); };
            if m.len() != 2 { return None; }
            let m = m.parse().ok()?;
            let start = month(y, m)?;
            if let Some(d) = parts.next() {
                if d.len() != 2 || parts.next().is_some() { return None; }
                return day(start.replace_day(d.parse().ok()?).ok()?);
            }
            Some((start, if m == 12 { month(y + 1, 1)? } else { month(y, m + 1)? }))
        }
    }
}

pub fn parse(input: &str) -> DbResult<Vec<Vec<Token>>> {
    let today = OffsetDateTime::now_utc().date();
    let mut chars = input.chars().enumerate().peekable();
    let mut groups = Vec::new();
    let mut group = Vec::new();
    let mut count = 0;
    while let Some(&(i, ch)) = chars.peek() {
        if ch.is_whitespace() { chars.next(); continue; }
        if ch == ',' {
            if group.is_empty() { return Err(invalid(i + 1, "Expected a search term.")); }
            groups.push(std::mem::take(&mut group));
            chars.next();
            continue;
        }
        count += 1;
        if count > 64 { return Err(invalid(i + 1, "Use at most 64 terms.")); }
        let mut word = String::new();
        let mut quoted = false;
        let mut literal = false;
        while let Some(&(_, c)) = chars.peek() {
            if !quoted && (c.is_whitespace() || c == ',') { break; }
            chars.next();
            if c == '"' {
                if word.is_empty() { literal = true; }
                quoted = !quoted;
            } else if quoted && c == '\\' && chars.peek().is_some_and(|(_, next)| matches!(next, '"' | '\\')) {
                word.push(chars.next().unwrap().1);
            } else {
                word.push(c);
            }
        }
        if quoted { return Err(invalid(i + 1, "Close the quoted phrase.")); }
        let mut op = Op::Contains;
        if !literal {
            for (symbol, kind) in [(">=", Op::Ge), ("<=", Op::Le), ("!=", Op::Ne), (">", Op::Gt),
                ("<", Op::Lt), ("=", Op::Eq), ("^", Op::Starts), ("$", Op::Ends), ("~", Op::Excludes)] {
                if let Some(rest) = word.strip_prefix(symbol) {
                    op = kind;
                    word = rest.into();
                    break;
                }
            }
        }
        if word.is_empty() { return Err(invalid(i + 1, "Enter a value or use EMPTY.")); }
        let mut upper = word.to_ascii_uppercase();
        if !literal && matches!(upper.as_str(), "NOT" | "THIS" | "LAST") {
            let mut look = chars.clone();
            while look.peek().is_some_and(|(_, c)| c.is_whitespace()) { look.next(); }
            let next: String = std::iter::from_fn(|| look.next_if(|(_, c)| !c.is_whitespace() && *c != ',').map(|(_, c)| c)).collect();
            let phrase = format!("{upper} {}", next.to_ascii_uppercase());
            if matches!(phrase.as_str(), "NOT NULL" | "THIS WEEK" | "LAST MONTH" | "THIS YEAR") {
                chars = look;
                upper = phrase;
                word.push(' ');
                word.push_str(&next);
            }
        }
        if !literal && op == Op::Contains {
            op = match upper.as_str() {
                "NULL" => Op::Null, "NOT NULL" => Op::NotNull, "EMPTY" => Op::Empty, _ => op,
            };
        }
        let dates = if literal { None } else { range(&upper, today) };
        if matches!(op, Op::Gt | Op::Ge | Op::Lt | Op::Le) && dates.is_none() && !numeric(&word) {
            return Err(invalid(i + 1, "Expected a number or date."));
        }
        group.push(Token { op, text: word, range: dates, database_search: false });
    }
    if group.is_empty() { return Err(invalid(input.chars().count().max(1), "Expected a search term.")); }
    groups.push(group);
    Ok(groups)
}

fn numeric(value: &str) -> bool {
    value.parse::<f64>().is_ok_and(f64::is_finite)
}

#[derive(PartialEq)]
enum Kind { Number, Text, Date, Skip }

fn kind(c: &ColumnMeta) -> Kind {
    match c.base.to_ascii_lowercase().as_str() {
        "geometry" | "geography" | "point" | "polygon" | "linestring" | "multipoint" | "multilinestring"
        | "multipolygon" | "geometrycollection" => Kind::Skip,
        "date" | "datetime" | "timestamp" | "timestamptz" | "timestamp with time zone" | "timestamp without time zone" => Kind::Date,
        "numeric" | "decimal" | "number" => Kind::Number,
        _ => match c.class {
            ValueClass::Binary | ValueClass::Bool => Kind::Skip,
            ValueClass::Int | ValueClass::UInt | ValueClass::Float => Kind::Number,
            _ => Kind::Text,
        },
    }
}

impl Token {
    pub fn literal(op: Op, text: String) -> Self { Self { op, text, range: None, database_search: true } }

    pub fn accepts(&self, c: &ColumnMeta) -> bool {
        if matches!(self.op, Op::Null | Op::NotNull) { return kind(c) != Kind::Skip; }
        match kind(c) {
            Kind::Number => numeric(&self.text) && (self.database_search || !matches!(self.op, Op::Starts | Op::Ends | Op::Excludes)),
            Kind::Date => self.range.is_some() && !matches!(self.op, Op::Starts | Op::Ends | Op::Excludes),
            Kind::Text => !matches!(self.op, Op::Gt | Op::Lt | Op::Ge | Op::Le),
            Kind::Skip => false,
        }
    }

    pub fn condition(&self, b: &mut SqlBuf, d: Dialect, c: &ColumnMeta, prefix: &str) {
        let name = format!("{prefix}{}", d.quote(&c.name));
        if matches!(self.op, Op::Null | Op::NotNull) {
            b.raw(&name).raw(if self.op == Op::Null { " IS NULL" } else { " IS NOT NULL" });
            return;
        }
        if kind(c) == Kind::Date {
            let (start, end) = self.range.expect("validated date");
            let bound = |b: &mut SqlBuf, op: &str, date: Date| {
                b.raw(&name).raw(op).param(Param::Text(date.to_string()), Some("date"));
            };
            match self.op {
                Op::Ge => bound(b, " >= ", start),
                Op::Gt => bound(b, " >= ", end),
                Op::Le => bound(b, " < ", end),
                Op::Lt => bound(b, " < ", start),
                _ => {
                    b.raw(if self.op == Op::Ne { "NOT (" } else { "(" });
                    bound(b, " >= ", start);
                    b.raw(" AND ");
                    bound(b, " < ", end);
                    b.raw(")");
                }
            }
        } else if kind(c) == Kind::Number {
            let op = match self.op {
                Op::Gt => " > ", Op::Ge => " >= ", Op::Lt => " < ", Op::Le => " <= ", Op::Ne => " <> ", _ => " = ",
            };
            b.raw(&name).raw(op);
            if d == Dialect::Postgres {
                b.raw("CAST(").param(Param::Text(self.text.clone()), None).raw(" AS numeric)");
            } else {
                b.param(Param::Text(self.text.clone()), None);
            }
        } else {
            if d == Dialect::Postgres { b.raw("CAST(").raw(&name).raw(" AS text)"); }
            else { b.raw(&name); }
            if matches!(self.op, Op::Eq | Op::Ne | Op::Empty) {
                let value = if self.op == Op::Empty { String::new() } else { self.text.clone() };
                b.raw(if self.op == Op::Ne { " <> " } else { " = " }).param(Param::Text(value), None);
            } else {
                let escaped = self.text.replace('!', "!!").replace('%', "!%").replace('_', "!_");
                let pattern = match self.op {
                    Op::Starts => format!("{escaped}%"), Op::Ends => format!("%{escaped}"), _ => format!("%{escaped}%"),
                };
                if self.op == Op::Excludes { b.raw(" NOT"); }
                b.raw(if d == Dialect::Postgres { " ILIKE " } else { " LIKE " })
                    .param(Param::Text(pattern), None).raw(" ESCAPE '!'");
            }
        }
    }
}

pub fn push(b: &mut SqlBuf, d: Dialect, cols: &[ColumnMeta], q: &RowsQuery, prefix: &str) -> DbResult<()> {
    let Some(search) = &q.search else { return Ok(()); };
    let groups = parse(&search.text)?;
    let selected: Vec<_> = cols.iter().filter(|c| {
        if search.columns.is_empty() { kind(c) == Kind::Text } else { search.columns.contains(&c.name) }
    }).collect();
    b.raw(if q.filters.is_empty() { " WHERE (" } else { " AND (" });
    for (i, group) in groups.iter().enumerate() {
        if i > 0 { b.raw(" OR "); }
        b.raw("(");
        for (j, token) in group.iter().enumerate() {
            if j > 0 { b.raw(" AND "); }
            b.raw("(");
            let mut any = false;
            for col in selected.iter().filter(|c| token.accepts(c)) {
                if any { b.raw(" OR "); }
                token.condition(b, d, col, prefix);
                any = true;
            }
            if !any { b.raw("1 = 0"); }
            b.raw(")");
        }
        b.raw(")");
    }
    b.raw(")");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::sql::tests::col;

    #[test]
    fn groups_operators_and_locations() {
        let parsed = parse(r#"^a $b ~c =d !=e >2 >=3 <4 <=5 NULL NOT NULL EMPTY, "a b,c" "^x" "#).unwrap();
        use Op::*;
        assert_eq!(parsed[0].iter().map(|t| t.op).collect::<Vec<_>>(),
            [Starts, Ends, Excludes, Eq, Ne, Gt, Ge, Lt, Le, Null, NotNull, Empty]);
        assert_eq!(parsed[1][0].text, "a b,c");
        assert_eq!(parsed[1][1].op, Contains);
        for (input, pos) in [("é >x", 3), ("a,,b", 3), ("a,", 2), ("^", 1), ("a \"b", 3), (">2026-02-29", 1)] {
            assert!(parse(input).unwrap_err().message.starts_with(&format!("Search at character {pos}:")));
        }
    }

    #[test]
    fn calendar_boundaries() {
        let jan = month(2026, 1).unwrap();
        assert_eq!(range("LAST MONTH", jan), Some((month(2025, 12).unwrap(), jan)));
        for (term, days) in [("TODAY", 1), ("YESTERDAY", 1), ("THIS WEEK", 7), ("THIS YEAR", 365),
            ("2024", 366), ("2024-02", 29), ("2026-12-05", 1), ("2026-12", 31)] {
            let (a, b) = range(term, jan).unwrap();
            assert_eq!((b - a).whole_days(), days);
            assert!(parse(term).unwrap()[0][0].range.is_some());
        }
    }

    #[test]
    fn bound_values_and_column_types() {
        for d in [Dialect::Mysql, Dialect::Sqlite, Dialect::Postgres] {
            let text = col(d, "odd'name", "text", false);
            let num = col(d, "id", "integer", true);
            let date = col(d, "created", "date", false);
            let parsed = parse("a%_!' 12 >=2026-12-01").unwrap();
            let t = &parsed[0];
            assert!(!t[0].accepts(&num) && t[1].accepts(&num) && t[1].accepts(&text));
            assert!(!t[2].accepts(&text) && t[2].accepts(&date));
            assert!(!t[0].accepts(&col(d, "coords", "geometry", false)));
            let mut b = SqlBuf::new(d);
            t[0].condition(&mut b, d, &text, "");
            let stmt = b.finish();
            assert_eq!(stmt.params, vec![Param::Text("%a!%!_!!'%".into())]);
            assert!(!stmt.sql.contains("a%"));
            assert_eq!(stmt.sql.contains("ILIKE"), d == Dialect::Postgres);
        }
    }
}
