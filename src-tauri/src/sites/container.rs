//! Project mode container (Run with: Dockerfile / Compose).
//!
//! Kova menulis script sementara (PowerShell di Windows, sh di tempat lain)
//! yang menjalankan langkah engine satu per satu, lalu menjalankannya sebagai
//! proses project biasa: log, status, Stop, dan restart memakai mesin yang
//! sama dengan mode Command. Setiap argumen dikutip sendiri-sendiri; nilai
//! ENV tidak pernah ditulis ke script, hanya namanya (`-e NAMA`), karena engine
//! membaca nilainya dari environment proses yang dipasang Kova.
//!
//! Setelah proses selesai (Stop atau berhenti sendiri) container dihapus
//! (`rm -f` / `compose down`), supaya Start berikutnya tidak bentrok nama/port.

use std::path::{Path, PathBuf};

use crate::commands::config::{Project, RunMode};
#[cfg(test)]
use crate::commands::config::ContainerSpec;
use crate::open_in::{ps_quote, sh_quote};
use crate::runtime::RuntimeKind;

/// Network service Kova di Docker (lihat `commands::compose`).
pub const SERVICES_NETWORK: &str = "servel_default";

/// Langkah pembersihan setelah proses project selesai.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Cleanup {
    Remove { engine: &'static str, name: String },
    ComposeDown { args: Vec<String> },
}

#[derive(Debug, Clone)]
pub struct Plan {
    pub program: String,
    pub args: Vec<String>,
    /// Ringkasan untuk log (`$ …`).
    pub summary: String,
    pub cleanup: Cleanup,
}

/// Nama aman untuk image/container: huruf kecil, angka, `-`.
pub fn slug(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
        } else if !out.ends_with('-') && !out.is_empty() {
            out.push('-');
        }
    }
    let t = out.trim_matches('-').chars().take(40).collect::<String>();
    if t.is_empty() { "project".into() } else { t }
}

fn engine_bin(kind: RuntimeKind) -> &'static str {
    match kind {
        RuntimeKind::Docker => "docker",
        RuntimeKind::Wslc => "wslc",
    }
}

