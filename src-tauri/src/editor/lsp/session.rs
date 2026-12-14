use super::*;

impl Session {
    fn send(&self, side: Side, v: &Value) {
        let st = self.state.lock().unwrap();
        let p = match side {
            Side::Primary => Some(&st.primary),
            Side::Secondary => st.secondary.as_ref(),
        };
        if let Some(p) = p {
            let _ = p.tx.send(v.to_string().into_bytes());
        }
    }

    fn to_editor(&self, v: &Value) {
        let _ = self.out.send(v.to_string());
    }

    fn reply(&self, side: Side, id: &Value, result: Value) {
        self.send(side, &json!({ "jsonrpc": "2.0", "id": id, "result": result }));
    }

    /// Jawaban Kova untuk request dari server yang tidak ditangani editor.
    fn answer_server(&self, method: &str, params: &Value) -> Option<Value> {
        match method {
            "client/registerCapability" | "client/unregisterCapability" | "window/workDoneProgress/create" => Some(Value::Null),
            "workspace/workspaceFolders" => Some(self.workspace_folders()),
            "workspace/configuration" => {
                let st = self.state.lock().unwrap();
                let items = params.get("items").and_then(|i| i.as_array()).cloned().unwrap_or_default();
                Some(Value::Array(items.iter().map(|it| section(&st.settings, it.get("section").and_then(|s| s.as_str()))).collect()))
            }
            _ => None,
        }
    }

    pub(super) fn from_server(self: &Arc<Self>, side: Side, msg: Value) {
        let method = msg.get("method").and_then(|m| m.as_str()).map(str::to_string);
        let id = msg.get("id").cloned();
        match (method, id) {
            // Request dari server.
            (Some(m), Some(id)) => {
                // Diagnosis: KOVA_LSPDEBUG=1 menulis request server ke Logs (lihat doc modul).
                if std::env::var_os("KOVA_LSPDEBUG").is_some() {
                    (self.log)(format!("{:?} asks {} {}", side, m, msg.get("params").map(|p| p.to_string()).unwrap_or_default()));
                }
                if let Some(r) = self.answer_server(&m, msg.get("params").unwrap_or(&Value::Null)) {
                    self.reply(side, &id, r);
                } else if side == Side::Primary {
                    self.to_editor(&msg);
                } else {
                    self.send(side, &json!({ "jsonrpc": "2.0", "id": id, "error": { "code": -32601, "message": "not handled by Kova" } }));
                }
            }
            // Notifikasi dari server.
            (Some(m), None) => {
                let params = msg.get("params").cloned().unwrap_or(Value::Null);
                if m == "textDocument/publishDiagnostics" && self.has_secondary() {
                    self.merge_diagnostics(side, params);
                } else if m == "tsserver/request" && side == Side::Primary {
                    self.relay_tsserver(params);
                } else if side == Side::Primary {
                    self.to_editor(&msg);
                } else if m == "window/logMessage" || m == "window/showMessage" {
                    // Server kedua tidak terlihat oleh editor: pesannya ke Logs.
                    if let Some(t) = params.get("message").and_then(|t| t.as_str()) {
                        (self.log)(format!("vtsls: {}", t));
                    }
                }
            }
            // Balasan.
            (None, Some(id)) => {
                let key = id.to_string();
                if side == Side::Secondary {
                    let wait = self.state.lock().unwrap().sec_wait.remove(&key);
                    match wait {
                        Some(SecWait::Init) => self.secondary_ready(),
                        Some(SecWait::TsRelay(vue_id)) => {
                            let body = msg.get("result").and_then(|r| r.get("body")).cloned().unwrap_or(Value::Null);
                            self.send(Side::Primary, &json!({ "jsonrpc": "2.0", "method": "tsserver/response", "params": [[vue_id, body]] }));
                        }
                        Some(SecWait::Merge(k)) => self.merge_part(&k, Side::Secondary, msg.get("result").cloned()),
                        None => {}
                    }
                } else if self.state.lock().unwrap().merges.contains_key(&key) {
                    self.merge_part(&key, Side::Primary, msg.get("result").cloned());
                } else {
                    self.to_editor(&msg);
                }
            }
            _ => {}
        }
    }

