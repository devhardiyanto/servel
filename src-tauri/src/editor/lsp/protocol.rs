use super::*;

// ---------- membingkai pesan

pub fn frame(body: &[u8]) -> Vec<u8> {
    let mut out = format!("Content-Length: {}\r\n\r\n", body.len()).into_bytes();
    out.extend_from_slice(body);
    out
}

/// Baca satu pesan (header + isi). `None` saat stream selesai.
pub(super) async fn read_message<R: tokio::io::AsyncBufRead + Unpin>(r: &mut R) -> Option<Vec<u8>> {
    let mut len: Option<usize> = None;
    loop {
        let mut line = String::new();
        if r.read_line(&mut line).await.ok()? == 0 {
            return None;
        }
        let line = line.trim_end();
        if line.is_empty() {
            if len.is_some() {
                break;
            }
            continue;
        }
        if let Some(v) = line.strip_prefix("Content-Length:").or_else(|| line.strip_prefix("content-length:")) {
            len = v.trim().parse().ok();
        }
    }
    let mut buf = vec![0u8; len?];
    r.read_exact(&mut buf).await.ok()?;
    Some(buf)
}

/// Nilai section bertitik (`vtsls.tsserver`) dari pengaturan, atau null.
pub(super) fn section(settings: &Value, name: Option<&str>) -> Value {
    let Some(name) = name else { return settings.clone() };
    let mut cur = settings;
    for part in name.split('.') {
        match cur.get(part) {
            Some(v) => cur = v,
            None => return Value::Null,
        }
    }
    cur.clone()
}

fn completion_items(v: Option<Value>) -> (Vec<Value>, bool) {
    match v {
        Some(Value::Array(a)) => (a, false),
        Some(Value::Object(o)) => (
            o.get("items").and_then(|i| i.as_array()).cloned().unwrap_or_default(),
            o.get("isIncomplete").and_then(|b| b.as_bool()).unwrap_or(false),
        ),
        _ => (vec![], false),
    }
}

fn locations(v: Option<Value>) -> Vec<Value> {
    match v {
        Some(Value::Array(a)) => a,
        Some(Value::Null) | None => vec![],
        Some(o) => vec![o],
    }
}

/// Gabungkan jawaban dua server untuk satu request editor.
pub fn merge_results(method: &str, primary: Option<Value>, secondary: Option<Value>) -> Value {
    match method {
        "textDocument/completion" => {
            let (mut a, ia) = completion_items(primary);
            let (b, ib) = completion_items(secondary);
            a.extend(b);
            json!({ "isIncomplete": ia || ib, "items": a })
        }
        "textDocument/definition" => {
            let mut a = locations(primary);
            a.extend(locations(secondary));
            Value::Array(a)
        }
        _ => match primary {
            Some(v) if !v.is_null() => v,
            _ => secondary.unwrap_or(Value::Null),
        },
    }
}

/// `file:///C:/dev/x` dari path Windows atau Unix.
pub fn path_uri(p: &Path) -> String {
    let s = crate::editor::fs::display_path(p).replace('\\', "/");
    let s = if s.starts_with('/') { s } else { format!("/{}", s) };
    let mut out = String::from("file://");
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' | b'/' => out.push(b as char),
            b':' if out.len() <= 10 => out.push(':'),
            _ => out.push_str(&format!("%{:02X}", b)),
        }
    }
    out
}
