//! SQL Server lewat tiberius. Satu koneksi bersama untuk katalog dan grid
//! (dipakai bergiliran); query editor dan pencarian membuka koneksi sendiri
//! agar Stop cukup menutup koneksinya. Tanpa TLS di versi ini.

mod values;
pub mod run;
#[cfg(test)]
mod live_tests;

use crate::db::sql::{Param, Stmt};
use crate::db::types::*;
use futures_util::TryStreamExt;
use tiberius::{AuthMethod, Client, Config, EncryptionLevel, Query};
use tokio::net::TcpStream;
use tokio_util::compat::{Compat, TokioAsyncWriteCompatExt};

pub use values::{error, version_label};
use values::{bind, io};
pub(crate) use values::value;

pub type MsClient = Client<Compat<TcpStream>>;
pub type MsRow = Vec<Option<Param>>;

pub struct MsPool {
    config: Config,
    init: Vec<String>,
    client: tokio::sync::Mutex<MsClient>,
}

pub fn config(host: &str, port: u16, user: &str, password: &str, database: &str) -> Config {
    let mut c = Config::new();
    c.host(host);
    c.port(port);
    c.authentication(AuthMethod::sql_server(user, password));
    if !database.trim().is_empty() {
        c.database(database.trim());
    }
    c.application_name("Kova");
    c.encryption(EncryptionLevel::NotSupported);
    c
}

pub async fn connect(config: &Config) -> DbResult<MsClient> {
    let tcp = TcpStream::connect(config.get_addr()).await.map_err(io)?;
    tcp.set_nodelay(true).map_err(io)?;
    Client::connect(config.clone(), tcp.compat_write()).await.map_err(error)
}

fn rows_of(rows: Vec<tiberius::Row>) -> Vec<MsRow> {
    rows.iter().map(|r| r.cells().map(|(_, d)| value(d)).collect()).collect()
}

impl MsPool {
    /// `init`: statement SET yang dijalankan di setiap koneksi (KD-C3 Advanced).
    pub async fn open(config: Config, init: Vec<String>) -> DbResult<Self> {
        let mut client = connect(&config).await?;
        run_init(&mut client, &init).await?;
        Ok(Self { config, init, client: tokio::sync::Mutex::new(client) })
    }

    /// Koneksi terpisah untuk query yang bisa dihentikan.
    pub async fn dedicated(&self, database: &str) -> DbResult<MsClient> {
        let mut client = connect(&self.config).await?;
        run_init(&mut client, &self.init).await?;
        if !database.is_empty() {
            let sql = format!("USE {}", crate::db::sql::Dialect::Mssql.quote(database));
            client.simple_query(sql).await.map_err(error)?.into_results().await.map_err(error)?;
        }
        Ok(client)
    }

    pub async fn version(&self) -> DbResult<String> {
        let rows = self.client.lock().await.simple_query("SELECT @@VERSION").await.map_err(error)?.into_first_result().await.map_err(error)?;
        let raw = rows.first().and_then(|r| r.get::<&str, _>(0)).unwrap_or("SQL Server").to_string();
        Ok(version_label(&raw))
    }

    pub async fn query(&self, stmt: &Stmt) -> DbResult<Vec<MsRow>> {
        let mut client = self.client.lock().await;
        query_on(&mut client, stmt).await
    }

    pub async fn scan<F, Fut>(&self, stmt: &Stmt, mut consume: F) -> DbResult<()>
    where
        F: FnMut(MsRow) -> Fut + Send,
        Fut: std::future::Future<Output = DbResult<()>> + Send,
    {
        let mut client = self.client.lock().await;
        let mut q = Query::new(stmt.sql.as_str());
        bind(&mut q, &stmt.params);
        let mut rows = q.query(&mut client).await.map_err(error)?.into_row_stream();
        while let Some(row) = rows.try_next().await.map_err(error)? {
            consume(row.cells().map(|(_, d)| value(d)).collect()).await?;
        }
        Ok(())
    }

    /// Semua statement dalam satu transaksi; `expect_one` harus mengenai tepat satu baris.
    pub async fn transaction(&self, stmts: &[(Stmt, bool)]) -> DbResult<u64> {
        let mut client = self.client.lock().await;
        simple(&mut client, "BEGIN TRANSACTION").await?;
        let mut total = 0;
        for (i, (s, one)) in stmts.iter().enumerate() {
            let mut q = Query::new(s.sql.as_str());
            bind(&mut q, &s.params);
            let n = match q.execute(&mut *client).await {
                Ok(r) => r.total(),
                Err(e) => {
                    let _ = simple(&mut client, "IF @@TRANCOUNT > 0 ROLLBACK TRANSACTION").await;
                    let mut err = error(e);
                    err.message = format!("Statement {} of {} failed, nothing was saved. {}", i + 1, stmts.len(), err.message);
                    err.detail = Some(format!("{}\n\n{}", s.display, err.detail.unwrap_or_default()));
                    return Err(err);
                }
            };
            if *one && n != 1 {
                let _ = simple(&mut client, "IF @@TRANCOUNT > 0 ROLLBACK TRANSACTION").await;
                return Err(DbError::new(DbErrorKind::Sql, format!("Statement {} of {} changed {} rows instead of 1, so nothing was saved.", i + 1, stmts.len(), n))
                    .with_detail(s.display.clone()));
            }
            total += n;
        }
        simple(&mut client, "COMMIT TRANSACTION").await?;
        Ok(total)
    }

    pub async fn execute_raw(&self, sql: &str) -> DbResult<()> {
        simple(&mut *self.client.lock().await, sql).await
    }
}

pub async fn query_on(client: &mut MsClient, stmt: &Stmt) -> DbResult<Vec<MsRow>> {
    let mut q = Query::new(stmt.sql.as_str());
    bind(&mut q, &stmt.params);
    let rows = q.query(client).await.map_err(error)?.into_first_result().await.map_err(error)?;
    Ok(rows_of(rows))
}

async fn run_init(client: &mut MsClient, init: &[String]) -> DbResult<()> {
    for sql in init {
        simple(client, sql).await.map_err(crate::db::session::advanced::init_failed)?;
    }
    Ok(())
}

async fn simple(client: &mut MsClient, sql: &str) -> DbResult<()> {
    client.simple_query(sql).await.map_err(error)?.into_results().await.map_err(error)?;
    Ok(())
}
