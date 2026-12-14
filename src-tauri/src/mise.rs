//! Integrasi mise sebagai version manager PHP/Node.
//!
//! Prinsip:
//! - **Resolusi selalu oleh mise.** Kova menjalankan `mise` dengan cwd =
//!   folder project aktif (atau home untuk konteks Global) dan membaca output
//!   `--json`. Kova tidak mencari `mise.toml` sendiri, karena config bisa
//!   berada di folder induk (`D:\dev\acme\mise.toml` berlaku juga di
//!   `acme\source-code\acme-api`) dan sumber bisa berbeda per tool.
//! - **Tulis ke file yang memang berlaku.** Mengganti versi di project memakai
//!   `mise use --path <file sumber>`. Tanpa `--path`, `mise use` di subfolder
//!   akan membuat `mise.toml` baru di subfolder itu.
//! - **Pin dari global butuh keputusan user.** Bila tool di project masih
//!   bersumber dari config global, backend mengembalikan `MISE_NEEDS_SCOPE`
//!   dan UI menanyakan: pin di project, atau ubah global.
//! - **Error mise diteruskan apa adanya** ke panel log; error "not trusted"
//!   dikenali dan diberi kode `MISE_UNTRUSTED` supaya UI bisa menawarkan
//!   tombol Trust.
//!
//! Format output yang di-parse diverifikasi terhadap mise 2026.11.2 (Windows);
//! fixture ada di `src/fixtures/mise-*`.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;
use tauri::{AppHandle, Emitter};
use tokio::io::{AsyncBufReadExt, BufReader};

use crate::commands::config::{load_config, Project};
use crate::commands::util::{extract_semver, silent_command};

const BIN: &str = "mise";
/// Prefix error yang dikenali frontend.
pub const ERR_UNTRUSTED: &str = "MISE_UNTRUSTED";
pub const ERR_NEEDS_SCOPE: &str = "MISE_NEEDS_SCOPE";

static APP: OnceLock<AppHandle> = OnceLock::new();
/// Versi mise yang terdeteksi (hanya hasil positif yang di-cache, supaya
/// instalasi mise setelah Kova berjalan tetap terdeteksi).
static VERSION: OnceLock<String> = OnceLock::new();

pub fn init(app: &AppHandle) {
    let _ = APP.set(app.clone());
}

mod selection;
pub use selection::*;

mod process;
pub use process::*;

mod context;
pub use context::*;

// ---------------------------------------------------------------------------
// Command Tauri
// ---------------------------------------------------------------------------

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MiseContext {
    /// `mise` | `legacy` (mise tidak terpasang).
    pub provider: String,
    pub mise_version: Option<String>,
    pub project: Option<Project>,
    /// Folder project aktif tidak ada lagi di disk.
    pub project_missing: bool,
    pub php: Option<ToolCurrent>,
    pub node: Option<ToolCurrent>,
    /// Error dari mise (mis. `MISE_UNTRUSTED|<path>`), bila ada.
    pub error: Option<String>,
}

// ---------------------------------------------------------------------------
// Perintah lama untuk Go dan Python; halaman Runtimes kini memakai `runtime_overview`
// ---------------------------------------------------------------------------

/// Tool yang diterima `runtime_versions`, `runtime_install`, dan `runtime_use`.
pub const RUNTIME_TOOLS: &[&str] = &["go", "python"];

