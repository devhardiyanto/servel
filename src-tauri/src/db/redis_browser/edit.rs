//! Tulis key Redis dari Keys browser: tambah, ganti nama, isi field, kosongkan database.
use super::{connection, decode, from_detail, run, unsupported, TEXT_LIMIT};
use crate::db::{session::Session, types::*};
use base64::{engine::general_purpose::STANDARD, Engine};

fn exists() -> DbError {
    DbError::new(DbErrorKind::Other, "A key with this name already exists in this database.")
}

fn name(name: &str) -> DbResult<&str> {
    if name.is_empty() || name.len() > TEXT_LIMIT {
        return Err(unsupported("Enter a key name."));
    }
    Ok(name)
}

pub async fn add(session: &Session, key: &RedisNewKey) -> DbResult<String> {
    name(&key.name)?;
    let mut command = redis::cmd(match key.kind.as_str() {
        "string" => "SET",
        "hash" => "HSET",
        "list" => "RPUSH",
        "set" => "SADD",
        "zset" => "ZADD",
        "stream" => "XADD",
        _ => return Err(unsupported("Choose a key type.")),
    });
    command.arg(&key.name);
    match key.kind.as_str() {
        "hash" | "stream" => {
            if key.field.is_empty() {
                return Err(unsupported("Enter a field name."));
            }
            if key.kind == "stream" {
                command.arg("*");
            }
            command.arg(&key.field).arg(&key.value);
        }
        "zset" => {
            let score: f64 = key.field.trim().parse().ok().filter(|s: &f64| s.is_finite()).ok_or_else(|| unsupported("Enter a number for the score."))?;
            command.arg(score).arg(&key.value);
        }
        "string" => {
            command.arg(&key.value).arg("NX");
        }
        _ => {
            command.arg(&key.value);
        }
    }
    let mut connection = connection(session)?;
    if run::<bool>(&mut connection, redis::cmd("EXISTS").arg(&key.name)).await? {
        return Err(exists());
    }
    if let redis::Value::Nil = run::<redis::Value>(&mut connection, &command).await? {
        return Err(exists());
    }
    Ok(STANDARD.encode(&key.name))
}

pub async fn set_field(session: &Session, token: &str, field: &str, value: &str) -> DbResult<()> {
    if field.is_empty() {
        return Err(unsupported("Enter a field name."));
    }
    let key = decode(token)?;
    run::<redis::Value>(&mut connection(session)?, redis::cmd("HSET").arg(key).arg(field).arg(value)).await.map(|_| ())
}

pub async fn rename(session: &Session, token: &str, new: &str) -> DbResult<String> {
    let key = decode(token)?;
    name(new)?;
    if run::<bool>(&mut connection(session)?, redis::cmd("RENAMENX").arg(key).arg(new)).await? {
        Ok(STANDARD.encode(new))
    } else {
        Err(exists())
    }
}

/// `SELECT` dan `FLUSHDB` dalam satu transaksi, jadi database lain tidak pernah kena.
pub async fn flush(session: &Session, database: u32) -> DbResult<()> {
    let current: u32 = session.conn.database.trim().parse().unwrap_or(0);
    if current != database {
        return Err(unsupported("This tab shows a different Redis database. Reopen it and try again."));
    }
    let mut connection = connection(session)?;
    let mut pipe = redis::pipe();
    pipe.atomic().cmd("SELECT").arg(database).ignore().cmd("FLUSHDB").ignore();
    tokio::time::timeout(crate::db::session::STEP_TIMEOUT, pipe.query_async::<()>(&mut connection))
        .await
        .map_err(|_| DbError::new(DbErrorKind::Timeout, "The Redis command timed out."))?
        .map_err(|error| from_detail(error.to_string()))
}
