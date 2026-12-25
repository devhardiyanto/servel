//! Bounded key browsing and console commands on the connection's selected database.
use super::{
    errors::from_detail,
    session::{Pool, Session},
    types::*,
};
use base64::{engine::general_purpose::STANDARD, Engine};
use redis::{aio::MultiplexedConnection, Cmd, Value};
use serde_json::{json, Value as Json};

const SCAN_COUNT: usize = 500;
const SAMPLE: usize = 100;
const TEXT_LIMIT: usize = 16_384;

pub(super) fn unsupported(message: &str) -> DbError {
    DbError::new(DbErrorKind::Unsupported, message)
}

fn connection(session: &Session) -> DbResult<MultiplexedConnection> {
    match &session.pool {
        Pool::Redis(connection) => Ok(connection.clone()),
        _ => Err(unsupported("Choose a Redis connection.")),
    }
}

async fn run<T: redis::FromRedisValue>(
    connection: &mut MultiplexedConnection,
    command: &Cmd,
) -> DbResult<T> {
    match tokio::time::timeout(
        super::session::STEP_TIMEOUT,
        command.query_async(connection),
    )
    .await
    {
        Ok(result) => result.map_err(|error| from_detail(error.to_string())),
        Err(_) => Err(DbError::new(
            DbErrorKind::Timeout,
            "The Redis command timed out.",
        )),
    }
}

fn display(bytes: &[u8]) -> String {
    match std::str::from_utf8(bytes) {
        Ok(string) if !string.chars().any(char::is_control) => string.to_owned(),
        Ok(string) => string.chars().flat_map(char::escape_default).collect(),
        Err(_) => format!("<base64 {}>", STANDARD.encode(bytes)),
    }
}

fn decode(token: &str) -> DbResult<Vec<u8>> {
    STANDARD
        .decode(token)
        .map_err(|_| unsupported("The Redis key identifier is invalid. Reload the key list."))
}

fn reply(value: Value, depth: u8) -> Json {
    if depth >= 12 {
        return json!("<nested response>");
    }
    match value {
        Value::Nil => Json::Null,
        Value::Int(n) => json!(n),
        Value::Double(n) => json!(n),
        Value::Boolean(flag) => json!(flag),
        Value::Okay => json!("OK"),
        Value::SimpleString(s) | Value::VerbatimString { text: s, .. } => json!(s),
        Value::BulkString(bytes) => {
            let prefix = &bytes[..bytes.len().min(TEXT_LIMIT)];
            let value = display(prefix);
            if bytes.len() <= TEXT_LIMIT {
                json!(value)
            } else {
                json!({"preview": value, "bytes": bytes.len()})
            }
        }
        Value::Array(values) | Value::Set(values) => {
            let count = values.len();
            let mut values: Vec<_> = values
                .into_iter()
                .take(SAMPLE * 2)
                .map(|v| reply(v, depth + 1))
                .collect();
            if count > SAMPLE * 2 {
                values.push(json!({"remaining": count - SAMPLE * 2}));
            }
            Json::Array(values)
        }
        Value::Map(pairs) => Json::Array(
            pairs
                .into_iter()
                .take(SAMPLE * 2)
                .map(|(k, v)| json!([reply(k, depth + 1), reply(v, depth + 1)]))
                .collect(),
        ),
        Value::Attribute { data, .. } => reply(*data, depth + 1),
        _ => json!("<unsupported response>"),
    }
}

pub async fn scan(session: &Session, cursor: &str, pattern: &str) -> DbResult<RedisScan> {
    let cursor = cursor
        .parse::<u64>()
        .map_err(|_| unsupported("The Redis cursor is invalid. Start a new scan."))?;
    let mut connection = connection(session)?;
    let mut command = redis::cmd("SCAN");
    command.arg(cursor).arg("COUNT").arg(SCAN_COUNT);
    if !pattern.is_empty() {
        command.arg("MATCH").arg(pattern);
    }
    let (next, keys): (u64, Vec<Vec<u8>>) = run(&mut connection, &command).await?;
    if keys.is_empty() {
        return Ok(RedisScan {
            cursor: next.to_string(),
            keys: Vec::new(),
        });
    }
    let mut types = redis::pipe();
    for key in &keys {
        types.cmd("TYPE").arg(key.as_slice());
    }
    let kinds: Vec<String> = tokio::time::timeout(
        super::session::STEP_TIMEOUT,
        types.query_async(&mut connection),
    )
    .await
    .map_err(|_| DbError::new(DbErrorKind::Timeout, "Reading Redis key types timed out."))?
    .map_err(|error| from_detail(error.to_string()))?;
    Ok(RedisScan {
        cursor: next.to_string(),
        keys: keys
            .into_iter()
            .zip(kinds)
            .filter(|(_, kind)| kind != "none")
            .map(|(key, kind)| RedisKey {
                token: STANDARD.encode(&key),
                name: display(&key),
                kind,
            })
            .collect(),
    })
}

