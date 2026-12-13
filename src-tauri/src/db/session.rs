//! Sesi koneksi aktif: pool sqlx (MySQL/MariaDB, Postgres, SQLite), klien
//! Redis/MongoDB, plus tunnel SSH yang hidup selama sesi.

use super::errors::{from_detail, from_sqlx};
use super::sql::{Dialect, Param, Stmt, ValueClass};
use super::tunnel::SshTunnel;
use super::types::*;
use sqlx::mysql::{MySqlConnectOptions, MySqlPool, MySqlPoolOptions, MySqlRow, MySqlSslMode};
use sqlx::postgres::{PgConnectOptions, PgPool, PgPoolOptions, PgRow, PgSslMode, PgValueFormat};
use sqlx::sqlite::{SqliteConnectOptions, SqlitePool, SqlitePoolOptions, SqliteRow};
use sqlx::{Column as _, Row, TypeInfo, ValueRef};
use std::time::{Duration, Instant};

pub const STEP_TIMEOUT: Duration = Duration::from_secs(15);

pub enum Pool {
    My(MySqlPool),
    Pg(PgPool),
    Lite(SqlitePool),
    Redis(redis::aio::MultiplexedConnection),
    Mongo(mongodb::Client),
}

pub struct Session {
    pub conn: Connection,
    pub pool: Pool,
    pub version: String,
    pub tunnel: Option<SshTunnel>,
}

impl Session {
    pub fn dialect(&self) -> DbResult<Dialect> {
        Dialect::of(self.conn.kind).ok_or_else(|| {
            DbError::new(DbErrorKind::Unsupported, "Choose a SQL connection for this operation.")
        })
    }

    pub fn alive(&self) -> bool {
        self.tunnel.as_ref().is_none_or(|t| t.is_alive())
    }

    pub async fn close(&self) {
        match &self.pool {
            Pool::My(p) => p.close().await,
            Pool::Pg(p) => p.close().await,
            Pool::Lite(p) => p.close().await,
            Pool::Redis(_) => {}
            Pool::Mongo(c) => c.clone().shutdown().await,
        }
    }
}

/// Koneksi + rahasia yang sudah di-resolve (keyring atau .env).
pub struct Target {
    pub conn: Connection,
    pub password: Option<String>,
    pub tunnel_secret: Option<String>,
}

fn ms(t: Instant) -> u64 {
    t.elapsed().as_millis() as u64
}

async fn timed<T>(step: &str, fut: impl std::future::Future<Output = DbResult<T>>) -> DbResult<T> {
    match tokio::time::timeout(STEP_TIMEOUT, fut).await {
        Ok(r) => r.map_err(|mut e| {
            if e.step.is_none() {
                e.step = Some(step.to_string());
            }
            e
        }),
        Err(_) => Err(DbError::new(DbErrorKind::Timeout, super::errors::message(DbErrorKind::Timeout)).at_step(step)),
    }
}

fn version_label(kind: DbKind, raw: &str) -> String {
    let raw = raw.trim();
    match kind {
        DbKind::Mysql | DbKind::Mariadb => {
            if raw.to_ascii_lowercase().contains("mariadb") {
                format!("MariaDB {}", raw.split('-').next().unwrap_or(raw))
            } else {
                format!("MySQL {}", raw.split('-').next().unwrap_or(raw))
            }
        }
        DbKind::Postgres => format!("PostgreSQL {}", raw.split_whitespace().next().unwrap_or(raw)),
        DbKind::Sqlite => format!("SQLite {}", raw),
        DbKind::Redis => format!("Redis {}", raw),
        DbKind::Mongodb => format!("MongoDB {}", raw),
    }
}

/// Buka sesi dengan catatan langkah (tunnel, connect, auth, query).
#[cfg(test)]
pub async fn open(target: Target, steps: &mut Vec<TestStep>) -> DbResult<Session> {
    open_with_uri(target, None, steps, None).await
}

