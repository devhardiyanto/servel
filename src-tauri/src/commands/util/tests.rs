use super::*;

#[test]
fn appimage_env_is_stripped_for_children() {
    let v = |k: &str, x: &str| (k.to_string(), x.to_string());
    let vars = vec![
        v("APPDIR", "/tmp/.mount_KovaAB"),
        v("APPIMAGE", "/home/dev/Kova.AppImage"),
        v("LD_LIBRARY_PATH", "/tmp/.mount_KovaAB/usr/lib:/tmp/.mount_KovaAB/usr/lib64"),
        v("PATH", "/tmp/.mount_KovaAB/usr/bin:/usr/local/bin:/usr/bin"),
        v("XDG_DATA_DIRS", "/tmp/.mount_KovaAB/usr/share:/usr/share"),
        v("GDK_PIXBUF_MODULE_FILE", "/tmp/.mount_KovaAB/usr/lib/gdk-pixbuf/loaders.cache"),
        v("GSETTINGS_SCHEMA_DIR", "/tmp/.mount_KovaAB//usr/share/glib-2.0/schemas"),
        v("GDK_BACKEND", "x11"),
        v("GTK_THEME", ""),
        v("HOME", "/home/dev"),
    ];
    let got = host_env_changes(&vars);
    let get = |k: &str| got.iter().find(|(n, _)| n == k).map(|(_, v)| v.clone());
    assert_eq!(get("LD_LIBRARY_PATH"), Some(None));
    assert_eq!(get("PATH"), Some(Some("/usr/local/bin:/usr/bin".into())));
    assert_eq!(get("XDG_DATA_DIRS"), Some(Some("/usr/share".into())));
    assert_eq!(get("GDK_PIXBUF_MODULE_FILE"), Some(None));
    assert_eq!(get("APPIMAGE"), Some(None));
    assert_eq!(get("GSETTINGS_SCHEMA_DIR"), Some(None));
    assert_eq!(get("GDK_BACKEND"), Some(None));
    assert_eq!(get("GTK_THEME"), Some(None));
    assert_eq!(get("HOME"), None);
    // Di luar AppImage tidak ada yang diubah.
    assert!(host_env_changes(&[v("PATH", "/usr/bin")]).is_empty());
}

#[test]
fn docker_bind_conflicts_and_layer_progress() {
    let acc = " Container servel_mysql Error response from daemon: failed to set up container networking: driver failed programming external connectivity on endpoint servel_mysql (461f): failed to bind host port 0.0.0.0:3306/tcp: address already in use \n Container servel_postgres interrupted by the failure of Container servel_mysql \nError response from daemon: failed to set up container networking: driver failed programming external connectivity on endpoint servel_redis (6eb8): failed to bind host port 0.0.0.0:6379/tcp: address already in use";
    assert_eq!(bind_conflicts(acc), vec![("3306".to_string(), Some("mysql".to_string())), ("6379".to_string(), Some("redis".to_string()))]);
    let msg = parse_docker_error(acc).unwrap();
    assert!(msg.starts_with("Ports 3306 (mysql), 6379 (redis) are already used"), "{msg}");
    assert!(is_layer_progress(" 49ec2dab01d9 Downloading 93.32MB"));
    assert!(is_layer_progress("576cb8ef4643 Pull complete 0B"));
    assert!(!is_layer_progress(" Image mysql:8.0 Pulled "));
    assert!(!is_layer_progress(" Container servel_mysql Created"));
}

#[test]
fn test_extract_semver_plain() {
    assert_eq!(extract_semver("8.3.31"), Some("8.3.31".to_string()));
}

#[test]
fn test_extract_semver_v_prefix() {
    assert_eq!(extract_semver("v8.3.31"), Some("8.3.31".to_string()));
}

#[test]
fn test_extract_semver_php_verbose() {
    let s = "PHP 8.3.31 (cli) (built: May 5 2026 17:23:04) (NTS Visual C++ 2019 x64)";
    assert_eq!(extract_semver(s), Some("8.3.31".to_string()));
}

#[test]
fn test_extract_semver_active_prefix() {
    assert_eq!(extract_semver("Active: 8.3.31"), Some("8.3.31".to_string()));
}

#[test]
fn test_extract_semver_warn_message() {
    assert_eq!(
        extract_semver("[warn] No PHP version active. Run: phpvm use <version>"),
        None
    );
}

#[test]
fn test_extract_semver_empty() {
    assert_eq!(extract_semver(""), None);
}

#[test]
fn test_extract_semver_major_minor_only() {
    assert_eq!(extract_semver("8.3"), Some("8.3".to_string()));
}

#[test]
fn test_extract_semver_node_version() {
    assert_eq!(extract_semver("v20.14.0\n"), Some("20.14.0".to_string()));
    assert_eq!(extract_semver("20.14.0"), Some("20.14.0".to_string()));
}

#[test]
fn merge_path_appends_only_new_folders() {
    let cur = r"C:\Windows\system32;C:\Program Files\Git\cmd\;";
    let reg = r"C:\WINDOWS\System32;C:\Program Files\WSL\;C:\Program Files\Git\cmd";
    assert_eq!(
        merge_path(cur, reg).as_deref(),
        Some(r"C:\Windows\system32;C:\Program Files\Git\cmd\;C:\Program Files\WSL\")
    );
    assert_eq!(merge_path(cur, r"c:\windows\system32\"), None);
    assert_eq!(merge_path("", r"C:\a;;C:\a").as_deref(), Some(r"C:\a"));
}
