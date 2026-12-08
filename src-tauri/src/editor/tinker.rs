//! Tinker di Kova Editor (KE1 K6): `php artisan tinker` milik project,
//! dijalankan hanya saat pengguna menekan Run (Ctrl Enter) di tab Tinker.
//!
//! Satu proses per (jendela, folder). Proses memakai PHP versi project (env
//! `mise env` di folder itu) dan environment project Kova yang foldernya sama,
//! seperti dev server di `sites::process`. Proses dihentikan saat jendela
//! ditutup (`stop_window`), saat Stop ditekan, atau saat run melewati batas waktu.
//!
//! Protokol: baris pertama yang dikirim ke tinker adalah satu pernyataan PHP
//! (`BOOTSTRAP`) yang membaca permintaan JSON per baris dari stdin, menjalankan
//! tiap pernyataan dengan `eval` di scope yang sama (variabel bertahan antar
//! run), lalu menulis penanda `\x1eKOVA:<nonce>:...` ke stdout. Dengan begitu
//! Kova tidak bergantung pada prompt atau format keluaran PsySH.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::Manager;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::sync::mpsc;

use super::fs::display_path;
use super::EditorRoots;

/// Batas waktu satu run. Lewat dari ini proses dihentikan (variabel hilang).
pub const RUN_TIMEOUT: Duration = Duration::from_secs(30);
/// Batas waktu Laravel menyala (composer autoload + boot) sebelum siap.
pub const BOOT_TIMEOUT: Duration = Duration::from_secs(60);
/// Batas keluaran satu run yang dikirim ke halaman (semua pernyataan).
pub const MAX_OUTPUT: usize = 256 * 1024;
/// Batas keluaran dan nilai per pernyataan di sisi PHP.
const PHP_CAP: usize = 64 * 1024;
/// Pernyataan per run.
pub const MAX_STATEMENTS: usize = 200;
/// Panjang satu baris stdout yang dibaca sekaligus.
const MAX_LINE: u64 = 256 * 1024;

/// Pernyataan PHP pembuka (satu baris). `NONCE` dan `CAP` diganti saat start.
const BOOTSTRAP: &str = r#"$__kova_present = function ($v) { if (class_exists('Symfony\Component\VarDumper\Cloner\VarCloner')) { $c = new \Symfony\Component\VarDumper\Cloner\VarCloner(); $c->setMaxItems(500); $c->setMaxString(10000); if (class_exists('Laravel\Tinker\TinkerCaster')) { $c->addCasters(['Illuminate\Support\Collection' => 'Laravel\Tinker\TinkerCaster::castCollection', 'Illuminate\Database\Eloquent\Model' => 'Laravel\Tinker\TinkerCaster::castModel']); } $d = new \Symfony\Component\VarDumper\Dumper\CliDumper(); $d->setColors(false); return rtrim((string) $d->dump($c->cloneVar($v), true)); } return var_export($v, true); }; fwrite(STDOUT, "\n\x1eKOVA:NONCE:ready:" . PHP_VERSION . "\n"); while (($__kova_l = fgets(STDIN)) !== false) { $__kova_q = json_decode($__kova_l, true); if (!is_array($__kova_q) || !isset($__kova_q['id'], $__kova_q['code'])) { continue; } foreach ($__kova_q['code'] as $__kova_i => $__kova_s) { fwrite(STDOUT, "\n\x1eKOVA:NONCE:begin:" . $__kova_i . "\n"); ob_start(); $__kova_e = rtrim($__kova_s); if (substr($__kova_e, -1) === ';') { $__kova_e = substr($__kova_e, 0, -1); } try { $__kova_x = true; try { eval('if (false) { return ' . $__kova_e . "\n; }"); } catch (\ParseError $__kova_p) { $__kova_x = false; } if ($__kova_x) { $__kova_v = eval('return ' . $__kova_e . "\n;"); $__kova_r = ['kind' => 'value', 'text' => $__kova_present($__kova_v)]; } else { eval($__kova_s . "\n;"); $__kova_r = ['kind' => 'none']; } } catch (\Throwable $__kova_t) { $__kova_f = $__kova_t->getFile(); $__kova_ev = strpos($__kova_f, "eval()'d code") !== false; $__kova_r = ['kind' => 'error', 'class' => get_class($__kova_t), 'text' => $__kova_t->getMessage(), 'line' => $__kova_ev ? $__kova_t->getLine() : 0, 'file' => $__kova_ev ? '' : $__kova_f, 'fline' => $__kova_ev ? 0 : $__kova_t->getLine()]; } $__kova_o = (string) ob_get_clean(); $__kova_r['cut'] = strlen($__kova_o) > CAP || strlen($__kova_r['text'] ?? '') > CAP; $__kova_r['out'] = substr($__kova_o, 0, CAP); if (isset($__kova_r['text'])) { $__kova_r['text'] = substr($__kova_r['text'], 0, CAP); } fwrite(STDOUT, "\n\x1eKOVA:NONCE:result:" . $__kova_i . ":" . json_encode($__kova_r, JSON_INVALID_UTF8_SUBSTITUTE | JSON_PARTIAL_OUTPUT_ON_ERROR) . "\n"); if ($__kova_r['kind'] === 'error') { break; } } fwrite(STDOUT, "\n\x1eKOVA:NONCE:done:" . $__kova_q['id'] . "\n"); }"#;