/// Langkah-langkah (argv per langkah). Langkah pertama boleh gagal (bersih-bersih).
pub fn steps(site: &Project, kind: RuntimeKind, env_names: &[String]) -> Result<(Vec<Vec<String>>, Cleanup), String> {
    let spec = site.container.clone().unwrap_or_default();
    let base = instance_slug(site);
    let name = format!("kova-{base}");
    let bin = engine_bin(kind);
    let owned = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<String>>();
    match site.run_mode {
        RunMode::Command => Err("this project runs a command, not a container".into()),
        RunMode::Dockerfile => {
            let image = format!("kova/{base}");
            let dockerfile = if spec.dockerfile.trim().is_empty() { "Dockerfile".to_string() } else { spec.dockerfile.trim().to_string() };
            if !Path::new(&site.path).join(&dockerfile).is_file() {
                return Err(format!("{} was not found in the project folder", dockerfile));
            }
            let cport = if spec.container_port == 0 { site.port } else { spec.container_port };
            let rm = match kind {
                RuntimeKind::Docker => owned(&[bin, "rm", "-f", &name]),
                RuntimeKind::Wslc => owned(&[bin, "remove", "-f", &name]),
            };
            let mut build = owned(&[bin, "build", "-t", &image]);
            if dockerfile != "Dockerfile" {
                build.push("-f".into());
                build.push(Path::new(&site.path).join(&dockerfile).display().to_string());
            }
            build.push(site.path.clone());
            let mut run = owned(&[bin, "run", "--rm", "--name", &name]);
            if kind == RuntimeKind::Docker && spec.join_services {
                run.push("--network".into());
                run.push(SERVICES_NETWORK.into());
            }
            run.push("-p".into());
            run.push(format!("127.0.0.1:{}:{}", site.port, cport));
            for n in env_names {
                run.push("-e".into());
                run.push(n.clone());
            }
            run.push(image);
            Ok((vec![rm, build, run], Cleanup::Remove { engine: bin, name }))
        }
        RunMode::Compose => {
            if kind != RuntimeKind::Docker {
                return Err("Compose needs the Docker engine; WSL containers has no compose yet. Switch the engine in Settings, or use Run with: Dockerfile.".into());
            }
            let file = if spec.compose_file.trim().is_empty() { default_compose_file(&site.path) } else { spec.compose_file.trim().to_string() };
            if !Path::new(&site.path).join(&file).is_file() {
                return Err(format!("{} was not found in the project folder", file));
            }
            let mut base = owned(&[bin, "compose", "-f"]);
            base.push(Path::new(&site.path).join(&file).display().to_string());
            if spec.join_services {
                base.push("-f".into());
                base.push(join_override()?.display().to_string());
            }
            // Canvas K6: service yang menjawab di port project. Bila compose
            // belum memetakan port project ke service itu, Kova menambahkannya.
            let svc = spec.compose_service.trim();
            if valid_service_name(svc) {
                let yaml = std::fs::read_to_string(Path::new(&site.path).join(&file)).unwrap_or_default();
                let ports = compose_ports(&yaml);
                if port_publish_needed(&ports, svc, site.port) {
                    let cport = answer_container_port(&ports, svc, spec.container_port, site.port);
                    let p = crate::commands::compose::private_dir().join(format!("compose-port-{}.yaml", instance_slug(site)));
                    crate::commands::compose::write_private(&p, &port_override(svc, site.port, cport))?;
                    base.push("-f".into());
                    base.push(p.display().to_string());
                }
            }
            base.push("-p".into());
            base.push(name.clone());
            let mut up = base.clone();
            up.extend(owned(&["up", "--build"]));
            for s in spec.skip_compose_services.iter().filter(|s| valid_service_name(s)) {
                up.push("--scale".into());
                up.push(format!("{}=0", s));
            }
            let mut down: Vec<String> = base[1..].to_vec();
            down.push("down".into());
            Ok((vec![up], Cleanup::ComposeDown { args: down }))
        }
    }
}

fn valid_service_name(s: &str) -> bool {
    !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
}

/// `compose.yaml`, `compose.yml`, `docker-compose.yml`, `docker-compose.yaml`.
pub fn default_compose_file(dir: &str) -> String {
    for f in ["compose.yaml", "compose.yml", "docker-compose.yml", "docker-compose.yaml"] {
        if Path::new(dir).join(f).is_file() {
            return f.to_string();
        }
    }
    "compose.yaml".into()
}

/// Slug nama ditambah 8 karakter id project, supaya dua project bernama mirip
/// ("Acme API" dan "acme-api") tidak berbagi container, image, atau project compose.
pub fn instance_slug(site: &Project) -> String {
    let short: String = site.id.chars().filter(|c| c.is_ascii_alphanumeric()).take(8).collect::<String>().to_lowercase();
    if short.is_empty() { slug(&site.name) } else { format!("{}-{short}", slug(&site.name)) }
}

/// Override compose: network default project = network service Kova.
fn join_override() -> Result<PathBuf, String> {
    let p = crate::commands::compose::private_dir().join("compose-join.yaml");
    let body = format!("networks:\n  default:\n    name: {}\n    external: true\n", SERVICES_NETWORK);
    crate::commands::compose::write_private(&p, &body)?;
    Ok(p)
}

/// Baris log setelah build selesai: `Image built in 38 s` (canvas K3).
pub const BUILT_MARK: &str = "Image built in";

/// Langkah `<engine> build …`: lamanya diukur script dan dicetak sesudahnya.
fn is_build_step(st: &[String]) -> bool {
    st.get(1).is_some_and(|a| a == "build")
}

