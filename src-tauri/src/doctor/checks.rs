use super::*;

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Fix {
    pub id: &'static str,
    pub label: String,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Finding {
    pub id: &'static str,
    /// error | warn | info
    pub severity: &'static str,
    pub title: String,
    pub detail: String,
    pub fix: Option<Fix>,
}

pub(super) fn fix(id: &'static str, label: &str) -> Option<Fix> {
    Some(Fix { id, label: label.to_string() })
}

/// Kunci yang ditulis (bukan komentar) di file .env.
pub fn env_keys(text: &str) -> Vec<String> {
    let mut seen = HashSet::new();
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .filter_map(|l| l.strip_prefix("export ").unwrap_or(l).split_once('='))
        .map(|(k, _)| k.trim().to_string())
        .filter(|k| !k.is_empty() && seen.insert(k.clone()))
        .collect()
}

pub(super) fn env_value(text: &str, key: &str) -> Option<String> {
    text.lines().map(str::trim).filter(|l| !l.starts_with('#')).find_map(|l| {
        let (k, v) = l.strip_prefix("export ").unwrap_or(l).split_once('=')?;
        (k.trim() == key).then(|| v.trim().trim_matches('"').trim_matches('\'').to_string())
    })
}

fn mtime(p: &Path) -> Option<SystemTime> {
    std::fs::metadata(p).and_then(|m| m.modified()).ok()
}

/// Lockfile lebih baru dari penanda install: dependency belum mengikuti.
fn stale(lock: &Path, stamp: &Path) -> bool {
    match (mtime(lock), mtime(stamp)) {
        (Some(l), Some(s)) => l > s,
        (Some(_), None) => true,
        _ => false,
    }
}

/// Package manager Node dari lockfile: (program, lockfile, penanda install).
pub fn node_manager(dir: &Path) -> Option<(&'static str, PathBuf, PathBuf)> {
    let nm = dir.join("node_modules");
    [
        ("pnpm", "pnpm-lock.yaml", nm.join(".modules.yaml")),
        ("yarn", "yarn.lock", nm.join(".yarn-integrity")),
        ("bun", "bun.lock", nm.clone()),
        ("bun", "bun.lockb", nm.clone()),
        ("npm", "package-lock.json", nm.join(".package-lock.json")),
    ]
    .into_iter()
    .find(|(_, lock, _)| dir.join(lock).is_file())
    .map(|(pm, lock, stamp)| {
        // Yarn berry tidak menulis .yarn-integrity.
        let stamp = if pm == "yarn" && !stamp.exists() { nm.join(".yarn-state.yml") } else { stamp };
        (pm, dir.join(lock), stamp)
    })
}

pub fn is_laravel(dir: &Path) -> bool {
    dir.join("artisan").is_file() && dir.join("bootstrap/app.php").is_file()
}

/// Pemeriksaan yang hanya membaca file.
/// `kova_env` = key yang sudah ada di environment Default project di Kova.
pub fn check_files(dir: &Path, kova_env: &HashSet<String>) -> Vec<Finding> {
    let mut out = vec![];
    let laravel = is_laravel(dir);
    let example = std::fs::read_to_string(dir.join(".env.example")).ok();
    let env = std::fs::read_to_string(dir.join(".env")).ok();
    match (&example, &env) {
        (Some(_), None) => out.push(Finding {
            id: "env_missing",
            severity: "error",
            title: ".env is missing".into(),
            detail: "The project has .env.example but no .env, so it starts without its settings.".into(),
            fix: fix("env_copy", "Create .env from .env.example"),
        }),
        (Some(ex), Some(e)) => {
            let missing: Vec<String> = missing_from_example(e, ex, kova_env).into_iter().map(|(k, _)| k).collect();
            if !missing.is_empty() {
                let shown = missing.iter().take(8).cloned().collect::<Vec<_>>().join(", ");
                let more = if missing.len() > 8 { format!(" and {} more", missing.len() - 8) } else { String::new() };
                out.push(Finding {
                    id: "env_keys",
                    severity: "warn",
                    title: format!("{} key{} from .env.example missing in .env", missing.len(), if missing.len() == 1 { "" } else { "s" }),
                    detail: format!("{}{}. Adding them puts the example values in this project's Default environment in Kova. The .env file is not changed.", shown, more),
                    fix: fix("env_keys", "Add to Default environment"),
                });
            }
        }
        _ => {}
    }
    if laravel {
        if let Some(e) = &env {
            if env_value(e, "APP_KEY").is_none_or(|v| v.is_empty()) {
                out.push(Finding {
                    id: "app_key",
                    severity: "error",
                    title: "APP_KEY is empty".into(),
                    detail: "Laravel cannot encrypt sessions and cookies without it.".into(),
                    fix: fix("key_generate", "Generate key"),
                });
            }
        }
    }
    if dir.join("composer.json").is_file() {
        let vendor = dir.join("vendor");
        let installed = vendor.join("composer").join("installed.json");
        if !vendor.is_dir() {
            out.push(Finding {
                id: "composer_missing",
                severity: "error",
                title: "PHP dependencies are not installed".into(),
                detail: "The vendor folder is missing.".into(),
                fix: fix("composer_install", "Run composer install"),
            });
        } else if stale(&dir.join("composer.lock"), &installed) {
            out.push(Finding {
                id: "composer_stale",
                severity: "warn",
                title: "composer.lock changed since the last install".into(),
                detail: "vendor may not match the lockfile, for example after git pull or switching branches.".into(),
                fix: fix("composer_install", "Run composer install"),
            });
        }
    }
    if dir.join("package.json").is_file() {
        let nm = dir.join("node_modules");
        let pm = node_manager(dir);
        let program = pm.as_ref().map(|(p, _, _)| *p).unwrap_or("npm");
        if !nm.is_dir() {
            out.push(Finding {
                id: "node_missing",
                severity: "error",
                title: "Node dependencies are not installed".into(),
                detail: "The node_modules folder is missing.".into(),
                fix: Some(Fix { id: "node_install", label: format!("Run {} install", program) }),
            });
        } else if let Some((pm, lock, stamp)) = &pm {
            if stale(lock, stamp) {
                let name = lock.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                out.push(Finding {
                    id: "node_stale",
                    severity: "warn",
                    title: format!("{} changed since the last install", name),
                    detail: "node_modules may not match the lockfile, for example after git pull or switching branches.".into(),
                    fix: Some(Fix { id: "node_install", label: format!("Run {} install", pm) }),
                });
            }
        }
    }
    if laravel && dir.join("storage/app/public").is_dir() && !dir.join("public/storage").exists() {
        out.push(Finding {
            id: "storage_link",
            severity: "info",
            title: "public/storage link is missing".into(),
            detail: "Files saved to the public disk will not load in the browser until it exists.".into(),
            fix: fix("storage_link", "Run storage:link"),
        });
    }
    out
}

/// Jumlah migrasi berstatus Pending dari keluaran `migrate:status`.
pub fn pending_migrations(output: &str) -> usize {
    output.lines().filter(|l| l.trim_end().ends_with("Pending")).count()
}

/// Key `.env.example` yang tidak ada di `.env` maupun di env Default Kova,
/// beserta nilai contohnya (kutip dibuang), dalam urutan file contoh.
pub fn missing_from_example(env: &str, example: &str, kova_env: &HashSet<String>) -> Vec<(String, String)> {
    let have: HashSet<String> = env_keys(env).into_iter().collect();
    env_keys(example)
        .into_iter()
        .filter(|k| !have.contains(k) && !kova_env.contains(k))
        .map(|k| {
            let v = env_value(example, &k).unwrap_or_default();
            (k, v)
        })
        .collect()
}
