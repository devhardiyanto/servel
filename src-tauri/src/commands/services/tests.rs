use super::*;

#[test]
fn test_parse_running_container() {
    let line = r#"{"Command":"\"docker-entrypoint.s\"","CreatedAt":"2026-06-12 10:00:00 +0000 UTC","ID":"abc123","Image":"mysql:8.0","Labels":"","LocalVolumes":"1","Mounts":"servel_mysql_data","Names":"servel_mysql","Networks":"servel_default","Ports":"0.0.0.0:3306->3306/tcp","RunningFor":"2 hours ago","Size":"0B","State":"running","Status":"Up 2 hours","ExitCode":0}"#;

    let statuses = parse_docker_ps_json(line);
    assert_eq!(statuses.len(), 1);
    let s = &statuses[0];
    assert_eq!(s.id, "mysql");
    assert_eq!(s.container_name, "servel_mysql");
    assert!(s.running);
    assert_eq!(s.state, "running");
    assert_eq!(s.exit_code, Some(0));
}

#[test]
fn test_parse_stopped_exit_0() {
    let line = r#"{"Command":"\"docker-entrypoint.s\"","CreatedAt":"2026-06-12 09:00:00 +0000 UTC","ID":"def456","Image":"redis:7-alpine","Labels":"","LocalVolumes":"1","Mounts":"servel_redis_data","Names":"servel_redis","Networks":"servel_default","Ports":"","RunningFor":"3 hours ago","Size":"0B","State":"exited","Status":"Exited (0) 1 hour ago","ExitCode":0}"#;

    let statuses = parse_docker_ps_json(line);
    assert_eq!(statuses.len(), 1);
    let s = &statuses[0];
    assert_eq!(s.id, "redis");
    assert_eq!(s.container_name, "servel_redis");
    assert!(!s.running);
    assert_eq!(s.state, "exited");
    assert_eq!(s.exit_code, Some(0));
}

#[test]
fn test_parse_stopped_exit_nonzero() {
    let line = r#"{"Command":"\"docker-entrypoint.s\"","CreatedAt":"2026-06-12 08:00:00 +0000 UTC","ID":"ghi789","Image":"postgres:16-alpine","Labels":"","LocalVolumes":"1","Mounts":"servel_postgres_data","Names":"servel_postgres","Networks":"servel_default","Ports":"","RunningFor":"4 hours ago","Size":"0B","State":"exited","Status":"Exited (1) 30 minutes ago","ExitCode":1}"#;

    let statuses = parse_docker_ps_json(line);
    assert_eq!(statuses.len(), 1);
    let s = &statuses[0];
    assert_eq!(s.id, "postgres");
    assert_eq!(s.container_name, "servel_postgres");
    assert!(!s.running);
    assert_eq!(s.state, "exited");
    assert_eq!(s.exit_code, Some(1));
}

fn status(id: &str, running: bool) -> ServiceStatus {
    ServiceStatus {
        id: id.to_string(),
        container_name: format!("servel_{}", id),
        running,
        state: if running { "running" } else { "exited" }.to_string(),
        exit_code: if running { None } else { Some(0) },
    }
}

#[test]
fn test_union_preserves_running_not_requested() {
    // Toggle mongodb saja, tapi 4 lain sedang running → semua ikut compose.
    let requested = vec!["mongodb".to_string()];
    let running = vec![
        status("mysql", true),
        status("postgres", true),
        status("minio", true),
        status("redis", true),
    ];
    let effective = union_with_running(&requested, &running);
    assert_eq!(effective.len(), 5);
    assert_eq!(effective[0], "mongodb", "requested harus tetap di depan");
    for id in ["mysql", "postgres", "minio", "redis"] {
        assert!(effective.contains(&id.to_string()), "{} harus terlindungi", id);
    }
}

#[test]
fn test_union_ignores_stopped_and_dedupes() {
    // exited (di-deselect) tidak ikut; running yang sudah diminta tidak dobel.
    let requested = vec!["mysql".to_string(), "redis".to_string()];
    let running = vec![status("mysql", true), status("postgres", false)];
    let effective = union_with_running(&requested, &running);
    assert_eq!(effective, vec!["mysql".to_string(), "redis".to_string()]);
}

#[test]
fn test_probe_host_port_detects_in_use() {
    // Bind port ephemeral → probe pada port itu harus true (terpakai).
    let listener = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let port = listener.local_addr().unwrap().port();
    assert!(probe_host_port(port), "port yang sedang di-bind harus terdeteksi terpakai");
}

#[test]
fn test_probe_host_port_free_after_release() {
    // Bind lalu drop listener → port kembali bebas → probe false.
    let port = {
        let l = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
        l.local_addr().unwrap().port()
    };
    assert!(!probe_host_port(port), "port yang sudah dilepas harus terdeteksi bebas");
}

#[test]
fn test_load_services_shape() {
    let json = include_str!("../../../../assets/services/services.json");
    let defs: Vec<ServiceDef> = serde_json::from_str(json).expect("services.json harus valid");

    assert_eq!(defs.len(), 8, "harus ada 8 service (SQL Server dihapus di v1.7)");

    let core_count = defs.iter().filter(|d| d.category == "core").count();
    let additional_count = defs.iter().filter(|d| d.category == "additional").count();
    assert_eq!(core_count, 4, "harus ada 4 core service");
    assert_eq!(additional_count, 4, "harus ada 4 additional service");

    for def in &defs {
        assert!(
            def.container_name.starts_with("servel_"),
            "containerName '{}' harus prefix servel_",
            def.container_name
        );
    }
}
