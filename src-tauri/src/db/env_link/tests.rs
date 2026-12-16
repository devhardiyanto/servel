use super::*;
use crate::commands::config::ProjectEnv;
use crate::db::session::{open, Pool};

fn fixture(path: &Path, text: &str) -> Project {
    std::fs::write(path.join(".env"), text).unwrap();
    Project {
        id: "shop".into(), name: "acme-shop".into(), path: path.to_string_lossy().into_owned(),
        ..Project::default()
    }
}

#[test]
fn akhiran_dan_jenis_koneksi_ditebak_dari_blok_terpilih() {
    let dir = tempfile::tempdir().unwrap();
    for (database, user, password) in [
        ("DATABASE", "USER", "PASSWORD"), ("NAME", "USERNAME", "PASS"), ("DB", "USER", "PASS"),
    ] {
        let project = fixture(dir.path(), &format!(
            "DB_CONNECTION=mysql\nDB_LOG_CONNECTION=pgsql\nDB_LOG_HOST=localhost\nDB_LOG_PORT=\nDB_LOG_{database}=logs\nDB_LOG_{user}=reader\nDB_LOG_{password}=hidden\n"
        ));
        let source = EnvSource { kind: EnvSourceKind::File, name: ".env".into() };
        let block = Block::read(&project, &source).unwrap();
        let guess = block.guess(&project, [2, 7]).unwrap();
        assert_eq!(guess.name, "acme-shop · log");
        assert_eq!(guess.kind, DbKind::Postgres);
        assert!(!guess.production);
        let (input, pw, _) = assemble(guess.kind, &guess.keys, &block.values(), dir.path(), ".env").unwrap();
        assert_eq!(input.port, Some(5432));
        assert_eq!(input.database, "logs");
        assert_eq!(input.user, "reader");
        assert_eq!(pw, "hidden");
        assert!(block.guess(&project, [0, 2]).is_err());
    }
    let values = store::parse_dotenv("REDIS_HOST=localhost\nREDIS_DB=3\nREDIS_PASSWORD=null");
    let block = Block { rows: values.clone().into_iter().collect() };
    let guess = block.guess(&Project::default(), [1, 3]).unwrap();
    // Ctrl+Klik: hanya baris yang dipilih ikut dipetakan.
    let host_line = block.rows.iter().position(|(k, _)| k == "REDIS_HOST").unwrap() + 1;
    let picked = block.guess_picked(&Project::default(), [1, 3], &[host_line]).unwrap();
    assert_eq!(picked.keys.host.as_deref(), Some("REDIS_HOST"));
    assert!(picked.keys.password.is_none() && picked.keys.database.is_none());
    assert_eq!(guess.kind, DbKind::Redis);
    let (input, pw, _) = assemble(guess.kind, &guess.keys, &values, dir.path(), ".env").unwrap();
    assert_eq!(input.database, "3");
    assert!(pw.is_empty());
}

#[test]
fn override_lokal_tidak_mengganti_env_dan_bisa_dilepas() {
    let values = store::parse_dotenv("DB_HOST=localhost\nDB_PORT=5432\nDB_PASSWORD=fixture");
    let keys = EnvKeys { host: Some("DB_HOST".into()), port: Some("DB_PORT".into()),
        password: Some("DB_PASSWORD".into()), ..Default::default() };
    let local = EnvOverrides { host: Some("db.example.test".into()), port: Some(6432),
        database: Some("analytics".into()), user: Some("reader".into()), password: true };
    let (input, pw, _) = assemble_with(DbKind::Postgres, &keys, &values, Path::new("."), ".env", &local).unwrap();
    assert_eq!(input.host, "db.example.test");
    assert_eq!(input.port, Some(6432));
    assert_eq!(input.database, "analytics");
    assert_eq!(input.user, "reader");
    assert!(pw.is_empty());
    let (original, pw, _) = assemble(DbKind::Postgres, &keys, &values, Path::new("."), ".env").unwrap();
    assert_eq!(original.host, "localhost");
    assert_eq!(original.port, Some(5432));
    assert_eq!(pw, "fixture");
}

