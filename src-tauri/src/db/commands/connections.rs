use super::*;

// Koneksi

#[tauri::command]
pub async fn db_connections(app: AppHandle) -> DbResult<Vec<Connection>> {
    all_connections(&app)
}

#[tauri::command]
pub async fn db_connection_save(app: AppHandle, state: State<'_, DbState>, input: ConnectionInput, secrets: Secrets) -> DbResult<Connection> {
    if input.id.as_deref().is_some_and(|i| i.starts_with(store::PROJECT_PREFIX)) {
        return Err(DbError::new(DbErrorKind::Unsupported, "Project connections follow the project .env; duplicate it to save an editable copy."));
    }
    if input.name.trim().is_empty() {
        return Err(DbError::new(DbErrorKind::Other, "Give the connection a name."));
    }
    let path = store::path(&app)?;
    let list = store::load(&path)?;
    let prev = input.id.as_ref().and_then(|id| list.iter().find(|c| &c.id == id)).cloned();
    if prev.as_ref().is_some_and(|c| c.source == Source::Linked) {
        return Err(DbError::new(DbErrorKind::Unsupported, "Use Edit connection for linked settings."));
    }
    let id = prev.as_ref().map(|p| p.id.clone()).unwrap_or_else(store::new_id);
    let mut c = store::from_input(&input, id.clone(), Source::Saved, prev.as_ref());
    session::advanced::check(&c)?;
    // Koneksi manual milik project: project harus ada; namanya untuk pohon dan tab.
    if let Some(pid) = c.project_id.clone() {
        let cfg = crate::commands::config::load_config(&app).map_err(|e| DbError::new(DbErrorKind::Other, "Could not read the project list.").with_detail(e))?;
        let project = cfg.projects.iter().find(|p| p.id == pid).ok_or_else(|| DbError::new(DbErrorKind::NotFound, "That project is no longer in Kova."))?;
        c.project_name = Some(project.name.clone());
    } else {
        c.project_name = None;
    }

    let had_pw = prev.as_ref().is_some_and(|p| p.has_password);
    let had_ssh = prev.as_ref().and_then(|p| p.tunnel.as_ref()).is_some_and(|t| t.has_secret);
    let (pw, ssh, tunnel_on) = (secrets.password.clone(), secrets.tunnel_secret.clone(), c.tunnel.is_some());
    let kid = id.clone();
    let (has_pw, has_ssh) = blocking(move || {
        let a = secret::apply(&kid, Which::Db, &pw, had_pw)?;
        let b = if tunnel_on {
            secret::apply(&kid, Which::Ssh, &ssh, had_ssh)?
        } else {
            if had_ssh {
                secret::delete(&kid, Which::Ssh)?;
            }
            false
        };
        Ok((a, b))
    })
    .await?;
    c.has_password = has_pw;
    if let Some(t) = c.tunnel.as_mut() {
        t.has_secret = has_ssh;
    }
    {
        let _g = state.file.lock().unwrap_or_else(|e| e.into_inner());
        let mut list = store::load(&path)?;
        match list.iter_mut().find(|x| x.id == id) {
            Some(x) => *x = c.clone(),
            None => list.push(c.clone()),
        }
        store::save(&path, &list)?;
    }
    state.evict(&id).await;
    Ok(c)
}

