use super::*;

#[test]
fn polling_interval_follows_mode() {
    assert_eq!(interval_for(MODE_FAST), Some(std::time::Duration::from_secs(2)));
    assert_eq!(interval_for(MODE_NORMAL), Some(std::time::Duration::from_secs(2)));
    assert_eq!(interval_for(MODE_PAUSED), None);
}

#[test]
fn language_servers_are_split_from_kova_and_projects() {
    const MB: u64 = 1_000_000;
    // 1 Kova, 2 WebView, 10 dev server, 30 language server (anak 31).
    let procs: Vec<ProcInfo> = vec![(1, Some(0), 90 * MB), (2, Some(1), 60 * MB), (10, Some(1), 100 * MB), (30, Some(1), 150 * MB), (31, Some(30), 30 * MB)];
    let (lsp, projects, kova) = split_with_lsp(&procs, 1, &[10], &[30]);
    assert_eq!((bytes_to_mb(lsp), bytes_to_mb(projects), bytes_to_mb(kova)), (180, 100, 150));
    let (lsp, projects, kova) = split_with_lsp(&procs, 1, &[10], &[]);
    assert_eq!((lsp, bytes_to_mb(projects), bytes_to_mb(kova)), (0, 100, 330));
}

#[test]
fn process_memory_is_split_between_dev_servers_and_kova() {
    const MB: u64 = 1_000_000;
    // 1 = Kova, 2 = WebView, 3 = renderer WebView, 10 = shell dev server
    // (anak: 11 npm, 12 node), 20 = dev server yang sudah lepas dari Kova,
    // 99 = proses lain di PC.
    let procs: Vec<ProcInfo> = vec![
        (1, Some(0), 90 * MB),
        (2, Some(1), 60 * MB),
        (3, Some(2), 36 * MB),
        (10, Some(1), 2 * MB),
        (11, Some(10), 50 * MB),
        (12, Some(11), 300 * MB),
        (20, Some(5), 60 * MB),
        (99, Some(0), 999 * MB),
    ];
    let (projects, kova) = split_process_memory(&procs, 1, &[10, 20]);
    assert_eq!((bytes_to_mb(projects), bytes_to_mb(kova)), (412, 186));
    // Tanpa dev server: semua milik Kova; PID yang sudah mati diabaikan.
    assert_eq!(split_process_memory(&procs, 1, &[]), (0, 538 * MB));
    assert_eq!(split_process_memory(&procs, 1, &[777]).0, 0);
    // Siklus parent (data OS yang aneh) tidak membuat loop.
    assert_eq!(split_process_memory(&[(1, Some(2), MB), (2, Some(1), MB)], 1, &[]), (0, 2 * MB));
}

#[test]
fn tree_and_private_memory() {
    let procs: Vec<ProcInfo> = vec![(1, Some(0), 0), (2, Some(1), 0), (3, Some(2), 0), (20, Some(5), 0), (21, Some(20), 0), (99, Some(0), 0)];
    let t = tree_pids(&procs, 1, &[20]);
    assert_eq!(t, [1, 2, 3, 20, 21].into_iter().collect());
    let smaps = "Rss:              120000 kB\nPss:               60000 kB\nPrivate_Clean:      1000 kB\nPrivate_Dirty:     40000 kB\nSwap:                  0 kB\n";
    assert_eq!(parse_smaps_private(smaps), Some(41_000 * 1024));
    assert_eq!(parse_smaps_private("Rss: 1 kB\n"), None);
}

#[test]
fn parse_mib() {
    assert_eq!(parse_mem_usage_to_mb("123.4MiB / 1.95GiB"), Some(129));
}

#[test]
fn parse_gib() {
    // 1.2 GiB = 1.2 * 1024^3 / 1_000_000 = ~1288.49 MB -> 1288
    assert_eq!(parse_mem_usage_to_mb("1.2GiB / 8GiB"), Some(1288));
}

#[test]
fn parse_kib() {
    // 512 KiB = 524288 B = 0.524 MB -> 1 (round)
    assert_eq!(parse_mem_usage_to_mb("512KiB / 1GiB"), Some(1));
}

#[test]
fn parse_with_spaces() {
    assert_eq!(parse_mem_usage_to_mb("  256MiB  /  4GiB  "), Some(268));
}

#[test]
fn parse_bytes() {
    assert_eq!(parse_mem_usage_to_mb("100B / 1MiB"), Some(0));
}

#[test]
fn parse_unknown_unit_returns_none() {
    assert_eq!(parse_mem_usage_to_mb("123XB / 1GiB"), None);
}

#[test]
fn parse_empty_returns_none() {
    assert_eq!(parse_mem_usage_to_mb(""), None);
    assert_eq!(parse_mem_usage_to_mb("/ 1GiB"), None);
}

#[test]
fn parse_stats_lines_filters_prefix_and_strips() {
    let stdout = concat!(
        r#"{"Name":"servel_mysql","MemUsage":"345MiB / 2GiB"}"#,
        "\n",
        r#"{"Name":"other_container","MemUsage":"100MiB / 2GiB"}"#,
        "\n",
        r#"{"Name":"servel_redis","MemUsage":"12.5MiB / 2GiB"}"#,
        "\n",
        "",
        "\n",
        "not-json",
        "\n",
    );

    let parsed = parse_docker_stats_json(stdout);
    assert_eq!(parsed.len(), 2);
    assert_eq!(parsed[0].id, "mysql");
    assert_eq!(parsed[0].mem_mb, 362); // 345 MiB ~ 361.7 MB -> 362
    assert_eq!(parsed[1].id, "redis");
    assert_eq!(parsed[1].mem_mb, 13);
}

#[test]
fn parse_stats_skips_invalid_mem_usage() {
    let stdout = r#"{"Name":"servel_broken","MemUsage":"garbage"}"#;
    assert!(parse_docker_stats_json(stdout).is_empty());
}
