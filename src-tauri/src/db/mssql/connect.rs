//! Sambungan SQL Server: tingkat enkripsi, sertifikat, dan cara masuk.

use super::values::{error, io};
use super::MsClient;
use crate::db::types::*;
use tiberius::{error::Error, AuthMethod, Client, Config, EncryptionLevel};
use tokio::net::TcpStream;
use tokio_util::compat::TokioAsyncWriteCompatExt;

pub struct Server {
    config: Config,
    /// Alamat TCP. Berbeda dari host di `config` bila lewat tunnel SSH: sertifikat
    /// dan SPN tetap diperiksa terhadap nama server aslinya.
    addr: String,
    tls: TlsMode,
}

fn auth(conn: &Connection, password: &str) -> DbResult<AuthMethod> {
    if !conn.advanced.as_ref().is_some_and(|a| a.windows_auth) {
        return Ok(AuthMethod::sql_server(&conn.user, password));
    }
    #[cfg(windows)]
    {
        let user = conn.user.trim();
        Ok(if user.is_empty() { AuthMethod::Integrated } else { AuthMethod::windows(user, password) })
    }
    #[cfg(not(windows))]
    Err(DbError::new(DbErrorKind::Unsupported, "Windows authentication works only when Kova runs on Windows. Use a SQL Server login on this computer."))
}

impl Server {
    pub fn new(conn: &Connection, password: &str, host: &str, port: u16) -> DbResult<Self> {
        let mut config = Config::new();
        let name = conn.host.trim();
        config.host(if name.is_empty() { host } else { name });
        config.port(if conn.tunnel.is_some() { conn.port.unwrap_or(1433) } else { port });
        config.authentication(auth(conn, password)?);
        if !conn.database.trim().is_empty() {
            config.database(conn.database.trim());
        }
        config.application_name("Kova");
        // Off tetap mengenkripsi paket login agar password tidak terkirim terbuka.
        config.encryption(match conn.tls {
            TlsMode::Off => EncryptionLevel::Off,
            TlsMode::Prefer => EncryptionLevel::On,
            TlsMode::Require => EncryptionLevel::Required,
        });
        if conn.tls != TlsMode::Require || conn.advanced.as_ref().is_some_and(|a| a.trust_certificate) {
            config.trust_cert();
        }
        let addr = if host.contains(':') && !host.starts_with('[') { format!("[{host}]:{port}") } else { format!("{host}:{port}") };
        Ok(Self { config, addr, tls: conn.tls })
    }

    async fn attempt(&self) -> DbResult<Result<MsClient, Error>> {
        let tcp = TcpStream::connect(&self.addr).await.map_err(io)?;
        tcp.set_nodelay(true).map_err(io)?;
        Ok(Client::connect(self.config.clone(), tcp.compat_write()).await)
    }

    pub async fn connect(&self) -> DbResult<MsClient> {
        self.attempt().await?.map_err(|e| self.explain(e))
    }

    /// Sambungan pertama. Bila TLS gagal dan tidak diwajibkan, coba sekali lagi
    /// tanpa TLS (server lama yang hanya mengenal TLS 1.0 atau 1.1) dan ingat hasilnya.
    pub async fn negotiate(&mut self) -> DbResult<MsClient> {
        let first = match self.attempt().await? {
            Ok(client) => return Ok(client),
            Err(e) => e,
        };
        if self.tls == TlsMode::Require || !handshake_failed(&first) {
            return Err(self.explain(first));
        }
        self.config.encryption(EncryptionLevel::NotSupported);
        match self.attempt().await? {
            Ok(client) => Ok(client),
            Err(e @ Error::Server(_)) => Err(self.explain(e)),
            Err(_) => Err(self.explain(first)),
        }
    }

    fn explain(&self, e: Error) -> DbError {
        let detail = e.to_string();
        let message = match &e {
            Error::Tls(_) if detail.contains("certificate") =>
                "Kova could not verify the certificate of this SQL Server. Install its certificate authority on this computer, or turn on Trust server certificate in SSL.",
            Error::Tls(_) | Error::Io { .. } | Error::Protocol(_) if self.tls == TlsMode::Require && handshake_failed(&e) =>
                "The encrypted connection to SQL Server could not be set up. Kova needs TLS 1.2 or later on the server.",
            _ => return error(e),
        };
        DbError::new(DbErrorKind::Tls, message).with_detail(detail)
    }
}

/// Gagal sebelum login: TCP sudah tersambung, jadi putusnya soal enkripsi.
fn handshake_failed(e: &Error) -> bool {
    matches!(e, Error::Tls(_) | Error::Io { .. } | Error::Protocol(_))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn conn(tls: TlsMode, advanced: Advanced) -> Connection {
        let input = ConnectionInput {
            id: None, name: "acme-shop".into(), kind: DbKind::Mssql, host: "db.acme.test".into(), port: Some(1433), user: "acme".into(),
            database: "acme_shop".into(), production: false, color: None, group: None, tunnel: None, tls, advanced: Some(advanced), project_id: None,
        };
        crate::db::store::from_input(&input, "a".into(), Source::Saved, None)
    }

    #[test]
    fn address_supports_ipv6_and_tunnel() {
        let c = conn(TlsMode::Prefer, Advanced::default());
        assert_eq!(Server::new(&c, "", "::1", 1433).unwrap().addr, "[::1]:1433");
        let s = Server::new(&c, "", "127.0.0.1", 50123).unwrap();
        assert_eq!(s.addr, "127.0.0.1:50123");
        assert!(s.config.get_addr().starts_with("db.acme.test:"));
    }

    #[cfg(not(windows))]
    #[test]
    fn windows_sign_in_needs_windows() {
        let c = conn(TlsMode::Off, Advanced { windows_auth: true, ..Default::default() });
        assert_eq!(Server::new(&c, "", "db.acme.test", 1433).err().unwrap().kind, DbErrorKind::Unsupported);
    }

    #[test]
    fn errors_name_the_fix() {
        let s = Server::new(&conn(TlsMode::Require, Advanced::default()), "", "db.acme.test", 1433).unwrap();
        let e = s.explain(Error::Tls("invalid peer certificate: UnknownIssuer".into()));
        assert!(e.kind == DbErrorKind::Tls && e.message.contains("Trust server certificate"));
        let io = Error::Io { kind: std::io::ErrorKind::UnexpectedEof, message: "eof".into() };
        assert!(s.explain(io.clone()).message.contains("TLS 1.2"));
        let s = Server::new(&conn(TlsMode::Off, Advanced::default()), "", "db.acme.test", 1433).unwrap();
        assert_eq!(s.explain(io).kind, DbErrorKind::Network);
    }
}
