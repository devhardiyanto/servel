use super::*;
use super::values::TRUNCATE_AT;
use crate::db::sql::Param;

#[tokio::test]
async fn redis_tls_memulai_handshake_sebelum_autentikasi() {
    use tokio::io::AsyncReadExt;
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let input = ConnectionInput {
        project_id: None,
        id: None, name: "analytics".into(), kind: DbKind::Redis, host: "localhost".into(),
        port: Some(listener.local_addr().unwrap().port()), user: String::new(), database: "0".into(),
        production: true, color: None, group: None, tunnel: None, tls: TlsMode::Require, advanced: None,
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
        project_id: None,
        id: None, name: "analytics".into(), kind: DbKind::Postgres, host: "localhost".into(),
        port: Some(listener.local_addr().unwrap().port()), user: "reader".into(), database: "analytics".into(),
        production: true, color: None, group: None, tunnel: None, tls: TlsMode::Off, advanced: None,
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
