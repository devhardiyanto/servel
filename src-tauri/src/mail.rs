//! Mail per project (AV). Mailpit tetap satu service; Kova memberi dev server
//! dan proses pendamping project env `MAIL_*` yang mengarah ke Mailpit, dengan
//! username SMTP = penanda project. Mailpit (dengan `MP_TAGS_USERNAME`) memberi
//! tag dari username itu, dan tab Mail mencari pesan dengan `tag:<penanda>`.
//! File project (`.env`) tidak diubah; env di tab Environment tetap menang.
//!
//! Panggilan ke API Mailpit lewat Rust: CSP aplikasi tidak mengizinkan
//! localhost di `connect-src`. Klien HTTP sengaja kecil (HTTP/1.0, satu
//! request per koneksi), karena tujuannya hanya Mailpit di 127.0.0.1.

use crate::commands::util::LockExt;
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::Duration;

use serde::Serialize;
use serde_json::Value;
use tauri::{AppHandle, Manager, Runtime};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpStream;

use crate::commands::config::Project;

const HOST: &str = "127.0.0.1";
const TIMEOUT: Duration = Duration::from_secs(3);
/// Batas isi jawaban API yang dibaca (pesan besar dengan lampiran inline).
const MAX_BODY: usize = 16 * 1024 * 1024;
/// Password SMTP untuk Mailpit yang menerima kredensial apa pun.
const PASSWORD: &str = "kova";

