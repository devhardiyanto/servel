//! Search seluruh workspace (MVP 2) dengan mesin ripgrep: `ignore` untuk
//! berjalan di folder (ikut .gitignore), `grep-searcher` untuk membaca file
//! (lewati file biner, BOM UTF-16 dibaca), `regex` untuk posisi dan teks pengganti.
//!
//! Hasil dikirim per file lewat `Channel` selama pencarian berjalan. Kolom
//! dihitung dalam unit UTF-16 (sama dengan CodeMirror dan LSP), baris mulai 0.

use grep_regex::RegexMatcherBuilder;
use grep_searcher::{sinks::Lossy, BinaryDetection, SearcherBuilder};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use tauri::ipc::Channel;

use super::EditorRoots;

/// Batas hasil supaya halaman tidak tenggelam.
const MAX_MATCHES: usize = 20_000;
const MAX_PER_FILE: usize = 1_000;
/// Panjang potongan baris yang dikirim untuk ditampilkan.
const PREVIEW: usize = 240;

#[derive(Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Query {
    pub pattern: String,
    pub regex: bool,
    pub case_sensitive: bool,
    pub whole_word: bool,
    /// Glob dipisah koma, mis. `*.php, src/**`.
    pub include: String,
    pub exclude: String,
    /// Diisi bila pengguna ingin pratinjau Replace.
    pub replace: Option<String>,
    /// Cari juga di file yang dilewati .gitignore.
    pub ignored: bool,
}

#[derive(Serialize, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Hit {
    /// Baris (mulai 0).
    pub line: u32,
    /// Kolom [awal, akhir) tiap kecocokan di baris penuh (UTF-16).
    pub ranges: Vec<[u32; 2]>,
    /// Teks yang cocok, untuk memastikan baris belum berubah saat Replace.
    pub found: Vec<String>,
    /// Teks pengganti per kecocokan (bila `replace` diisi).
    pub replaced: Option<Vec<String>>,
    /// Potongan baris untuk ditampilkan dan offset-nya (UTF-16) di baris penuh.
    pub preview: String,
    pub offset: u32,
}

#[derive(Default)]
pub struct Searches {
    next: AtomicU64,
    running: Mutex<HashMap<String, (u64, Arc<AtomicBool>)>>,
}

/// Pola regex akhir: teks biasa di-escape; whole word memakai `\b` di sisi
/// yang berupa huruf/angka (supaya `$user` tetap bisa dicari utuh).
pub fn pattern(q: &Query) -> String {
    let body = if q.regex { q.pattern.clone() } else { regex::escape(&q.pattern) };
    if !q.whole_word {
        return body;
    }
    if q.regex {
        return format!(r"\b(?:{})\b", body);
    }
    let word = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || c == '_');
    let l = if word(q.pattern.chars().next()) { r"\b" } else { "" };
    let r = if word(q.pattern.chars().last()) { r"\b" } else { "" };
    format!("{}(?:{}){}", l, body, r)
}

pub fn build_regex(q: &Query) -> Result<regex::Regex, String> {
    regex::RegexBuilder::new(&pattern(q)).case_insensitive(!q.case_sensitive).build().map_err(|e| format!("regex: {}", e))
}

fn utf16_len(s: &str) -> u32 {
    s.encode_utf16().count() as u32
}

/// Semua kecocokan di satu baris (tanpa akhir baris).
pub fn hits_in_line(re: &regex::Regex, line_no: u32, line: &str, replace: Option<&str>, literal: bool) -> Option<Hit> {
    let mut ranges = Vec::new();
    let mut found = Vec::new();
    let mut replaced = replace.map(|_| Vec::new());
    for caps in re.captures_iter(line) {
        let m = caps.get(0).unwrap();
        if m.start() == m.end() {
            continue;
        }
        let s = utf16_len(&line[..m.start()]);
        ranges.push([s, s + utf16_len(m.as_str())]);
        found.push(m.as_str().to_string());
        if let (Some(r), Some(out)) = (replace, replaced.as_mut()) {
            if literal {
                out.push(r.to_string());
            } else {
                let mut dst = String::new();
                caps.expand(r, &mut dst);
                out.push(dst);
            }
        }
        if ranges.len() >= MAX_PER_FILE {
            break;
        }
    }
    if ranges.is_empty() {
        return None;
    }
    // Potongan baris: mulai sedikit sebelum kecocokan pertama.
    let units: Vec<u16> = line.encode_utf16().collect();
    let first = ranges[0][0] as usize;
    let start = first.saturating_sub(40);
    let end = (start + PREVIEW).min(units.len());
    let preview = String::from_utf16_lossy(&units[start..end]);
    Some(Hit { line: line_no, ranges, found, replaced, preview, offset: start as u32 })
}