    fn has_secondary(&self) -> bool {
        self.state.lock().unwrap().secondary.is_some()
    }

    fn merge_diagnostics(&self, side: Side, params: Value) {
        let uri = params.get("uri").and_then(|u| u.as_str()).unwrap_or_default().to_string();
        let list = params.get("diagnostics").and_then(|d| d.as_array()).cloned().unwrap_or_default();
        let all = {
            let mut st = self.state.lock().unwrap();
            let e = st.diags.entry(uri.clone()).or_default();
            match side {
                Side::Primary => e.0 = list,
                Side::Secondary => e.1 = list,
            }
            e.0.iter().chain(e.1.iter()).cloned().collect::<Vec<_>>()
        };
        self.to_editor(&json!({ "jsonrpc": "2.0", "method": "textDocument/publishDiagnostics", "params": { "uri": uri, "diagnostics": all } }));
    }

    /// vue-language-server 3 meminta tsserver lewat klien: `[[id, command, args]]`.
    fn relay_tsserver(&self, params: Value) {
        let items: Vec<Value> = match params.as_array() {
            Some(a) if a.first().is_some_and(|x| x.is_array()) => a.clone(),
            Some(a) => vec![Value::Array(a.clone())],
            None => return,
        };
        for it in items {
            let Some(a) = it.as_array() else { continue };
            let (Some(vue_id), Some(command)) = (a.first().cloned(), a.get(1).cloned()) else { continue };
            let args = a.get(2).cloned().unwrap_or(Value::Null);
            let key = format!("\"kova-ts-{}\"", next_id());
            let id: Value = serde_json::from_str(&key).unwrap();
            self.state.lock().unwrap().sec_wait.insert(key, SecWait::TsRelay(vue_id));
            self.to_secondary(json!({
                "jsonrpc": "2.0", "id": id, "method": "workspace/executeCommand",
                "params": { "command": "typescript.tsserverRequest", "arguments": [command, args, { "isAsync": true, "lowPriority": true }] }
            }));
        }
    }

    /// Kirim ke server kedua, atau antrekan sampai ia siap.
    fn to_secondary(&self, v: Value) {
        let mut st = self.state.lock().unwrap();
        if st.sec_ready {
            if let Some(p) = &st.secondary {
                let _ = p.tx.send(v.to_string().into_bytes());
            }
        } else {
            st.sec_queue.push(v);
        }
    }

    fn secondary_ready(&self) {
        let queue = {
            let mut st = self.state.lock().unwrap();
            st.sec_ready = true;
            std::mem::take(&mut st.sec_queue)
        };
        self.send(Side::Secondary, &json!({ "jsonrpc": "2.0", "method": "initialized", "params": {} }));
        let settings = self.state.lock().unwrap().settings.clone();
        self.send(Side::Secondary, &json!({ "jsonrpc": "2.0", "method": "workspace/didChangeConfiguration", "params": { "settings": settings } }));
        for v in queue {
            self.send(Side::Secondary, &v);
        }
    }

    fn merge_part(self: &Arc<Self>, key: &str, side: Side, result: Option<Value>) {
        let done = {
            let mut st = self.state.lock().unwrap();
            let Some(m) = st.merges.get_mut(key) else { return };
            match side {
                Side::Primary => {
                    m.primary = result;
                    m.got_primary = true;
                }
                Side::Secondary => {
                    m.secondary = result;
                    m.got_secondary = true;
                }
            }
            if m.got_primary && m.got_secondary { st.merges.remove(key) } else { None }
        };
        if let Some(m) = done {
            self.finish_merge(m);
        }
    }

    fn finish_merge(&self, m: MergeWait) {
        let result = merge_results(&m.method, m.primary, m.secondary);
        self.to_editor(&json!({ "jsonrpc": "2.0", "id": m.id, "result": result }));
    }

    /// Pesan dari halaman editor.
    fn workspace_folders(&self) -> Value {
        let folders = self.state.lock().unwrap().folders.clone();
        let list = if folders.is_empty() { vec![self.root.clone()] } else { folders };
        Value::Array(list.iter().map(|f| json!({ "uri": path_uri(f), "name": f.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default() })).collect())
    }

