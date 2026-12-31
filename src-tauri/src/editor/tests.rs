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
fn nested_folders_belong_to_the_deepest_root() {
    let base = std::env::temp_dir().join(format!("kova-nested-{}", std::process::id()));
    std::fs::create_dir_all(base.join("source/api")).unwrap();
    std::fs::write(base.join("source/api/web.php"), "x").unwrap();
    std::fs::write(base.join("compose.yaml"), "x").unwrap();
    let base = std::fs::canonicalize(&base).unwrap();
    let api = base.join("source/api");
    let folders = vec![base.clone(), api.clone()];
    assert_eq!(EditorRoots::nested(&folders, &base), vec![api.clone()]);
    assert!(EditorRoots::nested(&folders, &api).is_empty());
    assert_eq!(fs::index(&base, EditorRoots::nested(&folders, &base)), vec!["compose.yaml"]);
    let roots = EditorRoots::default();
    roots.0.lock().unwrap().insert("w".into(), Workspace { name: "x".into(), folders, single: false, source: None });
    assert_eq!(roots.root_for("w", &api.join("web.php").to_string_lossy()).unwrap(), api);
    assert_eq!(roots.root_for("w", &base.join("compose.yaml").to_string_lossy()).unwrap(), base);
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn query_is_encoded() {
    assert_eq!(encode_query("C:\\dev\\a b"), "C%3A%5Cdev%5Ca%20b");
}

/// W1, W9: setting dari `.code-workspace` ditemukan dari foldernya, dari mana pun editor dibuka.
#[test]
fn linked_workspace_file_is_found_by_its_folders() {
    use crate::commands::config::{ConfigState, Project, ProjectGroup};
    let d = std::fs::canonicalize(std::env::temp_dir()).unwrap().join(format!("kova-linked-{}", std::process::id()));
    let dir = |n: &str| {
        std::fs::create_dir_all(d.join(n)).unwrap();
        d.join(n)
    };
    let (api, web, root, solo) = (dir("api"), dir("web"), dir("root"), dir("solo"));
    let s = |p: &PathBuf| p.to_string_lossy().to_string();
    let (ws, one) = (d.join("acme.code-workspace"), d.join("solo.code-workspace"));
    std::fs::write(&ws, "{}").unwrap();
    std::fs::write(&one, "{}").unwrap();
    let project = |p: &PathBuf, group: Option<&str>| Project { path: s(p), group_id: group.map(Into::into), ..Default::default() };
    let cfg = ConfigState {
        groups: vec![ProjectGroup { id: "g".into(), source: Some(s(&ws)), editor_folders: vec![s(&root)], ..Default::default() }],
        projects: vec![project(&api, Some("g")), project(&web, Some("g")), Project { workspace_file: Some(s(&one)), ..project(&solo, None) }],
        ..Default::default()
    };
    let find = |f: &[&PathBuf]| linked::linked_source(&cfg, &f.iter().map(|p| (*p).clone()).collect::<Vec<_>>());
    assert_eq!(find(&[&web, &root, &api]), Some(ws.clone()), "urutan tidak berpengaruh");
    assert_eq!(find(&[&web, &api]), None, "folder harus lengkap");
    assert_eq!(find(&[&solo]), Some(one.clone()));
    assert_eq!(find(&[&api]), None);
    let mut one_left = cfg.clone();
    one_left.projects.retain(|p| p.path == s(&api));
    one_left.groups[0].editor_folders.clear();
    assert_eq!(linked::linked_source(&one_left, std::slice::from_ref(&api)), Some(ws.clone()), "grup yang tersisa satu folder");
    // CR-148-03: dua file untuk folder yang sama.
    let two = d.join("other.code-workspace");
    std::fs::write(&two, "{}").unwrap();
    let mut both = cfg.clone();
    both.groups.push(ProjectGroup { id: "h".into(), source: Some(s(&two)), editor_folders: vec![s(&root), s(&api), s(&web)], ..Default::default() });
    let all = [api.clone(), web.clone(), root.clone()];
    assert_eq!(linked::linked_source(&both, &all), None, "dua kandidat tidak ditebak");
    std::fs::remove_file(&ws).unwrap();
    assert_eq!(linked::linked_source(&both, &all), Some(two.clone()), "file yang hilang tidak menutupi yang masih ada");
    std::fs::remove_file(&one).unwrap();
    assert_eq!(find(&[&solo]), None, "file yang dihapus mengembalikan setting biasa");
    let _ = std::fs::remove_dir_all(&d);
}

/// CR-148-02: folder yang sama lewat symlink dan ejaan lain dikenali. CR-148-04: folder
/// yang hilang tidak ikut dibandingkan dengan jendela yang terbuka.
#[cfg(unix)]
#[test]
fn same_folder_is_recognised_by_its_real_path() {
    let d = std::fs::canonicalize(std::env::temp_dir()).unwrap().join(format!("kova-real-{}", std::process::id()));
    std::fs::create_dir_all(d.join("api")).unwrap();
    std::os::unix::fs::symlink(d.join("api"), d.join("link")).unwrap();
    let s = |n: &str| d.join(n).to_string_lossy().to_string();
    let real = kova::editor_real_paths(vec![s("api"), s("link"), s("./api/../api"), s("gone")]);
    assert_eq!(real, [Some(s("api")), Some(s("api")), Some(s("api")), None]);
    let dirs = window_id::existing_dirs(&[s("link"), s("gone"), s("api")]);
    assert_eq!(dirs, [d.join("api")]);
    let ws = Workspace { name: "acme".into(), folders: vec![d.join("api")], single: true, source: None };
    assert!(ws.same_folders(&dirs));
    assert!(!ws.same_folders(std::slice::from_ref(&d)));
    let _ = std::fs::remove_dir_all(&d);
}
