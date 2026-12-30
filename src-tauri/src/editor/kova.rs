//! Kova Editor dan Kova (MVP 4): grup project sebagai workspace, task dari
//! project, dan import `.code-workspace` (Preview, hanya daftar folder).

use serde::Serialize;
use serde_json::Value;
use std::path::{Path, PathBuf};

use super::fs::display_path;
use super::EditorRoots;

#[derive(Serialize, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Folder {
    pub name: String,
    pub path: String,
    pub exists: bool,
    /// Folder di WSL atau URI remote: belum didukung (Windows native dulu).
    pub unsupported: Option<String>,
    /// Path seperti tertulis di `.code-workspace`; kosong di luar import.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub written: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Group {
    pub id: String,
    pub name: String,
    pub folders: Vec<Folder>,
}

const WSL: &str = "WSL folders are not supported yet";

fn name_of(p: &Path) -> String {
    p.file_name().map_or_else(|| display_path(p), |n| n.to_string_lossy().to_string())
}

/// `.code-workspace` yang terhubung dengan folder-folder ini: project tunggal (W9) atau
/// grup hasil import (W1). Dicari di sini supaya setting-nya dipakai dari mana pun editor
/// dibuka: Projects, Logs, Recent, atau link.
pub fn linked_source(cfg: &crate::commands::config::ConfigState, folders: &[PathBuf]) -> Option<PathBuf> {
    let real = |p: &str| std::fs::canonicalize(p).ok();
    let project = match folders {
        [one] => cfg.projects.iter().find(|p| p.workspace_file.is_some() && real(&p.path).as_ref() == Some(one)),
        _ => None,
    };
    let file = if let Some(p) = project {
        p.workspace_file.clone()
    } else {
        let same = |g: &&crate::commands::config::ProjectGroup| {
            let members = cfg.projects.iter().filter(|p| p.group_id.as_deref() == Some(g.id.as_str())).map(|p| p.path.as_str());
            let all: std::collections::HashSet<PathBuf> = members.chain(g.editor_folders.iter().map(String::as_str)).filter_map(real).collect();
            all.len() == folders.len() && folders.iter().all(|f| all.contains(f))
        };
        cfg.groups.iter().filter(|g| g.source.is_some()).find(same)?.source.clone()
    };
    file.map(PathBuf::from).filter(|p| p.is_file())
}

fn is_wsl_path(p: &str) -> bool {
    let l = p.to_lowercase().replace('/', "\\");
    l.starts_with("\\\\wsl$\\") || l.starts_with("\\\\wsl.localhost\\")
}

/// Grup project Kova dengan folder project-nya, untuk dibuka sebagai workspace.
#[tauri::command]
pub fn editor_kova_groups(app: tauri::AppHandle) -> Result<Vec<Group>, String> {
    let cfg = crate::commands::config::load_config(&app)?;
    let mut out = Vec::new();
    for g in &cfg.groups {
        let folders: Vec<Folder> = cfg
            .projects
            .iter()
            .filter(|p| p.group_id.as_deref() == Some(g.id.as_str()) && !p.path.is_empty())
            .map(|p| Folder {
                name: p.name.clone(),
                path: p.path.clone(),
                exists: Path::new(&p.path).is_dir(),
                unsupported: (p.wsl || is_wsl_path(&p.path)).then(|| WSL.to_string()),
                written: String::new(),
            })
            .collect();
        // Folder yang bukan project ikut dibuka, di depan seperti di file asalnya.
        let mut all: Vec<Folder> = g
            .editor_folders
            .iter()
            .map(|f| Folder { name: name_of(Path::new(f)), path: f.clone(), exists: Path::new(f).is_dir(), unsupported: None, written: String::new() })
            .collect();
        all.extend(folders);
        let folders = all;
        if !folders.is_empty() {
            out.push(Group { id: g.id.clone(), name: g.name.clone(), folders });
        }
    }
    Ok(out)
}

#[derive(Serialize, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Task {
    pub label: String,
    pub detail: String,
    pub command: String,
    pub cwd: String,
    pub source: String,
}