/// Script PowerShell: tiap langkah dicetak lalu dijalankan; berhenti di kode
/// keluar pertama yang bukan 0 (kecuali langkah bersih-bersih).
pub fn ps_script(steps: &[Vec<String>], first_may_fail: bool) -> String {
    let mut out = String::from("Remove-Item -LiteralPath $PSCommandPath -ErrorAction SilentlyContinue\n");
    for (i, st) in steps.iter().enumerate() {
        let quoted: Vec<String> = st.iter().map(|a| ps_quote(a)).collect();
        if i == 0 && first_may_fail {
            out.push_str(&format!("& {} *> $null\n", quoted.join(" ")));
            continue;
        }
        out.push_str(&format!("Write-Output {}\n", ps_quote(&format!("$ {}", st.join(" ")))));
        let timed = is_build_step(st);
        if timed {
            out.push_str("$kovaBuild = [Diagnostics.Stopwatch]::StartNew()\n");
        }
        out.push_str(&format!("& {}\n", quoted.join(" ")));
        out.push_str("if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }\n");
        if timed {
            out.push_str(&format!("Write-Output (\"{} {{0}} s\" -f [math]::Round($kovaBuild.Elapsed.TotalSeconds))\n", BUILT_MARK));
        }
    }
    out.push_str("exit 0\n");
    out
}

pub fn sh_script(steps: &[Vec<String>], first_may_fail: bool) -> String {
    let mut out = String::from("#!/bin/sh\nrm -f -- \"$0\"\n");
    for (i, st) in steps.iter().enumerate() {
        let quoted: Vec<String> = st.iter().map(|a| sh_quote(a)).collect();
        if i == 0 && first_may_fail {
            out.push_str(&format!("{} >/dev/null 2>&1\n", quoted.join(" ")));
            continue;
        }
        out.push_str(&format!("printf '%s\\n' {}\n", sh_quote(&format!("$ {}", st.join(" ")))));
        let timed = is_build_step(st);
        if timed {
            out.push_str("kova_build=$(date +%s)\n");
        }
        out.push_str(&format!("{} || exit $?\n", quoted.join(" ")));
        if timed {
            out.push_str(&format!("printf '{} %s s\\n' $(( $(date +%s) - kova_build ))\n", BUILT_MARK));
        }
    }
    out
}

/// Rencana lengkap: tulis script, kembalikan program + argumen untuk proses project.
pub fn plan(site: &Project, kind: RuntimeKind, env_names: &[String]) -> Result<Plan, String> {
    let (steps, cleanup) = steps(site, kind, env_names)?;
    let first_may_fail = site.run_mode == RunMode::Dockerfile;
    let summary = steps.iter().skip(usize::from(first_may_fail)).map(|s| s.join(" ")).collect::<Vec<_>>().join(" && ");
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    if cfg!(windows) {
        let path = std::env::temp_dir().join(format!("kova-run-{}.ps1", nanos));
        std::fs::write(&path, ps_script(&steps, first_may_fail)).map_err(|e| format!("could not write the run script: {}", e))?;
        Ok(Plan {
            program: "powershell.exe".into(),
            args: vec!["-NoProfile".into(), "-NonInteractive".into(), "-ExecutionPolicy".into(), "Bypass".into(), "-File".into(), path.display().to_string()],
            summary,
            cleanup,
        })
    } else {
        let path = std::env::temp_dir().join(format!("kova-run-{}.sh", nanos));
        std::fs::write(&path, sh_script(&steps, first_may_fail)).map_err(|e| format!("could not write the run script: {}", e))?;
        Ok(Plan { program: "sh".into(), args: vec![path.display().to_string()], summary, cleanup })
    }
}

/// Jalankan pembersihan (diabaikan bila gagal: container mungkin sudah hilang).
pub async fn cleanup(c: &Cleanup) {
    use crate::commands::util::silent_command;
    match c {
        Cleanup::Remove { engine, name } => {
            let sub = if *engine == "wslc" { "remove" } else { "rm" };
            let _ = silent_command(engine).args([sub, "-f", name]).output().await;
        }
        Cleanup::ComposeDown { args } => {
            let _ = silent_command("docker").args(args).output().await;
        }
    }
}