pub fn bootstrap(nonce: &str) -> String {
    format!("{}\n", BOOTSTRAP.replace("NONCE", nonce).replace("CAP", &PHP_CAP.to_string()))
}

// ---------- pemilihan blok dan pemecahan pernyataan

/// Kode yang dijalankan: pilihan (offset UTF-16 dari CodeMirror) atau seluruh
/// isi tab bila tidak ada pilihan. Mengembalikan kode dan nomor baris awalnya
/// (mulai 1) di tab, supaya baris error menunjuk ke tab.
pub fn select_code(text: &str, from: usize, to: usize) -> (String, u32) {
    let (a, b) = if from <= to { (from, to) } else { (to, from) };
    if a == b {
        return (text.to_string(), 1);
    }
    let start = utf16_to_byte(text, a);
    let end = utf16_to_byte(text, b);
    let line = text[..start].matches('\n').count() as u32 + 1;
    (text[start..end].to_string(), line)
}

fn utf16_to_byte(text: &str, units: usize) -> usize {
    let mut n = 0;
    for (i, c) in text.char_indices() {
        if n >= units {
            return i;
        }
        n += c.len_utf16();
    }
    text.len()
}

#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct Stmt {
    pub code: String,
    /// Baris awal pernyataan di tab (mulai 1).
    pub line: u32,
}

/// Kata pembuka pernyataan yang selesai di `}` (tanpa `;`).
const BLOCK_WORDS: &[&str] = &[
    "if", "foreach", "for", "while", "switch", "try", "function", "class", "interface", "trait", "enum", "abstract", "final", "readonly", "declare",
];
/// Kata setelah `}` yang melanjutkan pernyataan yang sama.
const CONTINUE_WORDS: &[&str] = &["else", "elseif", "catch", "finally"];

