use super::{Project, ProjectGroup, SiteRuntime, SiteState};

/// Satu baris project di menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectEntry {
    pub id: String,
    pub label: String,
    pub enabled: bool,
    /// Berjalan, memulai, tidak menjawab, atau keluar: naik ke atas menu.
    pub active: bool,
    /// Kelompok yang ada di config; `None` = Ungrouped.
    pub group_id: Option<String>,
}

/// Jumlah project yang tampil langsung di menu; sisanya masuk submenu, supaya
/// menu tidak memanjang tanpa batas.
pub const PROJECT_LIMIT: usize = 5;

/// Project dalam urutan layar Projects: per kelompok sesuai urutan `groups`,
/// lalu Ungrouped (termasuk id kelompok yang sudah tidak ada).
pub fn ordered_projects<'a>(projects: &'a [Project], groups: &[ProjectGroup]) -> Vec<&'a Project> {
    let known = |id: &Option<String>| id.as_ref().is_some_and(|id| groups.iter().any(|g| &g.id == id));
    let mut out: Vec<&Project> = Vec::with_capacity(projects.len());
    for g in groups {
        out.extend(projects.iter().filter(|p| p.group_id.as_deref() == Some(g.id.as_str())));
    }
    out.extend(projects.iter().filter(|p| !known(&p.group_id)));
    out
}

/// Sisa project di luar menu utama, dipecah menjadi submenu per kelompok
/// ("Acme (3)", lalu "Ungrouped (N)"). Tanpa kelompok: satu submenu
/// "More projects (N)". Kelompok tanpa sisa tidak dibuatkan submenu.
pub fn rest_submenus(rest: &[ProjectEntry], groups: &[ProjectGroup]) -> Vec<(String, Vec<ProjectEntry>)> {
    if rest.is_empty() {
        return Vec::new();
    }
    if groups.is_empty() {
        return vec![(format!("More projects ({})", rest.len()), rest.to_vec())];
    }
    let mut out = Vec::new();
    for g in groups {
        let items: Vec<ProjectEntry> = rest.iter().filter(|e| e.group_id.as_deref() == Some(g.id.as_str())).cloned().collect();
        if !items.is_empty() {
            out.push((format!("{} ({})", g.name, items.len()), items));
        }
    }
    let ungrouped: Vec<ProjectEntry> = rest
        .iter()
        .filter(|e| !e.group_id.as_ref().is_some_and(|id| groups.iter().any(|g| &g.id == id)))
        .cloned()
        .collect();
    if !ungrouped.is_empty() {
        out.push((format!("Ungrouped ({})", ungrouped.len()), ungrouped));
    }
    out
}

/// Urutkan project aktif lebih dulu (urutan asli tetap di tiap kelompok),
/// lalu pisahkan `limit` yang pertama dari sisanya.
pub fn split_projects(entries: &[ProjectEntry], limit: usize) -> (Vec<ProjectEntry>, Vec<ProjectEntry>) {
    let mut sorted: Vec<ProjectEntry> = entries.iter().filter(|e| e.active).cloned().collect();
    sorted.extend(entries.iter().filter(|e| !e.active).cloned());
    let rest = sorted.split_off(limit.min(sorted.len()));
    (sorted, rest)
}

/// Teks dan status aktif satu project. Bentuk penanda berbeda per status dan
/// statusnya selalu ditulis, jadi tidak bergantung pada warna.
pub fn project_entry(project: &Project, runtime: Option<&SiteRuntime>) -> ProjectEntry {
    let name = &project.name;
    let state = runtime.map(|r| r.state).unwrap_or(SiteState::Stopped);
    let runnable = !project.path.is_empty() && !project.command.trim().is_empty() && project.port >= 1024;
    let (label, enabled) = match state {
        SiteState::Running => (format!("● {} · running · open localhost:{}", name, project.port), true),
        SiteState::Unresponsive => (format!("◐ {} · not answering · open localhost:{}", name, project.port), true),
        SiteState::Starting => (format!("◌ {} · starting…", name), false),
        SiteState::Exited if runnable => {
            let code = runtime
                .and_then(|r| r.exit_code)
                .map(|c| format!("exited ({})", c))
                .unwrap_or_else(|| "exited".into());
            (format!("■ {} · {} · start and open", name, code), true)
        }
        _ if runnable => (format!("○ {} · stopped · start and open", name), true),
        _ => (format!("○ {} · not set up yet", name), false),
    };
    let active = matches!(state, SiteState::Running | SiteState::Unresponsive | SiteState::Starting | SiteState::Exited);
    ProjectEntry { id: project.id.clone(), label, enabled, active, group_id: project.group_id.clone() }
}

/// Teks "Stop all services"; tidak ditampilkan bila tidak ada yang berjalan.
pub fn stop_label(running: usize) -> Option<String> {
    (running > 0).then(|| format!("Stop all services ({} running)", running))
}

/// Tooltip ikon tray, dengan versi Kova.
pub fn tooltip_text(version: &str, running: usize) -> String {
    match running {
        0 => format!("Kova {} · idle", version),
        1 => format!("Kova {} · 1 service running", version),
        n => format!("Kova {} · {} services running", version, n),
    }
}
