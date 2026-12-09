//! Klasifikasi pesan error driver → `DbErrorKind` + kalimat untuk manusia.

use super::types::*;

/// Jenis error dari teks driver (MySQL, Postgres, SQLite, Redis, MongoDB, SSH).
pub fn classify(detail: &str) -> DbErrorKind {
    let m = detail.to_ascii_lowercase();
    let has = |xs: &[&str]| xs.iter().any(|x| m.contains(x));
    if has(&["access denied", "password authentication failed", "authentication failed", "wrongpass", "noauth", "invalid password",
        "invalid username-password", "auth failed", "authentication is required", "no password supplied", "pg_hba.conf",
        "client does not support authentication", "1045 (28000)", "28p01", "28000"]) {
        return DbErrorKind::Auth;
    }
    if has(&["certificate", "tls", "ssl", "handshake failure", "unknownissuer", "invalid peer"]) {
        return DbErrorKind::Tls;
    }
    if has(&["timed out", "timeout", "deadline has elapsed", "server selection timeout"]) {
        return DbErrorKind::Timeout;
    }
    let missing = (m.contains("database \"") || m.contains("relation \"")) && m.contains("does not exist");
    if missing || has(&["unknown database", "doesn't exist", "unable to open database file", "no such file",
        "cannot find the file", "1049 (42000)", "3d000", "no such table"]) {
        return DbErrorKind::NotFound;
    }
    if has(&["connection refused", "actively refused", "os error 111", "os error 10061", "no route to host", "network is unreachable",
        "failed to lookup address", "name or service not known", "nodename nor servname", "no such host", "temporary failure in name resolution",
        "connection reset", "broken pipe", "connection closed", "unexpected end of file", "unexpected eof", "connection aborted",
        "os error 10054", "os error 104", "pool closed", "io error", "error communicating with database", "server has gone away",
        "lost connection"]) {
        return DbErrorKind::Network;
    }
    if has(&["error returned from database", "syntax error", "sql", "constraint", "duplicate", "violates", "near \""]) {
        return DbErrorKind::Sql;
    }
    DbErrorKind::Other
}

/// Kalimat standar per jenis.
pub fn message(kind: DbErrorKind) -> &'static str {
    match kind {
        DbErrorKind::Auth => "The server rejected the user name or password.",
        DbErrorKind::Network => "Could not reach the database server; check the host, port and that the server is running.",
        DbErrorKind::Timeout => "The database server did not answer in time.",
        DbErrorKind::Tls => "The secure (TLS) connection could not be set up.",
        DbErrorKind::NotFound => "The database or file was not found.",
        DbErrorKind::Tunnel => "The SSH tunnel could not be opened.",
        DbErrorKind::Keyring => "The OS keychain could not be read or written.",
        DbErrorKind::Locked => "This is a production connection; unlock it before making changes.",
        DbErrorKind::Sql => "The database returned an error for this query.",
        DbErrorKind::Unsupported => "This is not supported yet.",
        DbErrorKind::Other => "Something went wrong talking to the database.",
    }
}

/// Error dari teks driver, sudah diklasifikasi.
pub fn from_detail(detail: impl Into<String>) -> DbError {
    let detail = detail.into();
    let kind = classify(&detail);
    DbError::new(kind, message(kind)).with_detail(detail)
}

/// Error sqlx: pakai kode database bila ada, selain itu teks.
pub fn from_sqlx(e: &sqlx::Error) -> DbError {
    match e {
        sqlx::Error::PoolTimedOut => DbError::new(DbErrorKind::Timeout, message(DbErrorKind::Timeout)).with_detail(e.to_string()),
        sqlx::Error::Tls(_) => DbError::new(DbErrorKind::Tls, message(DbErrorKind::Tls)).with_detail(e.to_string()),
        sqlx::Error::Io(_) | sqlx::Error::PoolClosed | sqlx::Error::WorkerCrashed => {
            let mut err = from_detail(e.to_string());
            if !matches!(err.kind, DbErrorKind::Timeout | DbErrorKind::NotFound) {
                err.kind = DbErrorKind::Network;
                err.message = message(DbErrorKind::Network).into();
            }
            err
        }
        sqlx::Error::Database(db) => {
            let detail = e.to_string();
            let kind = match classify(&detail) {
                DbErrorKind::Other => DbErrorKind::Sql,
                k => k,
            };
            let msg = if kind == DbErrorKind::Sql { format!("The database returned an error: {}", one_line(db.message())) } else { message(kind).to_string() };
            DbError::new(kind, msg).with_detail(detail)
        }
        _ => from_detail(e.to_string()),
    }
}

fn one_line(s: &str) -> String {
    let s = s.lines().next().unwrap_or("").trim();
    let s = s.replace('\u{2014}', ",");
    if s.ends_with('.') { s } else { format!("{}.", s) }
}

/// Error yang menandakan koneksi putus (layak reconnect sekali).
pub fn is_dropped(e: &DbError) -> bool {
    matches!(e.kind, DbErrorKind::Network)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_driver_messages() {
        let cases = [
            ("error returned from database: 1045 (28000): Access denied for user 'root'@'localhost' (using password: YES)", DbErrorKind::Auth),
            ("error returned from database: password authentication failed for user \"postgres\"", DbErrorKind::Auth),
            ("WRONGPASS invalid username-password pair or user is disabled.", DbErrorKind::Auth),
            ("Command failed: Authentication failed. SCRAM failure: bad auth", DbErrorKind::Auth),
            ("error communicating with database: Connection refused (os error 111)", DbErrorKind::Network),
            ("error communicating with database: No connection could be made because the target machine actively refused it. (os error 10061)", DbErrorKind::Network),
            ("error communicating with database: failed to lookup address information: Name or service not known", DbErrorKind::Network),
            ("pool timed out while waiting for an open connection", DbErrorKind::Timeout),
            ("Server selection timeout: No available servers", DbErrorKind::Timeout),
            ("error occurred while attempting to establish a TLS connection: invalid peer certificate: UnknownIssuer", DbErrorKind::Tls),
            ("error returned from database: 1049 (42000): Unknown database 'acme_shop'", DbErrorKind::NotFound),
            ("error returned from database: database \"analytics\" does not exist", DbErrorKind::NotFound),
            ("error returned from database: (code: 14) unable to open database file", DbErrorKind::NotFound),
            ("error returned from database: 1064 (42000): You have an error in your SQL syntax", DbErrorKind::Sql),
            ("weird", DbErrorKind::Other),
        ];
        for (msg, kind) in cases {
            assert_eq!(classify(msg), kind, "{}", msg);
        }
    }

    #[test]
    fn messages_have_no_em_dash() {
        for k in [DbErrorKind::Auth, DbErrorKind::Network, DbErrorKind::Timeout, DbErrorKind::Tls, DbErrorKind::NotFound, DbErrorKind::Tunnel,
            DbErrorKind::Keyring, DbErrorKind::Locked, DbErrorKind::Sql, DbErrorKind::Unsupported, DbErrorKind::Other] {
            assert!(!message(k).contains('\u{2014}'));
        }
        let e = from_detail("Connection refused (os error 111)");
        assert_eq!(e.kind, DbErrorKind::Network);
        assert_eq!(e.detail.as_deref(), Some("Connection refused (os error 111)"));
    }
}
