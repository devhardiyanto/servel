use super::*;

/// Project yang dev server-nya dijalankan dengan xhprof dan prepend Kova.
pub(super) fn loaded_set() -> &'static Mutex<HashSet<String>> {
    static S: OnceLock<Mutex<HashSet<String>>> = OnceLock::new();
    S.get_or_init(|| Mutex::new(HashSet::new()))
}

// ---------------------------------------------------------------------------
// Probe PHP project

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Probe {
    pub version: String,
    pub binary: PathBuf,
    /// Folder extension (absolut, sudah dihitung dari folder php bila relatif).
    pub ext_dir: PathBuf,
    /// Versi xhprof yang sudah dimuat php.ini, bila ada.
    pub loaded: Option<String>,
    /// File extension xhprof di folder extension, bila ada.
    pub file: Option<PathBuf>,
    pub build: Option<crate::pecl::PhpBuild>,
    /// `auto_prepend_file` milik php.ini project (bukan milik Kova).
    pub prepend: Option<String>,
}

const PROBE: &str = r#"echo PHP_VERSION, "\n", PHP_BINARY, "\n", ini_get('extension_dir'), "\n", (phpversion('xhprof') ?: ''), "\n", PHP_MAJOR_VERSION, '.', PHP_MINOR_VERSION, "\n", PHP_ZTS, "\n", PHP_INT_SIZE, "\n", (string) ini_get('auto_prepend_file'), "\n";"#;

pub fn parse_probe(out: &str, exists: impl Fn(&Path) -> bool) -> Option<Probe> {
    let lines: Vec<&str> = out.lines().map(str::trim).collect();
    let get = |i: usize| lines.get(i).copied().unwrap_or("");
    let version = get(0);
    if version.is_empty() || !version.chars().next().is_some_and(|c| c.is_ascii_digit()) {
        return None;
    }
    let binary = PathBuf::from(get(1));
    let raw_ext = PathBuf::from(get(2));
    let loaded = Some(get(3)).filter(|v| !v.is_empty()).map(str::to_string);
    let build = crate::pecl::parse_build(&format!("{}\n{}\n{}\n", get(4), get(5), get(6)));
    let prepend = Some(get(7)).filter(|v| !v.is_empty()).map(str::to_string);
    let ext_dir = if raw_ext.is_absolute() {
        raw_ext
    } else {
        let rel = if raw_ext.as_os_str().is_empty() { PathBuf::from("ext") } else { raw_ext };
        binary.parent().map(|p| p.join(&rel)).unwrap_or(rel)
    };
    let file = ["php_xhprof.dll", "xhprof.so"].iter().map(|n| ext_dir.join(n)).find(|p| exists(p));
    Some(Probe { version: version.to_string(), binary, ext_dir, loaded, file, build, prepend })
}

pub(super) async fn probe(path: &str) -> Result<Probe, String> {
    let env: HashMap<String, String> = if crate::mise::version().await.is_some() {
        crate::mise::env_for(Path::new(path)).await.unwrap_or_default()
    } else {
        HashMap::new()
    };
    let exe = crate::scaffold::resolve("php", env.get("PATH").map(String::as_str))
        .ok_or_else(|| "PHP was not found for this project. Install it in Runtimes › PHP.".to_string())?;
    let mut cmd = silent_command(&exe.to_string_lossy());
    cmd.args(["-r", PROBE]).current_dir(path).envs(&env).stdin(Stdio::null()).stdout(Stdio::piped());
    let out = tokio::time::timeout(std::time::Duration::from_secs(15), cmd.output())
        .await
        .map_err(|_| "php did not answer in time.".to_string())?
        .map_err(|e| format!("could not run php: {}", e))?;
    parse_probe(&String::from_utf8_lossy(&out.stdout), |p| p.is_file()).ok_or_else(|| "Could not read the PHP version.".to_string())
}

// ---------------------------------------------------------------------------
// File milik Kova

/// String PHP berkutip tunggal yang aman untuk path apa pun.
pub fn php_str(s: &str) -> String {
    format!("'{}'", s.replace('\\', "\\\\").replace('\'', "\\'"))
}