/// Penanda project di Mailpit: slug nama + 8 karakter id (sama dengan container).
pub fn tag_for(site: &Project) -> String {
    crate::sites::container::instance_slug(site)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ports {
    pub smtp: u16,
    pub web: u16,
}

/// Port Mailpit di PC (dengan Services › Change port) dan status jalannya.
fn mailpit<R: Runtime>(app: &AppHandle<R>, defs: &[crate::commands::services::ServiceDef]) -> Option<(Ports, bool)> {
    let def = defs.iter().find(|d| d.id == "mailpit")?;
    let port = |c: &str| def.ports.iter().find(|p| p.container == c).and_then(|p| p.host.parse::<u16>().ok());
    let ports = Ports { smtp: port("1025")?, web: port("8025")? };
    let running = app
        .try_state::<Mutex<HashMap<String, bool>>>()
        .and_then(|s| s.lock_or_recover().get("mailpit").copied())
        .unwrap_or(false);
    Some((ports, running))
}

async fn mailpit_ports<R: Runtime>(app: &AppHandle<R>) -> Option<(Ports, bool)> {
    let defs = crate::commands::services::load_services_internal(app).await.ok()?;
    mailpit(app, &defs)
}

/// Mailpit menawarkan AUTH di jawaban EHLO? `None` = SMTP belum menjawab
/// (mis. container baru menyala), jadi belum bisa disimpulkan. Tanpa AUTH, username SMTP membuat
/// Symfony Mailer gagal ("Failed to find an authenticator"), jadi Kova hanya
/// mengisi username bila AUTH ada.
pub async fn smtp_offers_auth(port: u16) -> Option<bool> {
    let attempt = async {
        let stream = TcpStream::connect((HOST, port)).await.ok()?;
        let (r, mut w) = stream.into_split();
        let mut lines = BufReader::new(r).lines();
        // Salam 220 (bisa beberapa baris "220-").
        loop {
            let l = lines.next_line().await.ok()??;
            if !l.starts_with("220") {
                return None;
            }
            if l.as_bytes().get(3) != Some(&b'-') {
                break;
            }
        }
        w.write_all(b"EHLO kova.local\r\n").await.ok()?;
        let mut auth = false;
        loop {
            let l = lines.next_line().await.ok()??;
            if !l.starts_with("250") {
                return Some(false);
            }
            if l[3..].trim_start_matches(['-', ' ']).to_ascii_uppercase().starts_with("AUTH") {
                auth = true;
            }
            if l.as_bytes().get(3) != Some(&b'-') {
                break;
            }
        }
        let _ = w.write_all(b"QUIT\r\n").await;
        Some(auth)
    };
    tokio::time::timeout(TIMEOUT, attempt).await.ok().flatten()
}

/// Env `MAIL_*` untuk dev server dan proses pendamping. `None` = tidak diisi
/// (Mailpit tidak jalan, Mail dimatikan untuk project ini, WSL atau container).
pub fn env_for(site: &Project, ports: Ports, tagged: bool) -> Vec<(String, String)> {
    let user = if tagged { tag_for(site) } else { "null".into() };
    let pass = if tagged { PASSWORD.to_string() } else { "null".into() };
    vec![
        ("MAIL_MAILER".into(), "smtp".into()),
        ("MAIL_HOST".into(), HOST.into()),
        ("MAIL_PORT".into(), ports.smtp.to_string()),
        ("MAIL_USERNAME".into(), user),
        ("MAIL_PASSWORD".into(), pass),
        ("MAIL_ENCRYPTION".into(), "null".into()),
    ]
}

pub async fn prepare<R: Runtime>(app: &AppHandle<R>, site: &Project) -> Option<Vec<(String, String)>> {
    if site.mail == Some(false) {
        return None;
    }
    let (ports, running) = mailpit_ports(app).await?;
    if !running {
        return None;
    }
    let tagged = smtp_offers_auth(ports.smtp).await == Some(true);
    crate::sites::process::emit_log(
        app,
        &site.name,
        &if tagged {
            format!("[mail] sending to Mailpit on {}:{} as {}", HOST, ports.smtp, tag_for(site))
        } else {
            format!("[mail] sending to Mailpit on {}:{} (open the Mail tab to sort mail per project)", HOST, ports.smtp)
        },
        None,
    );
    Some(env_for(site, ports, tagged))
}

/// Satu request HTTP/1.0 ke Mailpit. Mengembalikan (status, isi).
async fn http(method: &str, port: u16, path: &str, body: Option<&str>) -> Result<(u16, Vec<u8>), String> {
    let run = async {
        let mut s = TcpStream::connect((HOST, port)).await.map_err(|e| format!("Mailpit is not reachable: {}", e))?;
        let mut req = format!("{} {} HTTP/1.0\r\nHost: {}:{}\r\nAccept: application/json\r\n", method, path, HOST, port);
        if let Some(b) = body {
            req.push_str(&format!("Content-Type: application/json\r\nContent-Length: {}\r\n", b.len()));
        }
        req.push_str("\r\n");
        if let Some(b) = body {
            req.push_str(b);
        }
        s.write_all(req.as_bytes()).await.map_err(|e| e.to_string())?;
        let mut buf = Vec::new();
        s.take(MAX_BODY as u64 + 64 * 1024).read_to_end(&mut buf).await.map_err(|e| e.to_string())?;
        parse_response(&buf)
    };
    tokio::time::timeout(TIMEOUT, run).await.map_err(|_| "Mailpit did not answer in time.".to_string())?
}

/// Pisahkan status dan isi dari jawaban HTTP/1.x. Isi chunked dibuka.
fn parse_response(buf: &[u8]) -> Result<(u16, Vec<u8>), String> {
    let split = buf.windows(4).position(|w| w == b"\r\n\r\n").ok_or("Mailpit sent an incomplete answer.")?;
    let head = String::from_utf8_lossy(&buf[..split]);
    let mut lines = head.split("\r\n");
    let status = lines
        .next()
        .and_then(|l| l.split_whitespace().nth(1))
        .and_then(|c| c.parse::<u16>().ok())
        .ok_or("Mailpit sent an answer Kova cannot read.")?;
    let chunked = lines.any(|l| {
        let l = l.to_ascii_lowercase();
        l.starts_with("transfer-encoding:") && l.contains("chunked")
    });
    let body = &buf[split + 4..];
    Ok((status, if chunked { dechunk(body) } else { body.to_vec() }))
}

fn dechunk(mut b: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    loop {
        let Some(eol) = b.windows(2).position(|w| w == b"\r\n") else { break };
        let size = std::str::from_utf8(&b[..eol]).ok().and_then(|s| usize::from_str_radix(s.split(';').next()?.trim(), 16).ok());
        let Some(size) = size.filter(|s| *s > 0) else { break };
        let start = eol + 2;
        let end = (start + size).min(b.len());
        out.extend_from_slice(&b[start..end]);
        b = &b[(end + 2).min(b.len())..];
    }
    out
}

async fn api(method: &str, port: u16, path: &str, body: Option<&str>) -> Result<Value, String> {
    let (status, bytes) = http(method, port, path, body).await?;
    if !(200..300).contains(&status) {
        let text = String::from_utf8_lossy(&bytes);
        return Err(format!("Mailpit answered {}: {}", status, text.trim().chars().take(200).collect::<String>()));
    }
    if bytes.is_empty() {
        return Ok(Value::Null);
    }
    serde_json::from_slice(&bytes).or_else(|_| Ok(Value::String(String::from_utf8_lossy(&bytes).into_owned())))
}

/// `tag:"kova-…"` untuk query pencarian Mailpit, di-encode untuk URL.
pub fn search_query(tag: &str) -> String {
    encode(&format!("tag:\"{}\"", tag))
}

fn encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{:02X}", b));
        }
    }
    out
}

