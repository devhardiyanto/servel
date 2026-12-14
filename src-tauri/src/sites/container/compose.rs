use super::valid_service_name;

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