/// Pengelola paket npm dari lockfile di folder.
pub fn package_manager(dir: &Path) -> &'static str {
    if dir.join("pnpm-lock.yaml").is_file() {
        "pnpm"
    } else if dir.join("yarn.lock").is_file() {
        "yarn"
    } else if dir.join("bun.lockb").is_file() || dir.join("bun.lock").is_file() {
        "bun"
    } else {
        "npm"
    }
}

/// Task dari `package.json` dan `composer.json` satu folder.
pub fn file_tasks(dir: &Path) -> Vec<Task> {
    let mut out = Vec::new();
    let cwd = display_path(dir);
    let read = |name: &str| std::fs::read(dir.join(name)).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok());
    if let Some(pkg) = read("package.json") {
        let pm = package_manager(dir);
        if let Some(scripts) = pkg.get("scripts").and_then(|s| s.as_object()) {
            for (name, cmd) in scripts {
                out.push(Task {
                    label: format!("{}: {}", pm, name),
                    detail: cmd.as_str().unwrap_or_default().to_string(),
                    command: format!("{} run {}", pm, name),
                    cwd: cwd.clone(),
                    source: "package.json".into(),
                });
            }
        }
    }
    if let Some(c) = read("composer.json") {
        if let Some(scripts) = c.get("scripts").and_then(|s| s.as_object()) {
            for (name, cmd) in scripts {
                // Hook composer (post-install-cmd, ...) bukan task yang dijalankan manual.
                if name.starts_with("pre-") || name.starts_with("post-") {
                    continue;
                }
                let detail = match cmd {
                    Value::String(s) => s.clone(),
                    Value::Array(a) => a.iter().filter_map(|x| x.as_str()).collect::<Vec<_>>().join(" && "),
                    _ => String::new(),
                };
                out.push(Task { label: format!("composer: {}", name), detail, command: format!("composer run-script {}", name), cwd: cwd.clone(), source: "composer.json".into() });
            }
        }
    }
    out
}

fn same_dir(a: &Path, b: &str) -> bool {
    std::fs::canonicalize(b).map(|c| c == a).unwrap_or(false)
}

/// Task untuk jendela ini: script npm/composer tiap folder dan perintah
/// project Kova (dev server dan proses pendamping) yang foldernya sama.
#[tauri::command]
pub fn editor_tasks(app: tauri::AppHandle, window: tauri::WebviewWindow, roots: tauri::State<'_, EditorRoots>) -> Result<Vec<Task>, String> {
    let folders = roots.folders(window.label())?;
    let cfg = crate::commands::config::load_config(&app).ok();
    let multi = folders.len() > 1;
    let mut out = Vec::new();
    for dir in &folders {
        let prefix = if multi { format!("{} · ", dir.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()) } else { String::new() };
        if let Some(cfg) = &cfg {
            for p in cfg.projects.iter().filter(|p| !p.wsl && same_dir(dir, &p.path)) {
                if !p.command.trim().is_empty() {
                    let cmd = p.command.replace("{port}", &p.port.to_string());
                    out.push(Task { label: format!("{}Kova: {} dev server", prefix, p.name), detail: cmd.clone(), command: cmd, cwd: display_path(dir), source: "Kova".into() });
                }
                for proc in &p.processes {
                    out.push(Task {
                        label: format!("{}Kova: {} · {}", prefix, p.name, proc.name),
                        detail: proc.command.clone(),
                        command: proc.command.clone(),
                        cwd: display_path(dir),
                        source: "Kova".into(),
                    });
                }
            }
        }
        for mut t in file_tasks(dir) {
            t.label = format!("{}{}", prefix, t.label);
            out.push(t);
        }
    }
    Ok(out)
}

