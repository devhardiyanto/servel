use super::*;

pub async fn version() -> Option<String> {
    if let Some(v) = VERSION.get() {
        return Some(v.clone());
    }
    let out = command(&["--version".to_string()], &home_dir())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .output()
        .await
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let v = parse_version(&String::from_utf8_lossy(&out.stdout))?;
    let _ = VERSION.set(v.clone());
    Some(v)
}

/// mise terpasang dan bisa dijalankan.
pub async fn provider_is_mise() -> bool {
    // mise satu-satunya pengelola versi; `version_provider` di config tidak
    // dibaca (field dibiarkan untuk kompatibilitas file config).
    version().await.is_some()
}

pub const ERR_NO_MISE: &str =
    "mise is not installed. Install it from Runtimes or mise.jdx.dev.";

pub async fn require_mise() -> Result<(), String> {
    if version().await.is_some() {
        Ok(())
    } else {
        Err(ERR_NO_MISE.to_string())
    }
}

pub(super) fn active_project() -> Option<Project> {
    let cfg = load_config(APP.get()?).ok()?;
    let id = cfg.active_project_id?;
    cfg.projects.into_iter().find(|p| p.id == id)
}

pub(super) fn context_dir(project: Option<&Project>) -> PathBuf {
    project
        .map(|p| PathBuf::from(&p.path))
        .filter(|p| p.is_dir())
        .unwrap_or_else(home_dir)
}

pub(super) fn env_lookup(k: &str) -> Option<String> {
    std::env::var(k).ok()
}

pub(super) async fn current_tools(project: Option<&Project>) -> Result<Vec<ToolCurrent>, String> {
    let out = capture(&["ls".into(), "--current".into(), "--json".into()], &context_dir(project)).await?;
    Ok(parse_current(&out, &global_config_roots(&env_lookup)))
}

pub async fn list_installed(tool: &str) -> Result<Vec<InstalledVersion>, String> {
    let project = active_project();
    let out = capture(
        &["ls".into(), "--installed".into(), "--json".into(), tool.into()],
        &context_dir(project.as_ref()),
    )
    .await?;
    Ok(parse_installed(&out))
}

/// Folder instalasi `tool@version` (`mise where`), mis. folder PHP 8.3.35.
pub async fn install_dir(tool: &str, version: &str) -> Result<PathBuf, String> {
    validate_version(version)?;
    let out = capture(&["where".into(), format!("{}@{}", tool, version)], &home_dir()).await?;
    let dir = out.lines().map(str::trim).rfind(|l| !l.is_empty()).unwrap_or("");
    if dir.is_empty() {
        return Err(format!("mise could not find {}@{}", tool, version));
    }
    Ok(PathBuf::from(dir))
}

pub async fn get_active(tool: &str) -> Result<Option<String>, String> {
    let project = active_project();
    Ok(current_tools(project.as_ref())
        .await?
        .into_iter()
        .find(|t| t.tool == tool)
        .map(|t| t.version))
}

pub async fn use_version(
    app: &AppHandle,
    tool: &str,
    version: &str,
    scope: Option<&str>,
) -> Result<(), String> {
    let project = active_project();
    let dir = context_dir(project.as_ref());
    let current = current_tools(project.as_ref()).await?;
    let root = project.as_ref().map(|p| PathBuf::from(&p.path));
    let plan = plan_use(root.as_deref(), tool, &current, scope);

    let Some(args) = use_args(&plan, tool, version) else {
        let UsePlan::NeedsScope { project_file } = plan else { unreachable!() };
        return Err(format!("{}|{}|{}", ERR_NEEDS_SCOPE, tool, project_file));
    };
    run_logged(app, &args, &dir).await
}

pub async fn install(app: &AppHandle, tool: &str, version: &str) -> Result<(), String> {
    let dir = context_dir(active_project().as_ref());
    run_logged(app, &["install".into(), format!("{}@{}", tool, version)], &dir).await
}
