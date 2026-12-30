//! Infinity, -Infinity, dan NaN. JSON tidak punya nilai ini (serde menulisnya sebagai
//! null), jadi semua jalur ke UI, file hasil query, dan SQL melewati berkas ini.

use super::{ColumnMeta, Dialect, ValueClass};
use crate::db::types::NonFinite;

/// Teks untuk CSV, JSON, dan panel sel. Dibaca kembali oleh `NonFinite::parse` dan PostgreSQL.
pub fn text(f: f64) -> String {
    NonFinite::of(f).map_or_else(|| f.to_string(), |n| n.text().to_string())
}

/// Boleh ditulis atau dibandingkan di dialek ini? Menolak lebih baik daripada database
/// mengubahnya diam-diam: SQLite menyimpan NaN sebagai NULL, MySQL membaca teksnya sebagai 0.
pub fn check(d: Dialect, f: f64) -> Result<(), &'static str> {
    match (d, NonFinite::of(f)) {
        (_, None) | (Dialect::Postgres, _) => Ok(()),
        (Dialect::Sqlite, Some(NonFinite::NaN)) => Err("SQLite stores NaN as NULL. Use a number or NULL."),
        (Dialect::Sqlite, _) => Ok(()),
        (Dialect::Mysql | Dialect::Mssql, _) => Err("MySQL and SQL Server do not support Infinity or NaN. Use a number or NULL."),
    }
}

/// Literal SQL untuk nilai yang bukan angka biasa.
pub fn literal(d: Dialect, n: NonFinite) -> String {
    match (d, n) {
        // Teks 'Infinity' disimpan SQLite sebagai TEXT, juga di kolom REAL.
        (Dialect::Sqlite, NonFinite::Infinity) => "9e999".into(),
        (Dialect::Sqlite, NonFinite::NegInfinity) => "-9e999".into(),
        (Dialect::Sqlite, NonFinite::NaN) => "NULL".into(),
        _ => format!("'{}'", n.text()),
    }
}

/// Afinitas TEXT di SQLite: angka yang ditulis ke sana menjadi teks.
fn text_affinity(d: Dialect, col: &ColumnMeta) -> bool {
    let base = col.base.to_ascii_lowercase();
    d == Dialect::Sqlite && col.class == ValueClass::Text && ["char", "clob", "text"].iter().any(|t| base.contains(t))
}

/// `numeric`, `decimal`, dan variasinya, yang kelas nilainya teks. Dicocokkan per kata:
/// `enum` juga memuat "num", dan `DECIMAL TEXT` di SQLite adalah teks.
fn is_decimal(d: Dialect, col: &ColumnMeta) -> bool {
    let base = col.base.to_ascii_lowercase();
    let mut words = base.split(|c: char| !c.is_ascii_alphanumeric() && c != '_');
    words.any(|w| matches!(w, "numeric" | "decimal") || d == Dialect::Sqlite && matches!(w, "number" | "dec")) && !text_affinity(d, col)
}

/// Nilai filter sebagai float, atau `None` bila tetap teks. `special`: pengguna memilih
/// angkanya, bukan teks yang sama. Hanya SQLite yang bisa menyimpan keduanya di satu kolom.
pub fn filter_value(d: Dialect, col: &ColumnMeta, value: &str, special: bool) -> Option<f64> {
    use ValueClass::{Float, Int, UInt};
    let numeric = match d {
        Dialect::Sqlite => special && !text_affinity(d, col),
        Dialect::Postgres => col.class == Float,
        // Ditolak `check`: MySQL membandingkan teksnya sebagai 0.
        Dialect::Mysql | Dialect::Mssql => matches!(col.class, Float | Int | UInt) || is_decimal(d, col),
    };
    if numeric { NonFinite::parse(value).map(NonFinite::value) } else { None }
}

/// Teks dari file import. CSV tidak menyimpan tipe, jadi di kolom pecahan selalu angka.
pub fn import_value(d: Dialect, col: &ColumnMeta, text: &str) -> Result<Option<f64>, &'static str> {
    let Some(n) = NonFinite::parse(text).filter(|_| col.class == ValueClass::Float || is_decimal(d, col)) else { return Ok(None) };
    check(d, n.value())?;
    if d == Dialect::Postgres && n != NonFinite::NaN && is_decimal(d, col) && col.full_type.contains('(') {
        return Err("A numeric column with a precision cannot store Infinity. Use a number or NULL.");
    }
    Ok(Some(n.value()))
}

/// Untuk `Param` di file hasil query.
pub mod json {
    use super::NonFinite;
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Stored {
        Number(f64),
        Special(NonFinite),
    }

