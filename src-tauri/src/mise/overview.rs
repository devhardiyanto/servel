use super::*;

// ---------------------------------------------------------------------------
// Halaman Runtimes per tool
// ---------------------------------------------------------------------------

/// Tool bawaan Runtimes; tool lain ditambah lewat Add tool.
pub const ALL_TOOLS: &[&str] = &["php", "node", "go", "python"];

/// Tool bawaan atau tool mise yang ditambah lewat Add tool (`bun`,
/// `rust`, `java`, `aqua:cli/cli`…). Tanpa spasi atau `@`, tidak diawali `-`.
pub fn valid_tool_name(tool: &str) -> bool {
    !tool.is_empty()
        && tool.len() <= 64
        && !tool.starts_with('-')
        && tool.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '-' | '_' | '.' | ':' | '/'))
}

pub(super) fn check_any_tool(tool: &str) -> Result<(), String> {
    if ALL_TOOLS.contains(&tool) || valid_tool_name(tool) {
        Ok(())
    } else {
        Err(format!("'{tool}' is not a supported runtime"))
    }
}

#[derive(Deserialize, Clone, Debug)]
pub struct ProjectRef {
    pub name: String,
    pub path: String,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct VersionRow {
    pub version: String,
    pub installed: bool,
    /// Versi global (di luar project mana pun).
    pub global: bool,
    /// Nama project yang `mise.toml`-nya meminta versi ini.
    pub used_by: Vec<String>,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ToolOverview {
    pub tool: String,
    pub global: Option<String>,
    pub versions: Vec<VersionRow>,
}

/// Gabungkan versi terpasang, versi global, dan pemakaian per project.
/// Versi yang diminta project tetapi belum terpasang ikut ditampilkan.
/// Urutan: versi terbaru di atas.
pub fn build_rows(installed: &[InstalledVersion], global: Option<&str>, uses: &[(String, String)]) -> Vec<VersionRow> {
    let mut rows: Vec<VersionRow> = installed
        .iter()
        .map(|v| VersionRow { version: v.version.clone(), installed: true, global: false, used_by: Vec::new() })
        .collect();
    let row_for = |rows: &mut Vec<VersionRow>, version: &str| -> usize {
        if let Some(i) = rows.iter().position(|r| r.version == version) {
            return i;
        }
        rows.push(VersionRow { version: version.to_string(), installed: false, global: false, used_by: Vec::new() });
        rows.len() - 1
    };
    if let Some(g) = global {
        let i = row_for(&mut rows, g);
        rows[i].global = true;
    }
    for (name, version) in uses {
        let i = row_for(&mut rows, version);
        if !rows[i].used_by.contains(name) {
            rows[i].used_by.push(name.clone());
        }
    }
    let key = |v: &str| -> Vec<u64> { v.split(|c: char| !c.is_ascii_digit()).filter_map(|n| n.parse().ok()).collect() };
    rows.sort_by(|a, b| key(&b.version).cmp(&key(&a.version)));
    rows
}
