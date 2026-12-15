#[test]
fn lock_stamp_changes_when_a_lockfile_changes() {
    let dir = std::env::temp_dir().join(format!("kova-lockstamp-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    assert_eq!(lock_stamp(&dir).stamp, "");
    std::fs::write(dir.join("composer.lock"), "{}").unwrap();
    let a = lock_stamp(&dir);
    assert_eq!(a.files, vec!["composer.lock".to_string()]);
    std::fs::write(dir.join("composer.lock"), "{\"packages\":[]}").unwrap();
    assert_ne!(lock_stamp(&dir).stamp, a.stamp, "ukuran berubah");
    let _ = std::fs::remove_dir_all(&dir);
}
use super::*;

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("kova-doctor-{}-{}", name, std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn env_keys_skip_comments_and_duplicates() {
    let t = "APP_NAME=Acme\n# DB_HOST=127.0.0.1\nexport APP_KEY=\n\nAPP_NAME=x\nMAIL_FROM=\"a b\"\n";
    assert_eq!(env_keys(t), vec!["APP_NAME", "APP_KEY", "MAIL_FROM"]);
    assert_eq!(env_value(t, "MAIL_FROM").as_deref(), Some("a b"));
    assert_eq!(env_value(t, "APP_KEY").as_deref(), Some(""));
    assert_eq!(env_value(t, "DB_HOST"), None);
}

#[test]
fn missing_from_example_skips_keys_in_env_file_and_kova() {
    let kova: HashSet<String> = ["QUEUE".to_string()].into_iter().collect();
    let m = missing_from_example("APP_NAME=Acme", "APP_NAME=Laravel\nAPP_DEBUG=true\n# DB_HOST=x\nQUEUE=sync\nMAIL_FROM=\"a b\"\n", &kova);
    assert_eq!(m, vec![("APP_DEBUG".to_string(), "true".to_string()), ("MAIL_FROM".to_string(), "a b".to_string())]);
    assert!(missing_from_example("A=1\n", "A=2\n", &HashSet::new()).is_empty());
}

#[test]
fn pending_migrations_are_counted() {
    let out = "  Migration name .............. Batch / Status\n  0001_01_01_000000_create_users_table .... [1] Ran\n  2026_11_01_000000_add_x ............ Pending\n  2026_11_02_000000_add_y ............ Pending  \n";
    assert_eq!(pending_migrations(out), 2);
}

#[test]
fn laravel_findings() {
    let d = tmp("laravel");
    std::fs::write(d.join("artisan"), "").unwrap();
    std::fs::create_dir_all(d.join("bootstrap")).unwrap();
    std::fs::write(d.join("bootstrap/app.php"), "").unwrap();
    std::fs::write(d.join(".env.example"), "APP_KEY=\nAPP_DEBUG=true\n").unwrap();
    std::fs::write(d.join("composer.json"), "{}").unwrap();
    std::fs::create_dir_all(d.join("storage/app/public")).unwrap();
    let ids: Vec<&str> = check_files(&d, &HashSet::new()).iter().map(|f| f.id).collect();
    assert_eq!(ids, vec!["env_missing", "composer_missing", "storage_link"]);

    std::fs::write(d.join(".env"), "APP_KEY=\n").unwrap();
    std::fs::create_dir_all(d.join("vendor/composer")).unwrap();
    std::fs::write(d.join("vendor/composer/installed.json"), "{}").unwrap();
    std::thread::sleep(std::time::Duration::from_millis(20));
    std::fs::write(d.join("composer.lock"), "{}").unwrap();
    let ids: Vec<&str> = check_files(&d, &HashSet::new()).iter().map(|f| f.id).collect();
    assert_eq!(ids, vec!["env_keys", "app_key", "composer_stale", "storage_link"]);
    let kova: HashSet<String> = ["APP_DEBUG".to_string()].into_iter().collect();
    assert!(!check_files(&d, &kova).iter().any(|f| f.id == "env_keys"), "key sudah di env Default Kova");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn node_findings_follow_the_lockfile() {
    let d = tmp("node");
    std::fs::write(d.join("package.json"), "{}").unwrap();
    std::fs::write(d.join("pnpm-lock.yaml"), "").unwrap();
    let f = check_files(&d, &HashSet::new());
    assert_eq!(f[0].id, "node_missing");
    assert_eq!(f[0].fix.as_ref().unwrap().label, "Run pnpm install");
    std::fs::create_dir_all(d.join("node_modules")).unwrap();
    std::fs::write(d.join("node_modules/.modules.yaml"), "").unwrap();
    assert!(check_files(&d, &HashSet::new()).is_empty(), "baru diinstal: tidak ada temuan");
    std::thread::sleep(std::time::Duration::from_millis(20));
    std::fs::write(d.join("pnpm-lock.yaml"), "x").unwrap();
    assert_eq!(check_files(&d, &HashSet::new())[0].id, "node_stale");
    let _ = std::fs::remove_dir_all(&d);
}
