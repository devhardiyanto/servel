//! Daftar database Redis (0..N) beserta jumlah key, untuk pohon koneksi.
//! Setiap database dibuka lewat id turunan `<id>#db<N>` yang punya sesinya
//! sendiri, jadi `SELECT` tidak pernah dijalankan pada koneksi bersama.
use super::{errors::from_detail, session::{Pool, Session}, types::*};

/// Pemisah id koneksi dan nomor database Redis.
pub const SEP: &str = "#db";
/// Jumlah database bawaan Redis bila `CONFIG GET databases` ditolak.
const DEFAULT_COUNT: u32 = 16;
/// Batas wajar supaya konfigurasi aneh tidak membuat ribuan node.
const MAX_COUNT: u32 = 256;

/// `("abc", Some(3))` untuk `abc#db3`; id biasa = `(id, None)`.
pub fn split(id: &str) -> (&str, Option<u32>) {
    match id.rsplit_once(SEP) {
        Some((base, n)) if !base.is_empty() => match n.parse::<u32>() {
            Ok(n) if n < MAX_COUNT => (base, Some(n)),
            _ => (id, None),
        },
        _ => (id, None),
    }
}

/// `dbN:keys=K,...` dari `INFO keyspace` menjadi (N, K).
pub fn keyspace(info: &str) -> Vec<(u32, u64)> {
    info.lines()
        .filter_map(|line| {
            let (db, rest) = line.trim().strip_prefix("db")?.split_once(':')?;
            let keys = rest.split(',').find_map(|kv| kv.strip_prefix("keys="))?;
            Some((db.parse().ok()?, keys.parse().ok()?))
        })
        .collect()
}

/// Node database untuk pohon: semua nomor 0..count, jumlah key 0 bila kosong.
pub fn nodes(count: u32, used: &[(u32, u64)]) -> Vec<TreeNode> {
    (0..count.clamp(1, MAX_COUNT))
        .map(|n| {
            let keys = used.iter().find(|(db, _)| *db == n).map(|(_, k)| *k).unwrap_or(0);
            TreeNode {
                path: vec![n.to_string()],
                name: format!("db{n}"),
                kind: NodeKind::Database,
                detail: Some(keys.to_string()),
                has_children: false,
            }
        })
        .collect()
}

pub async fn tree(session: &Session) -> DbResult<Vec<TreeNode>> {
    let Pool::Redis(connection) = &session.pool else {
        return Err(DbError::new(DbErrorKind::Unsupported, "Choose a Redis connection."));
    };
    let mut con = connection.clone();
    let timeout = super::session::STEP_TIMEOUT;
    let info: String = tokio::time::timeout(timeout, redis::cmd("INFO").arg("keyspace").query_async(&mut con))
        .await
        .map_err(|_| DbError::new(DbErrorKind::Timeout, "The Redis command timed out."))?
        .map_err(|e| from_detail(e.to_string()))?;
    let cluster: Option<String> = tokio::time::timeout(timeout, redis::cmd("INFO").arg("cluster").query_async(&mut con)).await.ok().and_then(|r| r.ok());
    let count = if cluster.is_some_and(|c| c.contains("cluster_enabled:1")) {
        1
    } else {
        // Redis terkelola sering menolak CONFIG; pakai jumlah bawaan.
        let reply: Option<Vec<String>> = tokio::time::timeout(timeout, redis::cmd("CONFIG").arg("GET").arg("databases").query_async(&mut con)).await.ok().and_then(|r| r.ok());
        reply.and_then(|r| r.get(1).and_then(|n| n.parse().ok())).unwrap_or(DEFAULT_COUNT)
    };
    Ok(nodes(count, &keyspace(&info)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn id_turunan_database() {
        assert_eq!(split("abc#db3"), ("abc", Some(3)));
        assert_eq!(split("abc"), ("abc", None));
        assert_eq!(split("abc#dbx"), ("abc#dbx", None));
        assert_eq!(split("#db1"), ("#db1", None));
        assert_eq!(split("abc#db999"), ("abc#db999", None));
    }

    #[test]
    fn keyspace_dan_node() {
        let info = "# Keyspace\r\ndb0:keys=5319,expires=2,avg_ttl=0\r\ndb2:keys=136,expires=0,avg_ttl=0\r\n";
        assert_eq!(keyspace(info), vec![(0, 5319), (2, 136)]);
        let n = nodes(16, &keyspace(info));
        assert_eq!(n.len(), 16);
        assert_eq!((n[0].name.as_str(), n[0].detail.as_deref()), ("db0", Some("5319")));
        assert_eq!(n[1].detail.as_deref(), Some("0"));
        assert_eq!(n[2].path, vec!["2".to_string()]);
        assert_eq!(nodes(0, &[]).len(), 1, "cluster atau nilai aneh tetap punya db0");
    }
}
