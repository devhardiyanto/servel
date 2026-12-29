use super::*;

#[test]
fn keep_both_names_count_up() {
    let d = std::env::temp_dir().join(format!("kova-keepboth-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    std::fs::write(d.join("web.php"), "").unwrap();
    assert!(keep_both_name(&d, "web.php", false).ends_with("web (1).php"));
    std::fs::write(d.join("web (1).php"), "").unwrap();
    assert!(keep_both_name(&d, "web.php", false).ends_with("web (2).php"));
    assert!(keep_both_name(&d, "app.v2", true).ends_with("app.v2 (1)"));
    assert!(keep_both_name(&d, ".env", false).ends_with(".env (1)"));
    let _ = std::fs::remove_dir_all(&d);
}

fn tmp(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("kova-ops-{}-{}", tag, std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::canonicalize(&dir).unwrap()
}

/// Di Linux keduanya dua file; rename tidak boleh menimpa yang sudah ada.
#[test]
fn rename_that_only_changes_case_never_replaces_another_file() {
    let root = tmp("case");
    let (lower, upper) = (root.join("notes.ts"), root.join("Notes.ts"));
    let s = |p: &Path| p.to_string_lossy().to_string();
    std::fs::write(&lower, "lower").unwrap();
    rename(&root, &s(&lower), &s(&upper)).unwrap();
    assert_eq!(std::fs::read_to_string(&upper).unwrap(), "lower");
    std::fs::write(&lower, "second").unwrap();
    // Disk yang tidak membedakan huruf besar: hanya ada satu file.
    if std::fs::read_dir(&root).unwrap().count() == 2 {
        assert!(rename(&root, &s(&lower), &s(&upper)).unwrap_err().starts_with("exists:"));
        assert_eq!(std::fs::read_to_string(&upper).unwrap(), "lower");
    }
    let _ = std::fs::remove_dir_all(&root);
}

/// CR-146-15: dua nama untuk satu inode tetap dua nama; rename-nya tidak berefek apa pun.
#[cfg(unix)]
#[test]
fn rename_onto_its_own_hard_link_is_refused() {
    let root = tmp("link");
    let (lower, upper) = (root.join("notes.ts"), root.join("Notes.ts"));
    let s = |p: &Path| p.to_string_lossy().to_string();
    std::fs::write(&lower, "x").unwrap();
    if std::fs::hard_link(&lower, &upper).is_ok() {
        assert!(rename(&root, &s(&lower), &s(&upper)).unwrap_err().starts_with("exists:"));
        assert!(lower.exists() && upper.exists());
    }
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn restore_picks_the_file_that_was_asked_for() {
    let p = |s: &str| PathBuf::from(s);
    let items = [(p("/p/Notes.ts"), 10), (p("/p/notes.ts"), 20), (p("/p/Notes.ts"), 15), (p("/p/other.ts"), 30)];
    // Yang terbaru dari file itu sendiri, bukan dari file yang hanya beda huruf besar.
    assert_eq!(newest(&items, &p("/p/Notes.ts"), false), Some(2));
    assert_eq!(newest(&items, &p("/p/notes.ts"), false), Some(1));
    assert_eq!(newest(&items, &p("/p/NOTES.ts"), false), None);
    // Windows: satu file, apa pun hurufnya.
    assert_eq!(newest(&items, &p("/p/NOTES.ts"), true), Some(1));
}

#[test]
fn create_rename_copy() {
    let root = tmp("crc");
    let s = |p: &Path| p.to_string_lossy().to_string();
    let f = create(&root, &s(&root.join("a.txt")), false).unwrap();
    assert!(create(&root, &f, false).unwrap_err().starts_with("exists:"));
    let d = create(&root, "src", true).unwrap();
    let moved = rename(&root, &f, &s(&root.join("src/b.txt"))).unwrap();
    assert!(Path::new(&moved).is_file());
    assert!(rename(&root, &d, &s(&root.join("src/inner"))).unwrap_err().contains("into itself"));
    let c1 = copy(&root, &moved, &d).unwrap();
    let c2 = copy(&root, &moved, &d).unwrap();
    assert!(c1.ends_with("b copy.txt") && c2.ends_with("b copy 2.txt"), "{} {}", c1, c2);
    let dc = copy(&root, &d, &s(&root)).unwrap();
    assert!(Path::new(&dc).join("b.txt").is_file());
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn stays_inside_root() {
    let root = tmp("in");
    assert!(create(&root, "../escape.txt", false).is_err());
    assert!(rename(&root, &root.to_string_lossy(), "x").is_err());
    assert!(resolve_entry(&root, "a/../../x").is_err());
    let _ = std::fs::remove_dir_all(&root);
}

/// Hapus ke trash lalu undo. Dilewati bila sistem tidak punya trash.
#[test]
fn trash_and_restore() {
    let root = tmp("trash");
    let f = root.join("gone.txt");
    std::fs::write(&f, "keep me").unwrap();
    if trash::delete(&f).is_err() {
        let _ = std::fs::remove_dir_all(&root);
        return;
    }
    assert!(!f.exists());
    restore(std::slice::from_ref(&f)).unwrap();
    assert_eq!(std::fs::read_to_string(&f).unwrap(), "keep me");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn names() {
    assert!(check_name("").is_err());
    assert!(check_name("..").is_err());
    assert!(check_name("a/b").is_err());
    assert!(check_name("ok.php").is_ok());
    if cfg!(windows) {
        assert!(check_name("a?.txt").is_err());
        assert!(check_name("a.").is_err());
    }
}
