//! Setting dari `.code-workspace` dan `.vscode/settings.json` (canvas W1, W9,
//! W10). Kova tidak pernah menulis file-file ini. Setiap key dikelompokkan:
//! dipakai Kova Editor (dengan nilainya) atau tidak dipakai (dengan alasan),
//! supaya import jujur dan bisa dibandingkan dengan setup VS Code.

use serde::Serialize;
use serde_json::Value;
use std::path::{Path, PathBuf};

use super::kova::strip_jsonc;
use super::{fs::display_path, EditorRoots};

/// Key yang benar-benar diterapkan editor (lihat `src/editor/settings.ts`).
const USED: [&str; 5] = ["editor.tabSize", "editor.insertSpaces", "editor.wordWrap", "editor.formatOnSave", "editor.fontSize"];

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    pub key: String,
    /// Nilai pendek untuk ditampilkan.
    pub value: String,
    /// Kosong untuk key yang dipakai.
    pub reason: String,
}

#[derive(Serialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct Applied {
    /// File sumber, terakhir menang (`.vscode/settings.json` lalu `.code-workspace`).
    pub sources: Vec<String>,
    pub used: Vec<Item>,
    pub not_used: Vec<Item>,
    /// Nilai yang diterapkan, untuk editor: `tabSize`, `insertSpaces`, `wordWrap`,
    /// `formatOnSave`, `fontSize`.
    pub overrides: serde_json::Map<String, Value>,
}

fn short(v: &Value) -> String {
    let s = match v {
        Value::String(s) => s.clone(),
        Value::Object(o) => {
            let keys: Vec<&str> = o.iter().filter(|(_, v)| v != &&Value::Bool(false)).map(|(k, _)| k.as_str()).collect();
            keys.join(", ")
        }
        other => other.to_string(),
    };
    if s.chars().count() > 60 {
        format!("{}…", s.chars().take(59).collect::<String>())
    } else {
        s
    }
}

/// Alasan key tidak dipakai.
pub fn reason(key: &str) -> &'static str {
    let k = key.trim_start_matches('[');
    if k.starts_with("workbench.") {
        "Kova has one dark theme"
    } else if k.starts_with("editor.minimap") {
        "No minimap"
    } else if k.starts_with("git.") || k.starts_with("scm.") {
        "No git in Kova Editor yet"
    } else if k.starts_with("files.exclude") || k.starts_with("search.exclude") || k.starts_with("files.watcherExclude") {
        "Kova uses .gitignore and its own list for now"
    } else if k.starts_with("files.eol") {
        "Kova keeps each file's own line endings"
    } else if k.starts_with("editor.") || k.starts_with("files.") || k.starts_with("search.") || k.starts_with("terminal.") || k.starts_with("explorer.") || k.starts_with("window.") || key.starts_with('[') {
        "Not supported in Kova Editor yet"
    } else {
        "Extension setting"
    }
}

/// Terapkan satu objek `settings` (sumber berikutnya menimpa yang sebelumnya).
pub fn apply(out: &mut Applied, settings: &serde_json::Map<String, Value>) {
    for (key, v) in settings {
        out.used.retain(|i| &i.key != key);
        out.not_used.retain(|i| &i.key != key);
        let usable = match key.as_str() {
            "editor.tabSize" => v.as_u64().filter(|n| (1..=8).contains(n)).map(Value::from),
            "editor.insertSpaces" | "editor.formatOnSave" => v.as_bool().map(Value::from),
            "editor.wordWrap" => v.as_str().map(|s| Value::from(s != "off")),
            "editor.fontSize" => v.as_u64().filter(|n| (8..=32).contains(n)).map(Value::from),
            _ => None,
        };
        match usable {
            Some(val) if USED.contains(&key.as_str()) => {
                let name = key.trim_start_matches("editor.").to_string();
                out.overrides.insert(name, val);
                out.used.push(Item { key: key.clone(), value: short(v), reason: String::new() });
            }
            _ => {
                let why = if USED.contains(&key.as_str()) { "Value Kova can't use" } else { reason(key) };
                out.not_used.push(Item { key: key.clone(), value: short(v), reason: why.into() });
            }
        }
    }
}

fn read_settings(file: &Path, from_workspace: bool) -> Option<serde_json::Map<String, Value>> {
    let text = std::fs::read_to_string(file).ok()?;
    let v: Value = serde_json::from_str(&strip_jsonc(&text)).ok()?;
    let obj = if from_workspace { v.get("settings")?.clone() } else { v };
    obj.as_object().cloned()
}

