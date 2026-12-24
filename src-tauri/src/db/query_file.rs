use super::{query, query_script::{self, Splitter}, sql::Dialect, types::*};
use std::collections::VecDeque;
use std::io::{BufReader, Read, Write};
use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

const EDITOR_LIMIT: u64 = 4 * 1024 * 1024;

pub struct Script {
    reader: BufReader<std::fs::File>,
    splitter: Option<Splitter>,
    buf: String,
    pending: VecDeque<QueryStatement>,
    first: bool,
    line: usize,
}

impl Script {
    pub fn open(path: &Path, dialect: Dialect) -> DbResult<Self> {
        let file = std::fs::File::open(path).map_err(query::io)?;
        Ok(Self { reader: BufReader::new(file), splitter: Some(Splitter::new(dialect)), buf: String::new(), pending: VecDeque::new(), first: true, line: 1 })
    }

    pub fn next_statement(&mut self, stop: &query::Stop) -> DbResult<Option<QueryStatement>> {
        while self.pending.is_empty() && !stop.stopped() {
            let Some(splitter) = &mut self.splitter else { break };
            self.line = splitter.current_line();
            let n = query_script::read_line(&mut self.reader, &mut self.buf)?;
            if n == 0 {
                if let Some(splitter) = self.splitter.take() { self.pending.extend(splitter.finish()?); }
                break;
            }
            let text = if self.first { self.buf.trim_start_matches('\u{feff}') } else { &self.buf };
            self.first = false;
            self.pending.extend(splitter.push(text)?);
        }
        if stop.stopped() { return Ok(None); }
        Ok(self.pending.pop_front())
    }
}

pub async fn run(
    mut script: Script, conn: &mut query::QueryConnection, stop: &Arc<query::Stop>, first: usize,
    stop_on_error: bool, mut authorize: impl FnMut() -> DbResult<()>,
    mut progress: impl FnMut(QueryFileProgress, &str, i64, Instant, &DbResult<query::StoredResult>) -> DbResult<()>,
) -> DbResult<QueryFileResult> {
    let mut summary = QueryFileResult { next: first.max(1), ..Default::default() };
    let mut index = 0;
    loop {
        let statement = match script.next_statement(stop) {
            Ok(Some(statement)) => statement,
            Ok(None) => break,
            Err(error) => {
                summary.failed += 1;
                summary.ran += 1;
                summary.stopped = true;
                summary.next = index + 1;
                let failure = QueryFileProgress {
                    index: summary.next, line: script.line, sql: script.buf.trim().chars().take(220).collect(),
                    ok: false, error: Some(error.detail.clone().unwrap_or_else(|| error.message.clone())), ms: 0, rows: None,
                };
                progress(failure, "", super::lock::now_ms(), Instant::now(), &Err(error))?;
                return Ok(summary);
            }
        };
        index += 1;
        if index < first { continue; }
        authorize()?;
        let started = Instant::now();
        let time = super::lock::now_ms();
        let result = conn.execute(query::Run { database: "", sql: &statement.sql, read_only: false,
            transaction: false, expected: None, rollback: false, retain: false, page_size: query::PAGE }, stop.clone()).await;
        let canceled = stop.stopped() && result.as_ref().err().is_some_and(|e| e.message == query::canceled().message);
        let status = QueryFileProgress {
            index, line: statement.line, sql: statement.sql.chars().take(220).collect(),
            ok: result.is_ok(), error: result.as_ref().err().map(|e| e.detail.clone().unwrap_or_else(|| e.message.clone())),
            ms: started.elapsed().as_millis() as u64,
            rows: result.as_ref().ok().map(|out| if out.result.columns.is_empty() { out.result.affected } else { out.result.count }),
        };
        summary.ran += 1;
        summary.failed += usize::from(!status.ok);
        summary.next = if canceled { index } else { index + 1 };
        let failed = !status.ok;
        progress(status, &statement.sql, time, started, &result)?;
        if (failed && stop_on_error) || stop.stopped() {
            summary.stopped = true;
            return Ok(summary);
        }
    }
    summary.stopped = stop.stopped();
    Ok(summary)
}

