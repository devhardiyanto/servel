//! Route explorer (N-D3): `php artisan route:list --json`, disimpan di
//! memori per project sampai `routes/**/*.php`, `bootstrap/app.php` atau
//! `composer.lock` berubah. Action `Controller@method` dicari filenya lewat
//! autoload PSR-4 di composer.json, lalu baris method-nya saat diklik.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

use serde::Serialize;
use serde_json::Value;
use tauri::AppHandle;

use super::{artisan, failure, find_project, unsupported, Failure};
use crate::commands::util::LockExt;

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Route {
    /// Tanpa HEAD bila GET ada.
    pub methods: Vec<String>,
    /// Selalu diawali `/`.
    pub uri: String,
    pub name: Option<String>,
    pub domain: Option<String>,
    /// `App\Http\Controllers\InvoiceController@index`, `Closure`, dst.
    pub action: String,
    pub middleware: Vec<String>,
    /// Controller dari paket (tidak ada di autoload project).
    pub package: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RoutesResult {
    pub unsupported: Option<String>,
    pub failure: Option<Failure>,
    pub routes: Vec<Route>,
    /// Waktu route:list dijalankan (detik Unix).
    pub loaded_at: u64,
    /// Hasil dari cache (route:list tidak dijalankan lagi).
    pub cached: bool,
}

struct Cached {
    stamp: String,
    routes: Vec<Route>,
    at: u64,
}

fn cache() -> &'static Mutex<HashMap<String, Cached>> {
    static C: OnceLock<Mutex<HashMap<String, Cached>>> = OnceLock::new();
    C.get_or_init(|| Mutex::new(HashMap::new()))
}

fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// Sidik file yang menentukan daftar route: nama, ukuran dan waktu ubah.
pub fn stamp(dir: &Path) -> String {
    let mut parts: Vec<String> = Vec::new();
    let mut add = |p: &Path| {
        if let Ok(m) = std::fs::metadata(p) {
            let t = m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_millis()).unwrap_or(0);
            parts.push(format!("{}|{}|{}", p.display(), m.len(), t));
        }
    };
    add(&dir.join("composer.lock"));
    add(&dir.join("bootstrap/app.php"));
    let mut stack = vec![dir.join("routes")];
    while let Some(d) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else { continue };
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
            } else if p.extension().is_some_and(|x| x == "php") {
                add(&p);
            }
        }
    }
    parts.sort();
    parts.join("\n")
}

// ---------------------------------------------------------------------------
// Parser

fn str_of(v: &Value) -> Option<String> {
    match v {
        Value::String(s) if !s.is_empty() => Some(s.clone()),
        _ => None,
    }
}

/// Middleware: array (Laravel 9+) atau string dipisah baris baru/koma.
fn list_of(v: &Value) -> Vec<String> {
    match v {
        Value::Array(a) => a.iter().filter_map(str_of).collect(),
        Value::String(s) => s.split(['\n', ',']).map(str::trim).filter(|s| !s.is_empty()).map(str::to_string).collect(),
        _ => vec![],
    }
}

/// Parse keluaran `route:list --json`. Teks sebelum JSON (peringatan PHP)
/// dilewati. "Your application doesn't have any routes." berarti kosong.
pub fn parse_route_list(out: &str) -> Result<Vec<Route>, String> {
    // JSON dimulai di awal baris; `[` di dalam peringatan tidak dihitung.
    let lead = out.len() - out.trim_start().len();
    let start = if out[lead..].starts_with('[') { Some(lead) } else { out.find("\n[").map(|i| i + 1) };
    let Some(start) = start else {
        if out.contains("doesn't have any routes") || out.contains("does not have any routes") || out.trim().is_empty() {
            return Ok(vec![]);
        }
        return Err("route:list did not print JSON.".into());
    };
    let end = out.rfind(']').filter(|e| *e >= start).ok_or("route:list printed incomplete JSON.")?;
    let v: Value = serde_json::from_str(&out[start..=end]).map_err(|e| format!("Could not read route:list JSON: {}", e))?;
    let arr = v.as_array().ok_or("route:list JSON is not a list.")?;
    let mut routes = Vec::with_capacity(arr.len());
    for r in arr {
        let mut methods: Vec<String> = r.get("method").and_then(str_of).unwrap_or_default().split('|').map(|m| m.trim().to_uppercase()).filter(|m| !m.is_empty()).collect();
        if methods.iter().any(|m| m == "GET") && methods.len() > 1 {
            methods.retain(|m| m != "HEAD");
        }
        let uri = r.get("uri").and_then(str_of).unwrap_or_else(|| "/".into());
        let uri = if uri.starts_with('/') { uri } else { format!("/{}", uri) };
        routes.push(Route {
            methods,
            uri,
            name: r.get("name").and_then(str_of),
            domain: r.get("domain").and_then(str_of),
            action: r.get("action").and_then(str_of).unwrap_or_else(|| "Closure".into()).trim_start_matches('\\').to_string(),
            middleware: r.get("middleware").map(list_of).unwrap_or_default(),
            package: false,
        });
    }
    Ok(routes)
}