pub async fn open_with_uri(target: Target, mongo_uri: Option<&str>, steps: &mut Vec<TestStep>, trust: Option<SshHost>) -> DbResult<Session> {
    let c = &target.conn;
    let mut host = c.host.trim().to_string();
    if host.is_empty() {
        host = "127.0.0.1".into();
    }
    let mut port = c.port.or(super::store::default_port(c.kind)).unwrap_or(0);

    // Tunnel SSH
    let mut tunnel = None;
    if let Some(t) = c.tunnel.as_ref().filter(|_| c.kind != DbKind::Sqlite) {
        let t0 = Instant::now();
        let r = timed("tunnel", super::tunnel::open(t, target.tunnel_secret.clone(), &host, port, trust)).await;
        let r = r.map_err(|mut e| {
            if e.kind == DbErrorKind::Timeout {
                e.kind = DbErrorKind::Tunnel;
                e.message = "The SSH server did not answer in time.".into();
            }
            e
        });
        steps.push(TestStep { step: "tunnel".into(), ok: r.is_ok(), ms: ms(t0) });
        let tun = r?;
        host = "127.0.0.1".into();
        port = tun.local_port;
        tunnel = Some(tun);
    }

    // Pisahkan resolusi nama dari uji TCP agar kegagalan DNS di VPN terlihat.
    let mut t0 = Instant::now();
    let r: DbResult<()> = if c.kind == DbKind::Sqlite {
        if c.database == ":memory:" || std::path::Path::new(&c.database).is_file() {
            Ok(())
        } else {
            Err(DbError::new(DbErrorKind::NotFound, "The SQLite file was not found.").with_detail(c.database.clone()))
        }
    } else if mongo_uri.is_some() {
        Ok(())
    } else {
        let addresses = if let Ok(ip) = host.parse::<std::net::IpAddr>() {
            vec![std::net::SocketAddr::new(ip, port)]
        } else {
            let lookup = timed("dns", async {
                let failed = || DbError::new(DbErrorKind::Network, "Could not resolve the database host. Check the host name, DNS and VPN.");
                let addresses: Vec<_> = tokio::net::lookup_host((host.as_str(), port)).await
                    .map_err(|_| failed())?.collect();
                if addresses.is_empty() { return Err(failed()); }
                Ok(addresses)
            }).await;
            steps.push(TestStep { step: "dns".into(), ok: lookup.is_ok(), ms: ms(t0) });
            t0 = Instant::now();
            lookup.map_err(|mut e| {
                if e.kind == DbErrorKind::Timeout { e.message = "DNS lookup timed out. Check DNS and VPN connectivity.".into(); }
                e
            })?
        };
        timed("connect", async {
            tokio::net::TcpStream::connect(addresses.as_slice()).await.map(|_| ()).map_err(|e| {
                let mut err = from_detail(e.to_string());
                if err.kind == DbErrorKind::Other {
                    err.kind = DbErrorKind::Network;
                    err.message = super::errors::message(DbErrorKind::Network).into();
                }
                err
            })
        }).await
    };
    steps.push(TestStep { step: "connect".into(), ok: r.is_ok(), ms: ms(t0) });
    r.map_err(|e| if e.step.is_none() { e.at_step("connect") } else { e })?;

    // Auth: handshake driver
    let t0 = Instant::now();
    let pw = target.password.clone().unwrap_or_default();
    let pool = timed("auth", async {
        Ok::<Pool, DbError>(match c.kind {
            DbKind::Mysql | DbKind::Mariadb => {
                let mut o = MySqlConnectOptions::new()
                    .host(&host)
                    .port(port)
                    .username(&c.user)
                    .password(&pw)
                    .ssl_mode(match c.tls {
                        TlsMode::Off => MySqlSslMode::Disabled,
                        TlsMode::Prefer => MySqlSslMode::Preferred,
                        TlsMode::Require => MySqlSslMode::Required,
                    })
                    .timezone(None)
                    .pipes_as_concat(false);
                if !c.database.trim().is_empty() {
                    o = o.database(c.database.trim());
                }
                let p = MySqlPoolOptions::new()
                    .max_connections(4)
                    .min_connections(0)
                    .acquire_timeout(STEP_TIMEOUT)
                    .connect_with(o)
                    .await
                    .map_err(|e| from_sqlx(&e))?;
                Pool::My(p)
            }
            DbKind::Postgres => {
                let db = if c.database.trim().is_empty() { "postgres" } else { c.database.trim() };
                let o = PgConnectOptions::new()
                    // PgBouncer dapat menolak parameter startup opsional ini, termasuk pada port kustom.
                    .extra_float_digits(None)
                    .host(&host)
                    .port(port)
                    .username(&c.user)
                    .password(&pw)
                    .database(db)
                    .application_name("Kova")
                    .ssl_mode(match c.tls {
                        TlsMode::Off => PgSslMode::Disable,
                        TlsMode::Prefer => PgSslMode::Prefer,
                        TlsMode::Require => PgSslMode::Require,
                    });
                let p = PgPoolOptions::new()
                    .max_connections(4)
                    .min_connections(0)
                    .acquire_timeout(STEP_TIMEOUT)
                    .connect_with(o)
                    .await
                    .map_err(|e| from_sqlx(&e))?;
                Pool::Pg(p)
            }
            DbKind::Sqlite => {
                let o = SqliteConnectOptions::new().filename(&c.database).create_if_missing(false).foreign_keys(true);
                let p = SqlitePoolOptions::new()
                    .max_connections(if c.database == ":memory:" { 1 } else { 2 })
                    .acquire_timeout(STEP_TIMEOUT)
                    .connect_with(o)
                    .await
                    .map_err(|e| from_sqlx(&e))?;
                Pool::Lite(p)
            }
            DbKind::Redis => {
                use redis::IntoConnectionInfo;
                let addr = if c.tls == TlsMode::Off {
                    redis::ConnectionAddr::Tcp(host.clone(), port)
                } else {
                    redis::ConnectionAddr::TcpTls { host: host.clone(), port, insecure: c.tls == TlsMode::Prefer, tls_params: None }
                };
                let info = addr.into_connection_info().map_err(|e| from_detail(e.to_string()))?;
                let mut rs = info.redis_settings().clone();
                if !c.user.is_empty() {
                    rs = rs.set_username(&c.user);
                }
                if !pw.is_empty() {
                    rs = rs.set_password(&pw);
                }
                if let Ok(db) = c.database.trim().parse::<i64>() {
                    rs = rs.set_db(db);
                }
                let client = redis::Client::open(info.set_redis_settings(rs)).map_err(|e| from_detail(e.to_string()))?;
                let con = client.get_multiplexed_async_connection().await.map_err(|e| from_detail(e.to_string()))?;
                Pool::Redis(con)
            }
            DbKind::Mongodb => {
                use mongodb::options::{ClientOptions, Credential, ServerAddress, Tls, TlsOptions};
                let mut o = ClientOptions::builder()
                    .hosts(vec![ServerAddress::Tcp { host: host.clone(), port: Some(port) }])
                    .app_name("Kova".to_string())
                    .server_selection_timeout(Duration::from_secs(10))
                    .connect_timeout(Duration::from_secs(10))
                    .direct_connection(true)
                    .build();
                if c.tls != TlsMode::Off {
                    let mut tls = TlsOptions::default();
                    if c.tls == TlsMode::Prefer {
                        tls.allow_invalid_certificates = Some(true);
                    }
                    o.tls = Some(Tls::Enabled(tls));
                }
                if !c.user.is_empty() {
                    let mut cred = Credential::default();
                    cred.username = Some(c.user.clone());
                    cred.password = Some(pw.clone());
                    cred.source = Some(if c.database.trim().is_empty() { "admin".into() } else { c.database.trim().to_string() });
                    o.credential = Some(cred);
                }
                if let Some(uri) = mongo_uri {
                    o = ClientOptions::parse(uri).await.map_err(|_| DbError::new(DbErrorKind::Unsupported, "Check the MongoDB URI and DNS settings for this environment."))?;
                    o.server_selection_timeout = Some(Duration::from_secs(10));
                    o.connect_timeout = Some(Duration::from_secs(10));
                }
                let client = mongodb::Client::with_options(o).map_err(|error| {
                    if mongo_uri.is_some() { DbError::new(DbErrorKind::Network, "Could not initialize the project's MongoDB connection.") }
                    else { from_detail(error.to_string()) }
                })?;
                // Driver Mongo malas: ping untuk benar-benar handshake + auth.
                client
                    .database("admin")
                    .run_command(mongodb::bson::doc! { "ping": 1 })
                    .await
                    .map_err(|error| {
                        let mut error = from_detail(error.to_string());
                        if mongo_uri.is_some() { error.detail = None; }
                        error
                    })?;
                Pool::Mongo(client)
            }
        })
    })
    .await;
    steps.push(TestStep { step: "auth".into(), ok: pool.is_ok(), ms: ms(t0) });
    let pool = pool.map_err(|e| e.at_step("auth"))?;

    // Query: versi server
    let t0 = Instant::now();
    let ver = timed("query", async {
        let raw = match &pool {
            Pool::My(p) => sqlx::query_scalar::<_, String>("SELECT CAST(VERSION() AS CHAR)").fetch_one(p).await.map_err(|e| from_sqlx(&e))?,
            Pool::Pg(p) => sqlx::query_scalar::<_, String>("SHOW server_version").fetch_one(p).await.map_err(|e| from_sqlx(&e))?,
            Pool::Lite(p) => sqlx::query_scalar::<_, String>("SELECT sqlite_version()").fetch_one(p).await.map_err(|e| from_sqlx(&e))?,
            Pool::Redis(con) => {
                let mut con = con.clone();
                let info: String = redis::cmd("INFO").arg("server").query_async(&mut con).await.map_err(|e| from_detail(e.to_string()))?;
                info.lines().find_map(|l| l.strip_prefix("redis_version:")).unwrap_or("?").trim().to_string()
            }
            Pool::Mongo(client) => {
                let doc = client
                    .database("admin")
                    .run_command(mongodb::bson::doc! { "buildInfo": 1 })
                    .await
                    .map_err(|e| from_detail(e.to_string()))?;
                doc.get_str("version").unwrap_or("?").to_string()
            }
        };
        Ok(version_label(c.kind, &raw))
    })
    .await;
    steps.push(TestStep { step: "query".into(), ok: ver.is_ok(), ms: ms(t0) });
    let version = ver.map_err(|e| e.at_step("query"))?;
    Ok(Session { conn: target.conn, pool, version, tunnel })
}

