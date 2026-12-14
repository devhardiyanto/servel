use super::*;

/// Kunci daftar project: huruf kecil, garis miring maju, tanpa garis di akhir.
/// Harus sama dengan normalisasi `getcwd()` di `prepend.php`.
pub(super) fn registry_key(path: &str) -> String {
    path.replace('\\', "/").trim_end_matches('/').to_lowercase()
}

fn write_if_changed(path: &Path, text: &str) -> std::io::Result<()> {
    if std::fs::read_to_string(path).ok().as_deref() == Some(text) {
        return Ok(());
    }
    std::fs::write(path, text)
}

/// Tulis prepend, penerima, dan ini milik Kova. Mengembalikan (folder ini, receiver.php).
pub(super) fn install(base: &Path) -> std::io::Result<(PathBuf, PathBuf)> {
    let ini_dir = base.join("ini");
    std::fs::create_dir_all(&ini_dir)?;
    let prepend = base.join("prepend.php");
    let receiver = base.join("receiver.php");
    write_if_changed(&prepend, PREPEND)?;
    write_if_changed(&receiver, RECEIVER)?;
    write_if_changed(&base.join("tree.php"), TREE)?;
    write_if_changed(&base.join("recorder.php"), include_str!("recorder.php"))?;
    write_if_changed(&base.join("inspector.php"), INSPECTOR)?;
    // Garis miring maju: PHP di Windows menerimanya, dan tidak ada escape di ini.
    let ini = format!(
        "; Kova Dumps (Experimental). Hanya untuk proses yang dijalankan Kova.\nauto_prepend_file=\"{}\"\n",
        prepend.to_string_lossy().replace('\\', "/")
    );
    write_if_changed(&ini_dir.join("kova-dumps.ini"), &ini)?;
    Ok((ini_dir, receiver))
}

pub(super) fn update_registry(base: &Path, project_path: &str, target: Option<Value>) {
    let file = base.join("projects.json");
    let mut map: serde_json::Map<String, Value> = std::fs::read_to_string(&file)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default();
    let key = registry_key(project_path);
    match target {
        Some(t) => {
            map.insert(key, t);
        }
        None => {
            map.remove(&key);
        }
    }
    let _ = std::fs::write(&file, Value::Object(map).to_string());
}

/// `PHP_INI_SCAN_DIR` yang menambahkan folder Kova tanpa membuang folder
/// bawaan PHP (elemen kosong = folder bawaan saat PHP dikompilasi).
pub(super) fn scan_dir_value(existing: Option<&str>, ours: &Path) -> String {
    let sep = if cfg!(windows) { ';' } else { ':' };
    format!("{}{}{}", existing.unwrap_or(""), sep, ours.to_string_lossy())
}

pub(super) fn free_port() -> Option<u16> {
    std::net::TcpListener::bind("127.0.0.1:0").ok()?.local_addr().ok().map(|a| a.port())
}

pub(super) fn emit_status<R: Runtime>(app: &AppHandle<R>, project_id: &str) {
    let _ = app.emit("dumps://status", serde_json::json!({ "projectId": project_id }));
}

/// Dipanggil sebelum dev server atau proses pendamping PHP dijalankan Kova
/// (bukan WSL, bukan container). Menyalakan penerima project bila perlu dan
/// mengembalikan env untuk proses itu. `None` = Dumps tidak dipakai.
pub async fn prepare<R: Runtime>(app: &AppHandle<R>, site: &crate::commands::config::Project) -> Option<Vec<(String, String)>> {
    let (project_id, project_name, project_path) = (site.id.as_str(), site.name.as_str(), site.path.as_str());
    if !enabled(app) || site.dumps == Some(false) || !supported(project_path) {
        return None;
    }
    let base = dir(app)?;
    let (ini_dir, receiver) = match install(&base) {
        Ok(x) => x,
        Err(e) => {
            emit_log(app, project_name, &format!("[dumps] could not write Kova's PHP files: {}", e), Some("warn"));
            return None;
        }
    };
    let state = app.state::<Dumps>();
    let running = lock(&state.map)
        .get(project_id)
        .filter(|r| r.state == "starting" || r.state == "listening")
        .map(|r| r.port);
    let port = match running {
        Some(p) => p,
        None => spawn(app, project_id, project_name, project_path, &receiver).await?,
    };
    let target = format!("tcp://127.0.0.1:{}", port);
    let inspector = inspector_paths(&base, project_path);
    if inspector.is_none() && is_laravel(project_path) {
        emit_log(app, project_name, "[dumps] Inspector is off: run composer install (package:discover) first, or keep the project on the same drive as Kova's data folder", None);
    }
    let mut entry = serde_json::json!({ "target": target, "base": project_path });
    if site.dumps_echo {
        entry["echo"] = Value::Bool(true);
    }
    if let Some((packages, services)) = &inspector {
        entry["packages"] = Value::String(packages.clone());
        entry["services"] = Value::String(services.clone());
        entry["editor"] = Value::Bool(true);
    }
    update_registry(&base, project_path, Some(entry));
    let existing = std::env::var("PHP_INI_SCAN_DIR").ok();
    let mut env = vec![
        ("PHP_INI_SCAN_DIR".into(), scan_dir_value(existing.as_deref(), &ini_dir)),
        ("KOVA_DUMPS".into(), target),
        ("KOVA_DUMPS_REGISTRY".into(), base.join("projects.json").to_string_lossy().into_owned()),
        ("KOVA_PROJECT".into(), project_path.to_string()),
    ];
    if site.dumps_echo {
        env.push(("KOVA_DUMPS_ECHO".into(), "1".into()));
    }
    if let Some((packages, services)) = inspector {
        env.push(("KOVA_INSPECTOR_PACKAGES".into(), packages));
        env.push(("KOVA_INSPECTOR_SERVICES".into(), services));
        // Halaman error Laravel: link file memakai kova:// (lihat deeplink.rs).
        env.push(("KOVA_EDITOR_LINKS".into(), "1".into()));
    }
    Some(env)
}