#[tauri::command]
pub async fn db_connection_delete(app: AppHandle, state: State<'_, DbState>, id: String) -> DbResult<()> {
    if id.starts_with(store::PROJECT_PREFIX) {
        return Err(DbError::new(DbErrorKind::Unsupported, "Project connections come from the project .env and cannot be deleted here."));
    }
    let path = store::path(&app)?;
    let linked;
    let has_local_secrets;
    {
        let _g = state.file.lock().unwrap_or_else(|e| e.into_inner());
        let mut list = store::load(&path)?;
        let previous = list.iter().find(|c| c.id == id).ok_or_else(not_found)?;
        linked = previous.source == Source::Linked;
        has_local_secrets = previous.link.as_ref().is_some_and(|l| l.overrides.password)
            || previous.tunnel.as_ref().is_some_and(|t| t.has_secret);
        list.retain(|c| c.id != id);
        store::save(&path, &list)?;
    }
    state.evict(&id).await;
    state.locks.lock(&id, false);
    if linked {
        use tauri::Emitter;
        let _ = app.emit("kova-db-links-changed", &id);
        if !has_local_secrets { return Ok(()); }
    }
    let kid = id.clone();
    blocking(move || {
        secret::delete(&kid, Which::Db)?;
        secret::delete(&kid, Which::Ssh)
    })
    .await
}

#[tauri::command]
pub async fn db_connection_duplicate(app: AppHandle, state: State<'_, DbState>, id: String) -> DbResult<Connection> {
    let src = resolve(&app, &id)?;
    let t = target(&app, src.clone()).await?;
    let new_id = store::new_id();
    let mut c = store::from_input(&store::to_input(&src), new_id.clone(), Source::Saved, None);
    c.name = format!("{} copy", src.name);
    c.source = Source::Saved;
    let (pw, ssh) = (t.password.clone(), t.tunnel_secret.clone());
    let kid = new_id.clone();
    blocking(move || {
        if let Some(p) = &pw {
            secret::set(&kid, Which::Db, p)?;
        }
        if let Some(p) = &ssh {
            secret::set(&kid, Which::Ssh, p)?;
        }
        Ok(())
    })
    .await?;
    c.has_password = t.password.is_some();
    if let Some(tt) = c.tunnel.as_mut() {
        tt.has_secret = t.tunnel_secret.is_some();
    }
    let path = store::path(&app)?;
    let _g = state.file.lock().unwrap_or_else(|e| e.into_inner());
    let mut list = store::load(&path)?;
    list.push(c.clone());
    store::save(&path, &list)?;
    Ok(c)
}

#[tauri::command]
pub async fn db_connection_test(app: AppHandle, input: ConnectionInput, secrets: Secrets, trust: Option<SshHost>, tunnel_only: Option<bool>) -> DbResult<TestResult> {
    let id = input.id.clone().unwrap_or_else(|| "test".into());
    let existing = input.id.as_ref().map(|i| resolve(&app, i)).transpose()?;
    if let Some(link) = existing.as_ref().and_then(|c| c.link.clone()) {
        return env_commands::db_env_test(app, input, link, Some(secrets), trust, tunnel_only).await;
    }
    let mut conn = store::from_input(&input, id, Source::Saved, existing.as_ref());
    if let Some(e) = &existing {
        conn.source = e.source;
        if let (Some(t), Some(et)) = (conn.tunnel.as_mut(), e.tunnel.as_ref()) {
            t.has_secret = et.has_secret;
        }
    }
    // Rahasia dari form menang; kosong/None = pakai yang tersimpan.
    let stored = match &existing {
        Some(_) => target(&app, conn.clone()).await?,
        None => Target { conn: conn.clone(), password: None, tunnel_secret: None },
    };
    let pick = |form: Option<String>, stored: Option<String>| match form {
        Some(v) if !v.is_empty() => Some(v),
        Some(_) => None,
        None => stored,
    };
    let t = Target { conn, password: pick(secrets.password, stored.password), tunnel_secret: pick(secrets.tunnel_secret, stored.tunnel_secret) };
    test_target(t, None, tunnel_only, trust).await
}

