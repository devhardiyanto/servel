use super::{detect, has_artisan_dev, has_script, package_manager, read_json, run_script, Path, Serialize, Value};

/// Pilihan perintah untuk field Command: hasil deteksi, lalu script
/// dari `composer.json` dan `package.json`.
#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ScriptOption {
    /// Teks tombol, mis. "composer run dev".
    pub label: String,
    pub command: String,
    /// `detected`, `composer.json` atau `package.json`.
    pub source: String,
    /// Peringatan singkat bila script kemungkinan bermasalah di OS ini.
    pub note: Option<String>,
}

/// Isi script composer: string atau array perintah.
fn composer_script_text(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Array(items) => items.iter().filter_map(Value::as_str).collect::<Vec<_>>().join(" "),
        _ => String::new(),
    }
}

/// `php artisan pail` butuh ekstensi `pcntl`, yang tidak ada di PHP Windows.
/// Dengan `concurrently --kill-others`, pail yang mati menghentikan semuanya.
fn composer_note(text: &str, windows: bool) -> Option<String> {
    if windows && text.contains("artisan pail") {
        return Some(
            "Runs php artisan pail, which needs the pcntl extension that PHP on Windows does not have. The script may stop right after it starts."
                .to_string(),
        );
    }
    if !text.contains("disableProcessTimeout") && (text.contains("concurrently") || text.contains("artisan serve")) {
        return Some(
            "Composer stops scripts after 300 seconds unless the script starts with Composer\\Config::disableProcessTimeout."
                .to_string(),
        );
    }
    None
}

pub fn script_options(dir: &Path, windows: bool) -> Vec<ScriptOption> {
    let mut out: Vec<ScriptOption> = Vec::new();
    fn push(out: &mut Vec<ScriptOption>, o: ScriptOption) {
        if !o.command.is_empty() && !out.iter().any(|e| e.command == o.command) {
            out.push(o);
        }
    }
    let d = detect(dir);
    push(&mut out, ScriptOption { label: d.command.clone(), command: d.command.clone(), source: "detected".into(), note: None });

    if d.kind == "laravel" && has_artisan_dev(dir) {
        let note = windows.then(|| {
            "Also runs php artisan pail, which needs the pcntl extension that PHP on Windows does not have. If it stops right after it starts, use php artisan serve.".to_string()
        });
        if let Some(existing) = out.iter_mut().find(|o| o.command == "php artisan dev") {
            // Sudah jadi hasil deteksi: cukup tambahkan catatannya.
            existing.note = existing.note.take().or(note);
        } else {
            out.push(ScriptOption {
                label: "php artisan dev".into(),
                command: "php artisan dev".into(),
                source: "artisan".into(),
                note,
            });
        }
    }

    if let Some(scripts) = read_json(&dir.join("composer.json")).and_then(|c| c.get("scripts").cloned()) {
        for key in ["dev", "serve", "start"] {
            if let Some(v) = scripts.get(key) {
                let command = format!("composer run {}", key);
                push(&mut out, ScriptOption {
                    label: command.clone(),
                    command,
                    source: "composer.json".into(),
                    note: composer_note(&composer_script_text(v), windows),
                });
            }
        }
    }
    if let Some(pkg) = read_json(&dir.join("package.json")) {
        let pm = package_manager(dir);
        for key in ["dev", "start", "serve", "preview"] {
            if has_script(&pkg, key) {
                let command = run_script(pm, key, "");
                // Hasil deteksi sudah memuat script yang sama dengan `--port`.
                if d.command.starts_with(&command) {
                    continue;
                }
                push(&mut out, ScriptOption { label: command.clone(), command, source: "package.json".into(), note: None });
            }
        }
    }
    out
}