#[test]
fn redis_azure_memakai_tls_dan_menyamarkan_passwd() {
    let dir = tempfile::tempdir().unwrap();
    let project = fixture(dir.path(), "REDIS_HOST=cache.redis.cache.windows.net\nREDIS_PORT=6380\nREDIS_PASSWD=fixture1\n# REDIS_PASSWD=fixture2\n");
    let source = EnvSource { kind: EnvSourceKind::File, name: ".env".into() };
    let block = Block::read(&project, &source).unwrap();
    let guess = block.guess(&project, [1, 3]).unwrap();
    assert_eq!(guess.keys.password.as_deref(), Some("REDIS_PASSWD"));
    let preview = block.preview(&project.id, &source, &[]);
    assert!(preview[2..].iter().all(|row| row.secret && !row.value.contains("fixture")));
    let (mut input, _, _) = assemble(guess.kind, &guess.keys, &block.values(), dir.path(), ".env").unwrap();
    assert_eq!(input.tls, TlsMode::Require);
    input.tls = TlsMode::Off;
    let mut conn = store::from_input(&input, "test".into(), Source::Linked, None);
    conn.link = Some(EnvLink { overrides: EnvOverrides::default(), project_id: project.id.clone(), source, keys: guess.keys, lines: [1, 3], picks: vec![] });
    let target = resolve(&project, conn.clone()).unwrap().target;
    assert_eq!(target.conn.tls, TlsMode::Require);
    assert_eq!(target.conn.database, "0");
    assert!(target.conn.user.is_empty());
    assert_eq!(target.password.as_deref(), Some("fixture1"));
    std::fs::write(dir.path().join(".env"), "REDIS_HOST=localhost\nREDIS_PORT=6379\nREDIS_PASSWD=null\n").unwrap();
    conn.tls = TlsMode::Prefer;
    assert_eq!(resolve(&project, conn.clone()).unwrap().target.conn.tls, TlsMode::Off);
    conn.tls = TlsMode::Require;
    assert_eq!(resolve(&project, conn).unwrap().target.conn.tls, TlsMode::Require);
    assert!(!project::azure_redis("cache.redis.cache.windows.net.example.test"));
}

#[test]
fn azure_postgres_with_group_after_field_and_explicit_tls() {
    let dir = tempfile::tempdir().unwrap();
    let project = fixture(dir.path(), "DB_HOST_REPORTING_APP=shop.postgres.database.azure.com\nDB_PORT_REPORTING_APP=6432\nDB_DATABASE_REPORTING_APP=analytics\nDB_USERNAME_REPORTING_APP=reader\nDB_PASS_REPORTING_APP=example\n");
    let source = EnvSource { kind: EnvSourceKind::File, name: ".env".into() };
    let block = Block::read(&project, &source).unwrap();
    let guess = block.guess(&project, [1, 5]).unwrap();
    assert_eq!(guess.kind, DbKind::Postgres);
    assert_eq!(guess.name, "acme-shop · reporting_app");
    assert!(guess.production);
    assert!(block.preview(&project.id, &source, &[])[4].secret);
    let (mut input, pw, _) = assemble(guess.kind, &guess.keys, &block.values(), dir.path(), ".env").unwrap();
    assert_eq!(input.port, Some(6432));
    assert_eq!(input.database, "analytics");
    assert_eq!(input.user, "reader");
    assert_eq!(pw, "example");
    input.tls = TlsMode::Require;
    let mut conn = store::from_input(&input, "test".into(), Source::Linked, None);
    conn.link = Some(EnvLink { overrides: EnvOverrides::default(), project_id: project.id.clone(), source, keys: guess.keys, lines: [1, 5], picks: vec![] });
    assert_eq!(resolve(&project, conn).unwrap().target.conn.tls, TlsMode::Require);
    assert_eq!(azure_driver("SHOP.POSTGRES.DATABASE.AZURE.COM."), Some(DbKind::Postgres));
    assert_eq!(azure_driver("shop.postgres.database.azure.com.example.test"), None);
    assert_eq!(field_parts("DB_CONNECTION_REPORTING_APP"), Some(("REPORTING_APP", "CONNECTION")));
}

#[test]
fn url_tanpa_dan_dengan_kredensial_termasuk_mongo_srv() {
    for (suffix, uri, kind, pw) in [
        ("URI", "mongodb+srv://user:secret@cluster.example.test/app", DbKind::Mongodb, "secret"),
        ("DSN", "mongodb://localhost/app", DbKind::Mongodb, ""),
        ("URI", "mongodb://db.example.test:27017,db2.example.test:27017/app", DbKind::Mongodb, ""),
        ("URL", "postgres://reader:p%40ss@db.example.test:5433/app", DbKind::Postgres, "p@ss"),
        ("DSN", "postgresql://localhost/app", DbKind::Postgres, ""),
        ("URL", "mysql://localhost/app", DbKind::Mysql, ""),
        ("URL", "mariadb://localhost/app", DbKind::Mariadb, ""),
        ("URL", "rediss://:secret@db.example.test/2", DbKind::Redis, "secret"),
        ("URI", "redis://localhost", DbKind::Redis, ""),
        ("URL", "sqlite:relative.sqlite", DbKind::Sqlite, ""),
    ] {
        let block = Block { rows: vec![(format!("DATABASE_{suffix}"), uri.into())] };
        let guess = block.guess(&Project::default(), [1, 1]).unwrap();
        assert_eq!(guess.kind, kind);
        let (input, password, mongo) = assemble(kind, &guess.keys, &block.values(), Path::new("demo"), "Default").unwrap();
        assert_eq!(password, pw);
        assert_eq!(mongo.as_deref(), (kind == DbKind::Mongodb).then_some(uri));
        assert_eq!(guess.production, uri.contains("example.test"));
        if kind == DbKind::Sqlite { assert_eq!(Path::new(&input.database), Path::new("demo").join("relative.sqlite")); }
        if uri.starts_with("postgres:") { assert_eq!(input.port, Some(5433)); }
        if uri.starts_with("rediss:") { assert_eq!(input.tls, TlsMode::Require); }
    }
}

