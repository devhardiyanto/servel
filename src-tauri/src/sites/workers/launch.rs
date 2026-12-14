use super::*;

pub async fn start_one<R: Runtime>(app: &AppHandle<R>, site: &Project, p: &ProjectProcess) -> Result<(), String> {
    validate_name(&p.name)?;
    let k = key(&site.id, &p.name);
    let workers = app.state::<Workers>();
    if workers.is_active(&k) {
        return Ok(());
    }
    if !Path::new(&site.path).is_dir() {
        return Err(format!("folder not found: {}", site.path));
    }
    if p.command.trim().is_empty() {
        return Err("the command is empty".to_string());
    }
    let wsl_target = if cfg!(target_os = "windows") && site.wsl {
        Some(crate::wsl::parse(&site.path).ok_or_else(|| "Run inside WSL needs a folder in a WSL distro".to_string())?)
    } else {
        None
    };
    if wsl_target.is_none() && process::is_unc(&site.path) {
        return Err("extra processes are not supported for network folders yet".to_string());
    }
    let line = crate::sites::detect::render_command(p.command.trim(), site.port);
    let mut cmd = match &wsl_target {
        Some(wp) => {
            let mut c = silent_command("wsl.exe");
            c.args(crate::wsl::start_args(wp, &line));
            c
        }
        None => process::shell_command(&line),
    };
    cmd.current_dir(if wsl_target.is_some() { std::env::temp_dir() } else { PathBuf::from(&site.path) })
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .env("PORT", site.port.to_string())
        .env("BROWSER", "none")
        .env("NO_COLOR", "1")
        .env("FORCE_COLOR", "0");
    if wsl_target.is_none() && crate::mise::version().await.is_some() {
        if let Ok(env) = crate::mise::env_for(Path::new(&site.path)).await {
            cmd.envs(env);
        }
    }
    if wsl_target.is_none() {
        if let Some(mail) = crate::mail::prepare(app, site).await {
            cmd.envs(mail);
        }
    }
    let env = site.effective_env();
    cmd.envs(&env);
    if wsl_target.is_none() {
        let mut extra = crate::dumps::prepare(app, site).await.unwrap_or_default();
        crate::debug::prepare(app, site, &mut extra).await;
        cmd.envs(extra);
    }
    if wsl_target.is_some() {
        let mut names: Vec<&str> = vec!["PORT", "BROWSER", "NO_COLOR", "FORCE_COLOR"];
        names.extend(env.keys().map(String::as_str));
        let existing = std::env::var("WSLENV").ok();
        cmd.env("WSLENV", crate::wsl::wslenv(existing.as_deref(), &names));
    }

    let source = site.name.clone();
    let tag = format!("[{}]", p.name);
    emit_log(app, &source, &format!("{} $ {}", tag, line), None);
    let mut child = cmd.spawn().map_err(|e| format!("could not run the command: {}", e))?;
    let pid = child.id();
    let hold_stdin = child.stdin.take();
    if let Some(pid) = pid {
        #[cfg(target_os = "windows")]
        let _ = process::job::assign(pid);
        process::track_pid(app, &k, pid).await;
    }
    let generation = {
        let mut c = workers.counter.lock_or_recover();
        *c += 1;
        *c
    };
    {
        let mut map = workers.entries.lock_or_recover();
        let prev = map.remove(&k);
        let (crashes, restarts) = prev.map(|e| (e.crashes, e.restarts)).unwrap_or_default();
        map.insert(
            k.clone(),
            Entry {
                pid,
                state: SiteState::Starting,
                exit_code: None,
                last_line: None,
                stopping: false,
                generation,
                wsl_group: None,
                crashes,
                restarts,
                gave_up: false,
            },
        );
    }
    emit_status(app);

    for (stream, capture) in [
        (child.stdout.take().map(Pipe::Out), wsl_target.as_ref().map(|w| w.distro.clone())),
        (child.stderr.take().map(Pipe::Err), None),
    ] {
        let Some(stream) = stream else { continue };
        let (app, k, source, tag) = (app.clone(), k.clone(), source.clone(), tag.clone());
        tauri::async_runtime::spawn(async move {
            match stream {
                Pipe::Out(s) => pump(app, k, source, tag, generation, BufReader::new(s), capture).await,
                Pipe::Err(s) => pump(app, k, source, tag, generation, BufReader::new(s), capture).await,
            }
        });
    }

    // Starting → Running setelah proses bertahan beberapa detik.
    {
        let (app, k) = (app.clone(), k.clone());
        tauri::async_runtime::spawn(async move {
            tokio::time::sleep(SETTLE).await;
            let changed = {
                let workers = app.state::<Workers>();
                let mut map = workers.entries.lock_or_recover();
                match map.get_mut(&k) {
                    Some(e) if e.generation == generation && e.state == SiteState::Starting => {
                        e.state = SiteState::Running;
                        true
                    }
                    _ => false,
                }
            };
            if changed {
                emit_status(&app);
            }
        });
    }

    let (wait_app, wait_site, wait_proc) = (app.clone(), site.clone(), p.clone());
    tauri::async_runtime::spawn(async move {
        let code = child.wait().await.ok().and_then(|s| s.code());
        drop(hold_stdin);
        let k = key(&wait_site.id, &wait_proc.name);
        process::untrack_pid(&wait_app, &k);
        let mut retry_after = None;
        let mut gave_up = false;
        let requested;
        {
            let workers = wait_app.state::<Workers>();
            let mut map = workers.entries.lock_or_recover();
            let Some(e) = map.get_mut(&k).filter(|e| e.generation == generation) else { return };
            requested = e.stopping;
            e.pid = None;
            e.exit_code = code;
            if requested {
                e.state = SiteState::Stopped;
                e.last_line = None;
            } else {
                e.state = SiteState::Exited;
                let now = Instant::now();
                e.crashes.retain(|t| now.duration_since(*t) < RESTART_WINDOW);
                e.crashes.push(now);
                if wait_proc.auto_restart {
                    if e.crashes.len() > MAX_RESTARTS {
                        e.gave_up = true;
                        gave_up = true;
                    } else {
                        retry_after = Some(backoff(e.crashes.len()));
                    }
                }
            }
        }
        let tag = format!("[{}]", wait_proc.name);
        if requested {
            emit_log(&wait_app, &wait_site.name, &format!("{} stopped", tag), None);
        } else {
            let ended = match code {
                Some(c) => format!("{} the process ended (exit {})", tag, c),
                None => format!("{} the process ended", tag),
            };
            emit_log(&wait_app, &wait_site.name, &ended, Some("error"));
            if gave_up {
                emit_log(
                    &wait_app,
                    &wait_site.name,
                    &format!("{} crashed {} times in 2 minutes; Kova stopped restarting it", tag, MAX_RESTARTS + 1),
                    Some("error"),
                );
                crate::notify::process_gave_up(&wait_app, &wait_site.name, &wait_proc.name);
            } else if !wait_proc.auto_restart {
                crate::notify::process_exited(&wait_app, &wait_site.name, &wait_proc.name, code);
            }
        }
        emit_status(&wait_app);
        if let Some(delay) = retry_after {
            emit_log(
                &wait_app,
                &wait_site.name,
                &format!("{} restarting in {} s", tag, delay.as_secs()),
                Some("warn"),
            );
            tokio::time::sleep(delay).await;
            // Dihentikan atau dijalankan ulang pengguna selama jeda: jangan ganggu.
            let still_exited = wait_app
                .state::<Workers>()
                .entries
                .lock_or_recover()
                .get(&k)
                .is_some_and(|e| e.generation == generation && e.state == SiteState::Exited && !e.stopping);
            if still_exited {
                {
                    let workers = wait_app.state::<Workers>();
                    let mut map = workers.entries.lock_or_recover();
                    if let Some(e) = map.get_mut(&k) {
                        e.restarts += 1;
                    }
                }
                if let Err(err) = start_boxed(wait_app.clone(), wait_site.clone(), wait_proc.clone()).await {
                    emit_log(&wait_app, &wait_site.name, &format!("{} could not restart: {}", tag, err), Some("error"));
                }
            }
        }
    });
    Ok(())
}

