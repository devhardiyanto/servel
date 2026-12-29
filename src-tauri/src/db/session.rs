//! Sesi koneksi aktif: pool sqlx (MySQL/MariaDB, Postgres, SQLite), klien
//! Redis/MongoDB, plus tunnel SSH yang hidup selama sesi.

use super::errors::{from_detail, from_sqlx};
use super::sql::Dialect;
use super::tunnel::SshTunnel;
use super::types::*;
use futures_util::future::BoxFuture;
use sqlx::mysql::{MySqlConnectOptions, MySqlPool, MySqlPoolOptions, MySqlSslMode};
use sqlx::postgres::{PgConnectOptions, PgPool, PgPoolOptions, PgSslMode};
use sqlx::sqlite::{SqliteConnectOptions, SqlitePool, SqlitePoolOptions};
use std::time::{Duration, Instant};

pub const STEP_TIMEOUT: Duration = Duration::from_secs(15);

pub enum Pool {
    My(MySqlPool),
    Pg(PgPool),
    Lite(SqlitePool),
    Redis(redis::aio::MultiplexedConnection),
    Mongo(mongodb::Client),
    Ms(Box<super::mssql::MsPool>),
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

    /// Dari server, bukan tipe koneksi: project sering memakai `mysql` untuk MariaDB.
    pub fn is_mariadb(&self) -> bool {
        self.version.starts_with("MariaDB")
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
            Pool::Ms(_) => {}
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

async fn timed<T>(limit: Duration, step: &str, fut: impl std::future::Future<Output = DbResult<T>>) -> DbResult<T> {
    match tokio::time::timeout(limit, fut).await {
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
        DbKind::Mssql => raw.to_string(),
    }
}

/// Buka sesi dengan catatan langkah (tunnel, connect, auth, query).
#[cfg(test)]
pub async fn open(target: Target, steps: &mut Vec<TestStep>) -> DbResult<Session> {
    open_with_uri(target, None, steps, None).await
}

/// Future semua driver ditaruh di heap: tanpa ini tiap perintah `db_*` ikut
/// membawanya di stack main thread, yang di Windows hanya 1 MB.
pub fn open_with_uri<'a>(target: Target, mongo_uri: Option<&'a str>, steps: &'a mut Vec<TestStep>, trust: Option<SshHost>) -> BoxFuture<'a, DbResult<Session>> {
    Box::pin(connect(target, mongo_uri, steps, trust))
}

async fn connect(target: Target, mongo_uri: Option<&str>, steps: &mut Vec<TestStep>, trust: Option<SshHost>) -> DbResult<Session> {
    crate::tls_provider::install();
    let c = &target.conn;
    let limit = advanced::timeout(c);
    let init = std::sync::Arc::new(advanced::init_statements(c)?);
    let mut host = c.host.trim().to_string();
    if host.is_empty() {
        host = "127.0.0.1".into();
    }
    let mut port = c.port.or(super::store::default_port(c.kind)).unwrap_or(0);

    // Tunnel SSH
    let mut tunnel = None;
    if let Some(t) = c.tunnel.as_ref().filter(|_| c.kind != DbKind::Sqlite) {
        let t0 = Instant::now();
        let r = timed(limit, "tunnel", super::tunnel::open(t, target.tunnel_secret.clone(), &host, port, trust)).await;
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
            let lookup = timed(limit, "dns", async {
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
        timed(limit, "connect", async {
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
    let pool = timed(limit, "auth", async {
        Ok::<Pool, DbError>(match c.kind {
            DbKind::Mysql | DbKind::Mariadb => {
                let mut o = MySqlConnectOptions::new()
                    .host(&host)
                    .port(port)
                    .username(&c.user)
                    .charset(advanced::charset(c)?)
                    .ssl_mode(match c.tls {
                        TlsMode::Off => MySqlSslMode::Disabled,
                        TlsMode::Prefer => MySqlSslMode::Preferred,
                        TlsMode::Require => MySqlSslMode::Required,
                    })
                    .timezone(None)
                    .pipes_as_concat(false);
                // Password kosong yang tetap dikirim ditolak server untuk user tanpa password.
                if !pw.is_empty() {
                    o = o.password(&pw);
                }
                if !c.database.trim().is_empty() {
                    o = o.database(c.database.trim());
                }
                advanced::probe!(o, init);
                let p = MySqlPoolOptions::new()
                    .after_connect(advanced::on_connect!(init))
                    .max_connections(4)
                    .min_connections(0)
                    .acquire_timeout(limit)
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
                advanced::probe!(o, init);
                let p = PgPoolOptions::new()
                    .after_connect(advanced::on_connect!(init))
                    .max_connections(4)
                    .min_connections(0)
                    .acquire_timeout(limit)
                    .connect_with(o)
                    .await
                    .map_err(|e| from_sqlx(&e))?;
                Pool::Pg(p)
            }
            DbKind::Sqlite => {
                let o = SqliteConnectOptions::new().filename(&c.database).create_if_missing(false).foreign_keys(true);
                advanced::probe!(o, init);
                let p = SqlitePoolOptions::new()
                    .after_connect(advanced::on_connect!(init))
                    .max_connections(if c.database == ":memory:" { 1 } else { 2 })
                    .acquire_timeout(limit)
                    .connect_with(o)
                    .await
                    .map_err(|e| from_sqlx(&e))?;
                Pool::Lite(p)
            }
            DbKind::Mssql => {
                let server = super::mssql::Server::new(c, &pw, &host, port)?;
                Pool::Ms(Box::new(super::mssql::MsPool::open(server, init.to_vec()).await?))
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
                let mongo_limit = if c.advanced.as_ref().is_some_and(|a| a.timeout_secs.is_some()) { limit } else { Duration::from_secs(10) };
                let mut o = ClientOptions::builder()
                    .hosts(vec![ServerAddress::Tcp { host: host.clone(), port: Some(port) }])
                    .app_name("Kova".to_string())
                    .server_selection_timeout(mongo_limit)
                    .connect_timeout(mongo_limit)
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
                    o.server_selection_timeout = Some(mongo_limit);
                    o.connect_timeout = Some(mongo_limit);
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
    let ver = timed(limit, "query", async {
        let raw = match &pool {
            Pool::My(p) => sqlx::query_scalar::<_, String>("SELECT CAST(VERSION() AS CHAR)").fetch_one(p).await.map_err(|e| from_sqlx(&e))?,
            Pool::Pg(p) => sqlx::query_scalar::<_, String>("SHOW server_version").fetch_one(p).await.map_err(|e| from_sqlx(&e))?,
            Pool::Lite(p) => sqlx::query_scalar::<_, String>("SELECT sqlite_version()").fetch_one(p).await.map_err(|e| from_sqlx(&e))?,
            Pool::Ms(p) => p.version().await?,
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

pub(in crate::db) mod advanced;

mod values;
pub use values::to_cell;
pub(in crate::db) use values::{lite_value, my_value, pg_value};

mod execution;
pub use execution::Rows;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod live_tests;
#[cfg(test)]
mod live_float_tests;
