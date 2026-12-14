use super::{Serialize, SiteState};

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Action {
    Start,
    Stop,
    Restart,
    Status,
    /// Service: start `target` (id dipisah spasi; kosong = pilihan tersimpan).
    Up,
    /// Service: stop `target` (kosong = semua).
    Down,
    /// Service: daftar status.
    Services,
    /// Service: daftar yang tersedia beserta image dan port (`kova list`).
    Catalog,
    /// Tampilkan jendela utama. Dikirim oleh Kova yang dibuka kedua kali,
    /// supaya hanya ada satu Kova yang berjalan.
    Show,
    /// Buka link `kova://` (diteruskan oleh Kova yang dijalankan OS saat
    /// link di browser diklik). Lihat `deeplink.rs`.
    OpenUrl,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Request {
    pub action: Action,
    /// Nama atau id project; kosong hanya untuk `status` dan aksi service.
    pub target: String,
    /// Balasan teks, bukan JSON.
    pub plain: bool,
}

#[derive(Serialize, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ProjectStatus {
    pub name: String,
    pub state: SiteState,
    pub port: u16,
    pub exit_code: Option<i32>,
}

#[derive(Serialize, Debug)]
pub struct Response {
    pub ok: bool,
    pub message: String,
    pub projects: Vec<ProjectStatus>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub services: Vec<ServiceRow>,
}

#[derive(Serialize, Debug, PartialEq)]
pub struct ServiceRow {
    pub id: String,
    pub state: String,
    /// Hanya terisi untuk `list`: image dan pemetaan port `host->container`.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub image: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub ports: String,
}

impl Response {
    pub(super) fn fail(message: String) -> Self {
        Response { ok: false, message, projects: Vec::new(), services: Vec::new() }
    }
}

fn one_line(s: &str) -> String {
    s.replace(['\n', '\r', '\t'], " ")
}

/// Balasan untuk klien shell: baris 1 `ok` atau `error`, baris 2 pesan (boleh
/// kosong), lalu satu baris per entri dengan kolom dipisah tab:
/// `project<TAB>nama<TAB>status<TAB>url`, `service<TAB>id<TAB>status`, atau
/// untuk `list`: `catalog<TAB>id<TAB>image<TAB>port`.
pub fn to_plain(r: &Response) -> String {
    let mut out = format!("{}\n{}\n", if r.ok { "ok" } else { "error" }, one_line(&r.message));
    for p in &r.projects {
        let state = serde_json::to_value(p.state).ok().and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default();
        let state = match p.exit_code {
            Some(code) if state == "exited" => format!("exited ({})", code),
            _ => state,
        };
        let url = if p.port > 0 { format!("http://localhost:{}", p.port) } else { String::new() };
        out.push_str(&format!("project\t{}\t{}\t{}\n", one_line(&p.name), state, url));
    }
    for s in &r.services {
        if !s.image.is_empty() {
            out.push_str(&format!("catalog\t{}\t{}\t{}\n", one_line(&s.id), one_line(&s.image), one_line(&s.ports)));
            continue;
        }
        out.push_str(&format!("service\t{}\t{}\n", one_line(&s.id), one_line(&s.state)));
    }
    out
}

/// Bandingkan tanpa berhenti di byte pertama yang beda, supaya lama
/// perbandingan tidak membocorkan isi token.
fn same_token(a: &str, b: &str) -> bool {
    a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

/// `<token> <aksi> [target...]`. Target boleh berisi spasi.
pub fn parse_request(line: &str, token: &str) -> Result<Request, String> {
    let line = line.trim();
    let (given, rest) = line.split_once(' ').unwrap_or((line, ""));
    if !same_token(given, token) {
        return Err("token does not match".to_string());
    }
    let rest = rest.trim();
    let (plain, rest) = match rest.split_once(' ') {
        Some(("plain", more)) => (true, more.trim()),
        _ if rest == "plain" => (true, ""),
        _ => (false, rest),
    };
    let (verb, target) = rest.split_once(' ').unwrap_or((rest, ""));
    let action = match verb {
        "start" => Action::Start,
        "stop" => Action::Stop,
        "restart" => Action::Restart,
        "status" => Action::Status,
        "up" => Action::Up,
        "down" => Action::Down,
        "services" => Action::Services,
        "list" => Action::Catalog,
        "show" => Action::Show,
        "open-url" => Action::OpenUrl,
        other => return Err(format!("unknown action: {}", other)),
    };
    let target = target.trim().to_string();
    let needs_project = matches!(action, Action::Start | Action::Stop | Action::Restart);
    if needs_project && target.is_empty() {
        return Err("project name is missing".to_string());
    }
    Ok(Request { action, target, plain })
}