fn is_ident(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// Lewati spasi dan komentar mulai `i`; kembalikan indeks karakter berikutnya.
fn skip_trivia(b: &[char], mut i: usize) -> usize {
    loop {
        while i < b.len() && b[i].is_whitespace() {
            i += 1;
        }
        if i + 1 < b.len() && b[i] == '/' && b[i + 1] == '/' || i < b.len() && b[i] == '#' && b.get(i + 1) != Some(&'[') {
            while i < b.len() && b[i] != '\n' {
                i += 1;
            }
        } else if i + 1 < b.len() && b[i] == '/' && b[i + 1] == '*' {
            i += 2;
            while i + 1 < b.len() && !(b[i] == '*' && b[i + 1] == '/') {
                i += 1;
            }
            i = (i + 2).min(b.len());
        } else {
            return i;
        }
    }
}

fn word_at(b: &[char], i: usize) -> String {
    b[i..].iter().take_while(|c| is_ident(**c)).collect::<String>().to_lowercase()
}

/// Pecah kode menjadi pernyataan tingkat atas: `;` di luar kurung, string,
/// dan komentar; atau `}` penutup blok `if`/`foreach`/`function`/... Tag
/// `<?php` di awal dibuang. Kurung atau string yang belum ditutup → error
/// dengan nomor baris, tanpa ada yang dijalankan.
pub fn split_statements(code: &str, first_line: u32) -> Result<Vec<Stmt>, String> {
    let b: Vec<char> = code.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    let mut line = first_line;
    // Lewati `<?php` di awal kode.
    let lead = skip_ws(&b, 0);
    if b[lead..].iter().take(5).collect::<String>().eq_ignore_ascii_case("<?php") {
        line += b[..lead].iter().filter(|c| **c == '\n').count() as u32;
        i = lead + 5;
    }
    let mut stack: Vec<(char, u32)> = Vec::new();
    let mut start: Option<(usize, u32)> = None;
    let line_at = |from: usize, to: usize, base: u32| base + b[from..to].iter().filter(|c| **c == '\n').count() as u32;
    let mut pos_line = (i, line);
    let cur_line = |idx: usize, pos: &mut (usize, u32)| -> u32 {
        let l = line_at(pos.0, idx, pos.1);
        *pos = (idx, l);
        l
    };
    while i < b.len() {
        let t = skip_trivia(&b, i);
        if t >= b.len() {
            if t > i && b[i..].iter().collect::<String>().trim_start().starts_with("/*") && !b[i..].iter().collect::<String>().contains("*/") {
                return Err(format!("Line {}: a /* comment is not closed.", cur_line(i, &mut pos_line)));
            }
            break;
        }
        i = t;
        let c = b[i];
        if start.is_none() {
            start = Some((i, cur_line(i, &mut pos_line)));
        }
        match c {
            '\'' | '"' | '`' => {
                let l = cur_line(i, &mut pos_line);
                i += 1;
                while i < b.len() && b[i] != c {
                    if b[i] == '\\' {
                        i += 1;
                    }
                    i += 1;
                }
                if i >= b.len() {
                    return Err(format!("Line {}: a {} string is not closed.", l, c));
                }
                i += 1;
            }
            '<' if b[i..].iter().take(3).collect::<String>() == "<<<" => {
                let l = cur_line(i, &mut pos_line);
                let mut j = i + 3;
                while j < b.len() && (b[j] == ' ' || b[j] == '\'' || b[j] == '"') {
                    j += 1;
                }
                let id: String = b[j..].iter().take_while(|c| is_ident(**c)).collect();
                if id.is_empty() {
                    i += 3;
                    continue;
                }
                // Cari baris yang (setelah spasi) diawali penutup heredoc.
                let mut k = j + id.chars().count();
                let mut closed = None;
                while k < b.len() {
                    if b[k] == '\n' {
                        let s = skip_ws_inline(&b, k + 1);
                        let w: String = b[s..].iter().take(id.chars().count()).collect();
                        let after = b.get(s + id.chars().count()).copied();
                        if w == id && !after.is_some_and(is_ident) {
                            closed = Some(s + id.chars().count());
                            break;
                        }
                    }
                    k += 1;
                }
                match closed {
                    Some(e) => i = e,
                    None => return Err(format!("Line {}: the heredoc {} is not closed.", l, id)),
                }
            }
            '(' | '[' | '{' => {
                stack.push((c, cur_line(i, &mut pos_line)));
                i += 1;
            }
            ')' | ']' | '}' => {
                let want = match c {
                    ')' => '(',
                    ']' => '[',
                    _ => '{',
                };
                match stack.pop() {
                    Some((o, _)) if o == want => {}
                    _ => return Err(format!("Line {}: unexpected {}.", cur_line(i, &mut pos_line), c)),
                }
                i += 1;
                if c == '}' && stack.is_empty() {
                    let (s, l) = start.unwrap();
                    let first = word_at(&b, s);
                    let next = skip_trivia(&b, i);
                    let follow = if next < b.len() { word_at(&b, next) } else { String::new() };
                    if BLOCK_WORDS.contains(&first.as_str()) && !CONTINUE_WORDS.contains(&follow.as_str()) && (next >= b.len() || b[next] != ';') {
                        out.push(Stmt { code: b[s..i].iter().collect(), line: l });
                        start = None;
                    }
                }
            }
            ';' if stack.is_empty() => {
                let (s, l) = start.unwrap();
                i += 1;
                let code: String = b[s..i].iter().collect();
                if code.trim() != ";" {
                    out.push(Stmt { code, line: l });
                }
                start = None;
            }
            _ => {
                i += 1;
            }
        }
    }
    if let Some((o, l)) = stack.last() {
        return Err(format!("Line {}: a {} is not closed.", l, o));
    }
    if let Some((s, l)) = start {
        let code: String = b[s..].iter().collect::<String>().trim_end().to_string();
        if !code.is_empty() && code != "?>" {
            out.push(Stmt { code, line: l });
        }
    }
    Ok(out)
}

fn skip_ws(b: &[char], mut i: usize) -> usize {
    while i < b.len() && b[i].is_whitespace() {
        i += 1;
    }
    i
}

fn skip_ws_inline(b: &[char], mut i: usize) -> usize {
    while i < b.len() && (b[i] == ' ' || b[i] == '\t') {
        i += 1;
    }
    i
}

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

// ---------- proses

struct Session {
    window: String,
    php: String,
    child: Mutex<Option<tokio::process::Child>>,
    stdin: tokio::sync::Mutex<tokio::process::ChildStdin>,
    events: tokio::sync::Mutex<mpsc::UnboundedReceiver<Event>>,
    next: AtomicU64,
    boot_ms: u64,
}

impl Session {
    fn kill(&self) {
        let child = self.child.lock().unwrap().take();
        if let Some(mut c) = child {
            let pid = c.id();
            let _ = c.start_kill();
            if let Some(pid) = pid {
                tauri::async_runtime::spawn(crate::sites::process::kill_tree(pid));
            }
        }
    }
    fn exit_code(&self) -> Option<i32> {
        self.child.lock().unwrap().as_mut().and_then(|c| c.try_wait().ok().flatten()).and_then(|s| s.code())
    }
}

#[derive(Default)]
pub struct Tinkers {
    map: Mutex<HashMap<String, Arc<Session>>>,
    starting: tokio::sync::Mutex<()>,
}

fn key(label: &str, folder: &Path) -> String {
    format!("{}|{}", label, display_path(folder))
}

/// Folder harus salah satu folder jendela ini (bukan subfolder, bukan folder lain).
fn window_folder(roots: &EditorRoots, label: &str, folder: &str) -> Result<PathBuf, String> {
    let want = std::fs::canonicalize(folder).map_err(|e| format!("{}: {}", folder, e))?;
    roots.folders(label)?.into_iter().find(|f| *f == want).ok_or_else(|| "this folder is not open in this window".to_string())
}

/// Alasan folder tidak bisa menjalankan Tinker, atau `None` bila bisa.
pub fn not_ready_reason(dir: &Path) -> Option<String> {
    let shown = display_path(dir);
    if shown.starts_with("\\\\") {
        return Some("Tinker does not run in WSL or network folders yet.".into());
    }
    if !dir.join("artisan").is_file() {
        return Some("This folder is not a Laravel project (there is no artisan file).".into());
    }
    if !dir.join("vendor").join("autoload.php").is_file() {
        return Some("vendor is missing. Run composer install in this project first.".into());
    }
    if !dir.join("vendor").join("laravel").join("tinker").is_dir() {
        return Some("laravel/tinker is not installed in this project. Add it with composer require laravel/tinker --dev.".into());
    }
    None
}

/// Cari program di PATH tertentu (PATH hasil `mise env`), dengan PATHEXT di Windows.
pub fn find_in_path(name: &str, path: &std::ffi::OsStr) -> Option<PathBuf> {
    let exts: Vec<String> = if cfg!(windows) {
        std::env::var("PATHEXT").unwrap_or_else(|_| ".COM;.EXE;.BAT;.CMD".into()).split(';').map(|e| e.to_lowercase()).collect()
    } else {
        vec![String::new()]
    };
    for dir in std::env::split_paths(path) {
        for ext in &exts {
            let p = dir.join(format!("{}{}", name, ext));
            if p.is_file() {
                return Some(p);
            }
        }
    }
    None
}

fn nonce() -> String {
    let mut buf = [0u8; 8];
    if getrandom::getrandom(&mut buf).is_err() {
        let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
        buf.copy_from_slice(&(t as u64 ^ std::process::id() as u64).to_le_bytes());
    }
    buf.iter().map(|b| format!("{:02x}", b)).collect()
}

/// Environment project: `mise env` folder itu lalu environment project Kova
/// yang foldernya sama (menimpa mise), seperti Start di `sites::process`.
async fn project_env(app: &tauri::AppHandle, dir: &Path) -> (HashMap<String, String>, Option<String>) {
    let mut env = HashMap::new();
    let mut note = None;
    if crate::mise::version().await.is_some() {
        match crate::mise::env_for(dir).await {
            Ok(e) => env.extend(e),
            Err(e) => note = Some(format!("mise env failed ({}); using the PHP on PATH", e)),
        }
    }
    if let Ok(cfg) = crate::commands::config::load_config(app) {
        if let Some(p) = cfg.projects.iter().find(|p| !p.wsl && !p.path.is_empty() && std::fs::canonicalize(&p.path).ok().as_deref() == Some(dir)) {
            env.extend(p.effective_env());
        }
    }
    (env, note)
}

async fn start(app: &tauri::AppHandle, label: &str, dir: &Path) -> Result<Arc<Session>, String> {
    if let Some(r) = not_ready_reason(dir) {
        return Err(r);
    }
    let (env, _note) = project_env(app, dir).await;
    let path_var = env.iter().find(|(k, _)| k.eq_ignore_ascii_case("PATH")).map(|(_, v)| std::ffi::OsString::from(v));
    let php = path_var
        .as_deref()
        .and_then(|p| find_in_path("php", p))
        .or_else(|| super::lsp::which("php"))
        .ok_or("PHP was not found. Install PHP for this project in Kova (Runtimes) or add it to PATH.")?;
    let mut cmd = crate::commands::util::silent_command(&php.to_string_lossy());
    cmd.args(["artisan", "tinker"])
        .current_dir(dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .envs(&env)
        .env("NO_COLOR", "1")
        .env("TERM", "dumb")
        .kill_on_drop(true);
    #[cfg(unix)]
    cmd.process_group(0);
    let began = Instant::now();
    let mut child = cmd.spawn().map_err(|e| format!("could not run php artisan tinker: {}", e))?;
    #[cfg(windows)]
    if let Some(pid) = child.id() {
        let _ = crate::sites::process::job::assign(pid);
    }
    let mut stdin = child.stdin.take().ok_or("tinker has no stdin")?;
    let stdout = child.stdout.take().ok_or("tinker has no stdout")?;
    let stderr = child.stderr.take().ok_or("tinker has no stderr")?;
    let nonce = nonce();
    let (tx, mut rx) = mpsc::unbounded_channel();
    {
        let (tx, nonce) = (tx.clone(), nonce.clone());
        tauri::async_runtime::spawn(async move {
            let mut r = BufReader::new(stdout);
            let mut buf = Vec::new();
            loop {
                buf.clear();
                match (&mut r).take(MAX_LINE).read_until(b'\n', &mut buf).await {
                    Ok(0) | Err(_) => break,
                    Ok(_) => {
                        let line = String::from_utf8_lossy(&buf);
                        for ev in parse_line(line.trim_end_matches(['\n', '\r']), &nonce) {
                            if tx.send(ev).is_err() {
                                return;
                            }
                        }
                    }
                }
            }
            let _ = tx.send(Event::Exit);
        });
    }
    {
        let tx = tx.clone();
        tauri::async_runtime::spawn(async move {
            let mut lines = BufReader::new(stderr).lines();
            while let Ok(Some(l)) = lines.next_line().await {
                if tx.send(Event::Stderr(crate::sites::process::strip_ansi(&l))).is_err() {
                    return;
                }
            }
        });
    }
    let session = |php: String, stdin: tokio::process::ChildStdin, rx: mpsc::UnboundedReceiver<Event>, child: tokio::process::Child| Session {
        window: label.to_string(),
        php,
        child: Mutex::new(Some(child)),
        stdin: tokio::sync::Mutex::new(stdin),
        events: tokio::sync::Mutex::new(rx),
        next: AtomicU64::new(0),
        boot_ms: began.elapsed().as_millis() as u64,
    };
    if let Err(e) = stdin.write_all(bootstrap(&nonce).as_bytes()).await {
        let _ = child.start_kill();
        return Err(format!("could not talk to tinker: {}", e));
    }
    let _ = stdin.flush().await;
    // Tunggu penanda siap; simpan baris awal untuk pesan bila gagal.
    let deadline = tokio::time::Instant::now() + BOOT_TIMEOUT;
    let mut early: Vec<String> = Vec::new();
    let tail = |early: &[String]| {
        let lines: Vec<&str> = early.iter().map(String::as_str).filter(|l| !l.trim().is_empty()).collect();
        let from = lines.len().saturating_sub(6);
        lines[from..].join("\n")
    };
    loop {
        let ev = tokio::time::timeout_at(deadline, rx.recv()).await;
        match ev {
            Ok(Some(Event::Ready(v))) => return Ok(Arc::new(session(v, stdin, rx, child))),
            Ok(Some(Event::Text(t))) | Ok(Some(Event::Stderr(t))) => {
                early.push(t);
                if early.len() > 50 {
                    early.remove(0);
                }
            }
            Ok(Some(Event::Exit)) | Ok(None) => {
                let code = child.try_wait().ok().flatten().and_then(|s| s.code());
                let t = tail(&early);
                return Err(format!(
                    "Tinker stopped while starting{}.{}",
                    code.map(|c| format!(" (exit code {})", c)).unwrap_or_default(),
                    if t.is_empty() { String::new() } else { format!("\n{}", t) }
                ));
            }
            Ok(Some(_)) => {}
            Err(_) => {
                let s = session(String::new(), stdin, rx, child);
                s.kill();
                let t = tail(&early);
                return Err(format!(
                    "Tinker did not start within {} s.{}",
                    BOOT_TIMEOUT.as_secs(),
                    if t.is_empty() { String::new() } else { format!("\n{}", t) }
                ));
            }
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TinkerInfo {
    /// Alasan tidak bisa dijalankan; `None` = bisa.
    pub reason: Option<String>,
    pub running: bool,
    pub php: Option<String>,
}

/// Bisa tidaknya Tinker di folder ini (tanpa menjalankan apa pun).
#[tauri::command]
pub fn tinker_check(window: tauri::WebviewWindow, roots: tauri::State<'_, EditorRoots>, tinkers: tauri::State<'_, Tinkers>, folder: String) -> Result<TinkerInfo, String> {
    let dir = window_folder(&roots, window.label(), &folder)?;
    let s = tinkers.map.lock().unwrap().get(&key(window.label(), &dir)).cloned();
    Ok(TinkerInfo { reason: not_ready_reason(&dir), running: s.is_some(), php: s.map(|s| s.php.clone()) })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RunResult {
    pub statements: Vec<StmtResult>,
    /// Lama run dalam ms (tanpa waktu boot).
    pub ms: u64,
    /// Waktu boot bila run ini menyalakan Tinker.
    pub booted_ms: Option<u64>,
    pub php: String,
    pub timed_out: bool,
    /// Proses berhenti di tengah run (mis. `exit` atau fatal error).
    pub ended: Option<String>,
    pub truncated: bool,
}

/// Jalankan pilihan (atau seluruh isi tab) di Tinker folder ini. Hanya
/// dipanggil dari aksi Run pengguna. Tinker dinyalakan bila belum berjalan.
#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn tinker_run(
    app: tauri::AppHandle,
    window: tauri::WebviewWindow,
    roots: tauri::State<'_, EditorRoots>,
    tinkers: tauri::State<'_, Tinkers>,
    folder: String,
    text: String,
    from: usize,
    to: usize,
) -> Result<RunResult, String> {
    let label = window.label().to_string();
    let dir = window_folder(&roots, &label, &folder)?;
    let (code, first) = select_code(&text, from, to);
    let stmts = split_statements(&code, first)?;
    if stmts.is_empty() {
        return Err("There is no PHP code to run. Write a statement such as User::count(); first.".into());
    }
    if stmts.len() > MAX_STATEMENTS {
        return Err(format!("This run has {} statements. Run at most {} at a time.", stmts.len(), MAX_STATEMENTS));
    }
    let k = key(&label, &dir);
    let mut booted = None;
    let sess = {
        let _guard = tinkers.starting.lock().await;
        let existing = tinkers.map.lock().unwrap().get(&k).cloned();
        match existing {
            Some(s) => s,
            None => {
                let s = start(&app, &label, &dir).await?;
                booted = Some(s.boot_ms);
                tinkers.map.lock().unwrap().insert(k.clone(), s.clone());
                s
            }
        }
    };
    let Ok(mut rx) = sess.events.try_lock() else {
        return Err("busy: Tinker is still running the previous code.".into());
    };
    // Sisa event dari run yang dibatalkan sebelumnya dibuang.
    while let Ok(ev) = rx.try_recv() {
        if ev == Event::Exit {
            drop(rx);
            forget(&tinkers, &k, &sess);
            return Err("Tinker stopped. Run again to start a new session.".into());
        }
    }
    let id = sess.next.fetch_add(1, Ordering::Relaxed) + 1;
    let req = serde_json::json!({ "id": id, "code": stmts.iter().map(|s| s.code.as_str()).collect::<Vec<_>>() });
    let began = Instant::now();
    {
        let mut stdin = sess.stdin.lock().await;
        let line = format!("{}\n", req);
        if stdin.write_all(line.as_bytes()).await.is_err() || stdin.flush().await.is_err() {
            drop(rx);
            forget(&tinkers, &k, &sess);
            return Err("Tinker stopped. Run again to start a new session.".into());
        }
    }
    let mut col = Collector::new(id, &stmts);
    let deadline = tokio::time::Instant::now() + RUN_TIMEOUT;
    let mut timed_out = false;
    let mut ended = None;
    loop {
        match tokio::time::timeout_at(deadline, rx.recv()).await {
            Ok(Some(Event::Exit)) | Ok(None) => {
                // Sisa stderr bisa datang setelah stdout tertutup.
                tokio::time::sleep(Duration::from_millis(100)).await;
                while let Ok(ev) = rx.try_recv() {
                    col.apply(ev);
                }
                let code = sess.exit_code();
                ended = Some(match code {
                    Some(c) => format!("Tinker stopped with exit code {}.", c),
                    None => "Tinker stopped.".to_string(),
                });
                col.finish();
                break;
            }
            Ok(Some(ev)) => {
                if col.apply(ev) {
                    break;
                }
            }
            Err(_) => {
                timed_out = true;
                col.finish();
                break;
            }
        }
    }
    drop(rx);
    if timed_out || ended.is_some() {
        forget(&tinkers, &k, &sess);
    }
    Ok(RunResult {
        statements: col.stmts,
        ms: began.elapsed().as_millis() as u64,
        booted_ms: booted,
        php: sess.php.clone(),
        timed_out,
        ended,
        truncated: col.truncated,
    })
}

fn forget(tinkers: &Tinkers, k: &str, sess: &Arc<Session>) {
    let mut map = tinkers.map.lock().unwrap();
    if map.get(k).is_some_and(|s| Arc::ptr_eq(s, sess)) {
        map.remove(k);
    }
    drop(map);
    sess.kill();
}

/// Hentikan Tinker folder ini (variabel hilang). Run berikutnya menyalakan ulang.
#[tauri::command]
pub fn tinker_stop(window: tauri::WebviewWindow, roots: tauri::State<'_, EditorRoots>, tinkers: tauri::State<'_, Tinkers>, folder: String) -> Result<(), String> {
    let dir = window_folder(&roots, window.label(), &folder)?;
    let k = key(window.label(), &dir);
    let s = tinkers.map.lock().unwrap().remove(&k);
    if let Some(s) = s {
        s.kill();
    }
    Ok(())
}

/// Hentikan semua Tinker milik jendela yang ditutup.
pub fn stop_window(app: &tauri::AppHandle, label: &str) {
    let Some(t) = app.try_state::<Tinkers>() else { return };
    let gone: Vec<Arc<Session>> = {
        let mut map = t.map.lock().unwrap();
        let keys: Vec<String> = map.iter().filter(|(_, s)| s.window == label).map(|(k, _)| k.clone()).collect();
        keys.into_iter().filter_map(|k| map.remove(&k)).collect()
    };
    for s in gone {
        s.kill();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn codes(src: &str) -> Vec<(String, u32)> {
        split_statements(src, 1).unwrap().into_iter().map(|s| (s.code, s.line)).collect()
    }

    #[test]
    fn selection_or_whole_text() {
        let text = "<?php\nInvoice::count();\n\nCustomer::first();\n";
        assert_eq!(select_code(text, 3, 3), (text.to_string(), 1));
        let from = text.find("Customer").unwrap();
        let (code, line) = select_code(text, from + 18, from);
        assert_eq!(code, "Customer::first();");
        assert_eq!(line, 4);
        // Offset UTF-16: emoji dihitung dua unit.
        let t = "$a = '\u{1F600}';\n$b = 2;";
        let start = "$a = '\u{1F600}';\n".encode_utf16().count();
        assert_eq!(select_code(t, start, start + 7), ("$b = 2;".to_string(), 2));
    }

    #[test]
    fn splits_top_level_statements_with_lines() {
        let src = "<?php\n// Tinker scratch\nInvoice::query()->count();\n\nInvoice::latest()->first()?->amount;\n$x = ['a' => 1, 'b' => 'x;y'];\nCustomer::where('email', 'billing@example.com')->exists()";
        assert_eq!(
            codes(src),
            vec![
                ("Invoice::query()->count();".to_string(), 3),
                ("Invoice::latest()->first()?->amount;".to_string(), 5),
                ("$x = ['a' => 1, 'b' => 'x;y'];".to_string(), 6),
                ("Customer::where('email', 'billing@example.com')->exists()".to_string(), 7),
            ]
        );
    }

    #[test]
    fn blocks_end_at_their_closing_brace() {
        let src = "if ($a) {\n  echo 1;\n} else {\n  echo 2;\n}\nforeach ($xs as $x) { echo $x; }\n$f = function () { return 1; };\nfunction kova_demo() { return 2; }\ndo { $i++; } while ($i < 3);\ntry { x(); } catch (\\Throwable $e) { }\nfinally_done();";
        let got: Vec<String> = codes(src).into_iter().map(|(c, _)| c).collect();
        assert_eq!(
            got,
            vec![
                "if ($a) {\n  echo 1;\n} else {\n  echo 2;\n}",
                "foreach ($xs as $x) { echo $x; }",
                "$f = function () { return 1; };",
                "function kova_demo() { return 2; }",
                "do { $i++; } while ($i < 3);",
                "try { x(); } catch (\\Throwable $e) { }",
                "finally_done();",
            ]
        );
    }

    #[test]
    fn strings_comments_and_heredoc_do_not_split() {
        let src = "echo \"a;b\\\"c\"; # note; here\n/* x; y */ $s = <<<EOT\nline; {\nEOT;\n$t = 'ok';";
        let got: Vec<String> = codes(src).into_iter().map(|(c, _)| c).collect();
        assert_eq!(got, vec!["echo \"a;b\\\"c\";", "$s = <<<EOT\nline; {\nEOT;", "$t = 'ok';"]);
        assert_eq!(codes("#[Attr] function f() {}").len(), 1);
        assert!(codes("// only a comment\n").is_empty());
    }

    #[test]
    fn unfinished_code_is_refused_with_a_line() {
        assert_eq!(split_statements("$a = 1;\nfoo(1,\n", 1).unwrap_err(), "Line 2: a ( is not closed.");
        assert_eq!(split_statements("echo 'x;", 3).unwrap_err(), "Line 3: a ' string is not closed.");
        assert_eq!(split_statements("$a = [1);", 1).unwrap_err(), "Line 1: unexpected ).");
        assert!(split_statements("$s = <<<EOT\nno end", 1).unwrap_err().contains("heredoc EOT"));
    }

    #[test]
    fn parses_markers_and_text() {
        let n = "abc";
        assert_eq!(parse_line("\u{1e}KOVA:abc:ready:8.4.1", n), vec![Event::Ready("8.4.1".into())]);
        assert_eq!(parse_line("\u{1e}KOVA:abc:begin:2", n), vec![Event::Begin(2)]);
        assert_eq!(parse_line("partial\u{1e}KOVA:abc:done:7", n), vec![Event::Text("partial".into()), Event::Done(7)]);
        assert_eq!(parse_line("\u{1b}[32mhi\u{1b}[0m", n), vec![Event::Text("hi".into())]);
        // Nonce lain (mis. dicetak kode pengguna) hanyalah teks.
        assert_eq!(parse_line("\u{1e}KOVA:zzz:done:1", n).len(), 1);
        let r = parse_line(r#"\u{1e}KOVA:abc:result:0:{"kind":"value","text":"248","out":"","cut":false}"#.replace("\\u{1e}", "\u{1e}").as_str(), n);
        assert_eq!(r, vec![Event::Result(0, Outcome { kind: "value".into(), text: Some("248".into()), out: Some(String::new()), ..Default::default() })]);
        let bad = parse_line("\u{1e}KOVA:abc:result:1:{nope", n);
        assert!(matches!(&bad[0], Event::Result(1, o) if o.kind == "error"));
    }

    #[test]
    fn collector_builds_results_per_statement() {
        let stmts = split_statements("Invoice::count();\necho 'hi';\nInvoce::count();\n$after = 1;", 1).unwrap();
        let mut c = Collector::new(5, &stmts);
        let evs = vec![
            Event::Begin(0),
            Event::Result(0, Outcome { kind: "value".into(), text: Some("248".into()), ..Default::default() }),
            Event::Begin(1),
            Event::Text("dumped".into()),
            Event::Result(1, Outcome { kind: "none".into(), out: Some("hi".into()), ..Default::default() }),
            Event::Begin(2),
            Event::Result(2, Outcome { kind: "error".into(), class: Some("Error".into()), text: Some("Class \"Invoce\" not found".into()), line: Some(1), ..Default::default() }),
            Event::Done(4),
        ];
        for e in evs {
            assert!(!c.apply(e));
        }
        assert!(c.apply(Event::Done(5)));
        assert_eq!(c.stmts[0].value.as_deref(), Some("248"));
        assert_eq!(c.stmts[1].status, "none");
        assert_eq!(c.stmts[1].output, "dumped\nhi");
        let e = c.stmts[2].error.as_ref().unwrap();
        assert_eq!((e.class.as_str(), e.line), ("Error", 3));
        assert_eq!(c.stmts[3].status, "skipped");
        // Baris error dari `eval` tidak lewat dari baris terakhir pernyataan.
        let mut c = Collector::new(1, &stmts[..1]);
        c.apply(Event::Result(0, Outcome { kind: "error".into(), line: Some(2), ..Default::default() }));
        assert_eq!(c.stmts[0].error.as_ref().unwrap().line, 1);
    }

    #[test]
    fn collector_caps_output() {
        let stmts = vec![Stmt { code: "x();".into(), line: 1 }];
        let mut c = Collector::new(1, &stmts);
        c.apply(Event::Begin(0));
        let big = "é".repeat(MAX_OUTPUT);
        c.apply(Event::Text(big));
        c.apply(Event::Text("more".into()));
        assert!(c.truncated);
        assert!(c.stmts[0].output.len() <= MAX_OUTPUT);
    }

    #[test]
    fn bootstrap_is_one_line_with_the_nonce() {
        let b = bootstrap("n0nce");
        assert_eq!(b.matches('\n').count(), 1);
        assert!(b.ends_with('\n'));
        assert!(b.contains("KOVA:n0nce:ready:") && !b.contains("NONCE") && !b.contains("CAP"));
        assert!(!b.contains("//"));
    }

    #[test]
    fn readiness_reasons() {
        let dir = std::env::temp_dir().join(format!("kova-tinker-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        assert!(not_ready_reason(&dir).unwrap().contains("not a Laravel project"));
        std::fs::write(dir.join("artisan"), "").unwrap();
        assert!(not_ready_reason(&dir).unwrap().contains("composer install"));
        std::fs::create_dir_all(dir.join("vendor/laravel/tinker")).unwrap();
        std::fs::write(dir.join("vendor/autoload.php"), "").unwrap();
        assert_eq!(not_ready_reason(&dir), None);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