/// Buang komentar `//` dan `/* */` serta koma di akhir daftar dari JSONC
/// (format file `.code-workspace` VS Code). Isi string tidak disentuh.
pub fn strip_jsonc(src: &str) -> String {
    let b: Vec<char> = src.chars().collect();
    let mut out = String::with_capacity(src.len());
    let mut i = 0;
    while i < b.len() {
        let c = b[i];
        if c == '"' {
            out.push(c);
            i += 1;
            while i < b.len() {
                out.push(b[i]);
                if b[i] == '\\' && i + 1 < b.len() {
                    out.push(b[i + 1]);
                    i += 2;
                    continue;
                }
                if b[i] == '"' {
                    i += 1;
                    break;
                }
                i += 1;
            }
        } else if c == '/' && b.get(i + 1) == Some(&'/') {
            while i < b.len() && b[i] != '\n' {
                i += 1;
            }
        } else if c == '/' && b.get(i + 1) == Some(&'*') {
            i += 2;
            while i + 1 < b.len() && !(b[i] == '*' && b[i + 1] == '/') {
                // Baris baru di dalam komentar dipertahankan supaya nomor
                // baris error tetap sama dengan file aslinya.
                if b[i] == '\n' {
                    out.push('\n');
                }
                i += 1;
            }
            i += 2;
        } else if c == ',' {
            // Koma diikuti hanya spasi lalu } atau ]: koma di akhir, dibuang.
            let mut j = i + 1;
            while j < b.len() && b[j].is_whitespace() {
                j += 1;
            }
            if !(j < b.len() && (b[j] == '}' || b[j] == ']')) {
                out.push(c);
            }
            i += 1;
        } else {
            out.push(c);
            i += 1;
        }
    }
    out
}

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct CodeWorkspace {
    pub name: String,
    pub folders: Vec<Folder>,
    /// Bagian yang tidak diterapkan Kova (hanya disebutkan di Preview).
    pub ignored: Vec<String>,
}

/// `jsonc:<baris>:<kolom>:<pesan>` lalu baris di sekitarnya dengan awalan `<nomor>|`.
pub fn parse_error(text: &str, e: &serde_json::Error) -> String {
    let (line, col) = (e.line(), e.column());
    let msg = e.to_string();
    let msg = msg.split(" at line ").next().unwrap_or(&msg).to_string();
    let hint = if msg.contains("expected value") || msg.contains("expected `,` or `}`") {
        " Comments and trailing commas are fine; this looks like a missing value or comma."
    } else {
        ""
    };
    let mut out = format!("jsonc:{line}:{col}:The file could not be read: {msg} at line {line}, column {col}.{hint}");
    let lines: Vec<&str> = text.lines().collect();
    let from = line.saturating_sub(3);
    for (i, l) in lines.iter().enumerate().take(line.min(lines.len())).skip(from) {
        out.push_str(&format!("\n{}|{}", i + 1, l));
    }
    out
}

pub fn parse_code_workspace(file: &Path, text: &str) -> Result<CodeWorkspace, String> {
    let v: Value = serde_json::from_str(&strip_jsonc(text)).map_err(|e| parse_error(text, &e))?;
    let base = file.parent().unwrap_or(Path::new("."));
    let mut folders = Vec::new();
    for f in v.get("folders").and_then(|f| f.as_array()).cloned().unwrap_or_default() {
        let name = f.get("name").and_then(|n| n.as_str()).map(str::to_string);
        if let Some(p) = f.get("path").and_then(|p| p.as_str()) {
            let raw = PathBuf::from(p.replace('/', std::path::MAIN_SEPARATOR_STR));
            let full = if raw.is_absolute() { raw } else { base.join(raw) };
            let full = std::fs::canonicalize(&full).unwrap_or(full);
            let path = display_path(&full);
            let wsl = is_wsl_path(&path);
            folders.push(Folder {
                name: name.unwrap_or_else(|| name_of(&full)),
                exists: full.is_dir(),
                unsupported: wsl.then(|| WSL.to_string()),
                path,
                written: p.to_string(),
            });
        } else if let Some(u) = f.get("uri").and_then(|u| u.as_str()) {
            folders.push(Folder { name: name.unwrap_or_else(|| u.to_string()), path: u.to_string(), exists: false, unsupported: Some("remote folders are not supported".into()), written: u.to_string() });
        }
    }
    let ignored = ["settings", "extensions", "launch", "tasks"].iter().filter(|k| v.get(**k).is_some()).map(|k| k.to_string()).collect();
    let name = file.file_stem().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "Workspace".into());
    Ok(CodeWorkspace { name, folders, ignored })
}

