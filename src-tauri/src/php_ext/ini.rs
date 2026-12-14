use super::*;

/// Extension yang dimuat lewat `zend_extension=`, bukan `extension=`.
const ZEND_EXTENSIONS: &[&str] = &["opcache", "xdebug"];

// ---------------------------------------------------------------------------
// Bagian murni: parse dan ubah teks php.ini / output php
// ---------------------------------------------------------------------------

fn newline_of(s: &str) -> &'static str {
    if s.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    }
}

/// Nama extension dari nilai `extension=` / nama file:
/// `php_curl.dll`, `"C:\php\ext\php_xdebug.dll"`, `curl.so`, `curl` → `curl`.
pub fn ext_name(value: &str) -> String {
    let v = value.trim().trim_matches(['"', '\'']);
    let base = v.rsplit(['/', '\\']).next().unwrap_or(v);
    let base = base
        .strip_suffix(".dll")
        .or_else(|| base.strip_suffix(".so"))
        .unwrap_or(base);
    base.strip_prefix("php_").unwrap_or(base).to_ascii_lowercase()
}

/// Nama modul dari `php -m` → nama extension. `Zend OPcache` → `opcache`.
pub fn module_name(line: &str) -> String {
    let l = line.trim().to_ascii_lowercase();
    match l.as_str() {
        "zend opcache" => "opcache".to_string(),
        _ => l,
    }
}

/// Modul yang dimuat menurut `php -m`.
pub fn parse_modules(stdout: &str) -> BTreeSet<String> {
    stdout
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('['))
        .map(module_name)
        .collect()
}

/// Peringatan startup PHP (extension gagal dimuat dan sejenisnya).
pub fn startup_warning(output: &str) -> Option<String> {
    output
        .lines()
        .map(str::trim)
        .find(|l| l.contains("PHP Startup:") || l.contains("Unable to load dynamic library"))
        .map(|l| l.to_string())
}

/// Baris `extension=` / `zend_extension=` (aktif atau dikomentari dengan `;`).
/// Mengembalikan (aktif?, zend?, nama).
fn parse_ext_line(line: &str) -> Option<(bool, bool, String)> {
    let t = line.trim_start();
    let (active, rest) = match t.strip_prefix(';') {
        Some(r) => (false, r.trim_start()),
        None => (true, t),
    };
    let (zend, rest) = match rest.strip_prefix("zend_extension") {
        Some(r) => (true, r),
        None => (false, rest.strip_prefix("extension")?),
    };
    let value = rest.trim_start().strip_prefix('=')?;
    // Buang komentar di ujung baris (`extension=curl ; catatan`).
    let value = value.split(';').next().unwrap_or("").trim();
    if value.is_empty() {
        return None;
    }
    Some((active, zend, ext_name(value)))
}

/// Aktifkan atau nonaktifkan extension di teks `php.ini`.
///
/// - Aktifkan: baris komentar yang sesuai di-uncomment (satu saja); kalau tidak
///   ada, `extension=<nama>` ditambahkan di akhir.
/// - Nonaktifkan: semua baris aktif yang sesuai diberi `;`.
///
/// Baris lain tidak disentuh dan gaya baris (CRLF/LF) dipertahankan.
pub fn set_extension(ini: &str, name: &str, enable: bool) -> String {
    let nl = newline_of(ini);
    let name = name.to_ascii_lowercase();
    let mut lines: Vec<String> = ini.lines().map(str::to_string).collect();
    let matches: Vec<(usize, bool, bool)> = lines
        .iter()
        .enumerate()
        .filter_map(|(i, l)| parse_ext_line(l).filter(|(_, _, n)| *n == name).map(|(a, z, _)| (i, a, z)))
        .collect();

    if enable {
        if matches.iter().any(|(_, active, _)| *active) {
            return ini.to_string();
        }
        if let Some((i, _, _)) = matches.first() {
            let line = &lines[*i];
            let indent_len = line.len() - line.trim_start().len();
            let body = line.trim_start().trim_start_matches(';').trim_start();
            lines[*i] = format!("{}{}", &line[..indent_len], body);
        } else {
            let key = if ZEND_EXTENSIONS.contains(&name.as_str()) { "zend_extension" } else { "extension" };
            lines.push(format!("{}={}", key, name));
        }
    } else {
        for (i, active, _) in &matches {
            if *active {
                lines[*i] = format!(";{}", lines[*i]);
            }
        }
    }
    let mut out = lines.join(nl);
    out.push_str(nl);
    out
}

/// Set `key = "value"` di `php.ini`: baris aktif diganti, kalau tidak ada maka
/// baris komentar pertama di-uncomment, kalau tidak ada juga ditambahkan.
pub fn set_directive(ini: &str, key: &str, value: &str) -> String {
    let nl = newline_of(ini);
    let wanted = format!("{} = \"{}\"", key, value);
    let mut lines: Vec<String> = ini.lines().map(str::to_string).collect();
    let is_key = |l: &str, commented: bool| -> bool {
        let t = l.trim_start();
        let t = match (commented, t.strip_prefix(';')) {
            (true, Some(r)) => r.trim_start(),
            (true, None) => return false,
            (false, Some(_)) => return false,
            (false, None) => t,
        };
        t.strip_prefix(key).is_some_and(|r| r.trim_start().starts_with('='))
    };
    if let Some(i) = lines.iter().position(|l| is_key(l, false)) {
        lines[i] = wanted;
    } else if let Some(i) = lines.iter().position(|l| is_key(l, true)) {
        lines[i] = wanted;
    } else {
        lines.push(wanted);
    }
    let mut out = lines.join(nl);
    out.push_str(nl);
    out
}

/// Nama extension dari isi folder extension (`php_*.dll` atau `*.so`).
pub fn ext_files(names: &[String]) -> BTreeSet<String> {
    names
        .iter()
        .filter(|n| {
            let l = n.to_ascii_lowercase();
            (l.starts_with("php_") && l.ends_with(".dll")) || l.ends_with(".so")
        })
        .map(|n| ext_name(n))
        .collect()
}

/// Nilai dari output `php --ini`, mis. `Loaded Configuration File`.
pub fn ini_field(output: &str, label: &str) -> Option<String> {
    output
        .lines()
        .find_map(|l| l.trim().strip_prefix(label))
        .map(|r| unquote(r.trim_start_matches(':').trim()).to_string())
        .filter(|v| !v.is_empty() && v != "(none)")
}

/// PHP 8.5 menulis path di `php --ini` dalam tanda kutip (`"C:\php\php.ini"`);
/// kutipnya dibuang, kalau tidak Windows menolak path itu (os error 123).
fn unquote(v: &str) -> &str {
    for q in ['"', '\''] {
        if let Some(inner) = v.strip_prefix(q).and_then(|r| r.strip_suffix(q)) {
            return inner.trim();
        }
    }
    v
}
