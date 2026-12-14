#[test]
fn runtime_tools_are_allowlisted() {
    assert!(check_runtime_tool("go").is_ok());
    assert!(check_runtime_tool("python").is_ok());
    assert!(check_runtime_tool("php").is_err());
    assert!(check_runtime_tool("--yes").is_err());
}

#[test]
fn winget_installs_exact_mise_without_prompts() {
    let a = winget_install_args();
    assert_eq!(&a[..4], &["install", "--id", "jdx.mise", "--exact"]);
    assert!(a.contains(&"--disable-interactivity"));
    assert!(a.contains(&"--accept-package-agreements"));
}

use super::*;

#[test]
fn winget_splitter_separates_lines_and_progress() {
    let mut s = WingetSplitter::default();
    let mut segs = s.push(b"Found mise [jdx.mise] Version 2026.11.2\r\nDownloading https://x/mise.zip\n  \xe2\x96\x88\xe2\x96\x88  1.00 MB / 6.40 MB\r  \xe2\x96\x88\xe2\x96\x88\xe2\x96\x88  6.40 MB / 6.40 MB\r");
    segs.extend(s.push(b"\nSuccessfully ins"));
    segs.extend(s.push(b"talled\n"));
    assert_eq!(
        segs,
        vec![
            WingetSeg::Line("Found mise [jdx.mise] Version 2026.11.2".into()),
            WingetSeg::Line("Downloading https://x/mise.zip".into()),
            WingetSeg::Progress("1.00 MB / 6.40 MB".into()),
            WingetSeg::Line("6.40 MB / 6.40 MB".into()),
            WingetSeg::Line("Successfully installed".into()),
        ]
    );
    // `\r` di ujung potongan: belum bisa diputuskan sampai byte berikutnya.
    assert_eq!(s.push(b"50%\r"), vec![]);
    assert_eq!(s.push(b"\n"), vec![WingetSeg::Line("50%".into())]);
    assert_eq!(s.push(b"tail"), vec![]);
    assert_eq!(s.finish(), Some(WingetSeg::Line("tail".into())));
}

#[test]
fn version_rows_merge_installed_global_and_projects() {
    let installed = vec![
        InstalledVersion { version: "8.3.35".into(), active: true },
        InstalledVersion { version: "8.4.14".into(), active: false },
        InstalledVersion { version: "8.2.9".into(), active: false },
    ];
    let uses = vec![
        ("acme-api".to_string(), "8.3.35".to_string()),
        ("shop-api".to_string(), "8.3.35".to_string()),
        ("legacy".to_string(), "7.4.33".to_string()),
    ];
    let rows = build_rows(&installed, Some("8.4.14"), &uses);
    let versions: Vec<&str> = rows.iter().map(|r| r.version.as_str()).collect();
    assert_eq!(versions, vec!["8.4.14", "8.3.35", "8.2.9", "7.4.33"]);
    assert!(rows[0].global && rows[0].used_by.is_empty());
    assert_eq!(rows[1].used_by, vec!["acme-api", "shop-api"]);
    assert!(!rows[3].installed, "requested but not installed");
    // 10 > 9 secara numerik, bukan teks.
    let rows = build_rows(
        &[InstalledVersion { version: "1.9.0".into(), active: false }, InstalledVersion { version: "1.10.0".into(), active: false }],
        None,
        &[],
    );
    assert_eq!(rows[0].version, "1.10.0");
}

fn win_env(k: &str) -> Option<String> {
    match k {
        "USERPROFILE" => Some(r"C:\Users\dev".to_string()),
        _ => None,
    }
}

fn roots() -> Vec<String> {
    global_config_roots(&win_env)
}

#[test]
fn parse_real_ls_current_from_project() {
    // Output asli mise 2026.11.2 di folder project Windows.
    let tools = parse_current(include_str!("../fixtures/mise-2026.11.2-ls-current.json"), &roots());
    let names: Vec<&str> = tools.iter().map(|t| t.tool.as_str()).collect();
    assert_eq!(names, vec!["go", "node", "php", "python"]);

    let node = tools.iter().find(|t| t.tool == "node").unwrap();
    assert_eq!(node.version, "24.21.0");
    assert_eq!(node.requested.as_deref(), Some("24"));
    assert_eq!(node.source.as_deref(), Some(r"D:\dev\acme\mise.toml"));
    assert_eq!(node.scope, SourceScope::Project, "config di folder induk tetap 'project'");

    let php = tools.iter().find(|t| t.tool == "php").unwrap();
    assert_eq!(php.version, "8.5.11");
    assert_eq!(php.scope, SourceScope::Global);
    assert!(php.installed);
}

#[test]
fn parse_real_ls_installed_php() {
    let v = parse_installed(include_str!("../fixtures/mise-2026.11.2-ls-installed-php.json"));
    let got: Vec<(&str, bool)> = v.iter().map(|x| (x.version.as_str(), x.active)).collect();
    assert_eq!(got, vec![("8.3.33", false), ("8.3.35", false), ("8.5.11", true)]);
}