/// Di atas ini file tidak dihitung dulu: isinya baru dibaca saat dijalankan.
const INFO_LIMIT: u64 = 64 * 1024 * 1024;

pub fn info(path: &Path, dialect: Dialect) -> DbResult<QueryFileInfo> {
    let bytes = std::fs::metadata(path).map_err(query::io)?.len();
    if bytes > INFO_LIMIT { return Ok(QueryFileInfo { bytes, lines: None, statements: None }); }
    let mut script = Script::open(path, dialect)?;
    let stop = query::Stop::default();
    let mut count = 0;
    let statements = loop {
        match script.next_statement(&stop) {
            Ok(Some(_)) => count += 1,
            Ok(None) => break Some(count),
            Err(_) => break None,
        }
    };
    let mut reader = BufReader::new(std::fs::File::open(path).map_err(query::io)?);
    let mut buf = String::new();
    let mut lines = 0;
    while query_script::read_line(&mut reader, &mut buf)? > 0 { lines += 1; }
    Ok(QueryFileInfo { bytes, lines: Some(lines), statements })
}

pub fn read(path: &Path, line: Option<usize>) -> DbResult<QueryFileText> {
    let file = std::fs::File::open(path).map_err(query::io)?;
    if file.metadata().map_err(query::io)?.len() <= EDITOR_LIMIT {
        let mut text = String::new();
        let n = file.take(EDITOR_LIMIT + 1).read_to_string(&mut text).map_err(query::io)?;
        if n as u64 > EDITOR_LIMIT { return Err(query::io("The SQL file grew while it was being opened.")); }
        return Ok(QueryFileText { text, first_line: 1, partial: false });
    }
    let mut reader = BufReader::new(file);
    let line = line.unwrap_or(1).max(1);
    let first = line.saturating_sub(25).max(1);
    let mut buf = String::new();
    let mut text = String::new();
    let mut first_line = first;
    for index in 1..=line.saturating_add(50) {
        if query_script::read_line(&mut reader, &mut buf)? == 0 { break; }
        if index < first { continue; }
        if text.len() + buf.len() > EDITOR_LIMIT as usize {
            if index > line { break; }
            text.clear();
            first_line = index;
            if index < line { first_line += 1; continue; }
            let mut limit = EDITOR_LIMIT as usize;
            while limit < buf.len() && !buf.is_char_boundary(limit) { limit -= 1; }
            text.push_str(&buf[..limit.min(buf.len())]);
            break;
        }
        text.push_str(&buf);
    }
    Ok(QueryFileText { text, first_line, partial: true })
}

