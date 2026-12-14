use super::*;

// ---------------------------------------------------------------------------
// Penyusun argumen (murni — diuji unit)
// ---------------------------------------------------------------------------

/// Pecah string command bergaya shell: spasi memisahkan, kutip tunggal/ganda
/// mengelompokkan, `\` meng-escape karakter berikut (di luar kutip tunggal).
pub fn split_command(input: &str) -> Vec<String> {
    let mut args = Vec::new();
    let mut cur = String::new();
    let mut in_token = false;
    let mut quote: Option<char> = None;
    let mut chars = input.chars().peekable();

    while let Some(c) = chars.next() {
        match quote {
            Some(q) if c == q => quote = None,
            Some('\'') => cur.push(c),
            Some(_) if c == '\\' => {
                if let Some(&n) = chars.peek() {
                    if n == '"' || n == '\\' {
                        cur.push(n);
                        chars.next();
                        continue;
                    }
                }
                cur.push(c);
            }
            Some(_) => cur.push(c),
            None if c == '"' || c == '\'' => {
                quote = Some(c);
                in_token = true;
            }
            None if c == '\\' => {
                if let Some(n) = chars.next() {
                    cur.push(n);
                }
                in_token = true;
            }
            None if c.is_whitespace() => {
                if in_token {
                    args.push(std::mem::take(&mut cur));
                    in_token = false;
                }
            }
            None => {
                cur.push(c);
                in_token = true;
            }
        }
    }
    if in_token {
        args.push(cur);
    }
    args
}

/// Named volume = bagian sebelum `:` tanpa `/`, `\` atau `.` (bukan path host).
pub fn named_volume(spec: &str) -> Option<String> {
    // Path drive Windows (`C:\data:/data`) bukan named volume.
    let b = spec.as_bytes();
    if b.len() >= 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && (b[2] == b'\\' || b[2] == b'/') {
        return None;
    }
    let name = spec.split(':').next()?.trim();
    let is_named = !name.is_empty() && !name.contains(['/', '\\', '.']);
    is_named.then(|| name.to_string())
}

/// Argumen `wslc run` untuk satu service.
pub fn build_run_args(def: &ServiceDef) -> Vec<String> {
    let mut a = owned(&["run", "-d", "--name", &def.container_name]);

    for p in &def.ports {
        a.push("-p".into());
        a.push(format!("127.0.0.1:{}:{}", p.host, p.container));
    }
    for v in def.volumes.iter().flatten() {
        a.push("-v".into());
        a.push(v.clone());
    }
    let env: BTreeMap<_, _> = def.environment.iter().collect();
    for (k, v) in env {
        a.push("-e".into());
        a.push(format!("{}={}", k, v));
    }
    a.push(def.image.clone());
    if let Some(cmd) = &def.command {
        a.extend(split_command(cmd));
    }
    a
}

/// Sidik definisi service. Berubah → container di-recreate saat Start.
pub fn spec_hash(def: &ServiceDef) -> String {
    let mut h = Sha256::new();
    for arg in build_run_args(def) {
        h.update(arg.as_bytes());
        h.update([0u8]);
    }
    h.finalize().iter().take(8).map(|b| format!("{:02x}", b)).collect()
}

/// Apa yang harus dilakukan Start terhadap satu service.
#[derive(Debug, PartialEq, Eq)]
pub enum StartAction {
    /// Container belum ada → `run`.
    Create,
    /// Ada, sesuai definisi (atau adopsi), sedang running → tidak ada.
    AlreadyRunning,
    /// Ada, sesuai definisi (atau adopsi), berhenti → `start`.
    Start,
    /// Ada tapi definisi berubah → `remove -f` lalu `run`.
    Recreate,
}

pub fn plan_start(
    existing: Option<&ServiceStatus>,
    recorded_hash: Option<&str>,
    desired_hash: &str,
) -> StartAction {
    match existing {
        None => StartAction::Create,
        Some(s) => {
            // Tidak tercatat = container adopsi → pakai apa adanya.
            let up_to_date = recorded_hash.is_none_or(|h| h == desired_hash);
            match (up_to_date, s.running) {
                (false, _) => StartAction::Recreate,
                (true, true) => StartAction::AlreadyRunning,
                (true, false) => StartAction::Start,
            }
        }
    }
}
