use super::output::Outcome;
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
