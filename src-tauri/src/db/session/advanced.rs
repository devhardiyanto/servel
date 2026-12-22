//! Opsi lanjutan koneksi (KD-C10): batas waktu, charset, dan perintah awal.

use super::STEP_TIMEOUT;
use crate::db::query::keyword;
use crate::db::sql::Dialect;
use crate::db::types::*;
use sqlparser::tokenizer::{Token, Tokenizer};
use std::time::Duration;

const MAX_STATEMENTS: usize = 20;

/// PRAGMA yang hanya berlaku untuk koneksi ini. Yang menulis ke file database
/// (`user_version`, `journal_mode`, ...) ditolak.
const SESSION_PRAGMAS: [&str; 11] = [
    "automatic_index", "busy_timeout", "cache_size", "case_sensitive_like", "foreign_keys", "mmap_size",
    "query_only", "recursive_triggers", "synchronous", "temp_store", "threads",
];

fn invalid(message: impl Into<String>) -> DbError {
    DbError::new(DbErrorKind::Unsupported, message)
}

/// Batas tiap langkah sambungan.
pub fn timeout(conn: &Connection) -> Duration {
    conn.advanced.as_ref().and_then(|a| a.timeout_secs).map_or(STEP_TIMEOUT, |s| Duration::from_secs(s.clamp(1, 300).into()))
}

pub fn charset(conn: &Connection) -> DbResult<&'static str> {
    match conn.advanced.as_ref().and_then(|a| a.charset.as_deref()).map(str::trim) {
        None | Some("" | "utf8mb4") => Ok("utf8mb4"),
        Some("utf8") => Ok("utf8"),
        Some(_) => Err(invalid("Choose utf8mb4 or utf8 as the character set.")),
    }
}

fn session_only(dialect: Dialect, sql: &str) -> bool {
    let first = keyword(sql);
    if dialect == Dialect::Sqlite {
        let rest = sql.trim_start().get("PRAGMA".len()..).unwrap_or("").trim_start().to_ascii_lowercase();
        let name = rest.split(|c: char| !c.is_ascii_alphanumeric() && c != '_').next().unwrap_or("");
        return first == "PRAGMA" && SESSION_PRAGMAS.contains(&name);
    }
    if first != "SET" || sql.contains("/*!") || sql.contains("/*M!") {
        return false;
    }
    Tokenizer::new(crate::db::query_preview::parser_dialect(dialect), sql).tokenize().is_ok_and(|tokens| {
        !tokens.iter().any(|t| matches!(t, Token::Word(w) if matches!(
            w.value.trim_start_matches('@').to_ascii_uppercase().as_str(),
            "GLOBAL" | "PERSIST" | "PERSIST_ONLY" | "PASSWORD"
        )))
    })
}

/// Perintah awal yang sudah dipecah. Hanya pengaturan sesi, supaya koneksi
/// production yang terkunci tidak bisa menulis lewat jalur ini.
pub fn init_statements(conn: &Connection) -> DbResult<Vec<String>> {
    let Some(sql) = conn.advanced.as_ref().and_then(|a| a.init_sql.as_deref()).filter(|s| !s.trim().is_empty()) else {
        return Ok(vec![]);
    };
    let Some(dialect) = Dialect::of(conn.kind) else {
        return Err(invalid("Startup commands are only available for SQL connections."));
    };
    let list = crate::db::query_script::split(sql, dialect)?;
    if list.len() > MAX_STATEMENTS {
        return Err(invalid(format!("Use at most {MAX_STATEMENTS} startup commands.")));
    }
    if let Some(bad) = list.iter().find(|s| !session_only(dialect, &s.sql)) {
        let allowed = if dialect == Dialect::Sqlite { "PRAGMA statements that change this connection" } else { "SET statements that change this session" };
        return Err(invalid(format!("Line {} can't run on every connection. Use only {allowed}.", bad.line)));
    }
    Ok(list.into_iter().map(|s| s.sql).collect())
}

/// Validasi saat disimpan.
pub fn check(conn: &Connection) -> DbResult<()> {
    if conn.advanced.as_ref().and_then(|a| a.timeout_secs).is_some_and(|s| !(1..=300).contains(&s)) {
        return Err(invalid("Set the connect timeout between 1 and 300 seconds."));
    }
    if matches!(conn.kind, DbKind::Mysql | DbKind::Mariadb) {
        charset(conn)?;
    }
    init_statements(conn).map(|_| ())
}

pub fn init_failed(mut error: DbError) -> DbError {
    error.message = format!("A startup command from Advanced failed. {}", error.message);
    error
}