// Eksekusi statement

macro_rules! bind_params {
    ($q:expr, $params:expr) => {{
        let mut q = $q;
        for p in $params {
            q = match p {
                Param::Null => q.bind(Option::<String>::None),
                Param::Int(n) => q.bind(*n),
                Param::Float(f) => q.bind(*f),
                Param::Bool(b) => q.bind(*b),
                Param::Text(s) => q.bind(s.clone()),
                Param::Bytes(b) => q.bind(b.clone()),
            };
        }
        q
    }};
}

/// Batas teks di grid; sisanya lewat `db_cell`.
pub const TRUNCATE_AT: usize = 2000;

/// Param → nilai grid (teks panjang dipotong, biner jadi ukuran).
pub fn to_cell(v: Option<Param>, truncate: bool) -> CellValue {
    match v {
        None | Some(Param::Null) => CellValue::Null,
        Some(Param::Int(n)) => CellValue::Int(n),
        Some(Param::Float(f)) => CellValue::Float(f),
        Some(Param::Bool(b)) => CellValue::Bool(b),
        Some(Param::Bytes(b)) => CellValue::Binary { binary: b.len() as u64 },
        Some(Param::Text(s)) => {
            let n = s.chars().count();
            if truncate && n > TRUNCATE_AT {
                CellValue::Truncated { truncated: s.chars().take(TRUNCATE_AT).collect(), length: n as u64 }
            } else {
                CellValue::Text(s)
            }
        }
    }
}