    pub(super) fn from_editor(self: &Arc<Self>, mut msg: Value) {
        if msg.get("method").and_then(|m| m.as_str()) == Some("initialize") && msg["params"].is_object() {
            let init = self.state.lock().unwrap().init_options.clone();
            if !init.is_null() {
                msg["params"]["initializationOptions"] = init;
            }
            // Workspace: semua folder dikirim, bukan hanya rootUri.
            msg["params"]["workspaceFolders"] = self.workspace_folders();
            if !msg["params"]["capabilities"].is_object() {
                msg["params"]["capabilities"] = json!({});
            }
            if !msg["params"]["capabilities"]["workspace"].is_object() {
                msg["params"]["capabilities"]["workspace"] = json!({});
            }
            msg["params"]["capabilities"]["workspace"]["workspaceFolders"] = json!(true);
        }
        if !self.has_secondary() {
            self.send(Side::Primary, &msg);
            return;
        }
        let method = msg.get("method").and_then(|m| m.as_str()).unwrap_or_default().to_string();
        let id = msg.get("id").cloned();
        if method == "initialize" {
            let mut p = msg.get("params").cloned().unwrap_or(Value::Null);
            // vtsls membaca pengaturan (globalPlugins) lewat workspace/configuration,
            // dan hanya memintanya bila klien mengiklankan kemampuan itu.
            p["initializationOptions"] = self.state.lock().unwrap().settings.clone();
            if !p["capabilities"].is_object() {
                p["capabilities"] = json!({});
            }
            if !p["capabilities"]["workspace"].is_object() {
                p["capabilities"]["workspace"] = json!({});
            }
            p["capabilities"]["workspace"]["configuration"] = json!(true);
            let key = format!("\"kova-init-{}\"", next_id());
            let sid: Value = serde_json::from_str(&key).unwrap();
            self.state.lock().unwrap().sec_wait.insert(key, SecWait::Init);
            self.send(Side::Secondary, &json!({ "jsonrpc": "2.0", "id": sid, "method": "initialize", "params": p }));
            self.send(Side::Primary, &msg);
            return;
        }
        if id.is_none() && MIRRORED.contains(&method.as_str()) {
            self.send(Side::Primary, &msg);
            self.to_secondary(msg);
            return;
        }
        if let (Some(id), true) = (id.clone(), MERGED.contains(&method.as_str())) {
            let key = id.to_string();
            let skey = format!("\"kova-m-{}\"", next_id());
            let sid: Value = serde_json::from_str(&skey).unwrap();
            {
                let mut st = self.state.lock().unwrap();
                st.merges.insert(key.clone(), MergeWait { id: id.clone(), method: method.clone(), ..Default::default() });
                st.sec_wait.insert(skey, SecWait::Merge(key.clone()));
            }
            self.send(Side::Primary, &msg);
            let mut sm = msg.clone();
            sm["id"] = sid;
            self.to_secondary(sm);
            // Server yang lambat tidak boleh menahan yang lain: setelah 2 detik
            // kirim yang sudah ada.
            let s = self.clone();
            tauri::async_runtime::spawn(async move {
                tokio::time::sleep(Duration::from_secs(2)).await;
                let m = s.state.lock().unwrap().merges.remove(&key);
                if let Some(m) = m {
                    s.finish_merge(m);
                }
            });
            return;
        }
        if method == "shutdown" || method == "exit" {
            let mut sm = msg.clone();
            if sm.get("id").is_some() {
                sm["id"] = json!(format!("kova-x-{}", next_id()));
            }
            self.to_secondary(sm);
        }
        self.send(Side::Primary, &msg);
    }

    pub(super) async fn kill(&self) {
        let pids: Vec<u32> = {
            let st = self.state.lock().unwrap();
            [Some(&st.primary), st.secondary.as_ref()].into_iter().flatten().filter_map(|p| p.pid).collect()
        };
        for pid in pids {
            crate::sites::process::kill_tree(pid).await;
        }
    }
}

fn next_id() -> u64 {
    static N: AtomicU64 = AtomicU64::new(1);
    N.fetch_add(1, Ordering::Relaxed)
}
