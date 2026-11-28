//! Formatter PHP dari project (MVP 3): Laravel Pint, lalu PHP-CS-Fixer, lalu
//! phpcbf, semuanya dari `vendor/bin` project. Kova tidak mengunduh formatter.
//!
//! Formatter dijalankan pada file yang sudah disimpan (format on save), lewat
//! `php <vendor/bin/...>` dengan PHP dari mise project bila ada, selain itu
//! PHP di PATH. Konfigurasi project (`pint.json`, `.php-cs-fixer.php`,
//! `phpcs.xml`) dipakai karena cwd = folder project.

use std::path::{Path, PathBuf};
use std::time::Duration;

use super::EditorRoots;

/// Formatter yang ada di project: (nama, script, argumen sebelum path file).
pub fn detect(root: &Path) -> Option<(&'static str, PathBuf, Vec<&'static str>)> {
    let bin = root.join("vendor").join("bin");
    let list: [(&str, &str, Vec<&str>); 3] = [
        ("Pint", "pint", vec!["--quiet"]),
        ("PHP-CS-Fixer", "php-cs-fixer", vec!["fix", "--quiet"]),
        ("phpcbf", "phpcbf", vec!["-q"]),
    ];
    list.into_iter().find_map(|(name, file, args)| {
        let p = bin.join(file);
        p.is_file().then_some((name, p, args))
    })
}

/// Cari program di daftar folder PATH tertentu (PATH dari mise project).
fn which_in(name: &str, path: &str) -> Option<PathBuf> {
    let exts: Vec<String> = if cfg!(windows) { vec![".exe".into(), ".bat".into(), ".cmd".into()] } else { vec![String::new()] };
    for dir in std::env::split_paths(path) {
        for ext in &exts {
            let p = dir.join(format!("{}{}", name, ext));
            if p.is_file() {
                return Some(p);
            }
        }
    }
    None
}

/// Nama formatter PHP di project ini (tanpa menjalankannya), atau None.
#[tauri::command]
pub fn editor_php_formatter(window: tauri::WebviewWindow, roots: tauri::State<'_, EditorRoots>) -> Result<Option<String>, String> {
    let root = roots.0.lock().unwrap().get(window.label()).cloned().ok_or("this window has no folder")?;
    Ok(detect(&root).map(|(n, _, _)| n.to_string()))
}

/// Format satu file dengan formatter project. `Ok(None)` bila project tidak
/// punya formatter; `Ok(Some(nama))` bila formatter jalan (file mungkin berubah).
#[tauri::command]
pub async fn editor_format_file(window: tauri::WebviewWindow, roots: tauri::State<'_, EditorRoots>, path: String) -> Result<Option<String>, String> {
    let root = roots.0.lock().unwrap().get(window.label()).cloned().ok_or("this window has no folder")?;
    let file = super::fs::resolve(&root, &path)?;
    let Some((name, script, args)) = detect(&root) else { return Ok(None) };
    let mut env = std::collections::HashMap::new();
    if crate::mise::version().await.is_some() {
        if let Ok(e) = crate::mise::env_for(&root).await {
            env = e;
        }
    }
    let php = env.get("PATH").and_then(|p| which_in("php", p)).or_else(|| super::lsp::which("php")).ok_or_else(|| {
        format!("missing: {} needs PHP. Install PHP in Kova or add it to PATH.", name)
    })?;
    let mut cmd = crate::commands::util::silent_command(&php.to_string_lossy());
    cmd.arg(&script).args(&args).arg(&file).current_dir(&root).envs(&env).kill_on_drop(true);
    let out = tokio::time::timeout(Duration::from_secs(30), cmd.output())
        .await
        .map_err(|_| format!("{} took longer than 30 seconds", name))?
        .map_err(|e| format!("{}: {}", name, e))?;
    let code = out.status.code().unwrap_or(-1);
    // phpcbf: 1 = ada yang diperbaiki, 2 = sebagian tidak bisa diperbaiki.
    let ok = code == 0 || (name == "phpcbf" && (code == 1 || code == 2));
    if !ok {
        let msg = String::from_utf8_lossy(&out.stderr).trim().to_string();
        let msg = if msg.is_empty() { String::from_utf8_lossy(&out.stdout).trim().to_string() } else { msg };
        let first = msg.lines().find(|l| !l.trim().is_empty()).unwrap_or("no output").to_string();
        return Err(format!("{} failed (exit {}): {}", name, code, first));
    }
    Ok(Some(name.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prefers_pint_then_fixer_then_phpcbf() {
        let dir = std::env::temp_dir().join(format!("kova-fmt-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("vendor/bin")).unwrap();
        assert!(detect(&dir).is_none());
        std::fs::write(dir.join("vendor/bin/phpcbf"), "").unwrap();
        assert_eq!(detect(&dir).unwrap().0, "phpcbf");
        std::fs::write(dir.join("vendor/bin/php-cs-fixer"), "").unwrap();
        assert_eq!(detect(&dir).unwrap().0, "PHP-CS-Fixer");
        std::fs::write(dir.join("vendor/bin/pint"), "").unwrap();
        let (name, _, args) = detect(&dir).unwrap();
        assert_eq!((name, args), ("Pint", vec!["--quiet"]));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