/// Isi folder yang relevan untuk Project settings › Run with.
#[derive(serde::Serialize, Debug, Clone, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ContainerInfo {
    pub dockerfile: bool,
    pub compose_file: Option<String>,
    pub compose_services: Vec<String>,
    /// Pemetaan `ports:` per service, untuk "Service that answers on the port".
    pub compose_ports: Vec<ComposePort>,
    /// Port pertama dari `EXPOSE` di Dockerfile, untuk "Port in the container".
    pub expose_port: Option<u16>,
}

/// Port pertama di baris `EXPOSE` (mis. `EXPOSE 8080/tcp 9000` → 8080).
/// Variabel (`EXPOSE $PORT`) dilewati karena nilainya baru ada saat build.
pub fn dockerfile_expose(text: &str) -> Option<u16> {
    text.lines().find_map(|l| {
        let t = l.trim();
        let (kw, rest) = t.split_once(char::is_whitespace)?;
        if !kw.eq_ignore_ascii_case("EXPOSE") {
            return None;
        }
        rest.split_whitespace().find_map(|p| p.split('/').next()?.parse::<u16>().ok().filter(|n| *n > 0))
    })
}

/// Nama service tingkat atas di compose (`services:` lalu kunci berindentasi
/// satu tingkat). Cukup untuk menampilkan pilihan; bukan parser YAML lengkap.
pub fn compose_services(yaml: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut inside = false;
    let mut indent: Option<usize> = None;
    for line in yaml.lines() {
        let t = line.trim_end();
        if t.trim().is_empty() || t.trim_start().starts_with('#') {
            continue;
        }
        let lead = t.len() - t.trim_start().len();
        if lead == 0 {
            inside = t.starts_with("services:");
            indent = None;
            continue;
        }
        if !inside {
            continue;
        }
        let ind = *indent.get_or_insert(lead);
        if lead == ind {
            if let Some(name) = t.trim().strip_suffix(':') {
                let name = name.trim_matches(|c| c == '"' || c == '\'');
                if valid_service_name(name) {
                    out.push(name.to_string());
                }
            }
        }
    }
    out
}

/// Satu pemetaan `ports:` di compose (canvas K6).
#[derive(serde::Serialize, Debug, Clone, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ComposePort {
    pub service: String,
    /// Port di PC. `None` = dipilih acak oleh engine, atau tidak bisa dibaca.
    pub host: Option<u16>,
    /// Port di PC ditulis `${PORT}`: Kova mengisi PORT dengan port project.
    pub follows_project_port: bool,
    pub container: u16,
}

fn unquote(s: &str) -> &str {
    s.trim().trim_matches(|c| c == '"' || c == '\'')
}

/// Nilai port: angka, atau variabel (`$PORT`, `${PORT}`, `${API_PORT:-8080}`).
/// Hasil: (angka bila diketahui, apakah variabelnya PORT).
fn port_value(raw: &str) -> (Option<u16>, bool) {
    let v = unquote(raw);
    if let Some(var) = v.strip_prefix('$') {
        let inner = var.strip_prefix('{').and_then(|x| x.strip_suffix('}')).unwrap_or(var);
        let (name, default) = match inner.split_once(":-").or_else(|| inner.split_once('-')) {
            Some((n, d)) => (n, Some(d)),
            None => (inner, None),
        };
        return (default.and_then(|d| d.trim().parse().ok()).filter(|n| *n > 0), name == "PORT");
    }
    (v.parse().ok().filter(|n| *n > 0), false)
}

