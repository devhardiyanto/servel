//! Eksekusi SQL pengguna. Koneksi jaringan dipakai eksklusif selama query,
//! sehingga Cancel menargetkan sesi yang tepat dan perubahan sesi tidak bocor.
use super::errors::from_sqlx;
use super::export::Exporter;
use super::session::{lite_value, my_value, pg_value, to_cell, Pool, Session, STEP_TIMEOUT};
use super::sql::{Dialect, Param, ValueClass};
use super::types::*;
use futures_util::{FutureExt, TryStreamExt};
use sqlx::{Acquire, Column as _, ConnectOptions, Either, Executor, Row, TypeInfo};
use std::io::{BufRead, BufReader, BufWriter, Seek, SeekFrom, Write};
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Instant;

pub const PAGE: usize = 200;
type QueryRow = Vec<Option<Param>>;

pub fn io(e: impl std::fmt::Display) -> DbError {
    DbError::new(DbErrorKind::Other, "Could not access query data.").with_detail(e.to_string())
}

fn db(e: sqlx::Error) -> DbError { from_sqlx(&e) }

pub fn canceled() -> DbError { DbError::new(DbErrorKind::Other, "Query canceled.") }

#[derive(Default)]
pub struct Stop {
    notify: Arc<tokio::sync::Notify>,
    stopped: std::sync::atomic::AtomicBool,
}

impl Stop {
    pub fn request(&self) {
        self.stopped.store(true, std::sync::atomic::Ordering::Release);
        self.notify.notify_waiters();
    }

    pub fn stopped(&self) -> bool { self.stopped.load(std::sync::atomic::Ordering::Acquire) }

    pub(super) async fn wait(self: Arc<Self>) {
        let notified = self.notify.clone().notified_owned();
        if !self.stopped() { notified.await; }
    }
}

pub struct ResultFile {
    data: BufWriter<std::fs::File>,
    pages: Vec<u64>,
    position: u64,
}

impl ResultFile {
    fn new() -> DbResult<Self> {
        Ok(Self { data: BufWriter::new(tempfile::tempfile().map_err(io)?), pages: vec![], position: 0 })
    }

    fn push(&mut self, row: &QueryRow, index: u64, page_size: usize) -> DbResult<()> {
        if index.is_multiple_of(page_size as u64) { self.pages.push(self.position); }
        let bytes = serde_json::to_vec(row).map_err(io)?;
        self.data.write_all(&bytes).and_then(|_| self.data.write_all(b"\n")).map_err(io)?;
        self.position += bytes.len() as u64 + 1;
        Ok(())
    }
}

pub struct StoredResult {
    pub result: QueryResult,
    pub dialect: Dialect,
    file: Option<Mutex<ResultFile>>,
    page_size: usize,
}

fn cells(row: QueryRow, truncate: bool) -> Vec<CellValue> {
    row.into_iter().map(|v| to_cell(v, truncate)).collect()
}

impl StoredResult {
    pub fn page(&self, index: usize) -> DbResult<Vec<Vec<CellValue>>> {
        let Some(file) = &self.file else { return Ok(vec![]) };
        let mut file = file.lock().map_err(io)?;
        let Some(&position) = file.pages.get(index) else { return Ok(vec![]) };
        file.data.seek(SeekFrom::Start(position)).map_err(io)?;
        BufReader::new(file.data.get_mut()).lines().take(self.page_size)
            .map(|line| serde_json::from_str::<QueryRow>(&line.map_err(io)?).map(|row| cells(row, true)).map_err(io)).collect()
    }

    pub fn export(&self, path: &Path, format: ExportFormat, table: &str) -> DbResult<()> {
        let Some(file) = &self.file else {
            return Err(DbError::new(DbErrorKind::Unsupported, "This statement has no result to export."));
        };
        let mut file = file.lock().map_err(io)?;
        file.data.seek(SeekFrom::Start(0)).map_err(io)?;
        let out = BufWriter::new(std::fs::File::create(path).map_err(io)?);
        let mut export = Exporter::new(out, format, self.dialect, self.dialect.quote(table), self.result.columns.iter().map(|c| c.name.clone()).collect()).map_err(io)?;
        for line in BufReader::new(file.data.get_mut()).lines() {
            let row: QueryRow = serde_json::from_str(&line.map_err(io)?).map_err(io)?;
            export.row(&row).map_err(io)?;
        }
        export.finish().map_err(io)?;
        Ok(())
    }
}

struct Collector {
    columns: Vec<Column>,
    rows: Vec<Vec<CellValue>>,
    affected: u64,
    count: u64,
    file: Option<ResultFile>,
    retain: bool,
    page_size: usize,
}

