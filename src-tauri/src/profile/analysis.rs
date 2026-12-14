use super::*;

// ---------------------------------------------------------------------------
// Parser rekaman xhprof

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Edge {
    pub ct: u64,
    pub wt: u64,
}

/// `"parent==>child"` → (parent, child). `main()` tidak punya parent.
pub fn split_edge(key: &str) -> (Option<&str>, &str) {
    match key.split_once("==>") {
        Some((p, c)) => (Some(p), c),
        None => (None, key),
    }
}

/// Nama tanpa penanda rekursi xhprof (`foo@2` → `foo`).
pub fn base_name(sym: &str) -> &str {
    match sym.rsplit_once('@') {
        Some((b, n)) if !b.is_empty() && !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()) => b,
        _ => sym,
    }
}

pub fn parse_edges(data: &serde_json::Map<String, Value>) -> Vec<(Option<String>, String, Edge)> {
    data.iter()
        .map(|(k, v)| {
            let (p, c) = split_edge(k);
            let num = |f: &str| v.get(f).and_then(|x| x.as_f64().or_else(|| x.as_str().and_then(|s| s.parse().ok()))).unwrap_or(0.0).max(0.0) as u64;
            (p.map(str::to_string), c.to_string(), Edge { ct: num("ct"), wt: num("wt") })
        })
        .collect()
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Func {
    pub name: String,
    pub calls: u64,
    /// Mikrodetik.
    pub incl: u64,
    pub excl: u64,
    pub file: Option<String>,
    pub line: Option<u32>,
    /// File di folder project, bukan `vendor/`.
    pub own: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Rect {
    /// Indeks ke `names`.
    pub n: usize,
    pub d: usize,
    /// Awal dan lebar dalam mikrodetik.
    pub x: f64,
    pub w: f64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Profile {
    pub id: String,
    pub method: String,
    pub uri: String,
    pub status: u16,
    pub time: u64,
    /// Lama request saat merekam (ms), dari prepend.
    pub ms: f64,
    /// Waktu `main()` (mikrodetik).
    pub total: u64,
    pub calls: u64,
    pub functions: Vec<Func>,
    /// Jumlah fungsi sebelum dipotong `MAX_FUNCS`.
    pub function_count: usize,
    pub names: Vec<String>,
    pub flame: Vec<Rect>,
    pub php: Option<String>,
    pub xhprof: Option<String>,
}

#[derive(Deserialize)]
struct RawRun {
    #[serde(default)]
    id: Value,
    #[serde(default)]
    method: Option<String>,
    #[serde(default)]
    uri: Option<String>,
    #[serde(default)]
    status: Option<u16>,
    #[serde(default)]
    time: Option<u64>,
    #[serde(default)]
    ms: Option<f64>,
    #[serde(default)]
    php: Option<String>,
    #[serde(default)]
    xhprof: Option<String>,
    #[serde(default)]
    data: Value,
    #[serde(default)]
    files: Value,
}

pub(super) fn under(file: &str, root: &str) -> bool {
    let norm = |s: &str| s.replace('\\', "/").trim_end_matches('/').to_lowercase();
    let (f, r) = (norm(file), norm(root));
    !r.is_empty() && f.starts_with(&format!("{}/", r)) && !f[r.len()..].starts_with("/vendor/")
}

/// Tabel fungsi: calls dan exclusive dijumlah dari semua level rekursi;
/// inclusive diambil dari level terluar (tanpa `@N`) supaya tidak dihitung dua kali.
pub fn functions(edges: &[(Option<String>, String, Edge)]) -> Vec<(String, u64, u64, u64)> {
    let mut incl_raw: HashMap<&str, u64> = HashMap::new();
    let mut out_raw: HashMap<&str, u64> = HashMap::new();
    let mut calls: HashMap<&str, u64> = HashMap::new();
    for (p, c, e) in edges {
        *incl_raw.entry(c.as_str()).or_default() += e.wt;
        *calls.entry(base_name(c)).or_default() += e.ct;
        if let Some(p) = p {
            *out_raw.entry(p.as_str()).or_default() += e.wt;
        }
    }
    let mut merged: BTreeMap<&str, (u64, u64, u64)> = BTreeMap::new();
    for (sym, incl) in &incl_raw {
        let excl = incl.saturating_sub(out_raw.get(sym).copied().unwrap_or(0));
        let b = base_name(sym);
        let m = merged.entry(b).or_default();
        if b == *sym {
            m.1 += incl;
        }
        m.2 += excl;
    }
    let mut v: Vec<(String, u64, u64, u64)> = merged
        .into_iter()
        .map(|(name, (_, incl, excl))| (name.to_string(), calls.get(name).copied().unwrap_or(0), incl, excl))
        .collect();
    v.sort_by(|a, b| b.2.cmp(&a.2).then(b.3.cmp(&a.3)).then(a.0.cmp(&b.0)));
    v
}

/// Flame graph dari graf panggilan xhprof. xhprof hanya menyimpan pasangan
/// pemanggil-dipanggil, jadi anak sebuah fungsi dibagi menurut porsi waktu
/// panggilan ini terhadap seluruh waktu fungsi itu (pendekatan biasa).
pub fn flame(edges: &[(Option<String>, String, Edge)]) -> (Vec<String>, Vec<Rect>) {
    let mut children: HashMap<&str, Vec<(&str, u64)>> = HashMap::new();
    let mut incl: HashMap<&str, u64> = HashMap::new();
    let mut root: Option<(&str, u64)> = None;
    for (p, c, e) in edges {
        *incl.entry(c.as_str()).or_default() += e.wt;
        match p {
            Some(p) => children.entry(p.as_str()).or_default().push((c.as_str(), e.wt)),
            None => root = Some((c.as_str(), e.wt)),
        }
    }
    for list in children.values_mut() {
        list.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
    }
    let mut names: Vec<String> = Vec::new();
    let mut index: HashMap<String, usize> = HashMap::new();
    let mut rects = Vec::new();
    let Some((root, total)) = root else { return (names, rects) };
    let min = (total as f64 * FLAME_MIN_SHARE).max(1.0);
    // Tumpukan eksplisit: (simbol, kedalaman, x, lebar, jejak untuk mencegah siklus).
    let mut stack: Vec<(&str, usize, f64, f64, Vec<&str>)> = vec![(root, 0, 0.0, total as f64, vec![])];
    while let Some((sym, depth, x, w, path)) = stack.pop() {
        if rects.len() >= FLAME_RECTS {
            break;
        }
        let name = base_name(sym).to_string();
        let n = *index.entry(name.clone()).or_insert_with(|| {
            names.push(name);
            names.len() - 1
        });
        rects.push(Rect { n, d: depth, x, w });
        if depth + 1 >= FLAME_DEPTH || path.contains(&sym) {
            continue;
        }
        let own = incl.get(sym).copied().unwrap_or(0) as f64;
        if own <= 0.0 {
            continue;
        }
        let scale = w / own;
        let mut cx = x;
        let mut next = Vec::new();
        for (child, wt) in children.get(sym).map(Vec::as_slice).unwrap_or(&[]) {
            let cw = *wt as f64 * scale;
            if cw >= min {
                let mut p = path.clone();
                p.push(sym);
                next.push((*child, depth + 1, cx, cw, p));
            }
            cx += cw;
        }
        // Dibalik supaya anak terbesar diproses dulu (urutan kotak stabil).
        stack.extend(next.into_iter().rev());
    }
    (names, rects)
}

/// Baca satu rekaman JSON dari prepend.
pub fn parse_run(text: &str, project_path: &str) -> Result<Profile, String> {
    let raw: RawRun = serde_json::from_str(text).map_err(|e| format!("The recording could not be read: {}", e))?;
    let empty = serde_json::Map::new();
    let data = raw.data.as_object().unwrap_or(&empty);
    let edges = parse_edges(data);
    let files = raw.files.as_object().unwrap_or(&empty);
    let total = edges.iter().find(|(p, _, _)| p.is_none()).map(|(_, _, e)| e.wt).unwrap_or(0);
    let calls = edges.iter().map(|(_, _, e)| e.ct).sum();
    let all = functions(&edges);
    let function_count = all.len();
    let functions = all
        .into_iter()
        .take(MAX_FUNCS)
        .map(|(name, calls, incl, excl)| {
            let loc = files.get(&name).and_then(Value::as_array);
            let file = loc.and_then(|a| a.first()).and_then(Value::as_str).map(str::to_string);
            let line = loc.and_then(|a| a.get(1)).and_then(Value::as_u64).map(|l| l as u32);
            let own = file.as_deref().is_some_and(|f| under(f, project_path));
            Func { name, calls, incl, excl, file, line, own }
        })
        .collect();
    let (names, flame) = flame(&edges);
    let id = match &raw.id {
        Value::String(s) => s.clone(),
        Value::Number(n) => n.to_string(),
        _ => String::new(),
    };
    Ok(Profile {
        id,
        method: raw.method.unwrap_or_else(|| "GET".into()),
        uri: raw.uri.unwrap_or_else(|| "/".into()),
        status: raw.status.unwrap_or(0),
        time: raw.time.unwrap_or(0),
        ms: raw.ms.unwrap_or(0.0),
        total,
        calls,
        functions,
        function_count,
        names,
        flame,
        php: raw.php.filter(|s| !s.is_empty()),
        xhprof: raw.xhprof.filter(|s| !s.is_empty()),
    })
}
