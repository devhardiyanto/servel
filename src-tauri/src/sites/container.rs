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

mod compose;
mod inspect;

use compose::*;
use inspect::*;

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
mod tests;
