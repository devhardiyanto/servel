#[test]
fn compose_ps_both_formats() {
    let lines = r#"{"Service":"worker","State":"running","Publishers":[]}
{"Service":"api","State":"running","Publishers":[{"PublishedPort":8080},{"PublishedPort":8080},{"PublishedPort":0}]}"#;
    let l = super::parse_compose_ps(lines);
    assert_eq!(l[0].service, "api");
    assert_eq!(l[0].ports, vec![8080]);
    assert_eq!(l[1].state, "running");
    let arr = r#"[{"Service":"db","State":"exited","Publishers":null}]"#;
    assert_eq!(super::parse_compose_ps(arr)[0].state, "exited");
    assert!(super::parse_compose_ps("").is_empty());
}

use super::*;

fn site(dir: &Path, mode: RunMode) -> Project {
    Project {
        id: "p".into(),
        name: "Go Search API".into(),
        path: dir.display().to_string(),
        port: 8080,
        run_mode: mode,
        container: Some(ContainerSpec { container_port: 9000, join_services: true, ..Default::default() }),
        ..Default::default()
    }
}

#[test]
fn expose_port_from_dockerfile() {
    assert_eq!(dockerfile_expose("FROM golang:1.23\nexpose 8080/tcp 9000\n"), Some(8080));
    assert_eq!(dockerfile_expose("FROM node\nEXPOSE $PORT 3000\n"), Some(3000));
    assert_eq!(dockerfile_expose("FROM node\n# EXPOSE 80\nCMD npm start\n"), None);
    assert_eq!(dockerfile_expose("FROM alpine\n"), None);
}

#[test]
fn dockerfile_steps() {
    let dir = std::env::temp_dir().join("kova-container-test a&b");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("Dockerfile"), "FROM scratch").unwrap();
    let (st, cl) = steps(&site(&dir, RunMode::Dockerfile), RuntimeKind::Docker, &["APP_ENV".into()]).unwrap();
    assert_eq!(st[0], ["docker", "rm", "-f", "kova-go-search-api-p"]);
    assert_eq!(&st[1][..4], ["docker", "build", "-t", "kova/go-search-api-p"]);
    assert_eq!(st[1].last().unwrap(), &dir.display().to_string());
    assert!(st[2].windows(2).any(|w| w == ["--network", SERVICES_NETWORK]));
    assert!(st[2].windows(2).any(|w| w == ["-p", "127.0.0.1:8080:9000"]));
    assert!(st[2].windows(2).any(|w| w == ["-e", "APP_ENV"]));
    assert_eq!(cl, Cleanup::Remove { engine: "docker", name: "kova-go-search-api-p".into() });
    let (w, _) = steps(&site(&dir, RunMode::Dockerfile), RuntimeKind::Wslc, &[]).unwrap();
    assert_eq!(w[0][1], "remove");
    assert!(!w[2].contains(&"--network".to_string()), "WSL containers has no shared network");
    let ps = ps_script(&st, true);
    assert!(ps.contains("'kova-container-test a&b'") || ps.contains("a&b"));
    assert!(ps.contains("if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }"));
    let sh = sh_script(&st, true);
    assert!(sh.contains("|| exit $?"));
    assert!(steps(&site(&dir.join("missing"), RunMode::Dockerfile), RuntimeKind::Docker, &[]).is_err());
}

#[test]
fn compose_needs_docker_and_scales_skipped_services() {
    let dir = std::env::temp_dir().join("kova-compose-test");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("compose.yaml"), "services: {}").unwrap();
    let mut s = site(&dir, RunMode::Compose);
    s.container.as_mut().unwrap().skip_compose_services = vec!["elasticsearch".into(), "bad name".into()];
    assert!(steps(&s, RuntimeKind::Wslc, &[]).is_err());
    let (st, cl) = steps(&s, RuntimeKind::Docker, &[]).unwrap();
    assert!(st[0].windows(2).any(|w| w == ["--scale", "elasticsearch=0"]));
    assert!(!st[0].iter().any(|a| a.contains("bad name")));
    let Cleanup::ComposeDown { args } = cl else { panic!() };
    assert_eq!(args.last().unwrap(), "down");
    assert_eq!(slug("Go Search API!"), "go-search-api");
    let y = "name: x\nservices:\n  api:\n    build: .\n    ports: [\"8080:8080\"]\n  worker:\n    image: w\n  # comment\n  elasticsearch:\n    image: es\nvolumes:\n  data:\n";
    assert_eq!(compose_services(y), vec!["api", "worker", "elasticsearch"]);
}

#[test]
fn build_step_is_timed_in_both_scripts() {
    let st = vec![
        vec!["docker".to_string(), "rm".into(), "-f".into(), "kova-x".into()],
        vec!["docker".to_string(), "build".into(), "-t".into(), "kova/x".into(), ".".into()],
        vec!["docker".to_string(), "run".into(), "kova/x".into()],
    ];
    let sh = sh_script(&st, true);
    assert!(sh.contains("kova_build=$(date +%s)\n'docker' 'build'"));
    assert!(sh.contains("printf 'Image built in %s s\\n' $(( $(date +%s) - kova_build ))"));
    assert_eq!(sh.matches(BUILT_MARK).count(), 1, "only the build step is timed");
    let ps = ps_script(&st, true);
    assert!(ps.contains("$kovaBuild = [Diagnostics.Stopwatch]::StartNew()"));
    assert!(ps.contains("Write-Output (\"Image built in {0} s\" -f [math]::Round($kovaBuild.Elapsed.TotalSeconds))"));
    // Marker dicetak setelah cek kode keluar, jadi build gagal tidak mencetaknya.
    let build_at = ps.find("'build'").unwrap();
    let exit_at = ps[build_at..].find("exit $LASTEXITCODE").unwrap() + build_at;
    assert!(ps.find(BUILT_MARK).unwrap() > exit_at);
}