pub(super) async fn test_target(t: Target, uri: Option<&str>, tunnel_only: Option<bool>, trust: Option<SshHost>) -> DbResult<TestResult> {
    let mut steps = Vec::new();
    if tunnel_only == Some(true) {
        let ssh = t.conn.tunnel.as_ref().ok_or_else(|| DbError::new(DbErrorKind::Tunnel, "Enable the SSH tunnel first."))?;
        let start = Instant::now();
        let port = t.conn.port.or(store::default_port(t.conn.kind)).unwrap_or_default();
        let result = tokio::time::timeout(session::advanced::timeout(&t.conn), crate::db::tunnel::open(ssh, t.tunnel_secret, &t.conn.host, port, trust))
            .await.map_err(|_| DbError::new(DbErrorKind::Tunnel, "The SSH server did not answer in time.").at_step("tunnel"))?;
        steps.push(TestStep { step: "tunnel".into(), ok: result.is_ok(), ms: start.elapsed().as_millis() as u64 });
        return Ok(TestResult { ok: result.is_ok(), server_version: None, steps, error: result.err() });
    }
    Ok(match session::open_with_uri(t, uri, &mut steps, trust).await {
        Ok(s) => {
            let v = s.version.clone();
            s.close().await;
            TestResult { ok: true, server_version: Some(v), steps, error: None }
        }
        Err(e) => TestResult { ok: false, server_version: None, steps, error: Some(e) },
    })
}

#[tauri::command]
pub async fn db_connect(app: AppHandle, state: State<'_, DbState>, id: String, trust: Option<SshHost>) -> DbResult<ConnectInfo> {
    state.evict(&id).await;
    let s = session_with_trust(&app, &state, &id, trust).await?;
    Ok(ConnectInfo { server_version: s.version.clone() })
}

#[tauri::command]
pub async fn db_disconnect(state: State<'_, DbState>, id: String) -> DbResult<()> {
    state.evict(&id).await;
    Ok(())
}

#[tauri::command]
pub async fn db_import_scan(app: AppHandle, state: State<'_, DbState>, source: String, path: Option<String>) -> DbResult<Vec<ImportCandidate>> {
    let found = blocking(move || match source.as_str() {
        "dbeaver" => import::scan_dbeaver(path.as_deref()),
        "navicat" => import::scan_navicat(path.as_deref()),
        _ => Err(DbError::new(DbErrorKind::Unsupported, "Import supports DBeaver and Navicat.")),
    })
    .await?;
    let existing = all_connections(&app)?;
    let mut cache = state.imports.lock().unwrap_or_else(|e| e.into_inner());
    cache.clear();
    let mut list: Vec<ImportCandidate> = found
        .into_iter()
        .map(|(c, s)| {
            cache.insert(import::candidate_key(&c), s);
            c
        })
        .collect();
    import::mark_duplicates(&mut list, &existing);
    Ok(list)
}

#[tauri::command]
pub async fn db_import_apply(app: AppHandle, state: State<'_, DbState>, candidates: Vec<ImportCandidate>) -> DbResult<Vec<Connection>> {
    let mut created = Vec::new();
    let mut secrets = Vec::new();
    {
        let cache = state.imports.lock().unwrap_or_else(|e| e.into_inner());
        for c in candidates.iter().filter(|c| c.unsupported.is_none()) {
            let sec = cache.get(&import::candidate_key(c)).cloned().unwrap_or_default();
            let mut conn = store::from_input(&c.input, store::new_id(), Source::Import, None);
            conn.has_password = sec.password.is_some();
            if let Some(t) = conn.tunnel.as_mut() {
                t.has_secret = sec.tunnel_secret.is_some();
            }
            secrets.push((conn.id.clone(), sec));
            created.push(conn);
        }
    }
    blocking(move || {
        for (id, s) in secrets {
            if let Some(p) = &s.password {
                secret::set(&id, Which::Db, p)?;
            }
            if let Some(p) = &s.tunnel_secret {
                secret::set(&id, Which::Ssh, p)?;
            }
        }
        Ok(())
    })
    .await?;
    let path = store::path(&app)?;
    {
        let _g = state.file.lock().unwrap_or_else(|e| e.into_inner());
        let mut list = store::load(&path)?;
        list.extend(created.iter().cloned());
        store::save(&path, &list)?;
    }
    state.imports.lock().unwrap_or_else(|e| e.into_inner()).clear();
    Ok(created)
}