/// Stub `auto_prepend_file` per project: jalankan profiler Kova, lalu
/// prepend lain (Dumps atau milik php.ini) di lingkup global.
pub fn stub_text(profile_php: &Path, dir: &Path, chain: Option<&str>) -> String {
    let mut s = String::from("<?php\n// Kova Profile request. Dibuat Kova; jangan diubah.\n");
    s.push_str(&format!(
        "(require {})({});\n",
        php_str(&profile_php.to_string_lossy()),
        php_str(&dir.to_string_lossy())
    ));
    if let Some(c) = chain.filter(|c| !c.is_empty()) {
        let c = php_str(c);
        s.push_str(&format!("if (is_file({c})) {{\n    require_once {c};\n}}\n"));
    }
    s
}

/// Isi ini milik Kova. `extension` hanya bila xhprof belum dimuat php.ini.
pub fn ini_text(file: Option<&Path>, stub: &Path) -> String {
    let mut s = String::from("; Kova Profile request. Hanya untuk dev server project ini yang dijalankan Kova.\n");
    if let Some(f) = file {
        s.push_str(&format!("extension=\"{}\"\n", f.to_string_lossy().replace('\\', "/")));
    }
    s.push_str(&format!("auto_prepend_file=\"{}\"\n", stub.to_string_lossy().replace('\\', "/")));
    s
}

fn base_dir<R: Runtime>(app: &AppHandle<R>) -> Option<PathBuf> {
    app.path().app_data_dir().ok().map(|d| d.join("profile"))
}

fn short_id(id: &str) -> String {
    let short: String = id.chars().filter(|c| c.is_ascii_alphanumeric()).take(16).collect();
    if short.is_empty() { "project".into() } else { short }
}

pub(super) fn project_dir<R: Runtime>(app: &AppHandle<R>, site: &Project) -> Option<PathBuf> {
    base_dir(app).map(|d| d.join(short_id(&site.id)))
}

fn write_if_changed(path: &Path, text: &str) -> std::io::Result<()> {
    if std::fs::read_to_string(path).ok().as_deref() == Some(text) {
        return Ok(());
    }
    std::fs::write(path, text)
}

/// Dipanggil saat dev server start (bukan WSL, bukan container), setelah
/// Dumps dan sebelum Debug. Menambah folder ini Kova ke `PHP_INI_SCAN_DIR`.
pub async fn prepare<R: Runtime>(app: &AppHandle<R>, site: &Project, env: &mut Vec<(String, String)>) {
    loaded_set().lock_or_recover().remove(&site.id);
    if !site.profiler || !crate::debug::is_php(&site.path) {
        return;
    }
    let p = match probe(&site.path).await {
        Ok(p) => p,
        Err(e) => {
            emit_log(app, &site.name, &format!("[profile] {}", e), Some("warn"));
            return;
        }
    };
    if p.loaded.is_none() && p.file.is_none() {
        emit_log(
            app,
            &site.name,
            &format!("[profile] xhprof is not installed for PHP {}. Install it in the Profile tab, then restart.", p.version),
            Some("warn"),
        );
        return;
    }
    let (Some(base), Some(dir)) = (base_dir(app), project_dir(app, site)) else { return };
    // Prepend Dumps sudah dipasang di env ini? Teruskan ke sana; kalau tidak,
    // ke auto_prepend_file milik php.ini project.
    let dumps_on = env.iter().any(|(k, _)| k == "KOVA_DUMPS");
    let dumps_prepend = app.path().app_data_dir().ok().map(|d| d.join("dumps").join("prepend.php"));
    let chain = if dumps_on {
        dumps_prepend.map(|p| p.to_string_lossy().into_owned())
    } else {
        p.prepend.clone()
    };
    let ini_dir = dir.join("ini");
    let profile_php = base.join("profile.php");
    let stub = dir.join("prepend.php");
    let written = std::fs::create_dir_all(&ini_dir)
        .and_then(|_| write_if_changed(&profile_php, PROFILE_PHP))
        .and_then(|_| write_if_changed(&stub, &stub_text(&profile_php, &dir, chain.as_deref())))
        .and_then(|_| write_if_changed(&ini_dir.join("kova-profile.ini"), &ini_text(if p.loaded.is_some() { None } else { p.file.as_deref() }, &stub)));
    if let Err(e) = written {
        emit_log(app, &site.name, &format!("[profile] could not write Kova's profiler settings: {}", e), Some("warn"));
        return;
    }
    // Penanda lama dari sesi sebelumnya tidak boleh merekam diam-diam.
    let _ = std::fs::remove_file(dir.join("armed.json"));
    crate::debug::add_scan_dir(env, &ini_dir);
    loaded_set().lock_or_recover().insert(site.id.clone());
    emit_log(app, &site.name, "[profile] xhprof loaded for this project; it records only when you press Record next request", None);
}
