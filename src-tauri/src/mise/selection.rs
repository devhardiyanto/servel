use super::*;

// ---------------------------------------------------------------------------
// Parsing (murni — diuji dengan output asli)
// ---------------------------------------------------------------------------

#[derive(Serialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum SourceScope {
    /// Dari config global user (`~/.config/mise/config.toml`, dsb).
    Global,
    /// Dari config project (`mise.toml` di folder project atau induknya).
    Project,
    /// Tidak diminta oleh config mana pun.
    None,
}

#[derive(Serialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ToolCurrent {
    pub tool: String,
    pub version: String,
    pub requested: Option<String>,
    /// Path file config sumber versi ini.
    pub source: Option<String>,
    pub scope: SourceScope,
    pub installed: bool,
}

#[derive(Serialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct InstalledVersion {
    pub version: String,
    pub active: bool,
}

fn str_field(m: &serde_json::Map<String, Value>, key: &str) -> Option<String> {
    m.get(key).and_then(Value::as_str).map(str::to_string).filter(|s| !s.is_empty())
}

fn source_path(m: &serde_json::Map<String, Value>) -> Option<String> {
    m.get("source")
        .and_then(Value::as_object)
        .and_then(|s| str_field(s, "path"))
}

/// Normalisasi path untuk perbandingan: `/` → `\`-agnostik, lowercase
/// (Windows case-insensitive), tanpa separator di ujung.
fn norm(p: &str) -> String {
    p.replace('\\', "/").trim_end_matches('/').to_lowercase()
}

/// Lokasi config global mise. Urutan mengikuti dokumentasi mise: variabel
/// override, lalu `$XDG_CONFIG_HOME/mise`, lalu `~/.config/mise`, plus
/// `~/.tool-versions`.
pub fn global_config_roots(env: &dyn Fn(&str) -> Option<String>) -> Vec<String> {
    let mut roots = Vec::new();
    for key in ["MISE_GLOBAL_CONFIG_FILE", "MISE_CONFIG_DIR"] {
        if let Some(v) = env(key).filter(|v| !v.is_empty()) {
            roots.push(norm(&v));
        }
    }
    if let Some(x) = env("XDG_CONFIG_HOME").filter(|v| !v.is_empty()) {
        roots.push(norm(&format!("{}/mise", x)));
    }
    if let Some(home) = env("USERPROFILE").or_else(|| env("HOME")).filter(|v| !v.is_empty()) {
        roots.push(norm(&format!("{}/.config/mise", home)));
        roots.push(norm(&format!("{}/.tool-versions", home)));
    }
    roots
}

pub fn classify_source(source: Option<&str>, global_roots: &[String]) -> SourceScope {
    let Some(src) = source else { return SourceScope::None };
    let s = norm(src);
    let is_global = global_roots
        .iter()
        .any(|r| s == *r || s.starts_with(&format!("{}/", r)));
    if is_global {
        SourceScope::Global
    } else {
        SourceScope::Project
    }
}

/// Parse `mise ls --current --json`: objek `{ "<tool>": [ {...}, ... ] }`.
/// Per tool diambil entri `active` (fallback: entri pertama).
pub fn parse_current(stdout: &str, global_roots: &[String]) -> Vec<ToolCurrent> {
    let Ok(Value::Object(tools)) = serde_json::from_str::<Value>(stdout.trim()) else {
        return Vec::new();
    };
    let mut out: Vec<ToolCurrent> = tools
        .iter()
        .filter_map(|(tool, entries)| {
            let list = entries.as_array()?;
            let pick = list
                .iter()
                .filter_map(Value::as_object)
                .find(|e| e.get("active").and_then(Value::as_bool) == Some(true))
                .or_else(|| list.iter().filter_map(Value::as_object).next())?;
            let source = source_path(pick);
            Some(ToolCurrent {
                tool: tool.clone(),
                version: str_field(pick, "version")?,
                requested: str_field(pick, "requested_version"),
                scope: classify_source(source.as_deref(), global_roots),
                source,
                installed: pick.get("installed").and_then(Value::as_bool).unwrap_or(false),
            })
        })
        .collect();
    out.sort_by(|a, b| a.tool.cmp(&b.tool));
    out
}

/// Parse `mise ls --installed --json <tool>`: array entri versi.
pub fn parse_installed(stdout: &str) -> Vec<InstalledVersion> {
    let Ok(Value::Array(items)) = serde_json::from_str::<Value>(stdout.trim()) else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(Value::as_object)
        .filter(|e| e.get("installed").and_then(Value::as_bool).unwrap_or(true))
        .filter_map(|e| {
            Some(InstalledVersion {
                version: str_field(e, "version")?,
                active: e.get("active").and_then(Value::as_bool).unwrap_or(false),
            })
        })
        .collect()
}