/// `start_one` lewat `Box<dyn Future + Send>`: restart otomatis memanggil
/// `start_one` dari dalam task yang dibuat `start_one` sendiri.
fn start_boxed<R: Runtime>(
    app: AppHandle<R>,
    site: Project,
    p: ProjectProcess,
) -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<(), String>> + Send>> {
    Box::pin(async move { start_one(&app, &site, &p).await })
}

/// Jeda sebelum restart ke-`n` (1-based): 1, 2, 5, 10, 20 detik.
pub fn backoff(n: usize) -> Duration {
    const STEPS: [u64; 5] = [1, 2, 5, 10, 20];
    Duration::from_secs(STEPS[n.saturating_sub(1).min(STEPS.len() - 1)])
}

enum Pipe {
    Out(tokio::process::ChildStdout),
    Err(tokio::process::ChildStderr),
}

async fn pump<R: Runtime, B: tokio::io::AsyncBufRead + Unpin>(
    app: AppHandle<R>,
    k: String,
    source: String,
    tag: String,
    generation: u64,
    reader: B,
    mut pgid_distro: Option<String>,
) {
    let mut lines = reader.lines();
    while let Ok(Some(raw)) = lines.next_line().await {
        let line = strip_ansi(&raw);
        let line = line.trim_end();
        if line.trim().is_empty() {
            continue;
        }
        if let Some(distro) = pgid_distro.take() {
            if let Some(pgid) = crate::wsl::parse_pgid(line) {
                let workers = app.state::<Workers>();
                let mut map = workers.entries.lock_or_recover();
                if let Some(e) = map.get_mut(&k).filter(|e| e.generation == generation) {
                    e.wsl_group = Some((distro, pgid));
                }
                continue;
            }
        }
        emit_log(&app, &source, &format!("{} {}", tag, line), line_level(line));
        let workers = app.state::<Workers>();
        let mut map = workers.entries.lock_or_recover();
        if let Some(e) = map.get_mut(&k).filter(|e| e.generation == generation) {
            e.last_line = Some(line.to_string());
        }
    }
}