fn bytes_to_text(b: Vec<u8>, class: Option<ValueClass>) -> Param {
    if class == Some(ValueClass::Binary) {
        return Param::Bytes(b);
    }
    match String::from_utf8(b) {
        Ok(s) => Param::Text(s),
        Err(e) if class.is_some() => Param::Bytes(e.into_bytes()),
        Err(e) => Param::Text(String::from_utf8_lossy(e.as_bytes()).to_string()),
    }
}

pub(super) fn my_value(row: &MySqlRow, i: usize, class: Option<ValueClass>) -> Option<Param> {
    let raw = row.try_get_raw(i).ok()?;
    if raw.is_null() {
        return None;
    }
    let t = row.column(i).type_info().name().to_ascii_uppercase();
    if t.contains("INT") || t == "YEAR" || t == "BOOLEAN" {
        if t.contains("UNSIGNED") {
            let n: u64 = row.try_get_unchecked(i).ok()?;
            return Some(if n <= i64::MAX as u64 { Param::Int(n as i64) } else { Param::Text(n.to_string()) });
        }
        return row.try_get_unchecked::<i64, _>(i).ok().map(Param::Int);
    }
    if t == "FLOAT" || t == "DOUBLE" {
        return row.try_get_unchecked::<f64, _>(i).ok().map(Param::Float);
    }
    let b: Vec<u8> = row.try_get_unchecked(i).ok()?;
    if t == "BIT" {
        return Some(Param::Int(b.iter().fold(0i64, |acc, x| (acc << 8) | *x as i64)));
    }
    Some(bytes_to_text(b, class))
}

