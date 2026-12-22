//! Uji enkripsi terhadap SQL Server sungguhan (`#[ignore]`). Tiga server:
//! `KOVA_MSSQL_PORT` bawaan (sertifikat buatan sendiri), `KOVA_MSSQL_CA_PORT` wajib
//! enkripsi dengan sertifikat `localhost` dari CA di `SSL_CERT_FILE`, dan
//! `KOVA_MSSQL_OLD_PORT` yang hanya mengenal TLS 1.0. Lihat `docs/tasks/v3.39.16-kova-database-mssql-tls.md`.

use crate::db::session::{self, Pool, Target};
use crate::db::store;
use crate::db::types::*;

fn port(var: &str) -> Option<u16> {
    std::env::var(var).ok()?.parse().ok()
}

async fn encrypted(port: u16, tls: TlsMode, trust: bool) -> DbResult<bool> {
    let input = ConnectionInput {
        project_id: None, id: None, name: "acme".into(), kind: DbKind::Mssql, host: "localhost".into(), port: Some(port), user: "sa".into(),
        database: String::new(), production: false, color: None, group: None, tunnel: None, tls,
        advanced: Some(Advanced { trust_certificate: trust, ..Default::default() }),
    };
    let conn = store::from_input(&input, "it".into(), Source::Saved, None);
    let password = std::env::var("KOVA_MSSQL_PASSWORD").ok();
    let s = session::open(Target { conn, password, tunnel_secret: None }, &mut Vec::new()).await?;
    let Pool::Ms(pool) = &s.pool else { panic!("mssql pool") };
    // Koneksi query editor harus memakai tingkat enkripsi yang sama.
    let mut client = pool.dedicated("master").await?;
    let sql = "SELECT encrypt_option FROM sys.dm_exec_connections WHERE session_id = @@SPID";
    let rows = client.simple_query(sql).await.unwrap().into_first_result().await.unwrap();
    Ok(rows[0].get::<&str, _>(0) == Some("TRUE"))
}

#[tokio::test]
#[ignore]
async fn self_signed_server() {
    let Some(p) = port("KOVA_MSSQL_PORT") else { return };
    assert!(!encrypted(p, TlsMode::Off, false).await.unwrap());
    assert!(encrypted(p, TlsMode::Prefer, false).await.unwrap());
    assert!(encrypted(p, TlsMode::Require, true).await.unwrap());
    let e = encrypted(p, TlsMode::Require, false).await.unwrap_err();
    assert!(e.kind == DbErrorKind::Tls && e.message.contains("Trust server certificate"), "{e:?}");
}

#[tokio::test]
#[ignore]
async fn server_that_forces_encryption() {
    let Some(p) = port("KOVA_MSSQL_CA_PORT") else { return };
    assert!(encrypted(p, TlsMode::Require, false).await.unwrap());
    assert!(encrypted(p, TlsMode::Prefer, false).await.unwrap());
    assert!(encrypted(p, TlsMode::Off, false).await.unwrap());
}

#[tokio::test]
#[ignore]
async fn server_with_old_tls_only() {
    let Some(p) = port("KOVA_MSSQL_OLD_PORT") else { return };
    assert!(!encrypted(p, TlsMode::Prefer, false).await.unwrap());
    assert!(!encrypted(p, TlsMode::Off, false).await.unwrap());
    let e = encrypted(p, TlsMode::Require, true).await.unwrap_err();
    assert!(e.kind == DbErrorKind::Tls && e.message.contains("TLS 1.2"), "{e:?}");
}