/// Pecah di `:` yang tidak berada di dalam `${…}`.
fn split_colons(s: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let (mut depth, mut start) = (0usize, 0usize);
    for (i, c) in s.char_indices() {
        match c {
            '{' => depth += 1,
            '}' => depth = depth.saturating_sub(1),
            ':' if depth == 0 => {
                parts.push(&s[start..i]);
                start = i + 1;
            }
            _ => {}
        }
    }
    parts.push(&s[start..]);
    parts
}

/// Sintaks pendek: `"8080"`, `8080:80`, `127.0.0.1:8080:80/tcp`, `${PORT:-8080}:8080`.
fn short_port(service: &str, raw: &str) -> Option<ComposePort> {
    let mut v = unquote(raw);
    if let Some((left, proto)) = v.rsplit_once('/') {
        if matches!(proto, "tcp" | "udp" | "sctp") {
            v = left;
        }
    }
    let parts = split_colons(v);
    let (host, cont) = match parts.as_slice() {
        [c] => (None, *c),
        [h, c] => (Some(*h), *c),
        [_, h, c] => (Some(*h), *c),
        _ => return None,
    };
    let container = port_value(cont).0?;
    let (host, follows) = host.filter(|h| !h.trim().is_empty()).map(port_value).unwrap_or((None, false));
    Some(ComposePort { service: service.to_string(), host, follows_project_port: follows, container })
}

/// Sintaks panjang (`- target: 80` lalu `published: "8080"`).
fn long_port(service: &str, target: Option<&str>, published: Option<&str>) -> Option<ComposePort> {
    let container = port_value(target?).0?;
    let (host, follows) = published.map(port_value).unwrap_or((None, false));
    Some(ComposePort { service: service.to_string(), host, follows_project_port: follows, container })
}

/// Kunci YAML biasa (`target: 80`), bukan port pendek (`8080:80`).
fn yaml_key(item: &str) -> Option<(&str, &str)> {
    let (k, v) = item.split_once(':')?;
    let k = k.trim();
    (!k.is_empty() && k.chars().all(|c| c.is_ascii_alphabetic() || c == '_')).then_some((k, v.trim()))
}

/// Item sintaks panjang yang sedang dibaca: indent tanda `-`, target, published.
type LongItem = (usize, Option<String>, Option<String>);

fn set_long(e: &mut LongItem, k: &str, v: &str) {
    match k {
        "target" => e.1 = Some(v.to_string()),
        "published" => e.2 = Some(v.to_string()),
        _ => {}
    }
}

fn flush_long(long: &mut Option<LongItem>, current: &Option<String>, out: &mut Vec<ComposePort>) {
    if let (Some((_, t, p)), Some(svc)) = (long.take(), current) {
        out.extend(long_port(svc, t.as_deref(), p.as_deref()));
    }
}

/// `ports:` tiap service compose. Seperti `compose_services`, ini pembaca
/// baris sederhana untuk tampilan dan pemetaan port, bukan parser YAML lengkap.
pub fn compose_ports(yaml: &str) -> Vec<ComposePort> {
    let mut out = Vec::new();
    let mut in_services = false;
    let mut svc_indent: Option<usize> = None;
    let mut current: Option<String> = None;
    let mut ports_indent: Option<usize> = None;
    let mut long: Option<LongItem> = None;
    for line in yaml.lines() {
        let t = line.trim_end();
        let body = t.trim_start();
        if body.is_empty() || body.starts_with('#') {
            continue;
        }
        let lead = t.len() - body.len();
        if long.as_ref().is_some_and(|(ind, ..)| lead <= *ind) {
            flush_long(&mut long, &current, &mut out);
        }
        if lead == 0 {
            in_services = body.starts_with("services:");
            svc_indent = None;
            current = None;
            ports_indent = None;
            continue;
        }
        if !in_services {
            continue;
        }
        let si = *svc_indent.get_or_insert(lead);
        if lead <= si {
            current = body.strip_suffix(':').map(unquote).filter(|n| valid_service_name(n)).map(str::to_string);
            ports_indent = None;
            continue;
        }
        let Some(svc) = current.clone() else { continue };
        if let Some(pi) = ports_indent {
            if lead > pi || (lead == pi && body.starts_with('-')) {
                if let Some(item) = body.strip_prefix('-') {
                    let item = item.trim();
                    match yaml_key(item) {
                        Some((k, v)) => {
                            let mut e: LongItem = (lead, None, None);
                            set_long(&mut e, k, v);
                            long = Some(e);
                        }
                        None => out.extend(short_port(&svc, item)),
                    }
                } else if let (Some(e), Some((k, v))) = (long.as_mut(), yaml_key(body)) {
                    set_long(e, k, v);
                }
                continue;
            }
            ports_indent = None;
        }
        if let Some(rest) = body.strip_prefix("ports:") {
            let rest = rest.trim();
            if let Some(inline) = rest.strip_prefix('[').and_then(|r| r.split(']').next()) {
                out.extend(inline.split(',').filter(|x| !x.trim().is_empty()).filter_map(|x| short_port(&svc, x)));
            } else if rest.is_empty() {
                ports_indent = Some(lead);
            }
        }
    }
    flush_long(&mut long, &current, &mut out);
    out
}