    pub fn serialize<S: Serializer>(f: &f64, s: S) -> Result<S::Ok, S::Error> {
        match NonFinite::of(*f) {
            Some(n) => n.serialize(s),
            None => s.serialize_f64(*f),
        }
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<f64, D::Error> {
        Ok(match Stored::deserialize(d)? {
            Stored::Number(f) => f,
            Stored::Special(n) => n.value(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::{session::to_cell, sql::{cell_param, render_literal, Param}, types::CellValue};

    const ALL: [Dialect; 4] = [Dialect::Mysql, Dialect::Postgres, Dialect::Sqlite, Dialect::Mssql];

    #[test]
    fn cells_keep_every_value_apart_through_json() {
        let cases = [
            (None, "null"),
            (Some(Param::Float(f64::INFINITY)), r#"{"float":"Infinity"}"#),
            (Some(Param::Float(f64::NEG_INFINITY)), r#"{"float":"-Infinity"}"#),
            (Some(Param::Float(f64::NAN)), r#"{"float":"NaN"}"#),
            (Some(Param::Float(1.5)), "1.5"),
            (Some(Param::Text("Infinity".into())), r#""Infinity""#),
            (Some(Param::Text("NaN".into())), r#""NaN""#),
        ];
        for (param, json) in cases {
            let cell = to_cell(param.clone(), true);
            assert_eq!(serde_json::to_string(&cell).unwrap(), json);
            let back: CellValue = serde_json::from_str(json).unwrap();
            assert_eq!(back, cell);
            // NaN tidak sama dengan dirinya, jadi bandingkan teksnya.
            assert_eq!(format!("{:?}", cell_param(&back).unwrap()), format!("{param:?}"));
        }
        assert!(serde_json::from_str::<CellValue>(r#"{"float":"huge"}"#).is_err());
    }

    #[test]
    fn stored_rows_keep_non_finite_values() {
        let row = vec![Some(Param::Float(f64::NEG_INFINITY)), Some(Param::Float(f64::NAN)), Some(Param::Float(2.0)), None];
        let text = serde_json::to_string(&row).unwrap();
        let back: Vec<Option<Param>> = serde_json::from_str(&text).unwrap();
        assert_eq!(format!("{back:?}"), format!("{row:?}"));
    }

    #[test]
    fn only_dialects_that_keep_the_value_accept_it() {
        for d in ALL {
            assert!(check(d, 1.5).is_ok());
            assert_eq!(check(d, f64::INFINITY).is_ok(), matches!(d, Dialect::Postgres | Dialect::Sqlite));
            assert_eq!(check(d, f64::NAN).is_ok(), d == Dialect::Postgres);
        }
        let lit = |d, f| render_literal(d, &Param::Float(f));
        assert_eq!(lit(Dialect::Sqlite, f64::INFINITY), "9e999");
        assert_eq!(lit(Dialect::Sqlite, f64::NEG_INFINITY), "-9e999");
        assert_eq!(lit(Dialect::Postgres, f64::NEG_INFINITY), "'-Infinity'");
        assert_eq!(lit(Dialect::Postgres, f64::NAN), "'NaN'");
        assert_eq!(lit(Dialect::Mssql, f64::INFINITY), "'Infinity'");
    }

    fn col(d: Dialect, full: &str) -> ColumnMeta {
        let base = full.split('(').next().unwrap().trim().to_ascii_lowercase();
        ColumnMeta { name: "v".into(), full_type: full.into(), class: crate::db::sql::classify_type(d, &base, full), base, nullable: true, primary_key: false, auto_increment: false, default: None }
    }

    /// CR-147-04: `enum` memuat "num", dan `DECIMAL TEXT` di SQLite adalah teks.
    #[test]
    fn only_real_number_columns_read_the_text_as_a_number() {
        use Dialect::*;
        for (d, ty) in [(Mysql, "enum('NaN','Infinity')"), (Mysql, "varchar(20)"), (Postgres, "order_num"), (Postgres, "text"), (Mssql, "nvarchar(20)"),
            (Sqlite, "DECIMAL TEXT"), (Sqlite, "NUMERIC VARCHAR(9)"), (Sqlite, "ENUM('NaN')"), (Sqlite, "TEXT"), (Sqlite, "DATETIME")] {
            assert_eq!(import_value(d, &col(d, ty), "Infinity"), Ok(None), "{d:?} {ty}");
            if d != Sqlite || !matches!(ty, "ENUM('NaN')" | "DATETIME") {
                assert_eq!(filter_value(d, &col(d, ty), "Infinity", true), None, "{d:?} {ty}");
            }
        }
        for (d, ty) in [(Postgres, "numeric"), (Postgres, "double precision"), (Sqlite, "DECIMAL(10,2)"), (Sqlite, "NUMBER"), (Sqlite, "DEC(4)"), (Sqlite, "REAL")] {
            assert_eq!(import_value(d, &col(d, ty), "Infinity"), Ok(Some(f64::INFINITY)), "{d:?} {ty}");
        }
        for (d, ty) in [(Mysql, "decimal(10,2)"), (Mysql, "double"), (Mssql, "numeric(9,2)"), (Mssql, "float")] {
            assert!(import_value(d, &col(d, ty), "Infinity").is_err(), "{d:?} {ty}");
            assert_eq!(filter_value(d, &col(d, ty), "Infinity", false), Some(f64::INFINITY), "{d:?} {ty}");
        }
    }

    #[test]
    fn typed_text_is_recognised() {
        for t in ["inf", "Infinity", "+INF", " infinity "] {
            assert_eq!(NonFinite::parse(t), Some(NonFinite::Infinity), "{t}");
        }
        assert_eq!(NonFinite::parse("-inf"), Some(NonFinite::NegInfinity));
        assert_eq!(NonFinite::parse("nan"), Some(NonFinite::NaN));
        for t in ["", "-nan", "info", "1e999", "--inf"] {
            assert_eq!(NonFinite::parse(t), None, "{t}");
        }
    }
}
