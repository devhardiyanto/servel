use super::*;

pub(super) async fn status_of(install: &PhpInstall) -> Result<PhpExtStatus, String> {
    let ini = ini_path(install).await?;
    let (info, _, _) = run(
        &install.binary,
        &["-r", "echo ini_get('extension_dir'), \"\\n\", ini_get('curl.cainfo'), \"\\n\", ini_get('openssl.cafile');"],
    )
    .await?;
    let mut info = info.lines();
    let reported_dir = info.next().unwrap_or("").to_string();
    let cainfo = info.next().map(str::trim).filter(|s| !s.is_empty()).map(str::to_string);
    let cafile = info.next().map(str::trim).filter(|s| !s.is_empty()).map(str::to_string);
    let (ext_dir, _) = resolve_ext_dir(&reported_dir, &install.binary);

    let names: Vec<String> = std::fs::read_dir(&ext_dir)
        .map(|rd| rd.filter_map(|e| e.ok()).map(|e| e.file_name().to_string_lossy().into_owned()).collect())
        .unwrap_or_default();
    let files = ext_files(&names);
    let (loaded, _, _) = modules(install).await?;

    let mut all: BTreeSet<String> = files.clone();
    all.extend(loaded.iter().cloned());
    let extensions = all
        .into_iter()
        .map(|name| PhpExt {
            loaded: loaded.contains(&name),
            available: files.contains(&name),
            builtin: !files.contains(&name),
            name,
        })
        .collect();

    let https = cfg!(windows).then(|| {
        let exists = |v: &Option<String>| v.as_ref().is_some_and(|p| Path::new(p).is_file());
        HttpsStatus { ok: exists(&cainfo) && exists(&cafile), cainfo, cafile }
    });

    Ok(PhpExtStatus {
        version: install.version.clone(),
        binary: install.binary.to_string_lossy().into_owned(),
        ini_exists: ini.is_file(),
        ini_path: ini.to_string_lossy().into_owned(),
        extension_dir: ext_dir.to_string_lossy().into_owned(),
        extensions,
        https,
        can_install: cfg!(windows),
    })
}
