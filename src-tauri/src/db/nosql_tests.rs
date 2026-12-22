//! Uji server lokal opsional. Fixture memakai prefiks/database sementara.
use super::{
    mongo_browser as mongo, redis_browser as redis,
    session::{self, Pool, Session, Target},
    store,
    types::*,
};
use mongodb::bson::doc;

async fn connect(kind: DbKind, variable: &str) -> Session {
    let port = std::env::var(variable)
        .unwrap_or_else(|_| panic!("Isi {variable} dengan port server uji lokal."));
    let input = ConnectionInput {
        project_id: None,
        id: None,
        name: "fixture".into(),
        kind,
        host: "127.0.0.1".into(),
        port: Some(port.parse().unwrap()),
        user: String::new(),
        database: String::new(),
        production: false,
        color: None,
        group: None,
        tunnel: None,
        tls: TlsMode::Off,
        advanced: None,
    };
    let conn = store::from_input(&input, store::new_id(), Source::Saved, None);
    session::open(
        Target {
            conn,
            password: None,
            tunnel_secret: None,
        },
        &mut Vec::new(),
    )
    .await
    .unwrap()
}

#[tokio::test]
#[ignore = "butuh Redis sementara pada KOVA_TEST_REDIS_PORT"]
async fn redis_server_lokal_memindai_semua_tipe_dan_mengelola_ttl() {
    let session = connect(DbKind::Redis, "KOVA_TEST_REDIS_PORT").await;
    let prefix = format!("kova:{}", store::new_id());
    let commands = [
        format!("SET {prefix}:string 'hello world'"),
        format!("HSET {prefix}:hash field value"),
        format!("RPUSH {prefix}:list one two"),
        format!("SADD {prefix}:set alpha beta"),
        format!("ZADD {prefix}:zset 1 alpha"),
        format!("XADD {prefix}:stream * field value"),
    ];
    for command in commands {
        redis::console(&session, redis::console_command(&command).unwrap())
            .await
            .unwrap();
    }
    let mut cursor = "0".to_owned();
    let mut keys = Vec::new();
    loop {
        let page = redis::scan(&session, &cursor, &format!("{prefix}:*"))
            .await
            .unwrap();
        keys.extend(page.keys);
        cursor = page.cursor;
        if cursor == "0" {
            break;
        }
    }
    keys.sort_by(|a, b| a.name.cmp(&b.name));
    keys.dedup_by(|a, b| a.token == b.token);
    assert_eq!(keys.len(), 6);
    for key in &keys {
        let details = redis::value(&session, &key.token).await.unwrap();
        assert_eq!(key.kind, details.kind);
        assert!(!details.data.is_null());
        assert_eq!(details.ttl, None);
    }
    let key = &keys[0].token;
    redis::expiry(&session, key, Some(90)).await.unwrap();
    assert!(redis::value(&session, key).await.unwrap().ttl.is_some());
    redis::expiry(&session, key, None).await.unwrap();
    assert_eq!(redis::value(&session, key).await.unwrap().ttl, None);
    let tokens = keys.into_iter().map(|key| key.token).collect::<Vec<_>>();
    assert_eq!(redis::delete(&session, &tokens).await.unwrap(), 6);
    session.close().await;
}

#[tokio::test]
#[ignore = "butuh MongoDB sementara pada KOVA_TEST_MONGO_PORT"]
async fn mongo_server_lokal_menelusuri_dan_menyimpan_dokumen_dan_index() {
    let session = connect(DbKind::Mongodb, "KOVA_TEST_MONGO_PORT").await;
    let target = MongoCollection {
        database: format!("kova_{}", store::new_id()),
        name: "requests".into(),
    };
    let Pool::Mongo(client) = &session.pool else {
        panic!("sesi MongoDB diperlukan")
    };
    let db = client.database(&target.database);
    db.create_collection(&target.name)
        .validator(doc! { "status": { "$type": "int" } })
        .await
        .unwrap();
    let initial = r#"{"_id":{"$oid":"6750a1c2e8f1000000000000"},"z":9,"status":500}"#;
    mongo::save(&session, &target, None, initial).await.unwrap();
    let page = mongo::find(
        &session,
        &target,
        MongoFind {
            filter: r#"{"status":{"$gte":500}}"#.into(),
            sort: r#"{"z":-1,"status":1}"#.into(),
            projection: r#"{"status":1}"#.into(),
            offset: 0,
            limit: 50,
        },
    )
    .await
    .unwrap();
    assert_eq!(page.documents.len(), 1);
    assert!(!page.documents[0].contains("\"z\""));
    let full = mongo::get(&session, &target, &page.documents[0])
        .await
        .unwrap();
    let changed = full.replace("500", "503");
    mongo::save(&session, &target, Some(&full), &changed)
        .await
        .unwrap();
    assert!(mongo::save(&session, &target, Some(&full), &changed)
        .await
        .is_err());
    mongo::create_index(
        &session,
        &target,
        MongoIndexInput {
            keys: r#"{"status":-1,"z":1}"#.into(),
            name: "status_z".into(),
            unique: false,
        },
    )
    .await
    .unwrap();
    assert!(mongo::indexes(&session, &target)
        .await
        .unwrap()
        .iter()
        .any(|index| index.contains("status_z")));
    mongo::drop_index(&session, &target, "status_z")
        .await
        .unwrap();
    assert!(mongo::validation(&session, &target)
        .await
        .unwrap()
        .validator
        .contains("status"));
    assert!(
        mongo::tree(&session, std::slice::from_ref(&target.database))
            .await
            .unwrap()
            .iter()
            .any(|node| node.name == target.name)
    );
    mongo::delete(&session, &target, &changed).await.unwrap();
    assert!(mongo::get(&session, &target, &changed).await.is_err());
    db.drop().await.unwrap();
    session.close().await;
}