pub(super) fn pg_value(row: &PgRow, i: usize, class: Option<ValueClass>) -> Option<Param> {
    let raw = row.try_get_raw(i).ok()?;
    if raw.is_null() {
        return None;
    }
    let t = raw.type_info().name().to_ascii_uppercase();
    if raw.format() == PgValueFormat::Text {
        let s = raw.as_str().ok()?.to_string();
        return Some(match t.as_str() {
            "INT2" | "INT4" | "INT8" | "OID" => s.parse().map(Param::Int).unwrap_or(Param::Text(s)),
            "FLOAT4" | "FLOAT8" => s.parse().map(Param::Float).unwrap_or(Param::Text(s)),
            "BOOL" => Param::Bool(s == "t"),
            "BYTEA" => s.strip_prefix("\\x").and_then(|b| hex::decode(b).ok()).map(Param::Bytes).unwrap_or(Param::Text(s)),
            _ => Param::Text(s),
        });
    }
    let b = raw.as_bytes().ok()?;
    let be = |b: &[u8]| b.iter().fold(0i64, |acc, x| (acc << 8) | *x as i64);
    Some(match t.as_str() {
        "INT2" if b.len() == 2 => Param::Int(i16::from_be_bytes([b[0], b[1]]) as i64),
        "INT4" if b.len() == 4 => Param::Int(i32::from_be_bytes([b[0], b[1], b[2], b[3]]) as i64),
        "INT8" if b.len() == 8 => Param::Int(be(b)),
        "OID" if b.len() == 4 => Param::Int(u32::from_be_bytes([b[0], b[1], b[2], b[3]]) as i64),
        "FLOAT4" if b.len() == 4 => Param::Float(f32::from_be_bytes([b[0], b[1], b[2], b[3]]) as f64),
        "FLOAT8" if b.len() == 8 => Param::Float(f64::from_be_bytes(b.try_into().ok()?)),
        "BOOL" => Param::Bool(b.first().copied().unwrap_or(0) != 0),
        "BYTEA" => Param::Bytes(b.to_vec()),
        "JSONB" if b.first() == Some(&1) => Param::Text(String::from_utf8_lossy(&b[1..]).to_string()),
        "UUID" if b.len() == 16 => {
            let h = hex::encode(b);
            Param::Text(format!("{}-{}-{}-{}-{}", &h[0..8], &h[8..12], &h[12..16], &h[16..20], &h[20..32]))
        }
        _ => bytes_to_text(b.to_vec(), class),
    })
}

pub(super) fn lite_value(row: &SqliteRow, i: usize, class: Option<ValueClass>) -> Option<Param> {
    let raw = row.try_get_raw(i).ok()?;
    if raw.is_null() {
        return None;
    }
    let t = raw.type_info().name().to_ascii_uppercase();
    match t.as_str() {
        "INTEGER" => row.try_get_unchecked::<i64, _>(i).ok().map(Param::Int),
        "REAL" => row.try_get_unchecked::<f64, _>(i).ok().map(Param::Float),
        "BLOB" => row.try_get_unchecked::<Vec<u8>, _>(i).ok().map(|b| bytes_to_text(b, class.or(Some(ValueClass::Binary)))),
        _ => row.try_get_unchecked::<String, _>(i).ok().map(Param::Text),
    }
}

/// Baris hasil (urutan kolom = urutan SELECT).
pub struct Rows {
    pub rows: Vec<Vec<Option<Param>>>,
}

impl Session {
    fn sql_pool_only(&self) -> DbResult<()> {
        self.dialect().map(|_| ())
    }