/// Id pesan Mailpit: huruf, angka, dan `-` saja (masuk ke path URL).
fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 64 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MailStatus {
    /// Mailpit ada di katalog service.
    available: bool,
    running: bool,
    /// Mailpit menerima username SMTP, jadi pesan bisa ditandai per project.
    /// `None` = belum menjawab.
    tagged: Option<bool>,
    smtp_port: Option<u16>,
    web_port: Option<u16>,
    tag: String,
    on: bool,
}

fn find_project<R: Runtime>(app: &AppHandle<R>, project_id: &str) -> Result<Project, String> {
    let state = app.state::<Mutex<crate::commands::config::ConfigState>>();
    let cfg = state.lock_or_recover();
    cfg.projects.iter().find(|p| p.id == project_id).cloned().ok_or_else(|| "This project is no longer in Kova.".to_string())
}

#[tauri::command]
pub async fn mail_status(app: AppHandle, project_id: String) -> Result<MailStatus, String> {
    let site = find_project(&app, &project_id)?;
    let found = mailpit_ports(&app).await;
    let (ports, running) = match found {
        Some((p, r)) => (Some(p), r),
        None => (None, false),
    };
    let tagged = match ports {
        Some(p) if running => smtp_offers_auth(p.smtp).await,
        _ => None,
    };
    Ok(MailStatus {
        available: ports.is_some(),
        running,
        tagged,
        smtp_port: ports.map(|p| p.smtp),
        web_port: ports.map(|p| p.web),
        tag: tag_for(&site),
        on: site.mail != Some(false),
    })
}

async fn web_port(app: &AppHandle) -> Result<u16, String> {
    match mailpit_ports(app).await {
        Some((p, true)) => Ok(p.web),
        Some((_, false)) => Err("Mailpit is not running. Start it in Services.".into()),
        None => Err("Mailpit is not in Services.".into()),
    }
}

/// Pesan project ini (terbaru dulu). `all` = semua pesan di Mailpit, untuk
/// Mailpit yang belum bisa menandai per project.
#[tauri::command]
pub async fn mail_list(app: AppHandle, project_id: String, all: bool, start: Option<u32>) -> Result<Value, String> {
    let site = find_project(&app, &project_id)?;
    let port = web_port(&app).await?;
    let start = start.unwrap_or(0);
    let path = if all {
        format!("/api/v1/messages?start={}&limit=50", start)
    } else {
        format!("/api/v1/search?query={}&start={}&limit=50", search_query(&tag_for(&site)), start)
    };
    api("GET", port, &path, None).await
}

