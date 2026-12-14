use super::window_id::label_for;
use super::*;

#[test]
fn same_folder_same_label() {
    let a = label_for(std::path::Path::new("C:\\dev\\Shop-API"));
    let b = label_for(std::path::Path::new("c:\\dev\\shop-api"));
    assert_eq!(a, b);
    assert!(is_editor(&a));
    assert_ne!(a, label_for(std::path::Path::new("C:\\dev\\other")));
}

#[test]
fn workspace_label_ignores_order_and_differs_from_folder() {
    let a = PathBuf::from("C:\\dev\\shop-api");
    let b = PathBuf::from("C:\\dev\\docs-site");
    let ab = label_for_folders(&[a.clone(), b.clone()]);
    assert_eq!(ab, label_for_folders(&[b, a.clone()]));
    assert_ne!(ab, label_for(&a));
    assert_eq!(label_for_folders(std::slice::from_ref(&a)), label_for(&a));
}

#[test]
fn root_for_picks_the_folder_that_holds_the_path() {
    let base = std::env::temp_dir().join(format!("kova-roots-{}", std::process::id()));
    std::fs::create_dir_all(base.join("a/src")).unwrap();
    std::fs::create_dir_all(base.join("b")).unwrap();
    let a = std::fs::canonicalize(base.join("a")).unwrap();
    let b = std::fs::canonicalize(base.join("b")).unwrap();
    let roots = EditorRoots::default();
    roots.0.lock().unwrap().insert("w".into(), Workspace { name: "x".into(), folders: vec![a.clone(), b.clone()], single: false, source: None });
    assert_eq!(roots.root_for("w", &b.join("new.txt").to_string_lossy()).unwrap(), b);
    assert_eq!(roots.root_for("w", &a.join("src").to_string_lossy()).unwrap(), a);
    assert_eq!(roots.root_for("w", "src").unwrap(), a);
    assert!(roots.root_for("w", &base.join("c.txt").to_string_lossy()).is_err());
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn query_is_encoded() {
    assert_eq!(encode_query("C:\\dev\\a b"), "C%3A%5Cdev%5Ca%20b");
}