fn overrides(root: &std::path::Path, q: &Query) -> Result<ignore::overrides::Override, String> {
    let mut b = ignore::overrides::OverrideBuilder::new(root);
    let split = |s: &str| s.split(',').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect::<Vec<_>>();
    for g in split(&q.include) {
        b.add(&g).map_err(|e| format!("glob: {}", e))?;
    }
    for g in split(&q.exclude) {
        b.add(&format!("!{}", g.trim_start_matches('!'))).map_err(|e| format!("glob: {}", e))?;
    }
    b.build().map_err(|e| format!("glob: {}", e))
}

/// Jalankan pencarian; `emit` dipanggil per file. Mengembalikan (file, kecocokan, terpotong).
/// Isi folder `skip` tidak dibaca (folder workspace di dalam folder ini).
pub fn run(root: &std::path::Path, skip: Vec<PathBuf>, q: &Query, cancel: &AtomicBool, emit: &(dyn Fn(String, Vec<Hit>) + Sync)) -> Result<(usize, usize, bool), String> {
    if q.pattern.is_empty() {
        return Ok((0, 0, false));
    }
    let re = build_regex(q)?;
    let matcher = RegexMatcherBuilder::new().case_insensitive(!q.case_sensitive).build(&pattern(q)).map_err(|e| format!("regex: {}", e))?;
    let ov = overrides(root, q)?;
    let files = AtomicUsize::new(0);
    let matches = AtomicUsize::new(0);
    let truncated = AtomicBool::new(false);
    let walker = ignore::WalkBuilder::new(root).standard_filters(!q.ignored).hidden(false).overrides(ov).filter_entry(move |e| e.file_name() != ".git" && !skip.iter().any(|s| s == e.path())).build_parallel();
    walker.run(|| {
        let re = re.clone();
        let matcher = matcher.clone();
        let mut searcher = SearcherBuilder::new().line_number(true).binary_detection(BinaryDetection::quit(0)).build();
        let (files, matches, truncated) = (&files, &matches, &truncated);
        Box::new(move |entry| {
            use ignore::WalkState;
            if cancel.load(Ordering::Relaxed) || truncated.load(Ordering::Relaxed) {
                return WalkState::Quit;
            }
            let Ok(e) = entry else { return WalkState::Continue };
            if !e.file_type().is_some_and(|t| t.is_file()) {
                return WalkState::Continue;
            }
            let mut hits = Vec::new();
            let _ = searcher.search_path(&matcher, e.path(), Lossy(|lnum, line| {
                let line = line.trim_end_matches(['\n', '\r']);
                if let Some(h) = hits_in_line(&re, (lnum - 1) as u32, line, q.replace.as_deref(), !q.regex) {
                    hits.push(h);
                }
                Ok(hits.len() < MAX_PER_FILE)
            }));
            if !hits.is_empty() {
                let n: usize = hits.iter().map(|h| h.ranges.len()).sum();
                files.fetch_add(1, Ordering::Relaxed);
                if matches.fetch_add(n, Ordering::Relaxed) + n >= MAX_MATCHES {
                    truncated.store(true, Ordering::Relaxed);
                }
                emit(super::fs::display_path(e.path()), hits);
            }
            WalkState::Continue
        })
    });
    Ok((files.load(Ordering::Relaxed), matches.load(Ordering::Relaxed), truncated.load(Ordering::Relaxed)))
}

/// Mulai pencarian di folder jendela ini. Pencarian sebelumnya dari jendela
/// yang sama dibatalkan. Pesan: `{file, hits}` lalu `{done, files, matches, truncated}`
/// atau `{error}`.
#[tauri::command]
pub fn editor_search(
    window: tauri::WebviewWindow,
    roots: tauri::State<'_, EditorRoots>,
    searches: tauri::State<'_, Searches>,
    query: Query,
    on_result: Channel<serde_json::Value>,
) -> Result<u64, String> {
    let folders: Vec<PathBuf> = roots.folders(window.label())?;
    let id = searches.next.fetch_add(1, Ordering::Relaxed) + 1;
    let cancel = Arc::new(AtomicBool::new(false));
    if let Some((_, old)) = searches.running.lock().unwrap().insert(window.label().to_string(), (id, cancel.clone())) {
        old.store(true, Ordering::Relaxed);
    }
    std::thread::spawn(move || {
        let ch = on_result.clone();
        let emit = move |path: String, hits: Vec<Hit>| {
            let _ = ch.send(json!({ "file": path, "hits": hits }));
        };
        // Workspace: tiap folder dicari bergantian.
        let (mut files, mut matches, mut truncated) = (0, 0, false);
        let mut error = None;
        for root in &folders {
            match run(root, EditorRoots::nested(&folders, root), &query, &cancel, &emit) {
                Ok((f, m, t)) => {
                    files += f;
                    matches += m;
                    truncated |= t;
                }
                Err(e) => {
                    error = Some(e);
                    break;
                }
            }
            if truncated || cancel.load(Ordering::Relaxed) {
                break;
            }
        }
        let msg = match error {
            None => json!({ "done": true, "files": files, "matches": matches, "truncated": truncated, "cancelled": cancel.load(Ordering::Relaxed) }),
            Some(e) => json!({ "error": e }),
        };
        let _ = on_result.send(msg);
    });
    Ok(id)
}

