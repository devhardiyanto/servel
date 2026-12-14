use super::*;

// ---------------------------------------------------------------------------
// AU · tersambung ke service Kova (Laravel)
// ---------------------------------------------------------------------------

/// Pilihan service untuk project Laravel baru.
#[derive(Deserialize, Default, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Connect {
    /// `mysql` | `postgres`
    pub database: Option<String>,
    /// `redis`
    pub cache: Option<String>,
    /// Isi MAIL_* ke Mailpit.
    #[serde(default)]
    pub mail: bool,
    /// Jalankan `php artisan migrate` setelah database dibuat.
    #[serde(default)]
    pub migrate: bool,
}

impl Connect {
    pub(super) fn any(&self) -> bool {
        self.database.is_some() || self.cache.is_some() || self.mail
    }
    pub(super) fn validate(&self, template: Template) -> Result<(), String> {
        if self.any() && template != Template::Laravel {
            return Err("Connecting services is available for Laravel projects only.".into());
        }
        if !matches!(self.database.as_deref(), None | Some("mysql") | Some("postgres")) {
            return Err("Pick MySQL or PostgreSQL.".into());
        }
        if !matches!(self.cache.as_deref(), None | Some("redis")) {
            return Err("Pick Redis as the cache.".into());
        }
        if self.migrate && self.database.is_none() {
            return Err("Pick a database to run the migration.".into());
        }
        Ok(())
    }
}

/// Nama database dari nama folder: huruf kecil, angka, `_` (aman di SQL dan sh).
pub fn db_name(folder: &str) -> String {
    let mut out: String = folder
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '_' })
        .collect();
    if out.starts_with(|c: char| c.is_ascii_digit()) {
        out.insert(0, '_');
    }
    out.truncate(63);
    if out.trim_matches('_').is_empty() { "app".into() } else { out }
}

/// Perintah `sh -c` di container untuk membuat database bila belum ada.
/// `db` sudah melewati `db_name`, jadi hanya `[a-z0-9_]`.
pub fn create_db_command(service: &str, db: &str) -> Option<String> {
    match service {
        "mysql" => Some(format!(
            r#"MYSQL_PWD="${{MYSQL_ROOT_PASSWORD:-}}" mysql -uroot -e 'CREATE DATABASE IF NOT EXISTS `{db}` CHARACTER SET utf8mb4 COLLATE utf8mb4_unicode_ci'"#
        )),
        "postgres" => Some(format!(
            r#"U="${{POSTGRES_USER:-postgres}}"; psql -U "$U" -d postgres -tAc "SELECT 1 FROM pg_database WHERE datname='{db}'" | grep -q 1 || psql -v ON_ERROR_STOP=1 -U "$U" -d postgres -c 'CREATE DATABASE "{db}"'"#
        )),
        _ => None,
    }
}

/// Ganti atau tambahkan `KEY=VALUE` di teks .env. Baris `# KEY=` (contoh
/// yang dikomentari, seperti di .env Laravel 11) diganti di tempat.
pub fn set_env(text: &str, pairs: &[(String, String)]) -> String {
    let mut lines: Vec<String> = text.lines().map(str::to_string).collect();
    for (k, v) in pairs {
        let line = format!("{}={}", k, v);
        let matches = |l: &str, commented: bool| {
            let t = l.trim_start();
            let t = if commented { t.strip_prefix('#').map(str::trim_start).unwrap_or("") } else { t };
            t.strip_prefix(k.as_str()).is_some_and(|r| r.trim_start().starts_with('='))
        };
        if let Some(i) = lines.iter().position(|l| matches(l, false)) {
            lines[i] = line;
        } else if let Some(i) = lines.iter().position(|l| matches(l, true)) {
            lines[i] = line;
        } else {
            lines.push(line);
        }
    }
    let mut out = lines.join("\n");
    out.push('\n');
    out
}

