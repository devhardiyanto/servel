use super::{json, Path, PathBuf, Value};

// ---------- menemukan server

/// Cari program di PATH (Windows: ikut PATHEXT, mis. `.cmd` dari npm global).
pub fn which(name: &str) -> Option<PathBuf> {
    crate::commands::util::refresh_windows_path();
    let path = std::env::var_os("PATH")?;
    let exts: Vec<String> = if cfg!(windows) {
        std::env::var("PATHEXT").unwrap_or_else(|_| ".COM;.EXE;.BAT;.CMD".into()).split(';').map(|e| e.to_lowercase()).collect()
    } else {
        vec![String::new()]
    };
    for dir in std::env::split_paths(&path) {
        for ext in &exts {
            let p = dir.join(format!("{}{}", name, ext));
            if p.is_file() {
                return Some(p);
            }
        }
    }
    None
}

/// Folder paket npm global dari lokasi shim-nya (`…\npm\vue-language-server.cmd`
/// → `…\npm\node_modules\@vue\language-server`; Unix: `prefix/bin` → `prefix/lib/node_modules`).
pub fn npm_package_dir(bin: &Path, package: &str) -> Option<PathBuf> {
    let dir = bin.parent()?;
    let candidates = [dir.join("node_modules").join(package), dir.parent()?.join("lib").join("node_modules").join(package)];
    candidates.into_iter().find(|p| p.is_dir())
}

pub(super) struct Spec {
    pub(super) program: PathBuf,
    pub(super) args: Vec<String>,
}

pub(super) fn find(name: &str, args: &[&str], hint: &str) -> Result<Spec, String> {
    let program = which(name).ok_or_else(|| format!("missing: {} was not found. {}", name, hint))?;
    Ok(Spec { program, args: args.iter().map(|s| s.to_string()).collect() })
}

/// Server yang akan dijalankan untuk satu bahasa.
pub(super) struct ServerSpec {
    pub(super) primary: Spec,
    pub(super) secondary: Option<Spec>,
    pub(super) settings: Value,
    pub(super) init_options: Value,
    /// Nama untuk status bar, mis. "PHP: Intelephense".
    pub(super) label: String,
}

pub const PHP_HINT: &str = "Install Intelephense with npm: npm install -g intelephense (free features, no licence key needed), then click Retry.";

/// PHP: Phpactor bila ada di PATH, selain itu Intelephense. Phpactor tidak
/// mendukung Windows native, jadi di Windows biasanya Intelephense.
fn php_spec(storage: Option<&Path>) -> Result<ServerSpec, String> {
    if let Ok(p) = find("phpactor", &["language-server"], "") {
        return Ok(ServerSpec { primary: p, secondary: None, settings: json!({}), init_options: Value::Null, label: "PHP: Phpactor".into() });
    }
    let p = find("intelephense", &["--stdio"], "").map_err(|_| format!("missing: No PHP language server on PATH. {}", PHP_HINT))?;
    // Cache index Intelephense di folder data Kova, bukan di folder project.
    let init = match storage {
        Some(dir) => json!({ "storagePath": crate::editor::fs::display_path(&dir.join("intelephense")), "globalStoragePath": crate::editor::fs::display_path(&dir.join("intelephense-global")) }),
        None => Value::Null,
    };
    Ok(ServerSpec { primary: p, secondary: None, settings: json!({}), init_options: init, label: "PHP: Intelephense".into() })
}

/// Program untuk tiap server, dicari di PATH. Kova tidak mengunduh server;
/// pesan `missing:` menyebut cara memasangnya.
pub(super) fn specs(server: &str, storage: Option<&Path>) -> Result<ServerSpec, String> {
    let ts_hint = "Install it with npm: npm install -g @vtsls/language-server, then click Retry.";
    let npm = "Install them with npm: npm install -g @vue/language-server @vtsls/language-server, then click Retry.";
    let single = |p: Spec, label: &str| ServerSpec { primary: p, secondary: None, settings: json!({}), init_options: Value::Null, label: label.into() };
    match server {
        "php" => php_spec(storage),
        "typescript" => Ok(single(find("vtsls", &["--stdio"], ts_hint)?, "TypeScript: vtsls")),
        "go" => Ok(single(find("gopls", &[], "Install it with: go install golang.org/x/tools/gopls@latest, then click Retry.")?, "Go: gopls")),
        "vue" => {
            let vue = find("vue-language-server", &["--stdio"], npm)?;
            let ts = find("vtsls", &["--stdio"], npm)?;
            let plugin = npm_package_dir(&vue.program, "@vue/language-server")
                .ok_or("missing: @vue/language-server was found on PATH but not its package folder")?;
            let settings = json!({
                "vtsls": { "tsserver": { "globalPlugins": [{
                    "name": "@vue/typescript-plugin",
                    "location": crate::editor::fs::display_path(&plugin),
                    "languages": ["vue"],
                    "configNamespace": "typescript",
                    "enableForWorkspaceTypeScriptVersions": true
                }]}}
            });
            Ok(ServerSpec { primary: vue, secondary: Some(ts), settings, init_options: Value::Null, label: "Vue: vue_ls + vtsls".into() })
        }
        other => Err(format!("unknown language server {}", other)),
    }
}