/// Service terpilih belum dipetakan ke port project (angka sama, atau `${PORT}`).
pub fn port_publish_needed(ports: &[ComposePort], service: &str, site_port: u16) -> bool {
    !ports.iter().any(|p| p.service == service && (p.follows_project_port || p.host == Some(site_port)))
}

/// Port di dalam container untuk pemetaan Kova: isian user, lalu port pertama
/// service itu di compose, lalu port project.
pub fn answer_container_port(ports: &[ComposePort], service: &str, configured: u16, site_port: u16) -> u16 {
    if configured != 0 {
        return configured;
    }
    ports.iter().find(|p| p.service == service).map(|p| p.container).unwrap_or(site_port)
}

/// Override compose yang memetakan `127.0.0.1:<port>` ke service terpilih.
pub fn port_override(service: &str, port: u16, cport: u16) -> String {
    format!("services:\n  {service}:\n    ports:\n      - \"127.0.0.1:{port}:{cport}\"\n")
}

/// File compose yang dipakai: isian user bila ada, selain itu nama baku.
fn compose_file_in(dir: &str, configured: Option<&str>) -> String {
    match configured.map(str::trim).filter(|f| !f.is_empty()) {
        Some(f) => f.to_string(),
        None => default_compose_file(dir),
    }
}

#[tauri::command]
pub fn project_container_info(path: String, compose_file: Option<String>) -> ContainerInfo {
    let dir = Path::new(&path);
    let file = compose_file_in(&path, compose_file.as_deref());
    let compose = dir.join(&file).is_file().then_some(file);
    let yaml = compose.as_ref().and_then(|f| std::fs::read_to_string(dir.join(f)).ok()).unwrap_or_default();
    let dockerfile = dir.join("Dockerfile");
    let expose_port = std::fs::read_to_string(&dockerfile).ok().and_then(|t| dockerfile_expose(&t));
    ContainerInfo {
        dockerfile: dockerfile.is_file(),
        compose_file: compose,
        compose_services: compose_services(&yaml),
        compose_ports: compose_ports(&yaml),
        expose_port,
    }
}

/// Image hasil build mode Dockerfile (canvas K3).
#[derive(serde::Serialize, Debug, Clone, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub struct ImageInfo {
    pub image: String,
    pub engine: String,
    /// Waktu image dibuat menurut engine, `YYYY-MM-DD HH:MM` (zona waktu PC).
    pub created: Option<String>,
    /// Bila engine hanya memberi waktu relatif, mis. "2 minutes ago".
    pub created_since: Option<String>,
    /// `None` bila engine tidak melaporkan ukuran (atau melaporkan 0).
    pub size_bytes: Option<u64>,
}