    /// Jalankan SELECT; `classes` (per kolom) menentukan teks vs biner.
    pub async fn query(&self, stmt: &Stmt, classes: Option<&[ValueClass]>) -> DbResult<Rows> {
        self.sql_pool_only()?;
        let cls = |i: usize| classes.and_then(|c| c.get(i).copied());
        macro_rules! run {
            ($p:expr, $dec:ident) => {{
                let rows = bind_params!(sqlx::query(&stmt.sql), &stmt.params).fetch_all($p).await.map_err(|e| from_sqlx(&e))?;
                let rows = rows.iter().map(|r| (0..r.len()).map(|i| $dec(r, i, cls(i))).collect()).collect();
                Rows { rows }
            }};
        }
        Ok(match &self.pool {
            Pool::My(p) => run!(p, my_value),
            Pool::Pg(p) => run!(p, pg_value),
            Pool::Lite(p) => run!(p, lite_value),
            _ => unreachable!(),
        })
    }

    /// Gunakan koneksi khusus agar Stop tidak membatalkan pekerjaan lain di pool.
    pub async fn search_read(
        &self, stmt: &Stmt, classes: &[ValueClass], stop: std::sync::Arc<super::query::Stop>, timeout: Option<Duration>,
    ) -> DbResult<Rows> {
        use super::query::{self, QueryConnection};
        use sqlx::ConnectOptions;
        let expired = || DbError::new(DbErrorKind::Timeout, "Table search timed out.");
        let deadline = timeout.map(|duration| Instant::now() + duration);
        let interrupted = async {
            if let Some(end) = deadline {
                tokio::select! {
                    _ = stop.clone().wait() => query::canceled(),
                    _ = tokio::time::sleep_until(end.into()) => expired(),
                }
            } else {
                stop.clone().wait().await;
                query::canceled()
            }
        };
        tokio::pin!(interrupted);
        let mut conn = tokio::select! {
            biased;
            reason = &mut interrupted => return Err(reason),
            connection = self.query_connection("") => connection?,
        };
        macro_rules! fetch {
            ($conn:expr, $decode:ident) => {{
                let rows = bind_params!(sqlx::query(&stmt.sql), &stmt.params)
                    .fetch_all(&mut **$conn).await.map_err(|e| from_sqlx(&e))?;
                Ok::<Rows, DbError>(Rows { rows: rows.iter().map(|r| {
                    (0..r.len()).map(|i| $decode(r, i, classes.get(i).copied())).collect()
                }).collect() })
            }};
        }
        macro_rules! network {
            ($conn:expr, $pool:expr, $pid:expr, $begin:literal, $decode:ident, $kill:ident) => {{
                let work = async {
                    sqlx::query($begin).execute(&mut **$conn).await.map_err(|e| from_sqlx(&e))?;
                    let rows = fetch!($conn, $decode)?;
                    sqlx::query("ROLLBACK").execute(&mut **$conn).await.map_err(|e| from_sqlx(&e))?;
                    Ok(rows)
                };
                tokio::select! {
                    result = work => result,
                    reason = &mut interrupted => {
                        let cancel = async {
                            let mut other = $pool.connect_options().connect().await.map_err(|e| from_sqlx(&e))?;
                            query::$kill(&mut other, *$pid).await
                        };
                        // Koneksi ditutup saat drop, juga bila pembatalan di server gagal.
                        let _ = tokio::time::timeout(Duration::from_secs(2), cancel).await;
                        Err(reason)
                    }
                }
            }};
        }
        match &mut conn {
            QueryConnection::My(c, pool, pid) => network!(c, pool, pid, "START TRANSACTION READ ONLY", my_value, kill_mysql),
            QueryConnection::Pg(c, pool, pid) => network!(c, pool, pid, "BEGIN READ ONLY", pg_value, kill_postgres),
            QueryConnection::Lite(c) => {
                let signal = stop.clone();
                c.lock_handle().await.map_err(|e| from_sqlx(&e))?.set_progress_handler(500, move || {
                    !signal.stopped() && deadline.is_none_or(|end| Instant::now() < end)
                });
                let result = async {
                    sqlx::query("PRAGMA query_only = ON").execute(&mut **c).await.map_err(|e| from_sqlx(&e))?;
                    sqlx::query("BEGIN").execute(&mut **c).await.map_err(|e| from_sqlx(&e))?;
                    fetch!(c, lite_value)
                }.await;
                c.lock_handle().await.map_err(|e| from_sqlx(&e))?.remove_progress_handler();
                conn.clean_up().await;
                if stop.stopped() { return Err(query::canceled()); }
                if deadline.is_some_and(|end| Instant::now() >= end) { return Err(expired()); }
                result
            }
        }
    }