/// Baca `.code-workspace` (dipilih pengguna lewat dialog) untuk Preview.
/// Hanya daftar folder yang dipakai; settings, extensions, launch, tasks
/// disebutkan sebagai tidak diterapkan.
#[tauri::command]
pub fn editor_read_code_workspace(path: String) -> Result<CodeWorkspace, String> {
    let p = Path::new(&path);
    if !path.to_lowercase().ends_with(".code-workspace") {
        return Err("choose a .code-workspace file".into());
    }
    let meta = std::fs::metadata(p).map_err(|e| e.to_string())?;
    if meta.len() > 1024 * 1024 {
        return Err("this .code-workspace file is larger than 1 MB".into());
    }
    let text = std::fs::read_to_string(p).map_err(|e| e.to_string())?;
    parse_code_workspace(p, &text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_errors_name_line_and_column() {
        let text = "{\n  /* a\n     b */\n  \"folders\": [],\n  \"settings\": {\n    \"files.eol\":\n  },\n}\n";
        let e = parse_code_workspace(Path::new("/x/acme.code-workspace"), text).unwrap_err();
        assert!(e.starts_with("jsonc:7:3:"), "{e}");
        assert!(e.contains("at line 7, column 3"));
        assert!(e.contains("\n6|    \"files.eol\":"));
        assert!(e.contains("\n7|  },"));
    }

    #[test]
    fn jsonc_comments_and_trailing_commas() {
        let src = "{\n // comment\n \"a\": \"x // not a comment\", /* block */\n \"b\": [1, 2,],\n}";
        let v: Value = serde_json::from_str(&strip_jsonc(src)).unwrap();
        assert_eq!(v["a"], "x // not a comment");
        assert_eq!(v["b"], serde_json::json!([1, 2]));
        assert_eq!(strip_jsonc(r#"{"s": "a\"b,}"}"#), r#"{"s": "a\"b,}"}"#);
    }

    #[test]
    fn code_workspace_folders_resolve_relative_to_the_file() {
        let dir = std::env::temp_dir().join(format!("kova-cw-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("shop-api")).unwrap();
        let file = dir.join("acme.code-workspace");
        let text = r#"{ "folders": [ { "path": "shop-api" }, { "name": "Docs", "path": "docs-site" }, { "uri": "vscode-remote://x/y" }, ], "settings": { "editor.tabSize": 2 } }"#;
        let cw = parse_code_workspace(&file, text).unwrap();
        assert_eq!(cw.name, "acme");
        assert_eq!(cw.folders.len(), 3);
        assert!(cw.folders[0].exists && cw.folders[0].name == "shop-api");
        assert!(!cw.folders[1].exists && cw.folders[1].name == "Docs");
        assert!(cw.folders[2].unsupported.is_some());
        assert_eq!(cw.ignored, vec!["settings".to_string()]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn tasks_from_package_and_composer() {
        let dir = std::env::temp_dir().join(format!("kova-tasks-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("package.json"), r#"{"scripts":{"dev":"vite","build":"vite build"}}"#).unwrap();
        std::fs::write(dir.join("pnpm-lock.yaml"), "").unwrap();
        std::fs::write(dir.join("composer.json"), r#"{"scripts":{"test":["@php artisan test"],"post-install-cmd":"x"}}"#).unwrap();
        let t = file_tasks(&dir);
        let labels: Vec<&str> = t.iter().map(|t| t.label.as_str()).collect();
        assert_eq!(labels, vec!["pnpm: build", "pnpm: dev", "composer: test"]);
        assert_eq!(t[1].command, "pnpm run dev");
        assert_eq!(t[2].command, "composer run-script test");
        assert!(is_wsl_path(r"\\wsl.localhost\Ubuntu\home\dev\x"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