/// Versi dari `mise --version` (output bisa diawali banner ASCII).
pub fn parse_version(stdout: &str) -> Option<String> {
    stdout.lines().rev().find_map(|l| {
        let t = l.trim();
        t.chars().next().filter(char::is_ascii_digit)?;
        extract_semver(t)
    })
}

/// Path config dari error "Config files in <path> are not trusted".
pub fn untrusted_path(stderr: &str) -> Option<String> {
    let lower = stderr.to_lowercase();
    if !lower.contains("not trusted") {
        return None;
    }
    let line = stderr.lines().find(|l| l.to_lowercase().contains("not trusted"))?;
    let start = line.to_lowercase().find(" in ")? + 4;
    let end = line.to_lowercase().find(" are not trusted").or_else(|| line.to_lowercase().find(" is not trusted"))?;
    (end > start).then(|| line[start..end].trim().trim_matches('"').to_string())
}

/// Rencana perintah `mise use` untuk mengganti versi.
#[derive(Debug, PartialEq, Eq)]
pub enum UsePlan {
    Global,
    /// Tulis ke file config tertentu (sudah ada, atau `mise.toml` baru di root project).
    File(String),
    /// Tool di project masih dari global — tanyakan user dulu.
    NeedsScope { project_file: String },
}

/// `requested_scope`: `None` (otomatis), `Some("global")`, `Some("project")`.
/// `all` = semua tool hasil `mise ls --current` di konteks yang sama.
///
/// Target pin untuk tool yang masih dari global: config project yang **sudah**
/// dipakai tool lain di konteks ini (mis. `D:\dev\acme\mise.toml` untuk
/// `acme-api`), supaya config tidak terpecah ke file baru di subfolder.
/// Bila belum ada config project sama sekali → `mise.toml` di root project.
pub fn plan_use(
    project: Option<&Path>,
    tool: &str,
    all: &[ToolCurrent],
    requested_scope: Option<&str>,
) -> UsePlan {
    let Some(root) = project else { return UsePlan::Global };
    if requested_scope == Some("global") {
        return UsePlan::Global;
    }
    let project_source = |t: &ToolCurrent| {
        (t.scope == SourceScope::Project).then(|| t.source.clone()).flatten()
    };
    if let Some(src) = all.iter().find(|t| t.tool == tool).and_then(project_source) {
        return UsePlan::File(src);
    }
    let project_file = all
        .iter()
        .filter_map(project_source)
        // Paling dekat ke folder project = path terpanjang.
        .max_by_key(|p| p.len())
        .unwrap_or_else(|| root.join("mise.toml").to_string_lossy().into_owned());
    if requested_scope == Some("project") {
        UsePlan::File(project_file)
    } else {
        UsePlan::NeedsScope { project_file }
    }
}

/// Versi untuk halaman Runtimes: `latest`, angka (`8.4.14`), atau untuk tool
/// tambahan bentuk lain yang dipakai mise (`temurin-21`, `1.2.4-beta`).
pub fn validate_tool_version(tool: &str, version: &str) -> Result<(), String> {
    if version == "latest" || validate_version(version).is_ok() {
        return Ok(());
    }
    let extra = !ALL_TOOLS.contains(&tool);
    let shape = !version.is_empty()
        && version.len() <= 64
        && version.chars().next().is_some_and(|c| c.is_ascii_alphanumeric())
        && version.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | '+'));
    if extra && shape { Ok(()) } else { Err(format!("version '{}' is not valid", version)) }
}

/// Versi yang boleh diteruskan ke mise: 1–3 segmen angka (`24`, `8.3`, `22.23.3`).
/// Menolak apa pun yang bisa disalahartikan sebagai flag atau spec lain.
pub fn validate_version(version: &str) -> Result<(), String> {
    let parts: Vec<&str> = version.split('.').collect();
    let ok = !version.is_empty()
        && parts.len() <= 3
        && parts.iter().all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()));
    if ok { Ok(()) } else { Err(format!("version '{}' is not valid", version)) }
}

pub fn use_args(plan: &UsePlan, tool: &str, version: &str) -> Option<Vec<String>> {
    let spec = format!("{}@{}", tool, version);
    match plan {
        UsePlan::Global => Some(vec!["use".into(), "-g".into(), spec]),
        UsePlan::File(f) => Some(vec!["use".into(), "--path".into(), f.clone(), spec]),
        UsePlan::NeedsScope { .. } => None,
    }
}
