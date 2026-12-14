use super::*;
use super::output::{Capture, Pipe, no_listen_hint, not_found_hint, pump, wsl_not_found_hint};
use super::platform::{persist_records, record_remove, release_drive, unc_wrap};

/// `start` lewat `Box<dyn Future + Send>`: restart otomatis memanggil `start`
/// dari dalam task yang dibuat `start` sendiri.
fn start_boxed<R: Runtime>(
    app: AppHandle<R>,
    site: Project,
) -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<(), String>> + Send>> {
    Box::pin(async move { start(&app, &site).await })
}

pub async fn start<R: Runtime>(app: &AppHandle<R>, site: &Project) -> Result<(), String> {
    validate(site)?;
    let procs = app.state::<SiteProcs>();
    if procs.is_active(&site.id) || !procs.starting.lock_or_recover().insert(site.id.clone()) {
        return Err(format!("{} is already running", site.name));
    }
    let _reserved = StartingGuard { procs: &procs, id: site.id.clone() };
    if !port_free(site.port).await {
        return Err(format!(
            "port {} is used by another program. Change this project's port or stop that program.",
            site.port
        ));
    }

    let source = site.name.clone();
    // Run with: Dockerfile / Compose → script engine (lihat `container.rs`).
    let cplan = if site.run_mode.is_command() {
        None
    } else {
        let mut names: Vec<String> = vec!["PORT".into()];
        names.extend(site.effective_env().into_keys());
        Some(crate::sites::container::plan(site, crate::runtime::ensure_resolved().await, &names)?)
    };
    let line = match &cplan {
        Some(c) => c.summary.clone(),
        None => render_command(site.command.trim(), site.port),
    };
    // "Run inside WSL": command dijalankan di distro, bukan oleh cmd Windows.
    let wsl_target = if cfg!(target_os = "windows") && site.wsl && cplan.is_none() {
        Some(crate::wsl::parse(&site.path).ok_or_else(|| {
            "Run inside WSL needs a folder in a WSL distro (\\\\wsl.localhost\\<distro>\\…)".to_string()
        })?)
    } else {
        None
    };
    let unc = cfg!(target_os = "windows") && wsl_target.is_none() && cplan.is_none() && is_unc(&site.path);
    let mut cmd = match (&cplan, &wsl_target) {
        (Some(c), _) => {
            let mut x = silent_command(&c.program);
            x.args(&c.args);
            #[cfg(unix)]
            x.process_group(0);
            x
        }
        (None, Some(wp)) => {
            let mut c = silent_command("wsl.exe");
            c.args(crate::wsl::start_args(wp, &line));
            c
        }
        (None, None) => shell_command(&if unc { unc_wrap(&site.path, &line) } else { line.clone() }),
    };
    // Folder UNC dimasuki lewat `pushd` (atau `--cd` di WSL); folder kerja
    // proses Windows-nya sendiri harus lokal.
    cmd.current_dir(if unc || wsl_target.is_some() || (cplan.is_some() && is_unc(&site.path)) {
        std::env::temp_dir()
    } else {
        std::path::PathBuf::from(&site.path)
    })
        // stdin = pipe yang tetap terbuka (tidak pernah ditulis), seperti
        // terminal yang diam. Dengan `null`, app yang membaca stdin (mis.
        // `fmt.Scanln()` sebagai penahan, atau goroutine pembaca perintah)
        // langsung dapat EOF dan keluar dengan exit 0 tepat setelah start.
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .env("PORT", site.port.to_string())
        // `php artisan serve` membaca SERVER_PORT/SERVER_HOST sebagai
        // default, jadi `composer run dev` (artisan serve di dalam
        // concurrently) ikut port project. Environment project tetap menang.
        .env("SERVER_PORT", site.port.to_string())
        .env("SERVER_HOST", "127.0.0.1")
        // Jangan buka browser sendiri (CRA) dan jangan beri warna di log.
        .env("BROWSER", "none")
        .env("NO_COLOR", "1")
        .env("FORCE_COLOR", "0");

    // Versi PHP/Node/Go mengikuti mise.toml project bila mise terpasang.
    // Di WSL, mise milik distro yang dipakai (lihat `wsl::start_script`).
    if wsl_target.is_none() && cplan.is_none() && crate::mise::version().await.is_some() {
        match crate::mise::env_for(Path::new(&site.path)).await {
            Ok(env) => {
                cmd.envs(env);
            }
            Err(e) => emit_log(
                app,
                &source,
                &format!("mise env failed ({}); using the versions on PATH", e),
                Some("warn"),
            ),
        }
    }
    // Mail per project: MAIL_* ke Mailpit, di bawah environment project.
    if wsl_target.is_none() && cplan.is_none() {
        if let Some(mail) = crate::mail::prepare(app, site).await {
            cmd.envs(mail);
        }
    }
    // Environment milik project dipasang paling akhir, jadi menimpa nilai mise.
    // Default lalu override environment aktif.
    let env = site.effective_env();
    let env_label = site.active_env_entry().map(|e| e.name.as_str()).unwrap_or("Default");
    if !env.is_empty() {
        cmd.envs(&env);
        let keys: Vec<&str> = env.keys().map(String::as_str).collect();
        emit_log(app, &source, &format!("env ({}): {}", env_label, keys.join(", ")), None);
    } else if site.active_env_entry().is_some() {
        emit_log(app, &source, &format!("env ({}): none", env_label), None);
    }

    // Dumps (Experimental): prepend milik Kova untuk PHP di Windows/Linux/macOS.
    if wsl_target.is_none() && cplan.is_none() && !unc {
        let mut extra = crate::dumps::prepare(app, site).await.unwrap_or_default();
        // Profile request: xhprof dan prepend Kova; harus setelah Dumps
        // (meneruskan ke prepend Dumps) dan hanya untuk dev server.
        crate::profile::prepare(app, site, &mut extra).await;
        // Debug: Xdebug hanya untuk proses project ini (ini milik Kova).
        crate::debug::prepare(app, site, &mut extra).await;
        // Dev server PHP lebih cepat (OPcache, worker); hanya dev server.
        crate::speed::prepare(app, site, &mut extra).await;
        cmd.envs(extra);
    }

    // WSL hanya meneruskan variabel yang namanya ada di WSLENV.
    if wsl_target.is_some() {
        let mut names: Vec<&str> = vec!["PORT", "SERVER_PORT", "SERVER_HOST", "BROWSER", "NO_COLOR", "FORCE_COLOR"];
        names.extend(env.keys().map(String::as_str));
        let existing = std::env::var("WSLENV").ok();
        cmd.env("WSLENV", crate::wsl::wslenv(existing.as_deref(), &names));
    }

    let place = match (&cplan, &wsl_target) {
        (Some(_), _) => format!("{} · container", site.path),
        (None, Some(wp)) => format!("{}:{} in WSL", wp.distro, wp.path),
        (None, None) => site.path.clone(),
    };
    emit_log(app, &source, &format!("$ {}  (in {})", line, place), None);
    let mut child = cmd.spawn().map_err(|e| format!("could not run the command: {}", e))?;
    let pid = child.id();
    // Dipegang sampai proses selesai supaya stdin-nya tidak pernah EOF.
    let hold_stdin = child.stdin.take();

    // Pastikan dev server tidak tertinggal bila Kova mati paksa.
    if let Some(pid) = pid {
        #[cfg(target_os = "windows")]
        if let Err(e) = job::assign(pid) {
            emit_log(app, &source, &format!("{}; the process may be left running if Kova crashes", e), Some("warn"));
        }
        if let Some(started) = process_started(pid).await {
            procs.records.lock_or_recover().insert(site.id.clone(), Record { pid, started });
            persist_records(&procs);
        }
    }

    let generation = {
        let mut c = procs.counter.lock_or_recover();
        *c += 1;
        *c
    };
    procs.entries.lock_or_recover().insert(
        site.id.clone(),
        Entry {
            pid,
            state: SiteState::Starting,
            exit_code: None,
            last_line: None,
            stopping: false,
            generation,
            env_name: site.active_env_entry().map(|e| e.name.clone()),
            wsl_group: None,
            printed_port: None,
        },
    );
    emit_status(app);

    // Drive sementara dari `pushd` (folder UNC), dilepas setelah proses selesai.
    let drive: std::sync::Arc<Mutex<Option<String>>> = Default::default();

    // Output → panel log. stderr diperlakukan sebagai output biasa: `php -S`
    // dan banyak dev server menulis log normalnya ke stderr.
    let mut readers = Vec::new();
    for (reader_app, id, src, stream, capture) in [
        (
            app.clone(),
            site.id.clone(),
            source.clone(),
            child.stdout.take().map(Pipe::Out),
            match &wsl_target {
                Some(wp) => Some(Capture::Pgid(wp.distro.clone())),
                None => unc.then(|| Capture::Drive(drive.clone())),
            },
        ),
        (app.clone(), site.id.clone(), source.clone(), child.stderr.take().map(Pipe::Err), None),
    ] {
        let Some(stream) = stream else { continue };
        readers.push(tauri::async_runtime::spawn(async move {
            match stream {
                Pipe::Out(s) => pump(reader_app, id, src, generation, BufReader::new(s), capture).await,
                Pipe::Err(s) => pump(reader_app, id, src, generation, BufReader::new(s), capture).await,
            }
        }));
    }

    // Tunggu proses selesai → Stopped (diminta) atau Exited (berhenti sendiri).
    let wait_app = app.clone();
    let wait_id = site.id.clone();
    let wait_src = source.clone();
    let wait_cmd = line.clone();
    let wait_drive = drive.clone();
    let wait_distro = wsl_target.as_ref().map(|w| w.distro.clone());
    let wait_port = site.port;
    let wait_cleanup = cplan.as_ref().map(|c| c.cleanup.clone());
    let wait_site = site.clone();
    tauri::async_runtime::spawn(async move {
        let code = child.wait().await.ok().and_then(|s| s.code());
        drop(hold_stdin);
        // Habiskan output yang masih di pipe dulu, supaya baris terakhir tidak
        // menimpa petunjuk di bawah. Dibatasi: proses anak yang masih memegang
        // pipe tidak boleh menahan status selamanya.
        let drain = async {
            for r in readers {
                let _ = r.await;
            }
        };
        let _ = tokio::time::timeout(std::time::Duration::from_secs(2), drain).await;
        if unc {
            release_drive(&wait_drive).await;
        }
        // Mode container: hapus container / compose down supaya nama dan port bebas.
        if let Some(c) = &wait_cleanup {
            crate::sites::container::cleanup(c).await;
        }
        let procs = wait_app.state::<SiteProcs>();
        let mut requested = false;
        let mut hint = None;
        let mut was_ready = false;
        {
            let mut map = procs.entries.lock_or_recover();
            if let Some(e) = map.get_mut(&wait_id) {
                // Proses lama dari start sebelumnya: catatan milik proses baru tetap ada.
                if e.generation != generation {
                    return;
                }
                requested = e.stopping;
                let ever_ready = e.state == SiteState::Running;
                was_ready = ever_ready;
                e.pid = None;
                e.exit_code = code;
                e.state = if requested { SiteState::Stopped } else { SiteState::Exited };
                if requested {
                    e.last_line = None;
                } else {
                    // Petunjuk dipasang bersama status Exited (satu lock), jadi
                    // siapa pun yang melihat Exited juga melihat petunjuknya.
                    hint = match &wait_distro {
                        Some(d) => wsl_not_found_hint(code, &wait_cmd, d),
                        None => not_found_hint(code, &wait_cmd),
                    }
                    .or_else(|| no_listen_hint(code, ever_ready, wait_port));
                    if let Some(h) = &hint {
                        e.last_line = Some(h.clone());
                    }
                }
            }
        }
        record_remove(&procs, &wait_id);
        if requested {
            emit_log(&wait_app, &wait_src, "stopped", None);
        } else {
            let msg = match code {
                Some(c) => format!("the process ended (exit {})", c),
                None => "the process ended".to_string(),
            };
            emit_log(&wait_app, &wait_src, &msg, Some("error"));
            // Self-healing hanya untuk server yang sudah sempat menjawab lalu
            // mati: perintah yang salah atau tool yang tidak ada tidak diulang.
            let heal = was_ready && hint.is_none() && wait_site.restart_on_crash != Some(false);
            if heal {
                let d = crate::heal::record(&crate::heal::project_key(&wait_id));
                emit_log(&wait_app, &wait_src, &crate::heal::log_line(d), Some("warn"));
                let (attempt, gave_up) = match d {
                    crate::heal::Decision::Restart(n) => (n, false),
                    crate::heal::Decision::GiveUp(_) => (0, true),
                };
                if gave_up {
                    crate::notify::gave_up(&wait_app, &wait_src);
                } else {
                    crate::notify::restarted(&wait_app, &wait_src, attempt);
                }
                crate::heal::emit(
                    &wait_app,
                    crate::heal::AutoRestart {
                        kind: "project",
                        id: wait_id.clone(),
                        name: wait_src.clone(),
                        attempt,
                        max: crate::heal::MAX_RESTARTS,
                        gave_up,
                        attempts: crate::heal::attempts(d),
                        last_error: crate::heal::exit_cause(code),
                    },
                );
                if !gave_up {
                    emit_status(&wait_app);
                    tokio::time::sleep(crate::heal::DELAY).await;
                    // Dijalankan atau dihentikan pengguna selama jeda: biarkan.
                    let still_exited = wait_app
                        .state::<SiteProcs>()
                        .entries
                        .lock_or_recover()
                        .get(&wait_id)
                        .is_some_and(|e| e.generation == generation && e.state == SiteState::Exited);
                    if still_exited {
                        if let Err(err) = start_boxed(wait_app.clone(), wait_site.clone()).await {
                            emit_log(&wait_app, &wait_src, &format!("[kova] could not restart: {}", err), Some("error"));
                        }
                    }
                    return;
                }
            } else {
                crate::notify::project_exited(&wait_app, &wait_src, code);
            }
            if let Some(hint) = hint {
                emit_log(&wait_app, &wait_src, &hint, Some("error"));
            }
        }
        emit_status(&wait_app);
    });

    readiness::watch(app, site, generation);
    Ok(())
}