/// Kelas dan method dari action. `None` untuk Closure.
pub fn split_action(action: &str) -> Option<(String, String)> {
    if action.is_empty() || action == "Closure" || action.contains("{closure}") {
        return None;
    }
    let a = action.trim_start_matches('\\');
    match a.split_once('@') {
        Some((c, m)) if !c.is_empty() && !m.is_empty() => Some((c.to_string(), m.to_string())),
        Some(_) => None,
        None => Some((a.to_string(), "__invoke".into())),
    }
}

/// Peta prefix namespace ke folder dari composer.json (autoload dan autoload-dev).
pub fn psr4(composer_json: &str) -> Vec<(String, Vec<String>)> {
    let Ok(v) = serde_json::from_str::<Value>(composer_json) else { return vec![] };
    let mut out = vec![];
    for key in ["autoload", "autoload-dev"] {
        if let Some(map) = v.get(key).and_then(|a| a.get("psr-4")).and_then(Value::as_object) {
            for (prefix, dirs) in map {
                let dirs = match dirs {
                    Value::String(s) => vec![s.clone()],
                    Value::Array(a) => a.iter().filter_map(|d| d.as_str().map(str::to_string)).collect(),
                    _ => vec![],
                };
                out.push((prefix.clone(), dirs));
            }
        }
    }
    // Prefix terpanjang lebih dulu.
    out.sort_by(|a, b| b.0.len().cmp(&a.0.len()));
    out
}

/// File kelas menurut PSR-4 project, relatif terhadap folder project.
pub fn class_file(map: &[(String, Vec<String>)], class: &str, exists: impl Fn(&str) -> bool) -> Option<String> {
    let class = class.trim_start_matches('\\');
    for (prefix, dirs) in map {
        let Some(rest) = class.strip_prefix(prefix.as_str()) else { continue };
        for d in dirs {
            let d = d.trim_end_matches('/');
            let rel = if d.is_empty() || d == "." { format!("{}.php", rest.replace('\\', "/")) } else { format!("{}/{}.php", d, rest.replace('\\', "/")) };
            if exists(&rel) {
                return Some(rel);
            }
        }
    }
    None
}

/// Baris (mulai 1) deklarasi `function <method>(` di teks PHP. Nama method
/// PHP tidak peka huruf besar-kecil.
pub fn method_line(src: &str, method: &str) -> Option<u32> {
    let re = regex::Regex::new(&format!(r"(?i)\bfunction\s+&?\s*{}\s*\(", regex::escape(method))).ok()?;
    src.lines().position(|l| re.is_match(l)).map(|i| i as u32 + 1)
}

/// Baris deklarasi kelas, sebagai cadangan bila method ada di trait/induk.
fn class_line(src: &str) -> Option<u32> {
    let re = regex::Regex::new(r"^\s*(?:final\s+|abstract\s+|readonly\s+)*class\s+\w+").ok()?;
    src.lines().position(|l| re.is_match(l)).map(|i| i as u32 + 1)
}

fn mark_packages(dir: &Path, routes: &mut [Route]) {
    let map = std::fs::read_to_string(dir.join("composer.json")).map(|s| psr4(&s)).unwrap_or_default();
    let mut seen: HashMap<String, bool> = HashMap::new();
    for r in routes.iter_mut() {
        let Some((class, _)) = split_action(&r.action) else { continue };
        let own = *seen.entry(class.clone()).or_insert_with(|| class_file(&map, &class, |f| dir.join(f).is_file()).is_some());
        r.package = !own;
    }
}

// ---------------------------------------------------------------------------
// Commands

const ROUTE_ARGS: [&str; 2] = ["route:list", "--json"];