pub fn check_runtime_tool(tool: &str) -> Result<(), String> {
    if RUNTIME_TOOLS.contains(&tool) {
        Ok(())
    } else {
        Err(format!("'{tool}' is not a supported runtime"))
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RuntimeVersions {
    pub tool: String,
    pub installed: Vec<InstalledVersion>,
    /// Versi yang berlaku di konteks aktif (project terpilih atau global).
    pub current: Option<ToolCurrent>,
}

#[tauri::command]
pub async fn runtime_versions(tool: String) -> Result<RuntimeVersions, String> {
    check_runtime_tool(&tool)?;
    let installed = list_installed(&tool).await?;
    let current = current_tools(active_project().as_ref()).await?.into_iter().find(|t| t.tool == tool);
    Ok(RuntimeVersions { tool, installed, current })
}

#[tauri::command]
pub async fn runtime_install(app: AppHandle, tool: String, version: String) -> Result<(), String> {
    check_runtime_tool(&tool)?;
    validate_version(&version)?;
    install(&app, &tool, &version).await
}

/// `scope`: `global` atau `project` (project aktif, lihat `active_project`).
#[tauri::command]
pub async fn runtime_use(app: AppHandle, tool: String, version: String, scope: String) -> Result<(), String> {
    check_runtime_tool(&tool)?;
    validate_version(&version)?;
    if scope != "global" && scope != "project" {
        return Err(format!("scope '{scope}' is not valid"));
    }
    use_version(&app, &tool, &version, Some(&scope)).await
}

mod overview;
pub use overview::*;

#[tauri::command]
pub async fn runtime_overview(tool: String, projects: Vec<ProjectRef>, distro: Option<String>) -> Result<ToolOverview, String> {
    check_any_tool(&tool)?;
    let host = host_of(&distro)?;
    let home = home_dir();
    let installed =
        parse_installed(&capture_on(&host, &["ls".into(), "--installed".into(), "--json".into(), tool.clone()], &home).await?);
    let roots = match &host {
        Host::Local => global_config_roots(&env_lookup),
        Host::Wsl(d) => wsl_global_roots(d).await,
    };
    let global = global_version_on(&host, &tool, &home, &roots).await?;
    let mut uses = Vec::new();
    for p in &projects {
        let dir = PathBuf::from(&p.path);
        if !dir.is_dir() {
            continue;
        }
        // Di WSL hanya project di distro yang sama.
        if let Host::Wsl(d) = &host {
            if crate::wsl::parse(&p.path).is_none_or(|w| &w.distro != d) {
                continue;
            }
        }
        // Project yang mise.toml-nya belum dipercaya membuat mise gagal; lewati saja.
        let Ok(out) = capture_on(&host, &["ls".into(), "--current".into(), "--json".into()], &dir).await else { continue };
        if let Some(t) = parse_current(&out, &roots).into_iter().find(|t| t.tool == tool && t.scope == SourceScope::Project) {
            uses.push((p.name.clone(), t.version));
        }
    }
    Ok(ToolOverview { versions: build_rows(&installed, global.as_deref(), &uses), global, tool })
}

/// Pasang versi untuk tool apa pun di Runtimes. Bisa dibatalkan dengan
/// `runtime_install_cancel`.
#[tauri::command]
pub async fn runtime_install_version(app: AppHandle, tool: String, version: String, distro: Option<String>) -> Result<bool, String> {
    check_any_tool(&tool)?;
    validate_tool_version(&tool, &version)?;
    let host = host_of(&distro)?;
    let home = home_dir();
    run_logged_on(&app, &host, &["install".into(), format!("{}@{}", tool, version)], &home).await?;
    // The first version of a tool becomes the global one, so `php` works in a
    // terminal right away. A failure here does not undo the install.
    let roots = match &host {
        Host::Local => global_config_roots(&env_lookup),
        Host::Wsl(d) => wsl_global_roots(d).await,
    };
    if !matches!(global_version_on(&host, &tool, &home, &roots).await, Ok(None)) {
        return Ok(false);
    }
    if run_logged_on(&app, &host, &["use".into(), "-g".into(), format!("{}@{}", tool, version)], &home).await.is_err() {
        return Ok(false);
    }
    let _ = app.emit("runtime-global-changed", serde_json::json!({ "tool": tool, "version": version }));
    Ok(true)
}

/// Version set in the global mise config for `tool`, if any.
async fn global_version_on(host: &Host, tool: &str, home: &Path, roots: &[String]) -> Result<Option<String>, String> {
    let out = capture_on(host, &["ls".into(), "--current".into(), "--json".into()], home).await?;
    Ok(parse_current(&out, roots).into_iter().find(|t| t.tool == tool && t.scope == SourceScope::Global).map(|t| t.version))
}

#[tauri::command]
pub async fn runtime_install_cancel() -> Result<(), String> {
    let pid = *INSTALL_PID.lock().map_err(|e| e.to_string())?;
    let Some(pid) = pid else { return Ok(()) };
    INSTALL_CANCELLED.store(true, Ordering::SeqCst);
    crate::sites::process::kill_tree(pid).await;
    Ok(())
}

/// `mise use -g tool@version`.
#[tauri::command]
pub async fn runtime_set_global(app: AppHandle, tool: String, version: String, distro: Option<String>) -> Result<(), String> {
    check_any_tool(&tool)?;
    validate_tool_version(&tool, &version)?;
    let host = host_of(&distro)?;
    run_logged_on(&app, &host, &["use".into(), "-g".into(), format!("{}@{}", tool, version)], &home_dir()).await
}

/// `mise use tool@version` di folder project: menulis `mise.toml` project itu.
#[tauri::command]
pub async fn runtime_use_in(app: AppHandle, tool: String, version: String, path: String, distro: Option<String>) -> Result<(), String> {
    check_any_tool(&tool)?;
    validate_tool_version(&tool, &version)?;
    let host = host_of(&distro)?;
    let dir = PathBuf::from(&path);
    if !dir.is_dir() {
        return Err(format!("Folder not found: {path}"));
    }
    run_logged_on(&app, &host, &["use".into(), format!("{}@{}", tool, version)], &dir).await
}

/// `mise uninstall tool@version`. Frontend hanya menawarkannya untuk versi
/// yang bukan global dan tidak dipakai project.
#[tauri::command]
pub async fn runtime_uninstall(app: AppHandle, tool: String, version: String, distro: Option<String>) -> Result<(), String> {
    check_any_tool(&tool)?;
    validate_tool_version(&tool, &version)?;
    let host = host_of(&distro)?;
    run_logged_on(&app, &host, &["uninstall".into(), format!("{}@{}", tool, version)], &home_dir())
        .await
        .map_err(|e| {
            if uninstall_in_use(&e) {
                format!(
                    "{} {} is in use by a running program, such as a project, a terminal or an editor. Stop it and try again.",
                    tool_label(&tool),
                    version
                )
            } else {
                e
            }
        })
}

fn tool_label(tool: &str) -> String {
    match tool {
        "php" => "PHP".into(),
        "node" => "Node".into(),
        "go" => "Go".into(),
        "python" => "Python".into(),
        t => t.to_string(),
    }
}

mod winget;
pub use winget::*;

/// Versi tool yang berlaku di folder project: dipakai panel detail
/// project. Kosong bila mise tidak ada atau folder tidak ditemukan.
#[tauri::command]
pub async fn mise_project_tools(path: String) -> Result<Vec<ToolCurrent>, String> {
    let dir = PathBuf::from(&path);
    if !dir.is_dir() {
        return Err(format!("Folder not found: {path}"));
    }
    let out = capture(&["ls".into(), "--current".into(), "--json".into()], &dir).await?;
    Ok(parse_current(&out, &global_config_roots(&env_lookup)))
}

#[tauri::command]
pub async fn mise_context() -> MiseContext {
    let mise_version = version().await;
    let is_mise = provider_is_mise().await;
    let project = active_project();
    let project_missing = project.as_ref().is_some_and(|p| !Path::new(&p.path).is_dir());

    let mut ctx = MiseContext {
        provider: if is_mise { "mise" } else { "legacy" }.to_string(),
        mise_version,
        project: project.clone(),
        project_missing,
        php: None,
        node: None,
        error: None,
    };
    if !is_mise {
        return ctx;
    }
    match current_tools(project.as_ref()).await {
        Ok(tools) => {
            ctx.php = tools.iter().find(|t| t.tool == "php").cloned();
            ctx.node = tools.iter().find(|t| t.tool == "node").cloned();
        }
        Err(e) => ctx.error = Some(e),
    }
    ctx
}

/// `mise trust <path>` — dipicu tombol Trust setelah error MISE_UNTRUSTED.
#[tauri::command]
pub async fn mise_trust(app: AppHandle, path: String) -> Result<(), String> {
    let p = PathBuf::from(&path);
    let dir = p.parent().filter(|d| d.is_dir()).map(Path::to_path_buf).unwrap_or_else(home_dir);
    run_logged(&app, &["trust".into(), path], &dir).await
}

/// Aksi pemulihan: `reshim` (shim rusak / tool baru tak terdeteksi) dan
/// `cache-clear` (daftar versi remote basi).
#[tauri::command]
pub async fn mise_repair(app: AppHandle, action: String, distro: Option<String>) -> Result<(), String> {
    let args: Vec<String> = match action.as_str() {
        "reshim" => vec!["reshim".into()],
        "cache-clear" => vec!["cache".into(), "clear".into()],
        "doctor" => vec!["doctor".into()],
        other => return Err(format!("unknown action '{}'", other)),
    };
    // `distro` = Runtimes di lokasi WSL: mise milik distro, bukan milik Windows.
    let host = host_of(&distro)?;
    // `doctor` exit non-zero bila menemukan masalah; laporannya tetap di log.
    let r = run_logged_on(&app, &host, &args, &home_dir()).await;
    if action == "doctor" { Ok(()) } else { r }
}

mod wsl;
pub use wsl::*;


#[cfg(test)]
mod wsl_host_tests {
    use super::*;

    #[test]
    fn wsl_args_pass_mise_arguments_as_argv() {
        let a = wsl_mise_args("Ubuntu-24.04", Some("/home/dev/a b"), &["install".into(), "go@1.23 ; rm".into()]);
        assert_eq!(&a[..4], ["-d", "Ubuntu-24.04", "--cd", "/home/dev/a b"]);
        assert_eq!(&a[4..9], ["--exec", "bash", "-lc", "exec mise \"$@\"", "mise"]);
        assert_eq!(a.last().unwrap(), "go@1.23 ; rm", "one argument, not shell text");
        assert_eq!(wsl_mise_args("U", None, &[])[3], "~");
        assert_eq!(host_of(&None).unwrap(), Host::Local);
        assert!(host_of(&Some("bad name".into())).is_err());
        assert!(valid_tool_name("bun") && valid_tool_name("aqua:cli/cli") && !valid_tool_name("-x") && !valid_tool_name("go@1"));
        assert!(validate_tool_version("php", "latest").is_ok());
        assert!(validate_tool_version("php", "temurin-21").is_err());
        assert!(validate_tool_version("java", "temurin-21").is_ok());
        assert!(validate_tool_version("java", "-rf").is_err());
    }

    #[test]
    fn distro_list_from_utf16() {
        let s = "Ubuntu-24.04\r\ndocker-desktop\r\nDebian\r\n";
        let bytes: Vec<u8> = s.encode_utf16().flat_map(|u| u.to_le_bytes()).collect();
        assert_eq!(parse_distros(&bytes), vec!["Ubuntu-24.04", "Debian"]);
        assert_eq!(parse_distros(b"Ubuntu\n"), vec!["Ubuntu"]);
    }
}

#[cfg(test)]
mod tests;