/// Setting untuk folder-folder ini: `.vscode/settings.json` folder utama, lalu
/// `.code-workspace` sumber jendela (bila ada).
pub fn collect(folders: &[PathBuf], source: Option<&Path>) -> Applied {
    let mut out = Applied::default();
    if let Some(primary) = folders.first() {
        let f = primary.join(".vscode").join("settings.json");
        if let Some(s) = read_settings(&f, false) {
            out.sources.push(display_path(&f));
            apply(&mut out, &s);
        }
    }
    if let Some(ws) = source {
        if let Some(s) = read_settings(ws, true) {
            out.sources.push(display_path(ws));
            apply(&mut out, &s);
        }
    }
    out
}

/// Setting yang dipakai jendela ini (W10 "What was applied").
#[tauri::command]
pub fn editor_applied_settings(window: tauri::WebviewWindow, roots: tauri::State<'_, EditorRoots>) -> Result<Applied, String> {
    let ws = roots.0.lock().unwrap().get(window.label()).cloned().ok_or("this window has no folder")?;
    Ok(collect(&ws.folders, ws.source.as_deref()))
}

/// Setting dari satu file `.code-workspace` (pratinjau import, W9/W10).
#[tauri::command]
pub fn editor_code_workspace_settings(path: String) -> Result<Applied, String> {
    let p = PathBuf::from(&path);
    if p.extension().and_then(|e| e.to_str()) != Some("code-workspace") {
        return Err("choose a .code-workspace file".into());
    }
    let mut out = Applied::default();
    if let Some(s) = read_settings(&p, true) {
        out.sources.push(display_path(&p));
        apply(&mut out, &s);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_keys_are_used_and_others_explained() {
        let s: serde_json::Map<String, Value> = serde_json::from_str(
            r#"{"editor.tabSize": 2, "editor.wordWrap": "on", "workbench.colorTheme": "One Dark", "editor.minimap.enabled": true,
                "git.autofetch": true, "vim.useSystemClipboard": true, "files.exclude": {"vendor": true, "node_modules": true, "x": false},
                "editor.fontSize": 99}"#,
        )
        .unwrap();
        let mut a = Applied::default();
        apply(&mut a, &s);
        assert_eq!(a.overrides.get("tabSize"), Some(&Value::from(2)));
        assert_eq!(a.overrides.get("wordWrap"), Some(&Value::from(true)));
        assert_eq!(a.used.len(), 2);
        let why = |k: &str| a.not_used.iter().find(|i| i.key == k).map(|i| i.reason.clone()).unwrap();
        assert_eq!(why("workbench.colorTheme"), "Kova has one dark theme");
        assert_eq!(why("editor.minimap.enabled"), "No minimap");
        assert_eq!(why("git.autofetch"), "No git in Kova Editor yet");
        assert_eq!(why("vim.useSystemClipboard"), "Extension setting");
        assert_eq!(why("editor.fontSize"), "Value Kova can't use");
        assert_eq!(a.not_used.iter().find(|i| i.key == "files.exclude").unwrap().value, "node_modules, vendor", "serde_json mengurutkan key");
    }

    #[test]
    fn later_sources_win() {
        let mut a = Applied::default();
        apply(&mut a, &serde_json::from_str(r#"{"editor.tabSize": 4}"#).unwrap());
        apply(&mut a, &serde_json::from_str(r#"{"editor.tabSize": 2}"#).unwrap());
        assert_eq!(a.used.len(), 1);
        assert_eq!(a.overrides.get("tabSize"), Some(&Value::from(2)));
    }

    #[test]
    fn reads_vscode_folder_settings_then_workspace_file() {
        let d = std::env::temp_dir().join(format!("kova-wsettings-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join(".vscode")).unwrap();
        std::fs::write(d.join(".vscode/settings.json"), "{ // komentar\n \"editor.tabSize\": 4, }").unwrap();
        std::fs::write(d.join("acme.code-workspace"), r#"{"folders":[{"path":"."}],"settings":{"editor.tabSize":2,"editor.formatOnSave":true}}"#).unwrap();
        let a = collect(&[d.clone()], Some(&d.join("acme.code-workspace")));
        assert_eq!(a.sources.len(), 2);
        assert_eq!(a.overrides.get("tabSize"), Some(&Value::from(2)));
        assert_eq!(a.overrides.get("formatOnSave"), Some(&Value::from(true)));
        let _ = std::fs::remove_dir_all(&d);
    }
}
