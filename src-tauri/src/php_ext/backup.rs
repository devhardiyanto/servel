use super::*;

fn epoch() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Backup php.ini → `<dir>/php.ini.servel-<epoch>.bak`, simpan 5 terakhir.
fn backup(ini: &Path) -> Result<Option<PathBuf>, String> {
    if !ini.is_file() {
        return Ok(None);
    }
    let dir = ini.parent().ok_or("php.ini folder is unknown")?;
    let target = dir.join(format!("{}{}{}", BACKUP_PREFIX, epoch(), BACKUP_SUFFIX));
    std::fs::copy(ini, &target).map_err(|e| format!("could not back up php.ini: {}", e))?;
    let mut olds: Vec<PathBuf> = std::fs::read_dir(dir)
        .map(|rd| {
            rd.filter_map(|e| e.ok())
                .map(|e| e.path())
                .filter(|p| {
                    p.file_name()
                        .map(|n| n.to_string_lossy())
                        .is_some_and(|n| n.starts_with(BACKUP_PREFIX) && n.ends_with(BACKUP_SUFFIX))
                })
                .collect()
        })
        .unwrap_or_default();
    olds.sort();
    while olds.len() > BACKUP_KEEP {
        let _ = std::fs::remove_file(olds.remove(0));
    }
    Ok(Some(target))
}

/// Isi awal php.ini yang belum ada: salinan `php.ini-development` (bawaan
/// paket PHP Windows) bila tersedia.
pub(super) fn initial_ini(ini: &Path) -> String {
    let template = ini.parent().map(|d| d.join("php.ini-development"));
    template.and_then(|t| std::fs::read_to_string(t).ok()).unwrap_or_default()
}

/// Tulis php.ini lalu pastikan PHP masih start dan `check` terpenuhi;
/// kalau tidak, kembalikan isi lama.
pub(super) async fn write_checked(
    install: &PhpInstall,
    ini: &Path,
    new_text: &str,
    check: impl Fn(&BTreeSet<String>) -> Result<(), String>,
) -> Result<(), String> {
    let existed = ini.is_file();
    let old = std::fs::read_to_string(ini).unwrap_or_default();
    let backup = backup(ini)?;
    std::fs::write(ini, new_text).map_err(|e| format!("could not write {}: {}", ini.display(), e))?;

    let result = match modules(install).await {
        Ok((_, Some(warning), _)) => Err(format!("PHP rejected the change: {}", warning)),
        Ok((_, None, false)) => Err("PHP failed to start after the change".to_string()),
        Ok((loaded, None, true)) => check(&loaded),
        Err(e) => Err(e),
    };
    if let Err(e) = result {
        let restored = if existed { std::fs::write(ini, &old) } else { std::fs::remove_file(ini) };
        let note = match (restored, backup) {
            (Ok(()), _) => "php.ini was put back as it was".to_string(),
            (Err(re), Some(b)) => format!("php.ini could not be put back ({}); the backup is at {}", re, b.display()),
            (Err(re), None) => format!("php.ini could not be put back ({})", re),
        };
        return Err(format!("{}. {}.", e, note));
    }
    Ok(())
}