impl Collector {
    fn new(retain: bool, page_size: usize) -> Self {
        Self { columns: vec![], rows: vec![], affected: 0, count: 0, file: None, retain, page_size }
    }

    fn columns<C: sqlx::Column>(&mut self, columns: &[C]) {
        self.columns = columns.iter().map(|c| Column {
            name: c.name().into(), r#type: c.type_info().name().into(), nullable: true,
            primary_key: false, auto_increment: false, default: None, editable: false,
        }).collect();
    }

    fn row(&mut self, row: QueryRow) -> DbResult<()> {
        if self.retain {
            if self.file.is_none() { self.file = Some(ResultFile::new()?); }
            if let Some(file) = &mut self.file { file.push(&row, self.count, self.page_size)?; }
        }
        if self.count < self.page_size as u64 { self.rows.push(cells(row, self.retain)); }
        self.count += 1;
        Ok(())
    }

    fn finish(mut self, dialect: Dialect, ms: u64) -> DbResult<StoredResult> {
        if self.retain && self.file.is_none() && !self.columns.is_empty() {
            self.file = Some(ResultFile::new()?);
        }
        if let Some(file) = &mut self.file { file.data.flush().map_err(io)?; }
        Ok(StoredResult {
            result: QueryResult { columns: self.columns, rows: self.rows, affected: self.affected,
                count: self.count, more: self.retain && self.count > self.page_size as u64, ms },
            dialect, file: self.file.map(Mutex::new), page_size: self.page_size,
        })
    }
}

pub fn leading_sql(mut sql: &str) -> &str {
    loop {
        sql = sql.trim_start();
        if let Some(rest) = sql.strip_prefix("--") {
            sql = rest.split_once('\n').map_or("", |(_, rest)| rest);
        } else if sql.starts_with("/*") && !sql.starts_with("/*!") && !sql.starts_with("/*M!") {
            let mut depth = 1;
            let mut end = None;
            let mut i = 2;
            while i + 1 < sql.len() {
                match &sql.as_bytes()[i..i + 2] {
                    b"/*" => depth += 1,
                    b"*/" => {
                        depth -= 1;
                        if depth == 0 { end = Some(i + 2); break; }
                    }
                    _ => { i += 1; continue; }
                }
                i += 2;
            }
            if let Some(end) = end { sql = &sql[end..]; } else { return sql; }
        } else {
            return sql;
        }
    }
}

pub fn keyword(sql: &str) -> String {
    leading_sql(sql).split(|c: char| !c.is_ascii_alphanumeric() && c != '_').next().unwrap_or("").to_ascii_uppercase()
}

pub fn read_candidate(dialect: Dialect, sql: &str) -> bool {
    use sqlparser::tokenizer::{Token, Tokenizer};
    let first = keyword(sql);
    if !matches!(first.as_str(), "SELECT" | "WITH") ||
        dialect == Dialect::Mysql && (sql.contains("/*!") || sql.contains("/*M!")) {
        return false;
    }
    Tokenizer::new(super::query_preview::parser_dialect(dialect), sql).tokenize().is_ok_and(|tokens| {
        !tokens.iter().any(|token| match token {
            Token::Word(w) => {
                let word = w.value.to_ascii_uppercase();
                matches!(word.as_str(), "LOAD_FILE" | "LOAD_EXTENSION" | "GET_LOCK" | "RELEASE_LOCK" | "RELEASE_ALL_LOCKS") ||
                    w.quote_style.is_none() && (matches!(word.as_str(), "INTO" | "OUTFILE" | "DUMPFILE") ||
                        first == "WITH" && matches!(word.as_str(), "INSERT" | "UPDATE" | "DELETE" | "MERGE" | "REPLACE" | "CALL"))
            }
            _ => false,
        })
    })
}

fn changed(expected: Option<u64>, affected: u64) -> DbResult<()> {
    if let Some(expected) = expected.filter(|&n| n != affected) {
        return Err(DbError::new(DbErrorKind::Sql, format!("Rolled back. Preview matched {expected} rows, but the statement affected {affected}.")));
    }
    Ok(())
}

#[derive(Clone, Copy)]
pub struct Run<'a> {
    pub database: &'a str,
    pub sql: &'a str,
    pub read_only: bool,
    pub transaction: bool,
    pub expected: Option<u64>,
    pub rollback: bool,
    pub retain: bool,
    pub page_size: usize,
}

pub enum QueryConnection {
    My(sqlx::pool::PoolConnection<sqlx::MySql>, sqlx::MySqlPool, u64),
    Pg(sqlx::pool::PoolConnection<sqlx::Postgres>, sqlx::PgPool, i32),
    Lite(sqlx::pool::PoolConnection<sqlx::Sqlite>),
}

