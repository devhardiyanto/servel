use super::{lite_value, my_value, pg_value, Pool, Session};
use crate::db::{errors::from_sqlx, sql::{Param, Stmt, ValueClass}, types::*};
use sqlx::Row;
use std::time::{Duration, Instant};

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
            Pool::Ms(p) => Rows { rows: p.query(stmt).await? },
            _ => unreachable!(),
        })
    }

    /// Gunakan koneksi khusus agar Stop tidak membatalkan pekerjaan lain di pool.
    pub async fn search_read(
        &self, stmt: &Stmt, classes: &[ValueClass], stop: std::sync::Arc<crate::db::query::Stop>, timeout: Option<Duration>,
    ) -> DbResult<Rows> {
        use crate::db::query::{self, QueryConnection};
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
        // SQL Server: koneksi sendiri; Stop atau batas waktu cukup menutupnya.
        if let Pool::Ms(pool) = &self.pool {
            return tokio::select! {
                biased;
                reason = &mut interrupted => Err(reason),
                rows = async {
                    let mut client = pool.dedicated("").await?;
                    crate::db::mssql::query_on(&mut client, stmt).await
                } => rows.map(|rows| Rows { rows }),
            };
        }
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
            QueryConnection::Ms(_) => Err(DbError::new(DbErrorKind::Unsupported, "Unexpected SQL Server connection.")),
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
            Pool::Ms(p) => p.scan(stmt, consume).await?,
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
            Pool::Ms(p) => p.transaction(stmts).await?,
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
            Pool::Ms(p) => p.execute_raw(sql).await,
            _ => unreachable!(),
        }
    }
}
