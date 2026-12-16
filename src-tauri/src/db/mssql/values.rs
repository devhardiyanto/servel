//! Nilai SQL Server: baris tiberius ke `Param`, parameter ke query, galat.

use crate::db::errors::{classify, message};
use crate::db::sql::Param;
use crate::db::types::*;
use tiberius::{ColumnData, FromSql, Query};

/// Galat tiberius ke DbError. Login gagal (18456) dan enkripsi wajib dibedakan.
pub fn error(e: tiberius::error::Error) -> DbError {
    let detail = e.to_string();
    let kind = match &e {
        tiberius::error::Error::Server(t) if t.code() == 18456 => DbErrorKind::Auth,
        tiberius::error::Error::Server(t) if t.code() == 4060 => DbErrorKind::NotFound,
        tiberius::error::Error::Server(_) => DbErrorKind::Sql,
        tiberius::error::Error::Io { .. } => DbErrorKind::Network,
        tiberius::error::Error::Tls(_) => DbErrorKind::Tls,
        _ => classify(&detail),
    };
    let msg = match (&e, kind) {
        (tiberius::error::Error::Server(t), DbErrorKind::Sql) => t.message().to_string(),
        (_, DbErrorKind::Tls) => "This SQL Server requires an encrypted connection. Kova does not support TLS for SQL Server yet; use an SSH tunnel or allow unencrypted connections.".into(),
        _ => message(kind).to_string(),
    };
    DbError::new(kind, msg).with_detail(detail)
}

pub fn io(e: std::io::Error) -> DbError {
    let mut err = crate::db::errors::from_detail(e.to_string());
    if err.kind == DbErrorKind::Other {
        err.kind = DbErrorKind::Network;
        err.message = message(DbErrorKind::Network).into();
    }
    err
}

/// Parameter `Param` ke query tiberius (`@P1`, `@P2`, ...).
pub fn bind<'a>(q: &mut Query<'a>, params: &'a [Param]) {
    for p in params {
        match p {
            Param::Null => q.bind(Option::<String>::None),
            Param::Int(n) => q.bind(*n),
            Param::Float(f) => q.bind(*f),
            Param::Bool(b) => q.bind(*b),
            Param::Text(s) => q.bind(s.as_str()),
            Param::Bytes(b) => q.bind(b.as_slice()),
        }
    }
}

fn time_text<T: for<'b> FromSql<'b> + ToString>(data: &ColumnData<'static>) -> Option<Param> {
    T::from_sql(data).ok().flatten().map(|v| Param::Text(v.to_string()))
}

/// Satu sel. NULL = None.
pub fn value(data: &ColumnData<'static>) -> Option<Param> {
    use ColumnData as C;
    match data {
        C::U8(v) => v.map(|n| Param::Int(n as i64)),
        C::I16(v) => v.map(|n| Param::Int(n as i64)),
        C::I32(v) => v.map(|n| Param::Int(n as i64)),
        C::I64(v) => v.map(Param::Int),
        C::F32(v) => v.map(|n| Param::Float(n as f64)),
        C::F64(v) => v.map(Param::Float),
        C::Bit(v) => v.map(Param::Bool),
        C::String(v) => v.as_ref().map(|s| Param::Text(s.to_string())),
        C::Guid(v) => v.map(|g| Param::Text(g.to_string().to_uppercase())),
        C::Binary(v) => v.as_ref().map(|b| Param::Bytes(b.to_vec())),
        C::Numeric(v) => v.map(|n| Param::Text(n.to_string())),
        C::Xml(v) => v.as_ref().map(|x| Param::Text(x.to_string())),
        C::DateTime(_) | C::SmallDateTime(_) | C::DateTime2(_) => time_text::<time::PrimitiveDateTime>(data),
        C::Date(_) => time_text::<time::Date>(data),
        C::Time(_) => time_text::<time::Time>(data),
        C::DateTimeOffset(_) => time_text::<time::OffsetDateTime>(data),
    }
}

/// `Microsoft SQL Server 2022 (RTM) - 16.0.1000.6 ...` menjadi `SQL Server 2022`.
pub fn version_label(raw: &str) -> String {
    let first = raw.lines().next().unwrap_or(raw).trim();
    let name = first.split(" (").next().unwrap_or(first).split(" - ").next().unwrap_or(first).trim();
    name.strip_prefix("Microsoft ").unwrap_or(name).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_label_keeps_the_product_name() {
        assert_eq!(version_label("Microsoft SQL Server 2022 (RTM-CU12) (KB5033663) - 16.0.4115.5 (X64)\n\tMar  4 2024"), "SQL Server 2022");
        assert_eq!(version_label("Microsoft Azure SQL Edge Developer (RTM) - 15.0.2000.1574"), "Azure SQL Edge Developer");
    }

    #[test]
    fn cells_keep_their_kind() {
        assert_eq!(value(&ColumnData::I32(Some(7))), Some(Param::Int(7)));
        assert_eq!(value(&ColumnData::Bit(None)), None);
        assert_eq!(value(&ColumnData::String(Some("x".into()))), Some(Param::Text("x".into())));
    }
}