/// "24.1MB", "1.2GB", "512kB", "3.4MiB", "0B" → byte. Angka mentah juga diterima.
pub fn parse_size(raw: &str) -> Option<u64> {
    let t = raw.trim();
    let split = t.find(|c: char| !(c.is_ascii_digit() || c == '.')).unwrap_or(t.len());
    let (num, unit) = t.split_at(split);
    let n: f64 = num.parse().ok()?;
    let mult = match unit.trim().to_ascii_lowercase().as_str() {
        "" | "b" => 1.0,
        "kb" | "k" => 1e3,
        "mb" | "m" => 1e6,
        "gb" | "g" => 1e9,
        "kib" => 1024.0,
        "mib" => 1024.0 * 1024.0,
        "gib" => 1024.0 * 1024.0 * 1024.0,
        _ => return None,
    };
    Some((n * mult).round() as u64)
}

/// "2026-12-06 11:02:31 +0700 WIB" → "2026-12-06 11:02".
fn created_clock(raw: &str) -> Option<String> {
    let t = raw.trim();
    let b = t.as_bytes();
    let ok = b.len() >= 16
        && b[4] == b'-'
        && b[7] == b'-'
        && (b[10] == b' ' || b[10] == b'T')
        && b[13] == b':'
        && [0, 1, 2, 3, 5, 6, 8, 9, 11, 12, 14, 15].iter().all(|i| b[*i].is_ascii_digit());
    ok.then(|| format!("{} {}", &t[..10], &t[11..16]))
}

/// Bandingkan nama image tanpa tag `:latest` dan prefix registry lokal.
fn same_image(a: &str, b: &str) -> bool {
    let norm = |s: &str| {
        let s = s.trim().trim_start_matches("docker.io/").trim_start_matches("localhost/");
        s.strip_suffix(":latest").unwrap_or(s).to_string()
    };
    norm(a) == norm(b)
}

/// Keluaran `image list --format json` (satu objek per baris, atau array).
/// Docker: `Repository`, `Tag`, `CreatedAt`, `Size`; engine lain bisa memakai
/// `Name`/`Image` dan ukuran berupa angka.
pub fn parse_image_list(out: &str, image: &str) -> Option<ImageInfo> {
    let t = out.trim();
    let items: Vec<serde_json::Value> = if t.starts_with('[') {
        serde_json::from_str(t).unwrap_or_default()
    } else {
        t.lines().filter_map(|l| serde_json::from_str(l.trim()).ok()).collect()
    };
    let text = |v: &serde_json::Value, keys: &[&str]| keys.iter().find_map(|k| v.get(*k).and_then(|x| x.as_str()).map(str::to_string));
    let item = items.iter().find(|v| {
        let repo = text(v, &["Repository", "Name", "Image"]).unwrap_or_default();
        let tag = text(v, &["Tag"]).unwrap_or_default();
        same_image(&repo, image) || (!tag.is_empty() && same_image(&format!("{repo}:{tag}"), image))
    })?;
    let size_bytes = ["Size", "SizeBytes", "VirtualSize"]
        .iter()
        .find_map(|k| match item.get(*k)? {
            serde_json::Value::Number(n) => n.as_u64(),
            serde_json::Value::String(s) => parse_size(s),
            _ => None,
        })
        .filter(|n| *n > 0);
    let created = text(item, &["CreatedAt", "Created"]).as_deref().and_then(created_clock);
    let created_since = text(item, &["CreatedSince"]);
    Some(ImageInfo { image: image.to_string(), engine: String::new(), created, created_since, size_bytes })
}