    /// Stream result rows so copies and exports never need the whole table.
    pub async fn scan<F, Fut>(&self, stmt: &Stmt, classes: &[ValueClass], mut consume: F) -> DbResult<()>
    where
        F: FnMut(Vec<Option<Param>>) -> Fut + Send,
        Fut: std::future::Future<Output = DbResult<()>> + Send,
    {
        use futures_util::TryStreamExt;
        self.sql_pool_only()?;
        macro_rules! scan {
            ($pool:expr,$decode:ident) => {{
                let mut rows = bind_params!(sqlx::query(&stmt.sql),&stmt.params).fetch($pool);
                while let Some(row) = rows.try_next().await.map_err(|e| from_sqlx(&e))? {
                    let values = (0..row.len()).map(|i| $decode(&row,i,classes.get(i).copied())).collect();
                    consume(values).await?;
                }
            }};
        }
        match &self.pool {
            Pool::My(p) => scan!(p,my_value),
            Pool::Pg(p) => scan!(p,pg_value),
            Pool::Lite(p) => scan!(p,lite_value),
            _ => unreachable!(),
        }
        Ok(())
    }

    /// Teks per sel (untuk query katalog).
    pub async fn query_text(&self, stmt: &Stmt) -> DbResult<Vec<Vec<Option<String>>>> {
        let r = self.query(stmt, None).await?;
        Ok(r.rows
            .into_iter()
            .map(|row| {
                row.into_iter()
                    .map(|v| {
                        v.and_then(|p| match p {
                            Param::Null => None,
                            Param::Int(n) => Some(n.to_string()),
                            Param::Float(f) => Some(f.to_string()),
                            Param::Bool(b) => Some(b.to_string()),
                            Param::Text(s) => Some(s),
                            Param::Bytes(b) => Some(String::from_utf8_lossy(&b).to_string()),
                        })
                    })
                    .collect()
            })
            .collect())
    }

    /// Semua statement dalam satu transaksi. Statement dengan `expect_one`
    /// harus mengenai tepat satu baris; selain itu rollback.
    pub async fn transaction(&self, stmts: &[(Stmt, bool)]) -> DbResult<u64> {
        self.sql_pool_only()?;
        macro_rules! tx {
            ($p:expr) => {{
                let mut tx = $p.begin().await.map_err(|e| from_sqlx(&e))?;
                let mut total = 0u64;
                for (i, (s, one)) in stmts.iter().enumerate() {
                    let res = bind_params!(sqlx::query(&s.sql), &s.params).execute(&mut *tx).await;
                    let n = match res {
                        Ok(r) => r.rows_affected(),
                        Err(e) => {
                            let _ = tx.rollback().await;
                            let mut err = from_sqlx(&e);
                            err.message = format!("Statement {} of {} failed, nothing was saved. {}", i + 1, stmts.len(), err.message);
                            err.detail = Some(format!("{}\n\n{}", s.display, err.detail.unwrap_or_default()));
                            return Err(err);
                        }
                    };
                    if *one && n != 1 {
                        let _ = tx.rollback().await;
                        return Err(DbError::new(
                            DbErrorKind::Sql,
                            format!("Statement {} of {} changed {} rows instead of 1, so nothing was saved.", i + 1, stmts.len(), n),
                        )
                        .with_detail(s.display.clone()));
                    }
                    total += n;
                }
                tx.commit().await.map_err(|e| from_sqlx(&e))?;
                total
            }};
        }
        Ok(match &self.pool {
            Pool::My(p) => tx!(p),
            Pool::Pg(p) => tx!(p),
            Pool::Lite(p) => tx!(p),
            _ => unreachable!(),
        })
    }