pub async fn value(session: &Session, token: &str) -> DbResult<RedisKeyValue> {
    let key = decode(token)?;
    let mut connection = connection(session)?;
    let kind: String = run(&mut connection, redis::cmd("TYPE").arg(key.as_slice())).await?;
    let (size_command, mut preview) = match kind.as_str() {
        "string" => ("STRLEN", redis::cmd("GETRANGE")),
        "hash" => ("HLEN", redis::cmd("HSCAN")),
        "list" => ("LLEN", redis::cmd("LRANGE")),
        "set" => ("SCARD", redis::cmd("SSCAN")),
        "zset" => ("ZCARD", redis::cmd("ZRANGE")),
        "stream" => ("XLEN", redis::cmd("XRANGE")),
        "none" => {
            return Err(DbError::new(
                DbErrorKind::NotFound,
                "The Redis key has expired or was deleted.",
            ))
        }
        _ => {
            return Err(unsupported(
                "This Redis key type can be inspected with its module's client.",
            ))
        }
    };
    let key_arg = key.as_slice();
    preview.arg(key_arg);
    match kind.as_str() {
        "string" => {
            preview.arg(0).arg(TEXT_LIMIT - 1);
        }
        "hash" | "set" => {
            preview.arg(0).arg("COUNT").arg(SAMPLE);
        }
        "stream" => {
            preview.arg("-").arg("+").arg("COUNT").arg(SAMPLE);
        }
        "zset" => {
            preview.arg(0).arg(SAMPLE - 1).arg("WITHSCORES");
        }
        _ => {
            preview.arg(0).arg(SAMPLE - 1);
        }
    }
    let ttl: i64 = run(&mut connection, redis::cmd("TTL").arg(key_arg)).await?;
    if ttl == -2 {
        return Err(DbError::new(
            DbErrorKind::NotFound,
            "The Redis key has expired or was deleted.",
        ));
    }
    let length: u64 = run(&mut connection, redis::cmd(size_command).arg(key_arg)).await?;
    let (partial, data) = if matches!(kind.as_str(), "hash" | "set") {
        let (next, value): (u64, Value) = run(&mut connection, &preview).await?;
        (next != 0 || length > SAMPLE as u64, value)
    } else {
        let limit = if kind == "string" { TEXT_LIMIT } else { SAMPLE };
        (length > limit as u64, run(&mut connection, &preview).await?)
    };
    let bytes = run::<Option<u64>>(&mut connection, redis::cmd("MEMORY").arg("USAGE").arg(key_arg)).await.unwrap_or(None);
    let data = reply(data, 0);
    let data = if kind == "hash" || kind == "zset" {
        match data {
            Json::Array(values) if values.first().is_none_or(|value| !value.is_array()) => {
                Json::Array(values.chunks(2).map(|pair| json!(pair)).collect())
            }
            data => data,
        }
    } else {
        data
    };
    Ok(RedisKeyValue {
        kind,
        ttl: (ttl >= 0).then_some(ttl as u64),
        length,
        partial,
        bytes,
        data,
    })
}

pub async fn expiry(session: &Session, token: &str, seconds: Option<u32>) -> DbResult<()> {
    if seconds == Some(0) {
        return Err(unsupported("Enter a TTL of at least one second."));
    }
    let key = decode(token)?;
    let mut connection = connection(session)?;
    let mut command = redis::cmd(if seconds.is_some() {
        "EXPIRE"
    } else {
        "PERSIST"
    });
    command.arg(key);
    if let Some(seconds) = seconds {
        command.arg(seconds);
    }
    let _: i32 = run(&mut connection, &command).await?;
    Ok(())
}

pub async fn delete(session: &Session, tokens: &[String]) -> DbResult<u64> {
    if tokens.is_empty() || tokens.len() > SCAN_COUNT {
        return Err(unsupported("Select between 1 and 500 keys to delete."));
    }
    let keys = tokens
        .iter()
        .map(|token| decode(token))
        .collect::<DbResult<Vec<_>>>()?;
    let mut command = redis::cmd("UNLINK");
    for key in &keys {
        command.arg(key.as_slice());
    }
    run(&mut connection(session)?, &command).await
}

mod edit;
pub use edit::{add, flush, rename, set_field};

/// The console accepts one command with Redis-style quotes. Arguments stay separate on the wire.
pub struct ConsoleCommand {
    pub command: Cmd,
    pub writes: bool,
}

