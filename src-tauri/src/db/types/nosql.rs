use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RedisKey { pub token: String, pub name: String, pub kind: String }

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RedisScan { pub cursor: String, pub keys: Vec<RedisKey> }

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RedisKeyValue {
    pub kind: String,
    pub ttl: Option<u64>,
    pub length: u64,
    pub partial: bool,
    /// `MEMORY USAGE`; kosong bila server atau ACL menolaknya.
    pub bytes: Option<u64>,
    pub data: serde_json::Value,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RedisNewKey {
    pub name: String,
    pub kind: String,
    /// Field hash, skor zset, atau field entri stream.
    #[serde(default)]
    pub field: String,
    pub value: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MongoCollection { pub database: String, pub name: String }

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MongoFind {
    pub filter: String,
    pub sort: String,
    pub projection: String,
    pub offset: u32,
    pub limit: u32,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MongoPage {
    pub documents: Vec<String>,
    pub has_more: bool,
    /// Jumlah dokumen yang cocok; `None` bila terlalu mahal dihitung.
    pub total: Option<u64>,
    pub ms: u64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MongoDiagnostic {
    pub message: String,
    pub line: usize,
    pub column: usize,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MongoValidation { pub validator: String, pub level: String, pub action: String }

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MongoIndexInput { pub keys: String, pub name: String, pub unique: bool }
