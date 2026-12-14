use super::*;
use crate::commands::services::PortMap;

#[test]
fn echoed_target_only_for_start_stop_remove() {
    assert_eq!(echoed_target(&owned(&["stop", "-t", "30", "servel_redis"])).as_deref(), Some("servel_redis"));
    assert_eq!(echoed_target(&owned(&["start", "servel_redis"])).as_deref(), Some("servel_redis"));
    assert_eq!(echoed_target(&owned(&["remove", "-f", "servel_mysql"])).as_deref(), Some("servel_mysql"));
    assert_eq!(echoed_target(&owned(&["stop"])), None);
    assert_eq!(echoed_target(&owned(&["exec", "servel_redis", "sh", "-c", "ls"])), None);
    assert_eq!(echoed_target(&owned(&["run", "-d", "--name", "servel_redis", "redis:7-alpine"])), None);
}

fn def(id: &str) -> ServiceDef {
    ServiceDef {
        id: id.to_string(),
        name: id.to_string(),
        category: "core".to_string(),
        image: "mysql:8.0".to_string(),
        container_name: format!("servel_{}", id),
        ports: vec![PortMap { host: "3306".into(), container: "3306".into() }],
        environment: HashMap::from([
            ("MYSQL_ROOT_HOST".to_string(), "%".to_string()),
            ("MYSQL_ALLOW_EMPTY_PASSWORD".to_string(), "yes".to_string()),
        ]),
        volumes: Some(vec!["servel_mysql_data:/var/lib/mysql".to_string()]),
        command: None,
        ram_estimate_mb: 80,
        custom: false,
        ready: None,
        connect_env: None,
    }
}

fn status(id: &str, running: bool) -> ServiceStatus {
    ServiceStatus {
        id: id.into(),
        container_name: format!("servel_{}", id),
        running,
        state: if running { "running" } else { "exited" }.into(),
        exit_code: None,
    }
}

#[test]
fn run_args_are_deterministic_and_loopback_bound() {
    let args = build_run_args(&def("mysql"));
    assert_eq!(
        args,
        vec![
            "run", "-d", "--name", "servel_mysql",
            "-p", "127.0.0.1:3306:3306",
            "-v", "servel_mysql_data:/var/lib/mysql",
            // env diurutkan → hash stabil walau HashMap acak
            "-e", "MYSQL_ALLOW_EMPTY_PASSWORD=yes",
            "-e", "MYSQL_ROOT_HOST=%",
            "mysql:8.0",
        ]
    );
}

#[test]
fn run_args_split_command_string() {
    let mut d = def("minio");
    d.image = "minio/minio".into();
    d.command = Some("server /data --console-address \":9001\"".into());
    let args = build_run_args(&d);
    let tail: Vec<&str> = args.iter().rev().take(5).rev().map(String::as_str).collect();
    assert_eq!(tail, vec!["minio/minio", "server", "/data", "--console-address", ":9001"]);
}