/// Pool sqlx mengulang sambungan sampai batas waktu bila `after_connect`
/// gagal. Satu sambungan percobaan membuat pesan server terlihat langsung.
macro_rules! probe {
    ($options:expr, $init:expr) => {
        if !$init.is_empty() {
            use sqlx::{ConnectOptions, Connection, Executor};
            let mut conn = $options.connect().await.map_err(|e| from_sqlx(&e))?;
            for sql in $init.iter() {
                conn.execute(sqlx::raw_sql(sql)).await.map_err(|e| advanced::init_failed(from_sqlx(&e)))?;
            }
            let _ = conn.close().await;
        }
    };
}

macro_rules! on_connect {
    ($init:expr) => {{
        let init = $init.clone();
        move |conn, _| {
            let init = init.clone();
            Box::pin(async move {
                for sql in init.iter() {
                    sqlx::Executor::execute(&mut *conn, sqlx::raw_sql(sql)).await?;
                }
                Ok(())
            })
        }
    }};
}

pub(super) use {on_connect, probe};

#[cfg(test)]
mod tests {
    use super::*;

    fn conn(kind: DbKind, advanced: Advanced) -> Connection {
        let input = ConnectionInput {
            id: None, name: "acme-shop".into(), kind, host: String::new(), port: None, user: String::new(),
            database: ":memory:".into(), production: false, color: None, group: None, tunnel: None,
            tls: TlsMode::Off, advanced: Some(advanced), project_id: None,
        };
        crate::db::store::from_input(&input, "a".into(), Source::Saved, None)
    }

    fn init(kind: DbKind, sql: &str) -> DbResult<Vec<String>> {
        init_statements(&conn(kind, Advanced { init_sql: Some(sql.into()), ..Default::default() }))
    }

    #[test]
    fn only_session_settings_pass() {
        assert_eq!(init(DbKind::Mysql, "SET time_zone = '+07:00';\nSET SESSION sql_mode = 'STRICT_ALL_TABLES';").unwrap().len(), 2);
        assert_eq!(init(DbKind::Postgres, "set search_path to shop, public").unwrap().len(), 1);
        assert_eq!(init(DbKind::Mssql, "SET LOCK_TIMEOUT 5000").unwrap().len(), 1);
        assert_eq!(init(DbKind::Sqlite, "PRAGMA busy_timeout = 3000;").unwrap().len(), 1);
        assert!(init(DbKind::Mysql, "  \n").unwrap().is_empty());
        for sql in ["DELETE FROM users", "SET GLOBAL max_connections = 1", "SET @a = 1, @@GLOBAL.read_only = 0",
            "SET PASSWORD = 'x'", "SET PERSIST max_connections = 1", "SET /*!50000 GLOBAL */ read_only = 0"] {
            assert!(init(DbKind::Mysql, sql).is_err(), "{sql}");
        }
        for sql in ["PRAGMA user_version = 4", "PRAGMA journal_mode = DELETE", "PRAGMA main.user_version = 4", "SET x = 1"] {
            assert!(init(DbKind::Sqlite, sql).is_err(), "{sql}");
        }
        assert!(init(DbKind::Mysql, "SET a = 1;\nDROP TABLE x").unwrap_err().message.starts_with("Line 2 "));
        assert!(init(DbKind::Redis, "SET a 1").is_err());
    }

    #[test]
    fn timeout_and_charset_have_defaults_and_limits() {
        let c = conn(DbKind::Mysql, Advanced::default());
        assert_eq!((timeout(&c), charset(&c).unwrap()), (STEP_TIMEOUT, "utf8mb4"));
        let c = conn(DbKind::Mysql, Advanced { timeout_secs: Some(60), charset: Some("utf8".into()), ..Default::default() });
        assert_eq!((timeout(&c).as_secs(), charset(&c).unwrap()), (60, "utf8"));
        assert!(check(&conn(DbKind::Mysql, Advanced { timeout_secs: Some(0), ..Default::default() })).is_err());
        assert!(check(&conn(DbKind::Mysql, Advanced { charset: Some("latin1".into()), ..Default::default() })).is_err());
        assert!(check(&conn(DbKind::Postgres, Advanced { charset: Some("latin1".into()), ..Default::default() })).is_ok());
    }

    #[tokio::test]
    async fn startup_commands_run_on_each_connection() {
        let c = conn(DbKind::Sqlite, Advanced { init_sql: Some("PRAGMA busy_timeout = 1234".into()), ..Default::default() });
        let target = super::super::Target { conn: c, password: None, tunnel_secret: None };
        let session = super::super::open(target, &mut vec![]).await.unwrap();
        let super::super::Pool::Lite(pool) = &session.pool else { panic!("sqlite pool") };
        let value: i64 = sqlx::query_scalar("PRAGMA busy_timeout").fetch_one(pool).await.unwrap();
        assert_eq!(value, 1234);
    }
}
