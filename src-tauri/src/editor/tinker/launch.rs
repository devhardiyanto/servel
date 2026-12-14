use super::*;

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

pub(super) async fn start(app: &tauri::AppHandle, label: &str, dir: &Path) -> Result<Arc<Session>, String> {
    if let Some(r) = not_ready_reason(dir) {
        return Err(r);
    }
    let (env, _note) = project_env(app, dir).await;
    let path_var = env.iter().find(|(k, _)| k.eq_ignore_ascii_case("PATH")).map(|(_, v)| std::ffi::OsString::from(v));
    let php = path_var
        .as_deref()
        .and_then(|p| find_in_path("php", p))
        .or_else(|| crate::editor::lsp::which("php"))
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
