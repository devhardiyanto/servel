use super::servers::{find, npm_package_dir, PHP_HINT};
use super::*;

#[tokio::test]
async fn frames_round_trip() {
    let mut data = frame(br#"{"a":1}"#);
    data.extend(frame("{\"b\":\"é\"}".as_bytes()));
    let mut r = BufReader::new(&data[..]);
    assert_eq!(read_message(&mut r).await.unwrap(), br#"{"a":1}"#);
    assert_eq!(String::from_utf8(read_message(&mut r).await.unwrap()).unwrap(), "{\"b\":\"é\"}");
    assert!(read_message(&mut r).await.is_none());
}

#[test]
fn merges_completion_definition_and_hover() {
    let c = merge_results("textDocument/completion", Some(json!([{ "label": "a" }])), Some(json!({ "isIncomplete": true, "items": [{ "label": "b" }] })));
    assert_eq!(c, json!({ "isIncomplete": true, "items": [{ "label": "a" }, { "label": "b" }] }));
    let d = merge_results("textDocument/definition", Some(json!({ "uri": "x" })), Some(Value::Null));
    assert_eq!(d, json!([{ "uri": "x" }]));
    let h = merge_results("textDocument/hover", Some(Value::Null), Some(json!({ "contents": "t" })));
    assert_eq!(h, json!({ "contents": "t" }));
}

#[test]
fn missing_servers_name_what_to_install() {
    let e = find("kova-no-such-server", &["--stdio"], PHP_HINT).err().unwrap();
    assert!(e.starts_with("missing: kova-no-such-server was not found."), "{}", e);
    assert!(PHP_HINT.contains("npm install -g intelephense") && PHP_HINT.contains("no licence key"));
}

#[test]
fn section_lookup() {
    let s = json!({ "vtsls": { "tsserver": { "x": 1 } } });
    assert_eq!(section(&s, Some("vtsls.tsserver")), json!({ "x": 1 }));
    assert_eq!(section(&s, Some("php")), Value::Null);
}

#[test]
fn uri_from_windows_and_unix_paths() {
    assert_eq!(path_uri(Path::new(r"C:\dev\acme api")), "file:///C:/dev/acme%20api");
    assert_eq!(path_uri(Path::new("/home/dev/x")), "file:///home/dev/x");
}

#[test]
fn npm_package_dir_next_to_shim() {
    let dir = std::env::temp_dir().join(format!("kova-npm-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("node_modules/@vue/language-server")).unwrap();
    let bin = dir.join("vue-language-server.cmd");
    std::fs::write(&bin, "").unwrap();
    assert_eq!(npm_package_dir(&bin, "@vue/language-server").unwrap(), dir.join("node_modules/@vue/language-server"));
    let _ = std::fs::remove_dir_all(&dir);
}

/// Uji nyata dengan vue-language-server dan vtsls dari npm global.
/// Jalankan manual: `cargo test vue_hybrid -- --ignored --nocapture`.
#[tokio::test(flavor = "multi_thread")]
#[ignore]
async fn vue_hybrid_end_to_end() {
    // KOVA_VUE_FIXTURE: folder dengan `npm install vue` supaya tipe Vue ada.
    let dir = std::env::var_os("KOVA_VUE_FIXTURE").map(PathBuf::from).unwrap_or_else(|| std::env::temp_dir().join(format!("kova-vue-{}", std::process::id())));
    std::fs::create_dir_all(dir.join("src")).unwrap();
    if !dir.join("package.json").exists() {
        std::fs::write(dir.join("package.json"), r#"{"name":"t","private":true}"#).unwrap();
    }
    std::fs::write(dir.join("tsconfig.json"), r#"{"compilerOptions":{"strict":true,"target":"ES2022","module":"ESNext","moduleResolution":"Bundler"},"include":["src/**/*"]}"#).unwrap();
    let text = "<script setup lang=\"ts\">\nconst count: number = 'x'\nconst label = 'total'\n</script>\n\n<template>\n  <p>{{ label.toUpperCase() }} {{ count }}</p>\n</template>\n";
    std::fs::write(dir.join("src/App.vue"), text).unwrap();
    let root = std::fs::canonicalize(&dir).unwrap();
    let got: Arc<Mutex<Vec<Value>>> = Arc::default();
    let g = got.clone();
    let out = Channel::<String>::new(move |b| {
        if let InvokeResponseBody::Json(s) = b {
            if let Ok(inner) = serde_json::from_str::<String>(&s) {
                if let Ok(v) = serde_json::from_str::<Value>(&inner) {
                    g.lock().unwrap().push(v);
                }
            }
        }
        Ok(())
    });
    let sess = start_session("t", "vue", root.clone(), out, Arc::new(|l| eprintln!("[stderr] {}", l)), None).await.expect("servers on PATH").0;
    let wait = |pred: Box<dyn Fn(&Value) -> bool + Send>, secs: u64| {
        let got = got.clone();
        async move {
            for _ in 0..secs * 10 {
                if let Some(v) = got.lock().unwrap().iter().find(|v| pred(v)).cloned() {
                    return Some(v);
                }
                tokio::time::sleep(Duration::from_millis(100)).await;
            }
            None
        }
    };
    let root_uri = path_uri(&root);
    sess.from_editor(json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {
        "processId": null, "rootUri": root_uri, "workspaceFolders": [{ "uri": root_uri, "name": "t" }],
        "capabilities": { "textDocument": { "completion": { "completionItem": { "snippetSupport": true } }, "hover": { "contentFormat": ["markdown", "plaintext"] }, "publishDiagnostics": {} } }
    }}));
    assert!(wait(Box::new(|v| v["id"] == 1 && v.get("result").is_some()), 30).await.is_some(), "initialize");
    sess.from_editor(json!({ "jsonrpc": "2.0", "method": "initialized", "params": {} }));
    let uri = path_uri(&root.join("src/App.vue"));
    sess.from_editor(json!({ "jsonrpc": "2.0", "method": "textDocument/didOpen", "params": { "textDocument": { "uri": uri, "languageId": "vue", "version": 0, "text": text } } }));
    let u = uri.clone();
    let diag = wait(Box::new(move |v| v["method"] == "textDocument/publishDiagnostics" && v["params"]["uri"] == u.as_str()
        && v["params"]["diagnostics"].as_array().is_some_and(|d| d.iter().any(|x| x["code"] == 2322))), 60).await;
    eprintln!("diagnostics: {}", diag.as_ref().map(|d| d["params"]["diagnostics"].to_string()).unwrap_or_default());
    // Completion di template setelah `label.` (baris 6, kolom 14).
    sess.from_editor(json!({ "jsonrpc": "2.0", "id": 2, "method": "textDocument/completion", "params": { "textDocument": { "uri": uri }, "position": { "line": 6, "character": 14 } } }));
    let comp = wait(Box::new(|v| v["id"] == 2), 30).await;
    let labels: Vec<String> = comp.as_ref().and_then(|c| c["result"]["items"].as_array().cloned()).unwrap_or_default().iter().filter_map(|i| i["label"].as_str().map(str::to_string)).collect();
    eprintln!("completion: {} items, has toUpperCase: {}", labels.len(), labels.iter().any(|l| l == "toUpperCase"));
    for v in got.lock().unwrap().iter() { eprintln!("[got] {}", v.to_string().chars().take(300).collect::<String>()); }
    sess.kill().await;
    if std::env::var_os("KOVA_VUE_FIXTURE").is_none() {
        let _ = std::fs::remove_dir_all(&dir);
    }
    assert!(diag.is_some(), "TS error 2322 from vtsls in the .vue file");
    assert!(labels.iter().any(|l| l == "toUpperCase"), "template completion through the tsserver relay");
}

/// Jalur satu server (sama dengan Phpactor dan gopls) dengan vtsls.
/// Jalankan manual: `cargo test single_server -- --ignored --nocapture`.
#[tokio::test(flavor = "multi_thread")]
#[ignore]
async fn single_server_end_to_end() {
    let dir = std::env::temp_dir().join(format!("kova-ts-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("tsconfig.json"), r#"{"compilerOptions":{"strict":true}}"#).unwrap();
    let text = "const n: number = 'x'\nconst s = 'abc'\ns.\n";
    std::fs::write(dir.join("a.ts"), text).unwrap();
    let root = std::fs::canonicalize(&dir).unwrap();
    let got: Arc<Mutex<Vec<Value>>> = Arc::default();
    let g = got.clone();
    let out = Channel::<String>::new(move |b| {
        if let InvokeResponseBody::Json(s) = b {
            if let Some(v) = serde_json::from_str::<String>(&s).ok().and_then(|i| serde_json::from_str::<Value>(&i).ok()) {
                g.lock().unwrap().push(v);
            }
        }
        Ok(())
    });
    let sess = start_session("t", "typescript", root.clone(), out, Arc::new(|l| eprintln!("[stderr] {}", l)), None).await.expect("vtsls on PATH").0;
    let find = |pred: &dyn Fn(&Value) -> bool| got.lock().unwrap().iter().find(|v| pred(v)).cloned();
    let root_uri = path_uri(&root);
    sess.from_editor(json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": { "processId": null, "rootUri": root_uri, "capabilities": { "textDocument": { "publishDiagnostics": {}, "completion": {} } } } }));
    let uri = path_uri(&root.join("a.ts"));
    let mut init = false;
    for _ in 0..300 {
        if !init && find(&|v| v["id"] == 1).is_some() {
            init = true;
            sess.from_editor(json!({ "jsonrpc": "2.0", "method": "initialized", "params": {} }));
            sess.from_editor(json!({ "jsonrpc": "2.0", "method": "textDocument/didOpen", "params": { "textDocument": { "uri": uri, "languageId": "typescript", "version": 0, "text": text } } }));
            sess.from_editor(json!({ "jsonrpc": "2.0", "id": 2, "method": "textDocument/completion", "params": { "textDocument": { "uri": uri }, "position": { "line": 2, "character": 2 } } }));
        }
        if init && find(&|v| v["id"] == 2).is_some() && find(&|v| v["method"] == "textDocument/publishDiagnostics" && v["params"]["diagnostics"].as_array().is_some_and(|d| !d.is_empty())).is_some() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    let diag = find(&|v| v["method"] == "textDocument/publishDiagnostics" && v["params"]["diagnostics"].as_array().is_some_and(|d| d.iter().any(|x| x["code"] == 2322)));
    let comp = find(&|v| v["id"] == 2);
    let has = comp.as_ref().and_then(|c| c["result"]["items"].as_array().cloned()).unwrap_or_default().iter().any(|i| i["label"] == "toUpperCase");
    sess.kill().await;
    let _ = std::fs::remove_dir_all(&dir);
    assert!(diag.is_some(), "diagnostics passed through");
    assert!(has, "completion passed through");
}
