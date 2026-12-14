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

pub(super) async fn capture(bin: &str, args: &[&str]) -> Result<String, String> {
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
