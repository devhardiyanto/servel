use super::*;

// ---------------------------------------------------------------------------
// Parsing JSON (toleran: array, objek tunggal, atau NDJSON; key case-insensitive)
// ---------------------------------------------------------------------------

/// Ambil semua objek JSON dari output: `[...]`, `{...}`, atau satu objek per baris.
pub fn json_objects(stdout: &str) -> Vec<serde_json::Map<String, Value>> {
    let trimmed = stdout.trim();
    if trimmed.is_empty() {
        return Vec::new();
    }
    if let Ok(v) = serde_json::from_str::<Value>(trimmed) {
        return match v {
            Value::Array(items) => items
                .into_iter()
                .filter_map(|i| match i {
                    Value::Object(m) => Some(m),
                    _ => None,
                })
                .collect(),
            Value::Object(m) => vec![m],
            _ => Vec::new(),
        };
    }
    trimmed
        .lines()
        .filter_map(|l| serde_json::from_str::<Value>(l.trim()).ok())
        .filter_map(|v| match v {
            Value::Object(m) => Some(m),
            _ => None,
        })
        .collect()
}

/// Cari key secara case-insensitive.
fn get<'a>(m: &'a serde_json::Map<String, Value>, key: &str) -> Option<&'a Value> {
    m.iter().find(|(k, _)| k.eq_ignore_ascii_case(key)).map(|(_, v)| v)
}

fn first_get<'a>(m: &'a serde_json::Map<String, Value>, keys: &[&str]) -> Option<&'a Value> {
    keys.iter().find_map(|k| get(m, k))
}

/// Nama container dari `Name` / `Names` (string atau array), tanpa `/` di depan.
fn container_name(m: &serde_json::Map<String, Value>) -> Option<String> {
    let raw = match first_get(m, &["Name", "Names"])? {
        Value::String(s) => s.split(',').next().unwrap_or("").to_string(),
        Value::Array(a) => a.iter().find_map(|v| v.as_str()).unwrap_or("").to_string(),
        _ => return None,
    };
    let name = raw.trim().trim_start_matches('/').to_string();
    (!name.is_empty()).then_some(name)
}

/// Normalisasi state WSLC/Docker → (`state` lowercase, `exit_code`).
///
/// WSLC `list --format json` memakai enum numerik: 1 created, 2 running,
/// 3 exited, 4 deleted. `inspect` memakai objek bergaya Docker
/// (`{"Status":"running","Running":true,"ExitCode":0}`). Fallback ke `Status`
/// teks ("Up 3 minutes" / "Exited (1) ...").
fn container_state(m: &serde_json::Map<String, Value>) -> (String, Option<i32>) {
    let status = get(m, "Status").and_then(Value::as_str).unwrap_or("").trim().to_lowercase();
    // "Exited (137) 3 minutes ago" → 137. Dipakai bila tak ada field ExitCode
    // (WSLC 3.0.5 `container list` hanya memberi teks Status).
    let status_exit = || -> Option<i32> {
        status
            .strip_prefix("exited")?
            .split(['(', ')'])
            .nth(1)
            .and_then(|s| s.trim().parse().ok())
    };

    let mut exit_code = first_get(m, &["ExitCode"]).and_then(Value::as_i64).map(|v| v as i32);

    let state = match get(m, "State") {
        Some(Value::Number(n)) => match n.as_i64() {
            Some(1) => "created",
            Some(2) => "running",
            Some(3) => "exited",
            Some(4) => "removed",
            _ => "unknown",
        }
        .to_string(),
        Some(Value::String(s)) if !s.trim().is_empty() => s.trim().to_lowercase(),
        Some(Value::Object(st)) => {
            if exit_code.is_none() {
                exit_code = get(st, "ExitCode").and_then(Value::as_i64).map(|v| v as i32);
            }
            match get(st, "Status").and_then(Value::as_str) {
                Some(s) if !s.is_empty() => s.to_lowercase(),
                _ => match get(st, "Running").and_then(Value::as_bool) {
                    Some(true) => "running".to_string(),
                    Some(false) => "exited".to_string(),
                    None => "unknown".to_string(),
                },
            }
        }
        // Tanpa State: turunkan dari teks Status.
        _ => {
            if status.starts_with("up") || status == "running" {
                "running"
            } else if status.starts_with("exited") {
                "exited"
            } else if status.starts_with("created") {
                "created"
            } else {
                "unknown"
            }
            .to_string()
        }
    };

    if exit_code.is_none() && state == "exited" {
        exit_code = status_exit();
    }
    (state, exit_code)
}

/// Parse `wslc container list --all --format json` → status container `servel_*`.
pub fn parse_list_json(stdout: &str) -> Vec<ServiceStatus> {
    json_objects(stdout)
        .iter()
        .filter_map(|m| {
            let name = container_name(m)?;
            let id = id_from_container_name(&name)?;
            let (state, exit_code) = container_state(m);
            Some(ServiceStatus {
                id,
                container_name: name,
                running: state == "running",
                state,
                exit_code,
            })
        })
        .collect()
}

/// Nilai memori → MB. Terima string bergaya Docker (`"123.4MiB / 1.9GiB"`),
/// angka (byte), atau objek (`{"Usage": <byte>}`).
fn mem_value_to_mb(v: &Value) -> Option<u64> {
    match v {
        Value::String(s) => parse_mem_usage_to_mb(s).or_else(|| {
            s.trim().parse::<f64>().ok().map(|b| (b / 1_000_000.0).round() as u64)
        }),
        Value::Number(n) => n.as_f64().map(|b| (b / 1_000_000.0).round().max(0.0) as u64),
        Value::Object(o) => first_get(o, &["Usage", "Current", "UsageBytes", "Used"]).and_then(mem_value_to_mb),
        _ => None,
    }
}

/// Parse `wslc stats --format json` (format belum terdokumentasi resmi —
/// sengaja toleran terhadap beberapa bentuk yang masuk akal).
pub fn parse_stats_json(stdout: &str) -> Vec<ContainerMemStat> {
    json_objects(stdout)
        .iter()
        .filter_map(|m| {
            let name = container_name(m).or_else(|| {
                first_get(m, &["Container"]).and_then(Value::as_str).map(|s| s.trim_start_matches('/').to_string())
            })?;
            let id = id_from_container_name(&name)?;
            let mem = first_get(
                m,
                &["MemUsage", "MemoryUsage", "Memory", "MemoryUsageBytes", "MemUsageBytes", "Mem"],
            )
            .and_then(mem_value_to_mb)?;
            Some(ContainerMemStat { id, mem_mb: mem })
        })
        .collect()
}

/// Nama volume dari `wslc volume list --format json`.
pub fn parse_names_json(stdout: &str) -> HashSet<String> {
    json_objects(stdout).iter().filter_map(container_name).collect()
}