/// Nilai .env Laravel untuk service terpilih, dari definisi service Kova.
pub fn env_pairs(
    connect: &Connect,
    defs: &[crate::commands::services::ServiceDef],
    db: &str,
    redis_ext: bool,
) -> Vec<(String, String)> {
    let host = |id: &str, container: &str| -> String {
        defs.iter()
            .find(|d| d.id == id)
            .and_then(|d| d.ports.iter().find(|p| p.container == container).or(d.ports.first()))
            .map(|p| p.host.clone())
            .unwrap_or_default()
    };
    let env = |id: &str, key: &str| defs.iter().find(|d| d.id == id).and_then(|d| d.environment.get(key).cloned());
    let mut out: Vec<(String, String)> = Vec::new();
    let mut put = |k: &str, v: String| out.push((k.to_string(), v));
    match connect.database.as_deref() {
        Some("mysql") => {
            put("DB_CONNECTION", "mysql".into());
            put("DB_HOST", "127.0.0.1".into());
            put("DB_PORT", host("mysql", "3306"));
            put("DB_DATABASE", db.into());
            put("DB_USERNAME", "root".into());
            put("DB_PASSWORD", env("mysql", "MYSQL_ROOT_PASSWORD").unwrap_or_default());
        }
        Some("postgres") => {
            put("DB_CONNECTION", "pgsql".into());
            put("DB_HOST", "127.0.0.1".into());
            put("DB_PORT", host("postgres", "5432"));
            put("DB_DATABASE", db.into());
            put("DB_USERNAME", env("postgres", "POSTGRES_USER").unwrap_or_else(|| "postgres".into()));
            put("DB_PASSWORD", env("postgres", "POSTGRES_PASSWORD").unwrap_or_default());
        }
        _ => {}
    }
    if connect.cache.as_deref() == Some("redis") {
        put("REDIS_HOST", "127.0.0.1".into());
        put("REDIS_PORT", host("redis", "6379"));
        put("REDIS_PASSWORD", "null".into());
        // Klien bawaan Laravel (phpredis) butuh ekstensi redis; tanpa itu
        // cache tetap seperti semula supaya app tidak rusak.
        if redis_ext {
            put("CACHE_STORE", "redis".into());
            put("CACHE_DRIVER", "redis".into());
        }
    }
    if connect.mail {
        put("MAIL_MAILER", "smtp".into());
        put("MAIL_HOST", "127.0.0.1".into());
        put("MAIL_PORT", host("mailpit", "1025"));
        put("MAIL_USERNAME", "null".into());
        put("MAIL_PASSWORD", "null".into());
        put("MAIL_ENCRYPTION", "null".into());
    }
    out
}

/// Laravel 10 memakai CACHE_DRIVER, 11 ke atas CACHE_STORE: tulis hanya yang ada di .env.
pub(super) fn keep_known_cache_key(text: &str, pairs: Vec<(String, String)>) -> Vec<(String, String)> {
    pairs
        .into_iter()
        .filter(|(k, _)| {
            if k != "CACHE_STORE" && k != "CACHE_DRIVER" {
                return true;
            }
            text.lines().any(|l| l.trim_start().trim_start_matches('#').trim_start().starts_with(&format!("{}=", k)))
        })
        .collect()
}

async fn php_has_redis(target: &Path, version: Option<&str>, env: &HashMap<String, String>) -> bool {
    let (prog, args): (String, Vec<String>) = match version {
        Some(v) => ("mise".into(), vec!["exec".into(), format!("php@{}", v), "--".into(), "php".into(), "-m".into()]),
        None => ("php".into(), vec!["-m".into()]),
    };
    let Some(exe) = resolve(&prog, env.get("PATH").map(String::as_str)) else { return false };
    let mut c = silent_command(&exe.to_string_lossy());
    c.args(&args).current_dir(target).envs(env).stdin(Stdio::null()).stdout(Stdio::piped());
    match c.output().await {
        Ok(o) => String::from_utf8_lossy(&o.stdout).lines().any(|l| l.trim().eq_ignore_ascii_case("redis")),
        Err(_) => false,
    }
}