#[test]
fn compose_ports_short_long_and_inline() {
    let y = r#"services:
  api:
    build: .
    ports:
      - "${PORT:-8080}:8080"
      - 127.0.0.1:9229:9229/tcp
  worker:
    image: w
    ports: ["9000", "8081:81"]
  web:
    ports:
    - target: 80
      published: "3000"
      protocol: tcp
    - target: 443
  es:
    image: es
    environment:
      - "A=1:2"
volumes:
  data:
"#;
    let p = compose_ports(y);
    let want = |s: &str, h: Option<u16>, f: bool, c: u16| ComposePort { service: s.into(), host: h, follows_project_port: f, container: c };
    assert_eq!(
        p,
        vec![
            want("api", Some(8080), true, 8080),
            want("api", Some(9229), false, 9229),
            want("worker", None, false, 9000),
            want("worker", Some(8081), false, 81),
            want("web", Some(3000), false, 80),
            want("web", None, false, 443),
        ]
    );
    assert_eq!(compose_ports("services:\n  db:\n    ports:\n      - \"$API_PORT:5432\"\n")[0].host, None);
    assert!(compose_ports("name: x\n").is_empty());
}

#[test]
fn port_override_only_when_compose_does_not_publish_the_project_port() {
    let y = "services:\n  api:\n    ports:\n      - \"8080:8080\"\n  worker:\n    ports:\n      - \"${PORT}:3000\"\n  queue:\n    image: q\n";
    let p = compose_ports(y);
    assert!(!port_publish_needed(&p, "api", 8080));
    assert!(port_publish_needed(&p, "api", 8001));
    assert!(!port_publish_needed(&p, "worker", 8001), "${{PORT}} follows the project port");
    assert!(port_publish_needed(&p, "queue", 8001));
    assert_eq!(answer_container_port(&p, "api", 0, 8001), 8080);
    assert_eq!(answer_container_port(&p, "api", 9000, 8001), 9000);
    assert_eq!(answer_container_port(&p, "queue", 0, 8001), 8001);
    assert_eq!(port_override("api", 8001, 8080), "services:\n  api:\n    ports:\n      - \"127.0.0.1:8001:8080\"\n");
}

#[test]
fn compose_steps_add_port_override_for_the_answering_service() {
    let dir = std::env::temp_dir().join("kova-compose-port-test");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("compose.yaml"), "services:\n  api:\n    build: .\n    ports:\n      - \"9000:3000\"\n").unwrap();
    let mut s = site(&dir, RunMode::Compose);
    s.id = "portcase".into();
    s.container = Some(ContainerSpec { compose_service: "api".into(), join_services: false, ..Default::default() });
    let (st, _) = steps(&s, RuntimeKind::Docker, &[]).unwrap();
    let files: Vec<&String> = st[0].windows(2).filter(|w| w[0] == "-f").map(|w| &w[1]).collect();
    assert_eq!(files.len(), 2);
    let body = std::fs::read_to_string(files[1]).unwrap();
    assert!(body.contains("127.0.0.1:8080:3000"), "{body}");
    // Compose sudah memetakan port project: tidak ada override.
    s.port = 9000;
    let (st, _) = steps(&s, RuntimeKind::Docker, &[]).unwrap();
    assert_eq!(st[0].iter().filter(|a| *a == "-f").count(), 1);
}

#[test]
fn image_list_docker_and_tolerant_shapes() {
    let docker = r#"{"Containers":"N/A","CreatedAt":"2026-12-06 11:02:31 +0700 WIB","CreatedSince":"2 minutes ago","ID":"abc","Repository":"kova/go-search-api-p","Size":"24.1MB","Tag":"latest"}
{"CreatedAt":"2026-12-01 09:00:00 +0700 WIB","Repository":"golang","Size":"800MB","Tag":"1.23"}"#;
    let i = parse_image_list(docker, "kova/go-search-api-p").unwrap();
    assert_eq!(i.created.as_deref(), Some("2026-12-06 11:02"));
    assert_eq!(i.size_bytes, Some(24_100_000));
    assert_eq!(i.created_since.as_deref(), Some("2 minutes ago"));
    // Ukuran 0 atau tidak ada = tidak dilaporkan; nama dengan tag juga cocok.
    let other = r#"[{"Name":"kova/go-search-api-p:latest","Size":"0B","Created":"2026-12-06T11:02:31Z"}]"#;
    let j = parse_image_list(other, "kova/go-search-api-p").unwrap();
    assert_eq!(j.size_bytes, None);
    assert_eq!(j.created.as_deref(), Some("2026-12-06 11:02"));
    let num = r#"{"Image":"localhost/kova/x","SizeBytes":1048576}"#;
    assert_eq!(parse_image_list(num, "kova/x").unwrap().size_bytes, Some(1_048_576));
    assert!(parse_image_list(docker, "kova/missing").is_none());
    assert!(parse_image_list("", "kova/x").is_none());
    assert_eq!(parse_size("3.5MiB"), Some(3_670_016));
    assert_eq!(parse_size("512kB"), Some(512_000));
    assert_eq!(parse_size("n/a"), None);
}