#[test]
fn sumber_berlapis_dan_pratinjau_menyamarkan_rahasia() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let mut project = fixture(root, "# database\nDB_CONNECTION=mysql\nDB_HOST=localhost\nDB_DATABASE=base\nDB_PASSWORD=hidden1\nAPI_SECRET=hidden2\nTOKEN=hidden3\nAPP_KEY=hidden4\nDATA_URL=mysql://user:hidden5@db.example.test/app\n");
    project.env.insert("DB_DATABASE".into(), "analytics".into());
    project.envs.push(ProjectEnv {
        name: "staging".into(),
        vars: Values::from([("DB_HOST".into(), "db.example.test".into())]),
    });
    std::fs::write(root.join(".env.local"), "").unwrap();
    std::fs::write(root.join(".env.example"), "").unwrap();
    let all = sources(&project).unwrap();
    assert_eq!(all.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(), [".env", ".env.local", "Default", "staging"]);
    assert!(read_env(root, ".env.local/../.env", false).is_err());
    let block = Block::read(&project, &all[0]).unwrap();
    let connection = legacy(&project).unwrap().unwrap();
    let preview = block.preview(&project.id, &all[0], std::slice::from_ref(&connection));
    assert!(preview[0].comment);
    assert_eq!(preview[2].line, 3);
    assert_eq!(preview[2].used_by.as_deref(), Some("acme-shop · main"));
    assert!(preview[4..].iter().all(|line| line.secret && line.value == "••••••••"));
    assert!(!serde_json::to_string(&preview).unwrap().contains("hidden"));
    let mut connection = connection;
    connection.link.as_mut().unwrap().source = all[3].clone();
    let resolved = resolve(&project, connection).unwrap();
    assert!(resolved.remote);
    assert_eq!(resolved.target.conn.database, "analytics");
    assert_eq!(resolved.target.conn.host, "db.example.test");
    assert!(!serde_json::to_string(&resolved.target.conn).unwrap().contains("hidden"));
    let keys = EnvKeys { host: Some("DB_PASSWORD".into()), ..Default::default() };
    assert!(assemble(DbKind::Mysql, &keys, &block.values(), root, ".env").is_err());
    let values = Values::from([("DATA_URL".into(), "sqlite://user:hidden@example.test/demo".into())]);
    let keys = EnvKeys { url: Some("DATA_URL".into()), ..Default::default() };
    assert!(assemble(DbKind::Sqlite, &keys, &values, root, ".env").is_err());
    let keys = EnvKeys { url: Some("DB_PASSWORD".into()), ..Default::default() };
    assert!(assemble(DbKind::Sqlite, &keys, &block.values(), root, ".env").is_err());
}

#[tokio::test]
async fn sqlite_membaca_ulang_env_saat_terhubung_dan_menolak_key_hilang() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let implicit = fixture(root, "DB_CONNECTION=sqlite");
    let old = legacy(&implicit).unwrap().unwrap();
    assert_eq!(Path::new(&resolve(&implicit, old).unwrap().target.conn.database), root.join("database/database.sqlite"));
    let project = fixture(root, "DB_CONNECTION=sqlite\nDB_DATABASE=first.db");
    let conn = legacy(&project).unwrap().unwrap();
    for (i, name) in ["first.db", "second.db"].into_iter().enumerate() {
        std::fs::write(root.join(".env"), format!("DB_CONNECTION=sqlite\nDB_DATABASE={name}")).unwrap();
        std::fs::File::create(root.join(name)).unwrap();
        let target = resolve(&project, conn.clone()).unwrap().target;
        assert_eq!(Path::new(&target.conn.database), root.join(name));
        let session = open(target, &mut vec![]).await.unwrap();
        let Pool::Lite(pool) = &session.pool else { panic!("SQLite") };
        let count: i64 = sqlx::query_scalar("SELECT count(*) FROM sqlite_schema WHERE name = 'test_data'").fetch_one(pool).await.unwrap();
        assert_eq!(count, 0);
        if i == 0 { sqlx::query("CREATE TABLE test_data(id INTEGER PRIMARY KEY)").execute(pool).await.unwrap(); }
        session.close().await;
    }
    std::fs::write(root.join(".env"), "DB_CONNECTION=sqlite").unwrap();
    let err = resolve(&project, conn).err().unwrap();
    assert_eq!(err.kind, DbErrorKind::NotFound);
    assert!(err.message.contains("DB_DATABASE is missing from .env"));
}