#[test]
fn split_command_handles_quotes_and_escapes() {
    assert_eq!(split_command("a  b\tc"), vec!["a", "b", "c"]);
    assert_eq!(split_command("x 'a b' \"c d\""), vec!["x", "a b", "c d"]);
    assert_eq!(split_command(r#"say "he said \"hi\"""#), vec!["say", r#"he said "hi""#]);
    assert_eq!(split_command("--opt=''"), vec!["--opt="]);
    assert_eq!(split_command(r"a\ b"), vec!["a b"]);
    assert!(split_command("   ").is_empty());
}

#[test]
fn spec_hash_changes_with_definition() {
    let a = def("mysql");
    let mut b = def("mysql");
    assert_eq!(spec_hash(&a), spec_hash(&b));
    b.image = "mysql:8.4".into();
    assert_ne!(spec_hash(&a), spec_hash(&b));
    assert_eq!(spec_hash(&a).len(), 16);
}

/// Golden hash untuk services.json bawaan. CLI (`assets/cli/servel.ps1`,
/// `Get-SpecHash`) harus menghasilkan nilai yang sama supaya container
/// buatan CLI dikenali aplikasi. Ubah services.json → perbarui golden ini.
#[test]
fn spec_hash_golden_for_bundled_services() {
    let defs: Vec<ServiceDef> =
        serde_json::from_str(include_str!("../../../../assets/services/services.json")).unwrap();
    let got: Vec<String> = defs.iter().map(|d| format!("{}={}", d.id, spec_hash(d))).collect();
    // Dihitung juga oleh port algoritma PowerShell (Split-Command, sort ordinal,
    // SHA-256 + byte 0) — kedua sisi harus sama persis.
    assert_eq!(
        got.join(" "),
        "mysql=7f8aaf88c96028cb postgres=f3ee80d28629a906 redis=72bb252f63b247e2 \
         rabbitmq=ff8170d88e5c25e8 mongodb=221430f9a2bd43ab minio=3a353b79fe64f289 \
         mailpit=7fa596bf2c7e44a9 gotenberg=0a3d299152c47ba6"
    );
}

#[test]
fn named_volume_detection() {
    assert_eq!(named_volume("servel_mysql_data:/var/lib/mysql").as_deref(), Some("servel_mysql_data"));
    assert_eq!(named_volume("./data:/data"), None);
    assert_eq!(named_volume("/abs:/data"), None);
    assert_eq!(named_volume(r"C:\data:/data"), None);
}

#[test]
fn adoption_notice_once_per_name() {
    assert!(first_adoption_notice("servel_test_a"));
    assert!(!first_adoption_notice("servel_test_a"));
    assert!(first_adoption_notice("servel_test_b"));
}

#[test]
fn adoption_is_recorded_once_across_sessions() {
    let dir = std::env::temp_dir().join(format!("kova-adopt-{}", std::process::id()));
    let path = dir.join("wslc-adopted.json");
    let _ = std::fs::remove_file(&path);
    assert!(record_adoption(&path, "servel_mysql"));
    assert!(!record_adoption(&path, "servel_mysql"));
    assert!(record_adoption(&path, "servel_redis"));
    assert!(!record_adoption(&path, "servel_mysql"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn plan_start_cases() {
    let up = status("mysql", true);
    let down = status("mysql", false);
    assert_eq!(plan_start(None, None, "h"), StartAction::Create);
    assert_eq!(plan_start(None, Some("old"), "h"), StartAction::Create);
    assert_eq!(plan_start(Some(&up), Some("h"), "h"), StartAction::AlreadyRunning);
    assert_eq!(plan_start(Some(&down), Some("h"), "h"), StartAction::Start);
    assert_eq!(plan_start(Some(&up), Some("old"), "h"), StartAction::Recreate);
    assert_eq!(plan_start(Some(&down), Some("old"), "h"), StartAction::Recreate);
    // Adopsi: tidak tercatat → tidak pernah recreate.
    assert_eq!(plan_start(Some(&up), None, "h"), StartAction::AlreadyRunning);
    assert_eq!(plan_start(Some(&down), None, "h"), StartAction::Start);
}

#[test]
fn parse_list_wslc_numeric_state_array() {
    let json = r#"[
            {"Id":"abc","Name":"servel_mysql","Image":"mysql:8.0","State":2,"Ports":[]},
            {"Id":"def","Name":"servel_redis","Image":"redis","State":3},
            {"Id":"ghi","Name":"other_app","Image":"nginx","State":2},
            {"Id":"jkl","Name":"servel_minio","Image":"minio","State":1}
        ]"#;
    let s = parse_list_json(json);
    assert_eq!(s.len(), 3);
    assert_eq!((s[0].id.as_str(), s[0].running, s[0].state.as_str()), ("mysql", true, "running"));
    assert_eq!((s[1].id.as_str(), s[1].running, s[1].state.as_str()), ("redis", false, "exited"));
    assert_eq!((s[2].id.as_str(), s[2].state.as_str()), ("minio", "created"));
}

#[test]
fn parse_list_docker_like_ndjson_and_objects() {
    let ndjson = concat!(
        r#"{"ID":"1","Names":"servel_postgres","State":"running","Status":"Up 2 hours"}"#,
        "\n",
        r#"{"ID":"2","Names":["/servel_mailpit"],"Status":"Exited (137) 3 minutes ago"}"#,
        "\n",
        r#"{"Name":"/servel_mongodb","State":{"Status":"exited","Running":false,"ExitCode":1}}"#,
    );
    let s = parse_list_json(ndjson);
    assert_eq!(s.len(), 3);
    assert!(s[0].running);
    assert_eq!((s[1].id.as_str(), s[1].state.as_str(), s[1].exit_code), ("mailpit", "exited", Some(137)));
    assert_eq!((s[2].id.as_str(), s[2].exit_code), ("mongodb", Some(1)));
}

/// Output asli `wslc container list --all --format json` dari WSL 3.0.5
/// (Windows, 2026-11-10): NDJSON bergaya Docker, `Names` string, `State`
/// teks, exit code hanya di `Status`, `Labels` berisi koma dan JSON escape.
#[test]
fn parse_list_real_wslc_3_0_5_output() {
    let s = parse_list_json(include_str!("../fixtures/wslc-3.0.5-container-list.ndjson"));
    let ids: Vec<&str> = s.iter().map(|x| x.id.as_str()).collect();
    assert_eq!(ids, vec!["minio", "rabbitmq", "mailpit", "gotenberg", "postgres", "mysql", "redis"]);
    for st in &s {
        assert!(!st.running, "{} harus terbaca stopped", st.id);
        assert_eq!(st.state, "exited");
        assert_eq!(st.exit_code, Some(0), "exit code {} dari Status", st.id);
        assert_eq!(st.container_name, format!("servel_{}", st.id));
    }
}

#[test]
fn parse_list_running_line_in_real_format() {
    let line = r#"{"Command":"\"docker-entrypoint.s…\"","ID":"52039129147c","Image":"mysql:8.0","Labels":"a=b,c=d","Names":"servel_mysql","State":"running","Status":"Up 5 minutes"}"#;
    let s = parse_list_json(line);
    assert_eq!((s[0].id.as_str(), s[0].running, s[0].exit_code), ("mysql", true, None));
}

#[test]
fn parse_list_ignores_garbage() {
    assert!(parse_list_json("").is_empty());
    assert!(parse_list_json("CONTAINER ID   NAME\n").is_empty());
    assert!(parse_list_json("[]").is_empty());
}

#[test]
fn parse_stats_shapes() {
    let docker_like = r#"[{"Name":"servel_mysql","MemUsage":"123.4MiB / 1.95GiB"}]"#;
    assert_eq!(parse_stats_json(docker_like)[0].mem_mb, 129);

    let bytes = r#"{"Name":"servel_redis","MemoryUsage":8000000}"#;
    assert_eq!(parse_stats_json(bytes)[0].mem_mb, 8);

    let nested = r#"[{"Container":"servel_minio","Memory":{"Usage":50000000,"Limit":1}}]"#;
    let s = parse_stats_json(nested);
    assert_eq!((s[0].id.as_str(), s[0].mem_mb), ("minio", 50));

    let foreign = r#"[{"Name":"nginx","MemUsage":"1MiB / 1GiB"}]"#;
    assert!(parse_stats_json(foreign).is_empty());
}

/// Output asli `wslc stats --format json` dari WSL 3.0.5: NDJSON bergaya
/// `docker stats` (`Name`, `MemUsage` "used / limit" dalam unit biner).
#[test]
fn parse_stats_real_wslc_3_0_5_output() {
    let s = parse_stats_json(include_str!("../fixtures/wslc-3.0.5-stats.ndjson"));
    assert_eq!(s.len(), 1);
    // 10.77 MiB = 11.29 MB → dibulatkan 11 (konvensi sama dengan backend Docker).
    assert_eq!((s[0].id.as_str(), s[0].mem_mb), ("redis", 11));
}

#[test]
fn parse_volume_names() {
    let v = parse_names_json(r#"[{"Name":"servel_mysql_data","Driver":"local"},{"name":"x"}]"#);
    assert!(v.contains("servel_mysql_data") && v.contains("x"));
}

#[test]
fn transient_and_friendly_errors() {
    assert!(is_transient("HRESULT ERROR_SHARING_VIOLATION"));
    assert!(!is_transient("no such container"));
    assert!(friendly_error("Too many volumes have been mounted (limit: 15)").unwrap().contains("wsl --shutdown"));
    assert!(friendly_error("bind: address already in use").unwrap().contains("port"));
    assert!(friendly_error("image not found").is_none());
}