#[tauri::command]
pub async fn laravel_routes(app: AppHandle, project_id: String, refresh: bool) -> Result<RoutesResult, String> {
    let site = find_project(&app, &project_id)?;
    let empty = |unsupported, failure| RoutesResult { unsupported, failure, routes: vec![], loaded_at: now(), cached: false };
    if let Some(u) = unsupported(&site) {
        return Ok(empty(Some(u), None));
    }
    let dir = PathBuf::from(&site.path);
    let st = stamp(&dir);
    if !refresh {
        if let Some(c) = cache().lock_or_recover().get(&project_id).filter(|c| c.stamp == st) {
            return Ok(RoutesResult { unsupported: None, failure: None, routes: c.routes.clone(), loaded_at: c.at, cached: true });
        }
    }
    let ran = artisan(&site, &ROUTE_ARGS, 90).await?;
    if !ran.ok {
        cache().lock_or_recover().remove(&project_id);
        if super::not_supported(&ran) {
            return Ok(empty(Some("This Laravel version cannot print routes as JSON (route:list --json). Upgrade Laravel to use the Route explorer.".into()), None));
        }
        return Ok(empty(None, Some(failure(&ROUTE_ARGS, &ran, &dir))));
    }
    let mut routes = parse_route_list(&ran.stdout)?;
    mark_packages(&dir, &mut routes);
    let at = now();
    cache().lock_or_recover().insert(project_id, Cached { stamp: st, routes: routes.clone(), at });
    Ok(RoutesResult { unsupported: None, failure: None, routes, loaded_at: at, cached: false })
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Source {
    /// Path absolut.
    pub path: String,
    pub line: Option<u32>,
    /// Method ditemukan di file itu (bukan di trait atau kelas induk).
    pub found: bool,
}

/// File dan baris method untuk action route. Hanya membaca file.
#[tauri::command]
pub fn laravel_route_source(app: AppHandle, project_id: String, action: String) -> Result<Source, String> {
    let site = find_project(&app, &project_id)?;
    let dir = PathBuf::from(&site.path);
    let (class, method) = split_action(&action).ok_or("This route uses a closure; open the routes file to see it.")?;
    let map = std::fs::read_to_string(dir.join("composer.json")).map(|s| psr4(&s)).unwrap_or_default();
    let rel = class_file(&map, &class, |f| dir.join(f).is_file())
        .ok_or_else(|| format!("{} is not in this project's code (it may come from a package).", class))?;
    let path = dir.join(&rel);
    let src = std::fs::read_to_string(&path).map_err(|e| format!("Could not read {}: {}", rel, e))?;
    let line = method_line(&src, &method);
    Ok(Source { path: path.to_string_lossy().to_string(), found: line.is_some(), line: line.or_else(|| class_line(&src)) })
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIST: &str = r#"Warning: something noisy [deprecated]
[{"domain":null,"method":"GET|HEAD","uri":"invoices","name":"invoices.index","action":"App\\Http\\Controllers\\InvoiceController@index","middleware":["web","auth"]},
{"domain":"api.acme.test","method":"POST","uri":"/api/invoices","name":null,"action":"App\\Http\\Controllers\\Api\\InvoiceController","middleware":"api\nauth:sanctum"},
{"domain":null,"method":"GET|HEAD","uri":"/","name":null,"action":"Closure","middleware":[]},
{"domain":null,"method":"PUT|PATCH","uri":"invoices/{invoice}","name":"invoices.update","action":"App\\Http\\Controllers\\InvoiceController@update","middleware":["web","auth","throttle:6,1"]}]"#;

    #[test]
    fn parses_route_list_json() {
        let r = parse_route_list(LIST).unwrap();
        assert_eq!(r.len(), 4);
        assert_eq!(r[0].methods, vec!["GET"]);
        assert_eq!(r[0].uri, "/invoices");
        assert_eq!(r[0].name.as_deref(), Some("invoices.index"));
        assert_eq!(r[0].middleware, vec!["web", "auth"]);
        assert_eq!(r[1].middleware, vec!["api", "auth:sanctum"]);
        assert_eq!(r[1].domain.as_deref(), Some("api.acme.test"));
        assert_eq!(r[1].uri, "/api/invoices");
        assert_eq!(r[2].uri, "/");
        assert_eq!(r[3].methods, vec!["PUT", "PATCH"]);
        assert_eq!(r[3].middleware, vec!["web", "auth", "throttle:6,1"]);
    }

    #[test]
    fn empty_and_broken_output() {
        assert_eq!(parse_route_list("\n   ERROR  Your application doesn't have any routes.\n").unwrap(), vec![]);
        assert_eq!(parse_route_list("[]").unwrap(), vec![]);
        assert!(parse_route_list("PHP Fatal error").is_err());
        assert!(parse_route_list("[{\"uri\": ").is_err());
    }

    #[test]
    fn actions_and_psr4() {
        assert_eq!(split_action("App\\Http\\Controllers\\InvoiceController@show"), Some(("App\\Http\\Controllers\\InvoiceController".into(), "show".into())));
        assert_eq!(split_action("App\\Http\\Controllers\\ShowDashboard"), Some(("App\\Http\\Controllers\\ShowDashboard".into(), "__invoke".into())));
        assert_eq!(split_action("Closure"), None);
        let map = psr4(r#"{"autoload":{"psr-4":{"App\\":"app/","Database\\Seeders\\":"database/seeders/"}},"autoload-dev":{"psr-4":{"Tests\\":["tests/"]}}}"#);
        assert_eq!(map[0].0, "Database\\Seeders\\");
        let have = |f: &str| f == "app/Http/Controllers/InvoiceController.php";
        assert_eq!(class_file(&map, "App\\Http\\Controllers\\InvoiceController", have), Some("app/Http/Controllers/InvoiceController.php".into()));
        assert_eq!(class_file(&map, "Laravel\\Fortify\\Http\\Controllers\\LoginController", have), None);
    }

    #[test]
    fn finds_method_lines() {
        let src = "<?php\n\nnamespace App;\n\nfinal class InvoiceController extends Controller\n{\n    public function index()\n    {\n    }\n\n    public function Show(Invoice $invoice): View\n    {\n    }\n}\n";
        assert_eq!(method_line(src, "index"), Some(7));
        assert_eq!(method_line(src, "show"), Some(11));
        assert_eq!(method_line(src, "store"), None);
        assert_eq!(class_line(src), Some(5));
    }
}