fn arguments(input: &str) -> DbResult<Vec<String>> {
    if input.len() > TEXT_LIMIT {
        return Err(unsupported("The command is too long."));
    }
    let mut args = Vec::new();
    let mut token = String::new();
    let mut quote = None;
    let mut started = false;
    let mut chars = input.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            let next = chars
                .next()
                .ok_or_else(|| unsupported("Finish the escaped argument."))?;
            token.push(match next {
                'n' => '\n',
                'r' => '\r',
                't' => '\t',
                other => other,
            });
            started = true;
        } else if let Some(delimiter) = quote {
            if c == delimiter {
                quote = None;
            } else {
                token.push(c);
            }
        } else if c == '\'' || c == '"' {
            quote = Some(c);
            started = true;
        } else if c.is_whitespace() {
            if started {
                args.push(std::mem::take(&mut token));
                started = false;
            }
        } else {
            token.push(c);
            started = true;
        }
    }
    if quote.is_some() {
        return Err(unsupported("Close the quoted argument."));
    }
    if started {
        args.push(token);
    }
    Ok(args)
}

pub fn console_command(input: &str) -> DbResult<ConsoleCommand> {
    let args = arguments(input)?;
    let name = args
        .first()
        .ok_or_else(|| unsupported("Enter a Redis command."))?
        .to_ascii_uppercase();
    let writes = match name.as_str() {
        "KEYS" => return Err(unsupported("Use SCAN or the Keys browser to find keys incrementally.")),
        "FLUSHDB" => return Err(unsupported("Not run: FLUSHDB empties this database. Use Tools › Flush database, which asks you to type its name first.")),
        "FLUSHALL" => return Err(unsupported("Not run: FLUSHALL empties every database on this server. Flush one database at a time from Tools.")),
        "CONFIG" | "SHUTDOWN" | "DEBUG" => return Err(unsupported("Use your Redis administration tools for server-level commands.")),
        "DEL" | "UNLINK" => return Err(unsupported("Use Delete in the Keys browser to review and confirm the selected keys.")),
        "PING" | "ECHO" | "DBSIZE" | "SCAN" | "TYPE" | "TTL" | "PTTL" | "EXISTS" |
        "GET" | "MGET" | "GETRANGE" | "STRLEN" | "HGET" | "HMGET" | "HGETALL" | "HLEN" | "HSCAN" |
        "LINDEX" | "LRANGE" | "LLEN" | "SISMEMBER" | "SCARD" | "SSCAN" | "SMEMBERS" |
        "ZCARD" | "ZSCORE" | "ZRANGE" | "ZSCAN" | "XLEN" | "XRANGE" | "XREVRANGE" => false,
        "SET" | "MSET" | "SETNX" | "APPEND" | "INCR" | "INCRBY" | "DECR" | "DECRBY" |
        "HSET" | "HDEL" | "LPUSH" | "RPUSH" | "LPOP" | "RPOP" | "SADD" | "SREM" |
        "ZADD" | "ZREM" | "XADD" | "XDEL" | "EXPIRE" | "PEXPIRE" | "PERSIST" | "RENAMENX" => true,
        _ => return Err(unsupported("This command is unavailable in Kova. Use an authorized Redis client for other commands.")),
    };
    let mut command = redis::cmd(&name);
    for arg in &args[1..] {
        command.arg(arg);
    }
    Ok(ConsoleCommand { command, writes })
}

pub async fn console(session: &Session, request: ConsoleCommand) -> DbResult<Json> {
    Ok(reply(
        run(&mut connection(session)?, &request.command).await?,
        0,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn memisahkan_argumen_dan_menolak_perintah_berbahaya() {
        assert_eq!(
            arguments(r#"SET "user:18 display" ''"#).unwrap(),
            ["SET", "user:18 display", ""]
        );
        assert!(arguments("GET 'k").is_err());
        assert!(!console_command("HGETALL user:18:profile").unwrap().writes);
        assert!(console_command("sEt one two").unwrap().writes);
        for name in [
            "FLUSHALL", "flushdb", "CONFIG", "SHUTDOWN", "DEBUG", "KEYS", "DEL", "EVAL", "SELECT",
        ] {
            assert!(console_command(name).is_err(), "{name}");
        }
    }

    #[test]
    fn respons_tiruan_menjaga_data_biner_dan_array() {
        let response = Value::Array(vec![Value::BulkString(vec![0xff]), Value::Int(2)]);
        assert_eq!(reply(response, 0), json!(["<base64 /w==>", 2]));
        let raw = b"user:\0:test";
        assert_eq!(decode(&STANDARD.encode(raw)).unwrap(), raw);
    }
}
