use super::*;

const WIN_INI: &str = "[PHP]\r\n;extension=curl\r\n;extension=intl\r\nextension=mbstring\r\n;zend_extension=opcache\r\n";

#[test]
fn names_from_values_and_files() {
    assert_eq!(ext_name("php_curl.dll"), "curl");
    assert_eq!(ext_name(r#""C:\php\ext\php_xdebug.dll""#), "xdebug");
    assert_eq!(ext_name("pdo_mysql.so"), "pdo_mysql");
    assert_eq!(ext_name(" Intl "), "intl");
    assert_eq!(module_name("Zend OPcache"), "opcache");
    let files = ext_files(&["php_curl.dll".into(), "php_pdo_pgsql.dll".into(), "libsodium.dll".into(), "redis.so".into()]);
    assert_eq!(files.into_iter().collect::<Vec<_>>(), vec!["curl", "pdo_pgsql", "redis"]);
}

#[test]
fn parse_php_m_output() {
    let out = "[PHP Modules]\nCore\ncurl\nmbstring\nZend OPcache\n\n[Zend Modules]\nZend OPcache\n";
    let m = parse_modules(out);
    assert!(m.contains("core") && m.contains("curl") && m.contains("opcache"));
    assert!(!m.iter().any(|x| x.starts_with('[')));
}

#[test]
fn enable_uncomments_existing_line_and_keeps_crlf() {
    let out = set_extension(WIN_INI, "intl", true);
    assert!(out.contains("\r\nextension=intl\r\n"));
    assert!(out.contains(";extension=curl\r\n"), "baris lain tidak berubah");
    assert_eq!(out.matches("intl").count(), 1);
    // Idempotent.
    assert_eq!(set_extension(&out, "intl", true), out);
}

#[test]
fn enable_appends_when_missing_with_zend_for_xdebug() {
    let out = set_extension("[PHP]\n", "sodium", true);
    assert!(out.ends_with("extension=sodium\n"));
    let out = set_extension("[PHP]\n", "xdebug", true);
    assert!(out.ends_with("zend_extension=xdebug\n"));
    let out = set_extension(WIN_INI, "opcache", true);
    assert!(out.contains("\r\nzend_extension=opcache\r\n"));
}

#[test]
fn disable_comments_every_active_line() {
    let ini = "extension=php_gd.dll\nextension = gd ; dobel\n;extension=gd\n";
    let out = set_extension(ini, "gd", false);
    assert_eq!(out, ";extension=php_gd.dll\n;extension = gd ; dobel\n;extension=gd\n");
    assert_eq!(set_extension(&out, "gd", false), out);
}

#[test]
fn similar_names_are_not_confused() {
    let ini = ";extension=pdo_pgsql\n;extension=pgsql\n";
    let out = set_extension(ini, "pgsql", true);
    assert_eq!(out, ";extension=pdo_pgsql\nextension=pgsql\n");
}

#[test]
fn directives_replace_uncomment_or_append() {
    let ini = "[curl]\n;curl.cainfo =\n[openssl]\nopenssl.cafile=\"old\"\n";
    let out = set_directive(ini, "curl.cainfo", "C:/Git/ca.crt");
    assert!(out.contains("\ncurl.cainfo = \"C:/Git/ca.crt\"\n"));
    let out = set_directive(&out, "openssl.cafile", "C:/Git/ca.crt");
    assert!(out.contains("openssl.cafile = \"C:/Git/ca.crt\"") && !out.contains("old"));
    let out = set_directive("", "extension_dir", "C:/php/ext");
    assert_eq!(out, "extension_dir = \"C:/php/ext\"\n");
    // `curl.cainfo_x` bukan `curl.cainfo`.
    let out = set_directive("curl.cainfo_x = 1\n", "curl.cainfo", "a");
    assert_eq!(out, "curl.cainfo_x = 1\ncurl.cainfo = \"a\"\n");
}

#[test]
fn php_ini_fields_and_startup_warnings() {
    let out = "Configuration File (php.ini) Path: \nLoaded Configuration File:         C:\\php\\8.3.35\\php.ini\nScan for additional .ini files in: (none)\n";
    assert_eq!(ini_field(out, "Loaded Configuration File").as_deref(), Some(r"C:\php\8.3.35\php.ini"));
    assert_eq!(ini_field("Loaded Configuration File:         (none)\n", "Loaded Configuration File"), None);
    // Format PHP 8.5: path dikutip.
    let out85 = "Configuration File (php.ini) Path: \"C:\\php\\8.5.11\"\nLoaded Configuration File:         \"C:\\php\\8.5.11\\php.ini\"\n";
    assert_eq!(ini_field(out85, "Loaded Configuration File").as_deref(), Some(r"C:\php\8.5.11\php.ini"));
    assert_eq!(ini_field(out85, "Configuration File (php.ini) Path").as_deref(), Some(r"C:\php\8.5.11"));
    let err = "PHP Warning:  PHP Startup: Unable to load dynamic library 'redis' (tried: C:\\ext\\redis)";
    assert!(startup_warning(err).is_some());
    assert!(startup_warning("[PHP Modules]\ncurl\n").is_none());
}

/// Uji ujung ke ujung dengan PHP sungguhan (dilewati bila tidak ada).
/// `php` dibungkus skrip yang memakai php.ini dan folder extension
/// sementara, jadi konfigurasi PHP sistem tidak tersentuh.
#[cfg(unix)]
#[test]
fn ini_probe_output() {
    assert_eq!(
        parse_ini_probe("/etc/php/8.5/cli/php.ini\n/etc/php/8.5/cli\n"),
        (Some("/etc/php/8.5/cli/php.ini".into()), Some("/etc/php/8.5/cli".into()))
    );
    assert_eq!(parse_ini_probe("\r\nC:\\php\r\n"), (None, Some("C:\\php".into())));
    assert_eq!(parse_ini_probe(""), (None, None));
}

#[tokio::test]
async fn real_php_enable_disable_and_rollback() {
    use std::os::unix::fs::PermissionsExt;
    let Ok(out) = std::process::Command::new("php").args(["-r", "echo ini_get('extension_dir');"]).output() else {
        eprintln!("php tidak ada; uji dilewati");
        return;
    };
    let sys_ext = PathBuf::from(String::from_utf8_lossy(&out.stdout).trim().to_string());
    if !sys_ext.join("calendar.so").is_file() {
        eprintln!("calendar.so tidak ada; uji dilewati");
        return;
    }
    let root = std::env::temp_dir().join(format!("servel-phpext-{}", epoch_nanos()));
    let ext = root.join("ext");
    std::fs::create_dir_all(&ext).unwrap();
    std::fs::copy(sys_ext.join("calendar.so"), ext.join("calendar.so")).unwrap();
    std::fs::write(ext.join("broken.so"), b"bukan library").unwrap();
    let ini = root.join("php.ini");
    std::fs::write(&ini, "[PHP]\n;extension=calendar\n").unwrap();
    let wrapper = root.join("php");
    std::fs::write(
        &wrapper,
        format!("#!/bin/sh\nexport PHP_INI_SCAN_DIR=\nexec php -c '{}' -d extension_dir='{}' \"$@\"\n", ini.display(), ext.display()),
    )
    .unwrap();
    std::fs::set_permissions(&wrapper, std::fs::Permissions::from_mode(0o755)).unwrap();
    let install = PhpInstall { version: "test".into(), binary: wrapper };

    let st = match status_of(&install).await {
        Ok(st) => st,
        Err(e) => {
            let ini_out = std::process::Command::new(&install.binary).arg("--ini").output().unwrap();
            let ver = std::process::Command::new("php").arg("-v").output().unwrap();
            panic!(
                "status_of: {e}\nphp -v: {}\n--ini stdout: {}\n--ini stderr: {}",
                String::from_utf8_lossy(&ver.stdout),
                String::from_utf8_lossy(&ini_out.stdout),
                String::from_utf8_lossy(&ini_out.stderr)
            );
        }
    };
    assert_eq!(PathBuf::from(&st.ini_path), ini);
    let cal = st.extensions.iter().find(|e| e.name == "calendar").unwrap();
    assert!(cal.available && !cal.loaded && !cal.builtin);
    assert!(st.extensions.iter().any(|e| e.name == "core" && e.builtin && e.loaded));

    // Aktifkan: baris komentar di-uncomment, modul termuat, backup dibuat.
    let st = set_ext(&install, "calendar", true).await.unwrap();
    assert!(st.extensions.iter().any(|e| e.name == "calendar" && e.loaded));
    assert!(std::fs::read_to_string(&ini).unwrap().contains("\nextension=calendar\n"));
    let backups = std::fs::read_dir(&root)
        .unwrap()
        .filter(|e| e.as_ref().unwrap().file_name().to_string_lossy().starts_with(BACKUP_PREFIX))
        .count();
    assert_eq!(backups, 1);

    // Extension rusak: PHP memberi peringatan startup → php.ini dikembalikan.
    let before = std::fs::read_to_string(&ini).unwrap();
    let err = set_ext(&install, "broken", true).await.unwrap_err();
    assert!(err.contains("put back"), "{}", err);
    assert_eq!(std::fs::read_to_string(&ini).unwrap(), before);

    // Nonaktifkan.
    let st = set_ext(&install, "calendar", false).await.unwrap();
    assert!(st.extensions.iter().any(|e| e.name == "calendar" && !e.loaded));
    assert!(std::fs::read_to_string(&ini).unwrap().contains(";extension=calendar"));

    // Modul tertanam tidak bisa diubah.
    assert!(set_ext(&install, "core", false).await.unwrap_err().contains("built into"));

    let _ = std::fs::remove_dir_all(&root);
}

fn epoch_nanos() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0)
}
