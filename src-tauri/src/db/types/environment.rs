use super::DbKind;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum EnvSourceKind { File, Environment }

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct EnvSource {
    pub kind: EnvSourceKind,
    pub name: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct EnvKeys {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub host: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub port: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub database: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub user: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub password: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
}

/// Nilai lokal yang dipilih pengguna. Password hanya berupa penanda keyring.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct EnvOverrides {
    pub host: Option<String>,
    pub port: Option<u16>,
    pub database: Option<String>,
    pub user: Option<String>,
    pub password: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EnvLink {
    #[serde(default)]
    pub overrides: EnvOverrides,
    pub project_id: String,
    pub source: EnvSource,
    pub keys: EnvKeys,
    pub lines: [usize; 2],
    /// Baris lepas yang dipilih dengan Ctrl+Klik di dalam `lines`; kosong = seluruh blok.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub picks: Vec<usize>,
}

#[derive(Serialize)]
pub struct EnvProject {
    pub id: String,
    pub name: String,
    pub path: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EnvLine {
    pub line: usize,
    pub key: String,
    pub value: String,
    pub secret: bool,
    pub comment: bool,
    pub used_by: Option<String>,
}

#[derive(Serialize)]
pub struct EnvGuess {
    pub kind: DbKind,
    pub keys: EnvKeys,
    pub name: String,
    pub production: bool,
}