impl Session {
    pub async fn query_connection(&self, database: &str) -> DbResult<QueryConnection> {
        match &self.pool {
            Pool::My(pool) => {
                let mut conn = pool.acquire().await.map_err(db)?;
                conn.close_on_drop();
                if !database.is_empty() {
                    sqlx::query(&format!("USE {}", Dialect::Mysql.quote(database))).execute(&mut *conn).await.map_err(db)?;
                }
                let pid = sqlx::query_scalar("SELECT CONNECTION_ID()").fetch_one(&mut *conn).await.map_err(db)?;
                Ok(QueryConnection::My(conn, pool.clone(), pid))
            }
            Pool::Pg(pool) => {
                let mut conn = pool.acquire().await.map_err(db)?;
                conn.close_on_drop();
                let pid = sqlx::query_scalar("SELECT pg_backend_pid()").fetch_one(&mut *conn).await.map_err(db)?;
                Ok(QueryConnection::Pg(conn, pool.clone(), pid))
            }
            Pool::Lite(pool) => {
                let mut conn = pool.acquire().await.map_err(db)?;
                if self.conn.database != ":memory:" { conn.close_on_drop(); }
                Ok(QueryConnection::Lite(conn))
            }
            _ => Err(DbError::new(DbErrorKind::Unsupported, "Choose a SQL connection.")),
        }
    }

    pub async fn execute_query(&self, run: Run<'_>, stop: &Arc<Stop>) -> DbResult<StoredResult> {
        self.query_connection(run.database).await?.execute(run, stop.clone()).await
    }
}

impl QueryConnection {
    pub async fn clean_up(&mut self) {
        // SQLite :memory: keeps this connection alive. End any transaction
        // left open by a stopped script before returning it to the pool.
        if let Self::Lite(conn) = self {
            let _ = sqlx::query("ROLLBACK").execute(&mut **conn).await;
            let _ = sqlx::query("PRAGMA query_only = OFF").execute(&mut **conn).await;
        }
    }

