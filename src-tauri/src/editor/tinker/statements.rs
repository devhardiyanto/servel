use serde::Serialize;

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
