use crate::db::{sql::{float, ColumnMeta, Dialect, Param, ValueClass}, types::{ImportOptions, NonFinite}};

pub fn decimal(value: &str, format: &str) -> Result<String, &'static str> {
    let (decimal, group) = match format {
        "dot" => ('.', ','),
        "comma" => (',', '.'),
        _ => return Err("Choose a decimal format."),
    };
    let (sign, rest) = match value.as_bytes().first() {
        Some(b'-') => ("-", &value[1..]),
        Some(b'+') => ("", &value[1..]),
        _ => ("", value),
    };
    let (whole, fraction) = rest
        .split_once(decimal)
        .map(|(w, f)| (w, Some(f)))
        .unwrap_or((rest, None));
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    if whole.contains(group) {
        let mut parts = whole.split(group);
        if !parts.next().is_some_and(|p| p.len() <= 3 && digits(p))
            || !parts.all(|p| p.len() == 3 && digits(p))
        {
            return Err("Invalid thousands grouping for this decimal format.");
        }
    } else if !digits(whole) && !(whole.is_empty() && fraction.is_some()) {
        return Err("Expected a number in the selected decimal format.");
    }
    if fraction.is_some_and(|f| !digits(f)) {
        return Err("Expected digits after the decimal separator.");
    }
    let w = if whole.is_empty() {
        "0".into()
    } else {
        whole.replace(group, "")
    };
    Ok(match fraction {
        Some(f) => format!("{sign}{w}.{f}"),
        None => format!("{sign}{w}"),
    })
}

pub fn date(value: &str, format: &str) -> Result<String, &'static str> {
    let parts: Vec<_> = value
        .split(if format == "iso" { '-' } else { '/' })
        .collect();
    let [a, b, c] = parts.as_slice() else {
        return Err("Expected a date in the selected format.");
    };
    let (year, month, day) = match format {
        "iso" => (*a, *b, *c),
        "dmy" => (*c, *b, *a),
        "mdy" => (*c, *a, *b),
        _ => return Err("Choose a date format."),
    };
    if year.len() != 4 {
        return Err("Use a four-digit year.");
    }
    let year = year.parse::<i32>().map_err(|_| "Invalid year.")?;
    let month = month
        .parse::<u8>()
        .ok()
        .and_then(|m| time::Month::try_from(m).ok())
        .ok_or("Invalid month.")?;
    let day = day.parse::<u8>().map_err(|_| "Invalid day.")?;
    let parsed =
        time::Date::from_calendar_date(year, month, day).map_err(|_| "Invalid calendar date.")?;
    Ok(format!(
        "{:04}-{:02}-{:02}",
        parsed.year(),
        u8::from(parsed.month()),
        parsed.day()
    ))
}

fn normalized_time(s: &str) -> Result<&str, &'static str> {
    let parts = s.split(':').collect::<Vec<_>>();
    let [h, m, sec] = parts.as_slice() else {
        return Err("Expected a time in HH:MM:SS form.");
    };
    let valid =
        |value: &str, max: u8| value.len() == 2 && value.parse::<u8>().is_ok_and(|v| v <= max);
    if !valid(h, 23) || !valid(m, 59) || !valid(sec, 59) {
        return Err("Invalid time.");
    }
    Ok(s)
}

pub(super) fn convert(
    d: Dialect,
    c: &ColumnMeta,
    value: &str,
    opt: &ImportOptions,
) -> Result<Option<Param>, &'static str> {
    let s = value.trim();
    if s.is_empty() {
        return if c.nullable {
            Ok(None)
        } else {
            Err("This column does not allow an empty value.")
        };
    }
    let ty = c.base.to_ascii_lowercase();
    let value = match c.class {
        ValueClass::Int => Param::Int(
            decimal(s, &opt.decimal_format)?
                .parse()
                .map_err(|_| "Expected an integer in range.")?,
        ),
        ValueClass::UInt => {
            let n = decimal(s, &opt.decimal_format)?
                .parse::<u64>()
                .map_err(|_| "Expected an unsigned integer in range.")?;
            i64::try_from(n)
                .map(Param::Int)
                .unwrap_or_else(|_| Param::Text(n.to_string()))
        }
        ValueClass::Float => {
            if let Some(n) = NonFinite::parse(s) {
                float::check(d, n.value())?;
                return Ok(Some(Param::Float(n.value())));
            }
            let n = decimal(s, &opt.decimal_format)?
                .parse::<f64>()
                .map_err(|_| "Expected a decimal number.")?;
            if !n.is_finite() {
                return Err("Expected a finite decimal number.");
            }
            Param::Float(n)
        }
        ValueClass::Bool => Param::Bool(match s.to_ascii_lowercase().as_str() {
            "true" | "t" | "1" | "yes" => true,
            "false" | "f" | "0" | "no" => false,
            _ => return Err("Expected a boolean value."),
        }),
        ValueClass::Binary => {
            let data = s
                .strip_prefix("0x")
                .ok_or("Use 0x followed by hexadecimal digits for binary values.")?;
            Param::Bytes(hex::decode(data).map_err(|_| "Invalid hexadecimal value.")?)
        }
        _ if matches!(ty.as_str(), "decimal" | "numeric" | "money" | "smallmoney") => {
            Param::Text(decimal(s, &opt.decimal_format)?)
        }
        _ if ty == "date" => Param::Text(date(s, &opt.date_format)?),
        _ if ty == "time" => Param::Text(normalized_time(s)?.into()),
        _ if matches!(ty.as_str(), "datetime" | "datetime2" | "smalldatetime" | "timestamp" | "timestamptz") => {
            let (day, clock) = s.split_once(['T', ' ']).unwrap_or((s, "00:00:00"));
            Param::Text(format!(
                "{} {}",
                date(day, &opt.date_format)?,
                normalized_time(clock)?
            ))
        }
        _ if matches!(ty.as_str(), "json" | "jsonb") => {
            serde_json::from_str::<serde_json::Value>(s).map_err(|_| "Expected valid JSON.")?;
            Param::Text(value.into())
        }
        _ if ty == "enum" => {
            use sqlparser::tokenizer::{Token, Tokenizer};
            let tokens = Tokenizer::new(&sqlparser::dialect::MySqlDialect {}, &c.full_type)
                .tokenize()
                .map_err(|_| "Invalid enum definition.")?;
            if !tokens
                .iter()
                .any(|token| matches!(token,Token::SingleQuotedString(item) if item==value))
            {
                return Err("This value is not in the enum.");
            }
            Param::Text(value.into())
        }
        _ => {
            if let Some(max) = c
                .full_type
                .split_once('(')
                .and_then(|(_, n)| n.trim_end_matches(')').parse::<usize>().ok())
            {
                if matches!(ty.as_str(), "varchar" | "char" | "bpchar" | "nvarchar" | "nchar")
                    && value.chars().count() > max
                {
                    return Err("This value exceeds the column length.");
                }
            }
            Param::Text(value.into())
        }
    };
    Ok(Some(value))
}