pub fn save(path: &Path, text: &str) -> DbResult<()> {
    let dir = path.parent().ok_or_else(|| query::io("Choose a folder for the SQL file."))?;
    let mut temporary = tempfile::NamedTempFile::new_in(dir).map_err(query::io)?;
    temporary.write_all(text.as_bytes()).map_err(query::io)?;
    temporary.persist(path).map_err(query::io)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};

    #[tokio::test]
    async fn sqlite_script_stops_reports_line_and_resumes() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("fixture.sql");
        std::fs::write(&path, "CREATE TABLE customers (id INTEGER PRIMARY KEY);\nINSERT INTO customers VALUES (1);\n-- duplicate\nINSERT INTO customers VALUES (1);\nINSERT INTO customers VALUES (2);\n").unwrap();
        let pool = SqlitePoolOptions::new().connect_with(SqliteConnectOptions::new()
            .filename(dir.path().join("fixture.db")).create_if_missing(true)).await.unwrap();
        let mut conn = query::QueryConnection::Lite(pool.acquire().await.unwrap());
        let stop = Arc::new(query::Stop::default());
        assert_eq!(info(&path, Dialect::Sqlite).unwrap(), QueryFileInfo { bytes: std::fs::metadata(&path).unwrap().len(), lines: Some(5), statements: Some(4) });
        let mut log = Vec::new();
        let first = run(Script::open(&path, Dialect::Sqlite).unwrap(), &mut conn, &stop, 1, true, || Ok(()),
            |entry, _, _, _, _| { log.push(entry); Ok(()) }).await.unwrap();
        assert!(first.stopped);
        assert_eq!((first.ran, first.failed, first.next), (3, 1, 4));
        assert_eq!((log[2].index, log[2].line), (3, 4));
        assert!(log[2].error.is_some());
        let resumed = run(Script::open(&path, Dialect::Sqlite).unwrap(), &mut conn, &stop, first.next, true, || Ok(()),
            |entry, _, _, _, _| { log.push(entry); Ok(()) }).await.unwrap();
        assert_eq!((resumed.ran, resumed.failed), (1, 0));
        assert_eq!(log[3].index, 4);
        let rows: Vec<i64> = sqlx::query_scalar("SELECT id FROM customers ORDER BY id").fetch_all(&pool).await.unwrap();
        assert_eq!(rows, [1, 2]);
        std::fs::write(&path, "INSERT INTO customers VALUES (2);\nINSERT INTO customers VALUES (3);\n").unwrap();
        let continued = run(Script::open(&path, Dialect::Sqlite).unwrap(), &mut conn, &stop, 1, false, || Ok(()),
            |_, _, _, _, _| Ok(())).await.unwrap();
        assert_eq!((continued.ran, continued.failed, continued.stopped), (2, 1, false));
    }

    #[tokio::test]
    async fn sqlite_query_paging_rollback_and_cancel() {
        let dir = tempfile::tempdir().unwrap();
        let pool = SqlitePoolOptions::new().connect_with(SqliteConnectOptions::new()
            .filename(dir.path().join("fixture.db")).create_if_missing(true)).await.unwrap();
        sqlx::raw_sql("CREATE TABLE customers (id INTEGER PRIMARY KEY, score INT); INSERT INTO customers VALUES (1, 10), (2, 20);")
            .execute(&pool).await.unwrap();
        let mut conn = query::QueryConnection::Lite(pool.acquire().await.unwrap());
        let stop = Arc::new(query::Stop::default());
        let write = conn.execute(query::Run { database: "", sql: "UPDATE customers SET score = 0", read_only: false,
            transaction: true, expected: Some(1), rollback: false, retain: false, page_size: query::PAGE }, stop.clone()).await;
        assert!(write.err().unwrap().message.contains("Preview matched 1"));
        let score: i64 = sqlx::query_scalar("SELECT SUM(score) FROM customers").fetch_one(&pool).await.unwrap();
        assert_eq!(score, 30);
        let output = conn.execute(query::Run { database: "", sql: "WITH RECURSIVE x(i) AS (VALUES(1) UNION ALL SELECT i+1 FROM x WHERE i<201) SELECT i FROM x",
            read_only: true, transaction: false, expected: None, rollback: false, retain: true, page_size: query::PAGE }, stop.clone()).await.unwrap();
        assert_eq!((output.result.rows.len(), output.result.count, output.result.more), (200, 201, true));
        assert_eq!(output.page(1).unwrap(), [vec![CellValue::Int(201)]]);
        let signal = stop.clone();
        tokio::spawn(async move { tokio::time::sleep(std::time::Duration::from_millis(20)).await; signal.request(); });
        let canceled = conn.execute(query::Run { database: "", sql: "WITH RECURSIVE x(i) AS (VALUES(1) UNION ALL SELECT i+1 FROM x) SELECT count(*) FROM x",
            read_only: true, transaction: false, expected: None, rollback: false, retain: false, page_size: query::PAGE }, stop.clone()).await;
        assert_eq!(canceled.err().unwrap().message, query::canceled().message);
    }
}