async fn capture(bin: &str, args: &[&str]) -> Result<String, String> {
    let fut = crate::commands::util::silent_command(bin)
        .args(args)
        .kill_on_drop(true)
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .output();
    let out = tokio::time::timeout(std::time::Duration::from_secs(20), fut)
        .await
        .map_err(|_| format!("{bin} did not answer within 20 s"))?
        .map_err(|e| format!("could not run {bin}: {e}"))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(if err.is_empty() { format!("{bin} {} failed", args.join(" ")) } else { err });
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// Waktu build dan ukuran image project (mode Dockerfile), dari engine aktif.
#[tauri::command]
pub async fn project_image_info(app: tauri::AppHandle, project_id: String) -> Result<ImageInfo, String> {
    let cfg = crate::commands::config::load_config(&app)?;
    let site = cfg.projects.iter().find(|p| p.id == project_id).ok_or("project not found")?;
    if site.run_mode != RunMode::Dockerfile {
        return Err("this project does not build an image".into());
    }
    let image = format!("kova/{}", instance_slug(site));
    let bin = engine_bin(crate::runtime::ensure_resolved().await);
    // Docker dan wslc sama-sama mencoba `image list --format json`; `images`
    // sebagai cadangan bila engine belum punya subperintah image.
    let out = match capture(bin, &["image", "list", "--format", "json"]).await {
        Ok(o) => o,
        Err(first) => capture(bin, &["images", "--format", "json"]).await.map_err(|_| first)?,
    };
    let mut info = parse_image_list(&out, &image).ok_or_else(|| format!("{bin} does not list {image}"))?;
    info.engine = bin.to_string();
    Ok(info)
}

/// Satu container project compose (canvas K7).
#[derive(serde::Serialize, Debug, Clone, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ComposeContainer {
    pub service: String,
    pub state: String,
    /// Port di PC yang dipetakan ke container, bila ada.
    pub ports: Vec<u16>,
}

/// `docker compose ps --format json`: array JSON (Compose lama) atau satu objek per baris.
pub fn parse_compose_ps(out: &str) -> Vec<ComposeContainer> {
    let t = out.trim();
    let items: Vec<serde_json::Value> = if t.starts_with('[') {
        serde_json::from_str(t).unwrap_or_default()
    } else {
        t.lines().filter_map(|l| serde_json::from_str(l.trim()).ok()).collect()
    };
    let mut list: Vec<ComposeContainer> = items
        .iter()
        .filter_map(|v| {
            let service = v.get("Service")?.as_str()?.to_string();
            let state = v.get("State").and_then(|s| s.as_str()).unwrap_or("unknown").to_string();
            let mut ports: Vec<u16> = v
                .get("Publishers")
                .and_then(|p| p.as_array())
                .map(|a| a.iter().filter_map(|p| p.get("PublishedPort")?.as_u64()).filter(|n| *n > 0 && *n <= 65535).map(|n| n as u16).collect())
                .unwrap_or_default();
            ports.sort_unstable();
            ports.dedup();
            Some(ComposeContainer { service, state, ports })
        })
        .collect();
    list.sort_by(|a, b| a.service.cmp(&b.service));
    list
}

#[tauri::command]
pub async fn project_compose_ps(app: tauri::AppHandle, project_id: String) -> Result<Vec<ComposeContainer>, String> {
    let cfg = crate::commands::config::load_config(&app)?;
    let site = cfg.projects.iter().find(|p| p.id == project_id).ok_or("project not found")?;
    if site.run_mode != RunMode::Compose {
        return Ok(Vec::new());
    }
    let name = format!("kova-{}", instance_slug(site));
    let fut = crate::commands::util::silent_command("docker")
        .args(["compose", "-p", &name, "ps", "--all", "--format", "json"])
        .kill_on_drop(true)
        .stdout(std::process::Stdio::piped())
        .output();
    let out = tokio::time::timeout(std::time::Duration::from_secs(20), fut)
        .await
        .map_err(|_| "docker compose ps did not answer within 20 s".to_string())?
        .map_err(|e| format!("could not run docker: {e}"))?;
    Ok(parse_compose_ps(&String::from_utf8_lossy(&out.stdout)))
}

#[cfg(test)]
mod tests {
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
}
