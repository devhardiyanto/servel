//! Keadaan satu workspace untuk panel detailnya di Projects (canvas W1): jendela
//! editor terbuka atau tidak, language server yang jalan, dan memorinya.

use serde::Serialize;
use tauri::{AppHandle, Manager};

use super::{window_id::existing_dirs, EditorRoots};

#[derive(Serialize, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceStatus {
    pub open: bool,
    pub language_servers: usize,
    /// Memori editor tidak ada: WebView2 memakai proses bersama untuk semua jendela.
    pub language_servers_mb: u64,
    pub dev_servers_mb: u64,
}

#[tauri::command]
pub async fn editor_workspace_status(app: AppHandle, folders: Vec<String>, project_ids: Vec<String>) -> Result<WorkspaceStatus, String> {
    // Folder yang hilang tidak ikut dibuka, jadi juga tidak ikut dibandingkan.
    let dirs = existing_dirs(&folders);
    let label = app
        .state::<EditorRoots>()
        .0
        .lock()
        .unwrap()
        .iter()
        .find(|(_, w)| w.same_folders(&dirs))
        .map(|(l, _)| l.clone());
    let servers = label.as_deref().map(|l| super::lsp::window_pids(&app, l)).unwrap_or_default();
    let dev = crate::sites::process::pids_of(&app, &project_ids);
    let lsp: Vec<u32> = servers.iter().flatten().copied().collect();
    let (dev_servers_mb, language_servers_mb) = if dev.is_empty() && lsp.is_empty() {
        (0, 0)
    } else {
        tokio::task::spawn_blocking(move || {
            let (dev, lsp, _) = crate::commands::stats::measure_processes(&mut sysinfo::System::new(), &dev, &lsp);
            (dev, lsp)
        })
        .await
        .map_err(|e| e.to_string())?
    };
    Ok(WorkspaceStatus { open: label.is_some(), language_servers: servers.len(), language_servers_mb, dev_servers_mb })
}