/// Buat database, isi .env project baru, dan jalankan migrasi pertama.
/// Mengembalikan catatan untuk dialog.
pub(super) async fn connect_services(
    app: &AppHandle,
    job: &str,
    target: &Path,
    folder: &str,
    version: Option<&str>,
    connect: &Connect,
) -> Result<Vec<String>, String> {
    let mut notes = Vec::new();
    let defs = crate::commands::services::load_services_internal(app).await?;
    let db = db_name(folder);
    let env = if crate::mise::version().await.is_some() { crate::mise::env_for(target).await.unwrap_or_default() } else { HashMap::new() };
    for id in connect.database.iter().chain(connect.cache.iter()) {
        let def = defs.iter().find(|d| d.id == *id).ok_or_else(|| format!("{} is not in Services.", id))?;
        let label = format!("start {}", def.name);
        emit_line(app, job, &format!("$ {}", label), "cmd");
        crate::runtime::restore::start_and_wait(app, &defs, id, &def.container_name)
            .await
            .map_err(|e| format!("Could not start {}: {}", def.name, e))?;
    }
    if let Some(service) = connect.database.as_deref() {
        let def = defs.iter().find(|d| d.id == service).ok_or("The database service is missing.")?;
        let cmd = create_db_command(service, &db).ok_or("Pick MySQL or PostgreSQL.")?;
        emit_line(app, job, &format!("$ create database {} in {}", db, def.name), "cmd");
        let source = service.to_uppercase();
        let r = match crate::runtime::ensure_resolved().await {
            crate::runtime::RuntimeKind::Wslc => crate::runtime::wslc::exec_streamed(app, &def.container_name, &cmd, &source).await,
            crate::runtime::RuntimeKind::Docker => crate::runtime::docker::exec_streamed(app, &def.container_name, &cmd, &source).await,
        };
        r.map_err(|e| format!("Could not create the database {} in {}: {}", db, def.name, e))?;
    }
    // .env project baru (milik Kova karena baru dibuat). Laravel menyalin
    // .env.example saat create-project; bila tidak ada, mulai dari contohnya.
    let env_file = target.join(".env");
    let text = std::fs::read_to_string(&env_file)
        .or_else(|_| std::fs::read_to_string(target.join(".env.example")))
        .unwrap_or_default();
    let redis_ext = connect.cache.is_some() && php_has_redis(target, version, &env).await;
    if connect.cache.is_some() && !redis_ext {
        notes.push("Redis values are in .env, but the cache stays as it was: PHP has no redis extension. Turn it on in Runtimes › PHP, then set CACHE_STORE=redis.".into());
    }
    let pairs = keep_known_cache_key(&text, env_pairs(connect, &defs, &db, redis_ext));
    let keys: Vec<&str> = pairs.iter().map(|(k, _)| k.as_str()).collect();
    emit_line(app, job, &format!("$ write .env ({})", keys.join(", ")), "cmd");
    std::fs::write(&env_file, set_env(&text, &pairs)).map_err(|e| format!("Could not write .env: {}", e))?;

    if connect.migrate {
        let base = ["artisan", "migrate", "--force"];
        let (prog, args): (String, Vec<String>) = match version {
            Some(v) => {
                let mut a = vec!["exec".to_string(), format!("php@{}", v), "--".into(), "php".into()];
                a.extend(base.iter().map(|s| s.to_string()));
                ("mise".into(), a)
            }
            None => ("php".into(), base.iter().map(|s| s.to_string()).collect()),
        };
        emit_line(app, job, "$ php artisan migrate --force", "cmd");
        let exe = resolve(&prog, env.get("PATH").map(String::as_str)).ok_or_else(|| missing_hint(&prog))?;
        run_step(app, job, &exe, &args, target, &env).await.map_err(|e| {
            format!("`php artisan migrate --force` failed: {}. The database and .env are ready; run the migration again from Terminal here.", e)
        })?;
    }
    Ok(notes)
}