#[tauri::command]
pub fn editor_search_cancel(window: tauri::WebviewWindow, searches: tauri::State<'_, Searches>) {
    if let Some((_, c)) = searches.running.lock().unwrap().remove(window.label()) {
        c.store(true, Ordering::Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn q(p: &str) -> Query {
        Query { pattern: p.into(), ..Default::default() }
    }

    #[test]
    fn patterns() {
        assert_eq!(pattern(&q("a.b")), r"a\.b");
        let mut w = q("user");
        w.whole_word = true;
        assert_eq!(pattern(&w), r"\b(?:user)\b");
        let mut w = q("$user");
        w.whole_word = true;
        assert_eq!(pattern(&w), r"(?:\$user)\b");
    }

    #[test]
    fn columns_are_utf16_and_replace_expands() {
        let mut query = q(r"(\w+)@x");
        query.regex = true;
        query.replace = Some("$1@y".into());
        let re = build_regex(&query).unwrap();
        let h = hits_in_line(&re, 3, "é😀 ab@x cd@x", query.replace.as_deref(), false).unwrap();
        // é = 1 unit, 😀 = 2 unit, spasi 1: "ab@x" mulai di kolom 4.
        assert_eq!(h.ranges, vec![[4, 8], [9, 13]]);
        assert_eq!(h.found, vec!["ab@x", "cd@x"]);
        assert_eq!(h.replaced, Some(vec!["ab@y".into(), "cd@y".into()]));
        assert_eq!(h.line, 3);
        // Teks biasa: `$1` tidak diekspansi.
        let lit = Query { pattern: "ab".into(), replace: Some("$1".into()), ..Default::default() };
        let h = hits_in_line(&build_regex(&lit).unwrap(), 0, "ab", lit.replace.as_deref(), true).unwrap();
        assert_eq!(h.replaced, Some(vec!["$1".into()]));
    }

    #[test]
    fn walks_with_globs_and_skips_binary() {
        let dir = std::env::temp_dir().join(format!("kova-search-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("app")).unwrap();
        std::fs::create_dir_all(dir.join("vendor")).unwrap();
        std::fs::write(dir.join("app/User.php"), "<?php\nclass User {}\n// user here\n").unwrap();
        std::fs::write(dir.join("vendor/x.php"), "User\n").unwrap();
        std::fs::write(dir.join("app/bin.dat"), b"User\0\0").unwrap();
        std::fs::write(dir.join("notes.md"), "User\n").unwrap();
        let root = std::fs::canonicalize(&dir).unwrap();
        let got = Mutex::new(Vec::new());
        let emit = |p: String, h: Vec<Hit>| got.lock().unwrap().push((p, h.len()));
        let mut query = q("user");
        query.include = "*.php".into();
        query.exclude = "vendor/**".into();
        let (files, matches, truncated) = run(&root, Vec::new(), &query, &AtomicBool::new(false), &emit).unwrap();
        let got = got.into_inner().unwrap();
        assert_eq!((files, matches, truncated), (1, 2, false), "{:?}", got);
        assert!(got[0].0.ends_with("User.php"));
        query.case_sensitive = true;
        query.include.clear();
        query.exclude.clear();
        let (files, matches, _) = run(&root, Vec::new(), &query, &AtomicBool::new(false), &|_, _| {}).unwrap();
        assert_eq!((files, matches), (1, 1));
        // Folder workspace di dalam folder ini dibaca sebagai folder sendiri.
        let nested = EditorRoots::nested(&[root.clone(), root.join("app")], &root);
        let (files, _, _) = run(&root, nested, &q("user"), &AtomicBool::new(false), &|_, _| {}).unwrap();
        assert_eq!(files, 2);
        // File di .gitignore dilewati, kecuali diminta. `.ignore` dipakai karena berlaku tanpa repo git.
        std::fs::write(dir.join(".ignore"), "vendor/\n").unwrap();
        let mut query = q("user");
        query.include = "*.php".into();
        assert_eq!(run(&root, Vec::new(), &query, &AtomicBool::new(false), &|_, _| {}).unwrap().0, 1);
        query.ignored = true;
        assert_eq!(run(&root, Vec::new(), &query, &AtomicBool::new(false), &|_, _| {}).unwrap().0, 2);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