    /// Statement DDL/tanpa parameter (TRUNCATE, DROP). Tidak lewat prepare.
    pub async fn execute_raw(&self, sql: &str) -> DbResult<()> {
        use sqlx::Executor;
        self.sql_pool_only()?;
        match &self.pool {
            Pool::My(p) => p.execute(sql).await.map(|_| ()).map_err(|e| from_sqlx(&e)),
            Pool::Pg(p) => p.execute(sql).await.map(|_| ()).map_err(|e| from_sqlx(&e)),
            Pool::Lite(p) => p.execute(sql).await.map(|_| ()).map_err(|e| from_sqlx(&e)),
            _ => unreachable!(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn redis_tls_memulai_handshake_sebelum_autentikasi() {
        use tokio::io::AsyncReadExt;
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let input = ConnectionInput {
            id: None, name: "analytics".into(), kind: DbKind::Redis, host: "localhost".into(),
            port: Some(listener.local_addr().unwrap().port()), user: String::new(), database: "0".into(),
            production: true, color: None, group: None, tunnel: None, tls: TlsMode::Require,
        };
        let conn = crate::db::store::from_input(&input, "test".into(), Source::Saved, None);
        let mut steps = Vec::new();
        let handshake = async {
            drop(listener.accept().await.unwrap());
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut header = [0; 6];
            socket.read_exact(&mut header).await.unwrap();
            assert_eq!(&header[..2], &[0x16, 0x03]);
            assert_eq!(header[5], 1); // ClientHello
        };
        let target = Target { conn, password: Some("fixture".into()), tunnel_secret: None };
        tokio::time::timeout(Duration::from_secs(5), async {
            tokio::select! {
                _ = handshake => (),
                _ = open(target, &mut steps) => panic!("Redis did not send a TLS ClientHello"),
            }
        }).await.unwrap();
    }

    #[tokio::test]
    async fn postgres_omits_optional_float_parameter_on_the_wire() {
        use tokio::io::AsyncReadExt;
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let input = ConnectionInput {
            id: None, name: "analytics".into(), kind: DbKind::Postgres, host: "localhost".into(),
            port: Some(listener.local_addr().unwrap().port()), user: "reader".into(), database: "analytics".into(),
            production: true, color: None, group: None, tunnel: None, tls: TlsMode::Off,
        };
        let conn = crate::db::store::from_input(&input, "test".into(), Source::Saved, None);
        let mut steps = Vec::new();
        let startup = async {
            // Sambungan pertama hanya menguji TCP. Yang kedua membawa StartupMessage SQLx.
            drop(listener.accept().await.unwrap());
            let (mut socket, _) = listener.accept().await.unwrap();
            let length = socket.read_u32().await.unwrap();
            assert!((8..4096).contains(&length));
            assert_eq!(socket.read_u32().await.unwrap(), 196608);
            let mut fields = vec![0; length as usize - 8];
            socket.read_exact(&mut fields).await.unwrap();
            let fields = String::from_utf8(fields).unwrap();
            assert!(fields.contains("application_name\0Kova\0"));
            assert!(fields.contains("database\0analytics\0"));
            assert!(!fields.split('\0').any(|f| f == "extra_float_digits"));
        };
        let target = Target { conn, password: None, tunnel_secret: None };
        tokio::time::timeout(Duration::from_secs(5), async {
            tokio::select! {
                _ = startup => (),
                _ = open(target, &mut steps) => panic!("PostgreSQL did not send a startup message"),
            }
        }).await.unwrap();
        assert_eq!(steps.iter().map(|s| s.step.as_str()).collect::<Vec<_>>(), ["dns", "connect"]);
    }

    #[test]
    fn version_labels() {
        assert_eq!(version_label(DbKind::Mysql, "8.4.0"), "MySQL 8.4.0");
        assert_eq!(version_label(DbKind::Mysql, "10.11.6-MariaDB-0ubuntu0.24.04.1"), "MariaDB 10.11.6");
        assert_eq!(version_label(DbKind::Postgres, "16.2 (Debian 16.2-1)"), "PostgreSQL 16.2");
    }

    #[test]
    fn truncates_long_text() {
        let long = "é".repeat(2500);
        match to_cell(Some(Param::Text(long)), true) {
            CellValue::Truncated { truncated, length } => {
                assert_eq!(truncated.chars().count(), TRUNCATE_AT);
                assert_eq!(length, 2500);
            }
            other => panic!("{:?}", other),
        }
        assert_eq!(to_cell(Some(Param::Bytes(vec![0; 9])), true), CellValue::Binary { binary: 9 });
        assert_eq!(to_cell(None, true), CellValue::Null);
    }
}