/// Project Laravel: ada `artisan` dan `bootstrap/app.php`.
pub fn is_laravel(project_path: &str) -> bool {
    let p = Path::new(project_path);
    p.join("artisan").is_file() && p.join("bootstrap/app.php").is_file()
}

/// Inspector (AS): salinan manifest paket Laravel milik Kova yang menambahkan
/// provider `kova/inspector`, dipakai lewat `APP_PACKAGES_CACHE` (dan
/// `APP_SERVICES_CACHE` supaya manifest provider project tidak ditulis ulang).
/// Mengembalikan nilai kedua env itu, atau `None` bila tidak bisa dipakai.
fn inspector_paths(base: &Path, project_path: &str) -> Option<(String, String)> {
    if !is_laravel(project_path) || !Path::new(project_path).join("bootstrap/cache/packages.php").is_file() {
        return None;
    }
    let dir = base.join("laravel").join(short_hash(&registry_key(project_path)));
    std::fs::create_dir_all(&dir).ok()?;
    let packages = dir.join("packages.php");
    let real = Path::new(project_path).join("bootstrap").join("cache").join("packages.php");
    write_if_changed(&packages, &packages_wrapper(&real.to_string_lossy())).ok()?;
    let services = dir.join("services.php");
    Some((laravel_cache_env(Path::new(project_path), &packages)?, laravel_cache_env(Path::new(project_path), &services)?))
}

fn short_hash(s: &str) -> String {
    use sha2::{Digest, Sha256};
    let h = Sha256::digest(s.as_bytes());
    h.iter().take(8).map(|b| format!("{:02x}", b)).collect()
}

/// Isi manifest paket milik Kova: manifest asli project ditambah provider
/// Inspector. Dibaca ulang tiap request, jadi `composer update` di project
/// tetap terlihat.
pub fn packages_wrapper(real: &str) -> String {
    let quoted = real.replace('\\', "\\\\").replace('\'', "\\'");
    format!(
        "<?php\n// Kova Inspector: manifest paket project ditambah provider Kova.\n$m = is_file('{q}') ? (include '{q}') : [];\nif (!is_array($m)) {{\n    $m = [];\n}}\n$m['kova/inspector'] = ['providers' => ['Kova\\\\Inspector\\\\InspectorServiceProvider']];\nreturn $m;\n",
        q = quoted
    )
}

/// Nilai `APP_*_CACHE` untuk Laravel. Laravel hanya menganggap absolut path
/// yang diawali `/` atau `\`; path lain digabung ke folder project. Di
/// Windows (`C:\…`) dipakai path relatif dari folder project, jadi harus satu drive.
pub fn laravel_cache_env(project: &Path, file: &Path) -> Option<String> {
    let shown = file.to_string_lossy().into_owned();
    if shown.starts_with('/') || shown.starts_with('\\') {
        return Some(shown);
    }
    relative(project, file).map(|r| r.replace('\\', "/"))
}

/// Path relatif `to` dari folder `from` (keduanya absolut). `None` bila beda drive.
pub(super) fn relative(from: &Path, to: &Path) -> Option<String> {
    use std::path::Component;
    let a: Vec<Component> = from.components().collect();
    let b: Vec<Component> = to.components().collect();
    let same = |x: &Component, y: &Component| x.as_os_str().to_string_lossy().eq_ignore_ascii_case(&y.as_os_str().to_string_lossy());
    if a.is_empty() || b.is_empty() || !same(&a[0], &b[0]) {
        return None;
    }
    let common = a.iter().zip(b.iter()).take_while(|(x, y)| same(x, y)).count();
    let mut parts: Vec<String> = std::iter::repeat_n("..".to_string(), a.len() - common).collect();
    parts.extend(b[common..].iter().map(|c| c.as_os_str().to_string_lossy().into_owned()));
    Some(parts.join("/"))
}
