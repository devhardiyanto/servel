use super::{Deserialize, Serialize, Stmt, MAX_OUTPUT};

// ---------- keluaran tinker

#[derive(Deserialize, Debug, Clone, PartialEq, Default)]
#[serde(default)]
pub struct Outcome {
    pub kind: String,
    pub text: Option<String>,
    pub class: Option<String>,
    pub line: Option<u32>,
    pub file: Option<String>,
    pub fline: Option<u32>,
    pub out: Option<String>,
    pub cut: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    Ready(String),
    Begin(usize),
    Result(usize, Outcome),
    Done(u64),
    Text(String),
    Stderr(String),
    Exit,
}

/// Satu baris stdout → event. Penanda bisa didahului teks di baris yang sama
/// (keluaran tanpa akhir baris), teks itu jadi `Text` lebih dulu.
pub fn parse_line(line: &str, nonce: &str) -> Vec<Event> {
    let tag = format!("\u{1e}KOVA:{}:", nonce);
    let Some(at) = line.find(&tag) else {
        return vec![Event::Text(crate::sites::process::strip_ansi(line))];
    };
    let mut out = Vec::new();
    if at > 0 {
        out.push(Event::Text(crate::sites::process::strip_ansi(&line[..at])));
    }
    let rest = &line[at + tag.len()..];
    let (kind, arg) = rest.split_once(':').unwrap_or((rest, ""));
    let ev = match kind {
        "ready" => Some(Event::Ready(arg.trim().to_string())),
        "begin" => arg.trim().parse().ok().map(Event::Begin),
        "done" => arg.trim().parse().ok().map(Event::Done),
        "result" => arg.split_once(':').and_then(|(i, json)| {
            let i = i.parse().ok()?;
            let o = serde_json::from_str::<Outcome>(json).unwrap_or_else(|e| Outcome {
                kind: "error".into(),
                class: Some("Kova".into()),
                text: Some(format!("Kova could not read this result: {}", e)),
                ..Default::default()
            });
            Some(Event::Result(i, o))
        }),
        _ => None,
    };
    out.extend(ev);
    out
}

#[derive(Serialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ErrorInfo {
    pub class: String,
    pub message: String,
    /// Baris di tab (mulai 1).
    pub line: u32,
    /// File di luar kode Tinker tempat error dilempar (mis. model aplikasi).
    pub file: Option<String>,
    pub file_line: Option<u32>,
}

#[derive(Serialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct StmtResult {
    pub code: String,
    pub line: u32,
    /// `pending` (belum dijawab), `value`, `none`, `error`, `skipped`.
    pub status: String,
    pub value: Option<String>,
    pub output: String,
    pub error: Option<ErrorInfo>,
    /// Nilai atau keluaran dipotong (batas per pernyataan atau per run).
    pub cut: bool,
}

/// Menyusun hasil satu run dari event. Murni, jadi bisa diuji tanpa PHP.
pub struct Collector {
    pub id: u64,
    pub stmts: Vec<StmtResult>,
    cur: Option<usize>,
    bytes: usize,
    pub truncated: bool,
    pub done: bool,
}

impl Collector {
    pub fn new(id: u64, stmts: &[Stmt]) -> Self {
        let stmts = stmts
            .iter()
            .map(|s| StmtResult { code: s.code.clone(), line: s.line, status: "pending".into(), value: None, output: String::new(), error: None, cut: false })
            .collect();
        Collector { id, stmts, cur: None, bytes: 0, truncated: false, done: false }
    }

    fn push_text(&mut self, i: usize, text: &str) {
        if self.bytes >= MAX_OUTPUT {
            self.truncated = true;
            return;
        }
        let room = MAX_OUTPUT - self.bytes;
        let mut t = text;
        if t.len() > room {
            let mut cut = room;
            while !t.is_char_boundary(cut) {
                cut -= 1;
            }
            t = &t[..cut];
            self.truncated = true;
        }
        self.bytes += t.len();
        let s = &mut self.stmts[i];
        s.output.push_str(t);
    }

    /// Terapkan satu event. `true` bila run selesai.
    pub fn apply(&mut self, ev: Event) -> bool {
        match ev {
            Event::Begin(i) if i < self.stmts.len() => self.cur = Some(i),
            Event::Text(t) | Event::Stderr(t) => {
                if let Some(i) = self.cur {
                    if !t.is_empty() || !self.stmts[i].output.is_empty() {
                        self.push_text(i, &format!("{}\n", t));
                    }
                }
            }
            Event::Result(i, o) if i < self.stmts.len() => {
                if let Some(out) = o.out.as_deref().filter(|s| !s.is_empty()) {
                    self.push_text(i, out);
                }
                let line = self.stmts[i].line;
                // Baris error di dalam pernyataan, tidak lewat dari baris terakhirnya
                // (`eval` menambah satu baris untuk `;`).
                let last = line + self.stmts[i].code.matches('\n').count() as u32;
                let s = &mut self.stmts[i];
                s.output = s.output.trim_end().to_string();
                s.cut |= o.cut;
                match o.kind.as_str() {
                    "value" => {
                        s.status = "value".into();
                        let v = o.text.unwrap_or_default();
                        self.bytes += v.len();
                        s.value = Some(v);
                    }
                    "error" => {
                        s.status = "error".into();
                        s.error = Some(ErrorInfo {
                            class: o.class.unwrap_or_else(|| "Error".into()),
                            message: o.text.unwrap_or_default(),
                            line: (line + o.line.filter(|l| *l > 0).map(|l| l - 1).unwrap_or(0)).min(last),
                            file: o.file.filter(|f| !f.is_empty()),
                            file_line: o.fline.filter(|l| *l > 0),
                        });
                    }
                    _ => s.status = "none".into(),
                }
                self.cur = None;
            }
            Event::Done(id) if id == self.id => {
                self.done = true;
                self.finish();
                return true;
            }
            _ => {}
        }
        false
    }

    /// Pernyataan yang belum dijawab ditandai `skipped`.
    pub fn finish(&mut self) {
        for s in &mut self.stmts {
            if s.status == "pending" {
                s.status = "skipped".into();
                s.output = s.output.trim_end().to_string();
            }
        }
    }
}