    pub fn execute<'a>(&'a mut self, run: Run<'a>, stop: Arc<Stop>) -> futures_util::future::BoxFuture<'a, DbResult<StoredResult>> {
        Box::pin(async move {
            let started = Instant::now();
            let dialect = match &self {
                Self::My(..) => Dialect::Mysql, Self::Pg(..) => Dialect::Postgres, Self::Lite(..) => Dialect::Sqlite,
            };
            let mut out = Collector::new(run.retain, run.page_size.clamp(1, 1000));
            if stop.stopped() { return Err(canceled()); }

            // Cancel memakai koneksi fisik kedua. Koneksi query tetap eksklusif
            // hingga server merespons agar pembatalan tidak mengenai query lain.
            macro_rules! network {
                ($conn:ident, $p:expr, $pid:expr, $dec:ident, $text:literal, $read:expr, $kill:expr) => {{
                    let conn = $conn;
                    let pid = *$pid;
                    let work_signal = stop.clone();
                    let read = $read;
                    let work: futures_util::future::BoxFuture<'_, DbResult<Collector>> = Box::pin(async move {
                        if work_signal.stopped() { return Err(canceled()); }
                        if let Some(start) = read { sqlx::query(start).execute(&mut **conn).await.map_err(db)?; }
                        if run.transaction && !run.read_only {
                            let mut tx = conn.begin().await.map_err(db)?;
                            collect!(&mut *tx, $dec, $text);
                            changed(run.expected, out.affected)?;
                            if let Some(file) = &mut out.file { file.data.flush().map_err(io)?; }
                            if work_signal.stopped() { return Err(canceled()); }
                            if run.rollback { tx.rollback().await.map_err(db)?; } else { tx.commit().await.map_err(db)?; }
                        } else {
                            collect!(&mut **conn, $dec, $text);
                        }
                        Ok(out)
                    });
                    tokio::pin!(work);
                    tokio::select! {
                        biased;
                        finished = &mut work => out = finished?,
                        _ = stop.clone().wait() => {
                            let options = $p.connect_options();
                            let kill = async move {
                                let mut cancel = options.connect().await.map_err(db)?;
                                $kill(&mut cancel, pid).await
                            };
                            match tokio::time::timeout(STEP_TIMEOUT, kill).await {
                                Ok(Ok(())) => { let _ = work.await; return Err(canceled()); }
                                Ok(Err(e)) => return Err(e.at_step("cancel")),
                                Err(_) => return Err(DbError::new(DbErrorKind::Timeout, "The server did not answer the cancel request.")),
                            }
                        }
                    }
                }};
            }
            macro_rules! collect {
                ($conn:expr, $dec:ident, $text:literal) => {{
                    let conn = $conn;
                    // Describe returns column metadata for empty result sets.
                    // On PostgreSQL it also validates that the server sees one
                    // statement before using the text protocol for wider type support.
                    let describe = $text || matches!(keyword(run.sql).as_str(), "SELECT" | "WITH" | "EXPLAIN" | "SHOW" | "VALUES");
                    let mysql_ddl = dialect == Dialect::Mysql && keyword(run.sql) == "CREATE" &&
                        leading_sql(run.sql).split_whitespace().take(8).any(|w| ["PROCEDURE", "FUNCTION", "TRIGGER", "EVENT"].iter().any(|kind| w.eq_ignore_ascii_case(kind)));
                    let description = if describe || mysql_ddl { Some((&mut *conn).describe(run.sql).await) } else { None };
                    let text_fallback = mysql_ddl && description.as_ref().and_then(|d| d.as_ref().err()).and_then(|e| e.as_database_error())
                        .and_then(|e| e.try_downcast_ref::<sqlx::mysql::MySqlDatabaseError>()).is_some_and(|error| error.number() == 1295);
                    let meta = description.as_ref().and_then(|result| result.as_ref().ok());
                    if let Some(meta) = meta { out.columns(meta.columns()); }
                    #[allow(deprecated)]
                    let mut stream = if ($text && meta.is_some()) || text_fallback {
                        sqlx::raw_sql(run.sql).fetch_many(&mut *conn)
                    } else {
                        sqlx::query(run.sql).persistent(false).fetch_many(&mut *conn)
                    };
                    while let Some(item) = stream.try_next().await.map_err(db)? {
                        match item {
                            Either::Left(done) => out.affected += done.rows_affected(),
                            Either::Right(row) => {
                                if out.count == 0 { out.columns(row.columns()); }
                                let values = (0..row.len()).map(|i| {
                                    let ty = row.column(i).type_info().name().to_ascii_uppercase();
                                    let binary = matches!(ty.as_str(), "BLOB" | "TINYBLOB" | "MEDIUMBLOB" | "LONGBLOB" | "BINARY" | "VARBINARY" | "BYTEA");
                                    $dec(&row, i, binary.then_some(ValueClass::Binary)).map(|value| match value {
                                        Param::Float(f) if !f.is_finite() => Param::Text(f.to_string()),
                                        other => other,
                                    })
                                }).collect();
                                out.row(values)?;
                            }
                        }
                    }
                }};
            }

            match self {
                Self::My(conn, pool, pid) => network!(conn, pool, pid, my_value, false,
                    run.read_only.then_some("START TRANSACTION READ ONLY"), kill_mysql),
                Self::Pg(conn, pool, pid) => network!(conn, pool, pid, pg_value, true,
                    run.read_only.then_some("BEGIN READ ONLY"), kill_postgres),
                Self::Lite(conn) => {
                    let signal = stop.clone();
                    conn.lock_handle().boxed().await.map_err(db)?.set_progress_handler(1000, move || !signal.stopped());
                    let result = async {
                        if run.read_only { sqlx::query("PRAGMA query_only = ON").execute(&mut **conn).await.map_err(db)?; }
                        if run.transaction {
                            let mut tx = conn.begin().await.map_err(db)?;
                            collect!(&mut *tx, lite_value, false);
                            changed(run.expected, out.affected)?;
                            if let Some(file) = &mut out.file { file.data.flush().map_err(io)?; }
                            if stop.stopped() { return Err(canceled()); }
                            if run.rollback { tx.rollback().await.map_err(db)?; } else { tx.commit().await.map_err(db)?; }
                        } else {
                            collect!(&mut **conn, lite_value, false);
                        }
                        Ok::<(), DbError>(())
                    }.await;
                    conn.lock_handle().boxed().await.map_err(db)?.remove_progress_handler();
                    if run.read_only {
                        sqlx::query("PRAGMA query_only = OFF").execute(&mut **conn).await.map_err(db)?;
                    }
                    if stop.stopped() && result.is_err() { return Err(canceled()); }
                    result?;
                }
            }
            out.finish(dialect, started.elapsed().as_millis() as u64)
        })
    }
}

pub(super) async fn kill_mysql(conn: &mut sqlx::MySqlConnection, pid: u64) -> DbResult<()> {
    // KILL requires an integer token in the MySQL protocol grammar.
    let statement = format!("KILL QUERY {pid}");
    conn.execute(sqlx::raw_sql(&statement)).await.map_err(db)?;
    Ok(())
}

pub(super) async fn kill_postgres(conn: &mut sqlx::PgConnection, pid: i32) -> DbResult<()> {
    let sent: bool = sqlx::query_scalar("SELECT pg_cancel_backend($1)").bind(pid).fetch_one(conn).await.map_err(db)?;
    if !sent { return Err(DbError::new(DbErrorKind::Other, "PostgreSQL could not cancel this query.")); }
    Ok(())
}