#[tauri::command]
pub async fn mail_message(app: AppHandle, id: String) -> Result<Value, String> {
    if !valid_id(&id) {
        return Err("This message id is not valid.".into());
    }
    let port = web_port(&app).await?;
    api("GET", port, &format!("/api/v1/message/{}", id), None).await
}

/// Hapus pesan project ini saja (pencarian tag yang sama dengan daftar).
#[tauri::command]
pub async fn mail_clear(app: AppHandle, project_id: String) -> Result<(), String> {
    let site = find_project(&app, &project_id)?;
    let port = web_port(&app).await?;
    api("DELETE", port, &format!("/api/v1/search?query={}", search_query(&tag_for(&site))), None).await.map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::AsyncWriteExt;

    fn site() -> Project {
        Project { id: "1a2b3c4d-5e6f".into(), name: "Shop API".into(), ..Default::default() }
    }

    #[test]
    fn tag_is_slug_plus_id() {
        assert_eq!(tag_for(&site()), "shop-api-1a2b3c4d");
        assert_eq!(search_query("shop-api-1a2b3c4d"), "tag%3A%22shop-api-1a2b3c4d%22");
    }

    #[test]
    fn env_uses_the_tag_only_when_mailpit_takes_auth() {
        let ports = Ports { smtp: 1025, web: 8025 };
        let tagged: HashMap<_, _> = env_for(&site(), ports, true).into_iter().collect();
        assert_eq!(tagged["MAIL_USERNAME"], "shop-api-1a2b3c4d");
        assert_eq!(tagged["MAIL_PORT"], "1025");
        assert_eq!(tagged["MAIL_MAILER"], "smtp");
        let plain: HashMap<_, _> = env_for(&site(), ports, false).into_iter().collect();
        assert_eq!(plain["MAIL_USERNAME"], "null");
    }

    #[test]
    fn ids_and_responses() {
        assert!(valid_id("aBc-123"));
        assert!(!valid_id("../messages"));
        assert!(!valid_id(""));
        let (s, b) = parse_response(b"HTTP/1.0 200 OK\r\nContent-Type: application/json\r\n\r\n{\"total\":1}").unwrap();
        assert_eq!((s, b.as_slice()), (200, b"{\"total\":1}".as_slice()));
        let (_, b) = parse_response(b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n4\r\n{\"a\"\r\n3\r\n:1}\r\n0\r\n\r\n").unwrap();
        assert_eq!(b, b"{\"a\":1}");
        assert!(parse_response(b"garbage").is_err());
    }

    async fn fake_smtp(lines: &'static [u8]) -> u16 {
        let l = tokio::net::TcpListener::bind((HOST, 0)).await.unwrap();
        let port = l.local_addr().unwrap().port();
        tokio::spawn(async move {
            let (mut s, _) = l.accept().await.unwrap();
            s.write_all(b"220 mailpit ESMTP\r\n").await.unwrap();
            let mut buf = [0u8; 64];
            let _ = s.read(&mut buf).await;
            s.write_all(lines).await.unwrap();
            let _ = s.read(&mut buf).await;
        });
        port
    }

    #[tokio::test]
    async fn ehlo_detects_auth() {
        let with = fake_smtp(b"250-mailpit\r\n250-AUTH PLAIN LOGIN\r\n250 ENHANCEDSTATUSCODES\r\n").await;
        assert_eq!(smtp_offers_auth(with).await, Some(true));
        let without = fake_smtp(b"250-mailpit\r\n250 ENHANCEDSTATUSCODES\r\n").await;
        assert_eq!(smtp_offers_auth(without).await, Some(false));
        // Port tanpa pendengar.
        let free = std::net::TcpListener::bind((HOST, 0)).unwrap().local_addr().unwrap().port();
        assert_eq!(smtp_offers_auth(free).await, None);
    }
}