#[test]
fn parse_env_keeps_string_values() {
    let env = parse_env(r#"{"PATH":"C:\\mise\\php\\8.3;C:\\Windows","APP_ENV":"local","N":1}"#).unwrap();
    assert_eq!(env.get("APP_ENV").map(String::as_str), Some("local"));
    assert!(env.get("PATH").unwrap().starts_with(r"C:\mise\php\8.3"));
    assert!(!env.contains_key("N"));
    assert!(parse_env("WARN something").is_err());
    assert!(parse_env("[]").is_err());
}

#[test]
fn parse_real_version_with_banner() {
    assert_eq!(
        parse_version(include_str!("../fixtures/mise-2026.11.2-version.txt")).as_deref(),
        Some("2026.11.2")
    );
    assert_eq!(parse_version("2026.11.5 linux-x64 (2026-11-09)").as_deref(), Some("2026.11.5"));
    assert_eq!(parse_version("no version here"), None);
}

#[test]
fn classify_global_variants() {
    let r = roots();
    assert_eq!(classify_source(Some(r"C:\Users\dev\.config\mise\config.toml"), &r), SourceScope::Global);
    assert_eq!(classify_source(Some(r"c:/users/DEV/.config/mise/conf.d/x.toml"), &r), SourceScope::Global);
    assert_eq!(classify_source(Some(r"C:\Users\dev\.tool-versions"), &r), SourceScope::Global);
    assert_eq!(classify_source(Some(r"D:\dev\shop\mise.toml"), &r), SourceScope::Project);
    // Prefix yang mirip tapi bukan folder yang sama → bukan global.
    assert_eq!(classify_source(Some(r"C:\Users\dev\.config\mise-other\x.toml"), &r), SourceScope::Project);
    assert_eq!(classify_source(None, &r), SourceScope::None);
}

#[test]
fn classify_on_macos_and_linux() {
    // macOS/Linux: HOME, bukan USERPROFILE.
    let env = |k: &str| (k == "HOME").then(|| "/home/dev".to_string());
    let r = global_config_roots(&env);
    assert_eq!(classify_source(Some("/home/dev/.config/mise/config.toml"), &r), SourceScope::Global);
    assert_eq!(classify_source(Some("/home/dev/code/app/mise.toml"), &r), SourceScope::Project);
    let mac = |k: &str| (k == "HOME").then(|| "/Users/dev".to_string());
    let r = global_config_roots(&mac);
    assert_eq!(classify_source(Some("/Users/dev/.tool-versions"), &r), SourceScope::Global);
}

#[test]
fn global_roots_respect_overrides() {
    let env = |k: &str| match k {
        "MISE_GLOBAL_CONFIG_FILE" => Some(r"E:\cfg\mise.toml".to_string()),
        "XDG_CONFIG_HOME" => Some(r"E:\xdg".to_string()),
        "USERPROFILE" => Some(r"C:\Users\a".to_string()),
        _ => None,
    };
    let r = global_config_roots(&env);
    assert_eq!(classify_source(Some(r"E:\cfg\mise.toml"), &r), SourceScope::Global);
    assert_eq!(classify_source(Some(r"E:\xdg\mise\config.toml"), &r), SourceScope::Global);
}

fn tool(name: &str, scope: SourceScope, source: Option<&str>) -> ToolCurrent {
    ToolCurrent {
        tool: name.into(),
        version: "1.0.0".into(),
        requested: None,
        source: source.map(str::to_string),
        scope,
        installed: true,
    }
}

const GLOBAL: &str = r"C:\Users\dev\.config\mise\config.toml";

#[test]
fn plan_use_global_context() {
    assert_eq!(plan_use(None, "php", &[], None), UsePlan::Global);
    assert_eq!(plan_use(None, "php", &[], Some("project")), UsePlan::Global);
}

#[test]
fn plan_use_updates_the_file_that_applies() {
    // acme-api: node dari D:\dev\acme\mise.toml (folder induk).
    let root = Path::new(r"D:\dev\acme\source-code\acme-api");
    let all = vec![
        tool("node", SourceScope::Project, Some(r"D:\dev\acme\mise.toml")),
        tool("php", SourceScope::Global, Some(GLOBAL)),
    ];
    let plan = plan_use(Some(root), "node", &all, None);
    assert_eq!(plan, UsePlan::File(r"D:\dev\acme\mise.toml".into()));
    assert_eq!(
        use_args(&plan, "node", "22.23.3").unwrap(),
        vec!["use", "--path", r"D:\dev\acme\mise.toml", "node@22.23.3"]
    );
}

#[test]
fn pin_from_global_reuses_existing_project_config() {
    // PHP acme-api masih global; pin harus masuk ke D:\dev\acme\mise.toml
    // (config yang sudah dipakai node), bukan file baru di subfolder.
    let root = Path::new(r"D:\dev\acme\source-code\acme-api");
    let all = vec![
        tool("node", SourceScope::Project, Some(r"D:\dev\acme\mise.toml")),
        tool("php", SourceScope::Global, Some(GLOBAL)),
    ];
    let target = UsePlan::NeedsScope { project_file: r"D:\dev\acme\mise.toml".into() };
    assert_eq!(plan_use(Some(root), "php", &all, None), target);
    assert_eq!(plan_use(Some(root), "php", &all, Some("project")), UsePlan::File(r"D:\dev\acme\mise.toml".into()));
    assert_eq!(plan_use(Some(root), "php", &all, Some("global")), UsePlan::Global);
}

#[test]
fn pin_picks_nearest_project_config() {
    let root = Path::new("/w/mono/apps/api");
    let all = vec![
        tool("node", SourceScope::Project, Some("/w/mono/mise.toml")),
        tool("go", SourceScope::Project, Some("/w/mono/apps/api/mise.toml")),
        tool("php", SourceScope::Global, Some("/home/u/.config/mise/config.toml")),
    ];
    assert_eq!(
        plan_use(Some(root), "php", &all, Some("project")),
        UsePlan::File("/w/mono/apps/api/mise.toml".into())
    );
}

#[test]
fn pin_without_any_project_config_creates_root_file() {
    let root = Path::new("/dev/shop-web");
    let all = vec![tool("php", SourceScope::Global, Some("/home/u/.config/mise/config.toml"))];
    let expected = root.join("mise.toml").to_string_lossy().into_owned();
    assert_eq!(plan_use(Some(root), "php", &all, None), UsePlan::NeedsScope { project_file: expected.clone() });
    // Tool belum diminta di mana pun → sama: tanya dulu.
    assert!(matches!(plan_use(Some(root), "deno", &[], None), UsePlan::NeedsScope { .. }));
}

#[test]
fn version_validation() {
    for ok in ["24", "8.3", "22.23.3"] {
        assert!(validate_version(ok).is_ok(), "{ok}");
    }
    for bad in ["", "latest", "-g", "8.3.1.2", "8..3", "8.3;rm", "lts"] {
        assert!(validate_version(bad).is_err(), "{bad}");
    }
}

#[test]
fn error_message_skips_warn_noise() {
    let e = "mise WARN  mise version 2026.11.5 available\nmise ERROR no version found for php@9.9";
    assert_eq!(map_error(e, ""), "no version found for php@9.9");
}

#[test]
fn untrusted_error_detection() {
    let e = "mise ERROR Config files in D:\\dev\\shop\\mise.toml are not trusted.\nTrust them with `mise trust`.";
    assert_eq!(untrusted_path(e).as_deref(), Some(r"D:\dev\shop\mise.toml"));
    assert_eq!(map_error(e, ""), format!("{}|{}", ERR_UNTRUSTED, r"D:\dev\shop\mise.toml"));
    assert_eq!(untrusted_path("mise ERROR tool not found"), None);
}

#[test]
fn error_message_skips_boilerplate() {
    let e = "mise ERROR failed to remove: C:\\mise\\installs\\node\\22.23.3\nmise ERROR Access is denied. (os error 5)\nmise ERROR Version: 2026.11.2 windows-x64 (2026-11-05)\nmise ERROR Run with --verbose or MISE_VERBOSE=1 for more information";
    assert_eq!(map_error(e, ""), "Access is denied. (os error 5)");
    assert!(uninstall_in_use(&map_error(e, "")));
    assert!(!uninstall_in_use("no version found for php@9.9"));
}

#[test]
fn log_levels_follow_mise_prefixes() {
    assert_eq!(line_level("mise ERROR failed to uninstall core:node@22.23.3"), Some("error"));
    assert_eq!(line_level("mise ✗ node@22.23.3 18ms · failed: failed to remove"), Some("error"));
    assert_eq!(line_level("mise WARN failed to remove C:\\x"), Some("warn"));
    assert_eq!(line_level("mise ✓ node@20.20.2 589ms"), None);
    assert_eq!(line_level("go@1.26.0 removing 3.0s"), None);
    assert_eq!(line_level("A file under it is in use. ERROR handling is fine"), None);
}

#[test]
fn clean_log_line_drops_progress_drawing() {
    assert_eq!(
        clean_log_line("\u{1b}[2K\u{1b}[1Gmise \u{2588}\u{2588}\u{2591}\u{2591} 0/1 \u{b7} 3.0s").as_deref(),
        Some("mise 0/1 \u{b7} 3.0s")
    );
    assert_eq!(
        clean_log_line("\u{2807} php@8.3.35 resolving\r\u{1b}[2Kmise \u{2192} php@8.3.35 already installed\r").as_deref(),
        Some("mise \u{2192} php@8.3.35 already installed")
    );
    assert_eq!(clean_log_line("\u{1b}[2K\r  "), None);
    assert_eq!(clean_log_line("mise use -g php@8.3.35").as_deref(), Some("mise use -g php@8.3.35"));
}
