use super::{query, types::*};
use serde::{de::DeserializeOwned, Serialize};
use std::io::{BufReader, BufWriter, Write};
use std::path::{Path, PathBuf};

const MAX_RETENTION: usize = 5_000;

impl Default for QueryPreferences {
    fn default() -> Self { Self { retention: 1_000, snippets: vec![], confirm_writes: true, page_size: 200,
        font_size: 13, tab_size: 4, unlock_minutes: 5, theme: "follow".into(), metadata_completion: true, on_start: "tabs".into(), remote_read_only: true, shortcuts: Default::default() } }
}

fn load<T: DeserializeOwned + Default>(path: &Path) -> DbResult<T> {
    match std::fs::File::open(path) {
        Ok(file) => serde_json::from_reader(BufReader::new(file)).map_err(query::io),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(T::default()),
        Err(e) => Err(query::io(e)),
    }
}

fn save(path: &Path, data: &impl Serialize) -> DbResult<()> {
    let dir = path.parent().ok_or_else(|| query::io("Missing query data folder."))?;
    std::fs::create_dir_all(dir).map_err(query::io)?;
    let mut temp = tempfile::NamedTempFile::new_in(dir).map_err(query::io)?;
    {
        let mut writer = BufWriter::new(temp.as_file_mut());
        serde_json::to_writer(&mut writer, data).map_err(query::io)?;
        writer.flush().map_err(query::io)?;
    }
    temp.persist(path).map_err(query::io)?;
    Ok(())
}

fn settings(dir: &Path) -> PathBuf { dir.join("preferences.json") }
fn history(dir: &Path, id: &str) -> PathBuf { dir.join(format!("{}.history.json", hex::encode(id.as_bytes()))) }

pub fn preferences(dir: &Path) -> DbResult<QueryPreferences> { load(&settings(dir)) }

pub fn set_preferences(dir: &Path, prefs: QueryPreferences) -> DbResult<QueryPreferences> {
    if prefs.retention > MAX_RETENTION || prefs.snippets.len() > 200 ||
        prefs.snippets.iter().any(|s| s.prefix.is_empty() || s.prefix.len() > 64 || s.name.len() > 120 || s.body.len() > 16_384 ||
            !s.prefix.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-'))) {
        return Err(DbError::new(DbErrorKind::Other, "Enter a retention between 0 and 5000 and valid snippet prefixes and bodies."));
    }
    if !(1..=1000).contains(&prefs.page_size) || !(10..=22).contains(&prefs.font_size) ||
        ![2,4,8].contains(&prefs.tab_size) || ![5,15,30,60].contains(&prefs.unlock_minutes) ||
        !matches!(prefs.on_start.as_str(),"tabs"|"welcome") || !matches!(prefs.theme.as_str(),"follow"|"dark"|"light") || prefs.shortcuts.len()>7 ||
        prefs.shortcuts.values().any(|value| value.is_empty() || value.len()>32) {
        return Err(DbError::new(DbErrorKind::Other,"One or more database settings are outside the supported range."));
    }
    let mut prefixes = std::collections::HashSet::new();
    if prefs.snippets.iter().any(|s| !prefixes.insert(s.prefix.to_ascii_lowercase())) {
        return Err(DbError::new(DbErrorKind::Other, "Snippet prefixes must be unique."));
    }
    save(&settings(dir), &prefs)?;
    if let Ok(files) = std::fs::read_dir(dir) {
        for file in files {
            let path = file.map_err(query::io)?.path();
            if path.file_name().is_some_and(|name| name.to_string_lossy().ends_with(".history.json")) {
                let mut entries: Vec<QueryHistoryEntry> = load(&path)?;
                if entries.len() > prefs.retention {
                    entries.truncate(prefs.retention);
                    save(&path, &entries)?;
                }
            }
        }
    }
    Ok(prefs)
}

pub fn list(dir: &Path, ids: &[String]) -> DbResult<Vec<QueryHistoryEntry>> {
    let retention = preferences(dir)?.retention;
    let mut out = Vec::new();
    for id in ids {
        let mut entries: Vec<QueryHistoryEntry> = load(&history(dir, id))?;
        entries.truncate(retention);
        out.extend(entries);
    }
    out.sort_by_key(|entry| std::cmp::Reverse(entry.time));
    Ok(out)
}

pub fn clear(dir: &Path, ids: &[String]) -> DbResult<()> {
    for id in ids {
        match std::fs::remove_file(history(dir, id)) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(query::io(e)),
        }
    }
    Ok(())
}

pub fn append(dir: &Path, mut entry: QueryHistoryEntry) -> DbResult<()> {
    let retention = preferences(dir)?.retention;
    if retention == 0 { return Ok(()); }
    let path = history(dir, &entry.connection_id);
    let mut entries: Vec<QueryHistoryEntry> = load(&path)?;
    if entry.sql.len() > 16_384 {
        entry.sql = "-- Statement exceeds the history size limit.".into();
        entry.error = None;
    } else if entry.sql.split(|c: char| !c.is_ascii_alphanumeric() && c != '_')
        .any(|word| ["PASSWORD", "IDENTIFIED", "CREDENTIAL", "CONNECTION_STRING"].iter().any(|s| word.eq_ignore_ascii_case(s))) {
        entry.sql = "-- Statement may contain credentials.".into();
        entry.error = None;
    }
    entries.insert(0, entry);
    entries.truncate(retention);
    save(&path, &entries)
}

fn draft_path(dir: &Path, id: &str) -> PathBuf {
    use sha2::{Digest, Sha256};
    dir.join(format!("{}.draft.json", hex::encode(Sha256::digest(id.as_bytes()))))
}

pub fn move_project_data(dir: &Path, project: &str, new: &str) -> DbResult<()> {
    let old = format!("{}{}", super::store::PROJECT_PREFIX, project);
    let default = super::project::environment_id(project, None, "sql");
    let paths = [old.as_str(), default.as_str()];
    let mut entries = Vec::<QueryHistoryEntry>::new();
    for id in paths {
        let old_history: Vec<QueryHistoryEntry> = load(&history(dir, id))?;
        entries.extend(old_history);
    }
    if !entries.is_empty() {
        entries.sort_by_key(|entry| std::cmp::Reverse(entry.time));
        for entry in &mut entries { entry.connection_id = new.to_owned(); }
        save(&history(dir, new), &entries)?;
    }
    for id in paths {
        let path = draft_path(dir, id);
        if path.try_exists().map_err(query::io)? {
            std::fs::rename(path, draft_path(dir, new)).map_err(query::io)?;
            break;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hidden_statements_lose_their_error_and_old_files_load() {
        let dir = tempfile::tempdir().unwrap();
        let entry = |sql: &str| QueryHistoryEntry { connection_id: "one".into(), database: "main".into(), sql: sql.into(),
            time: 1, ms: 0, ok: false, rows: None, error: Some("near 'hunter2'".into()) };
        append(dir.path(), entry("SELECT totl FROM invoices")).unwrap();
        append(dir.path(), entry("ALTER USER acme IDENTIFIED BY 'hunter2'")).unwrap();
        let list = list(dir.path(), &["one".into()]).unwrap();
        assert!(list.iter().any(|e| e.error.is_some()));
        assert!(list.iter().all(|e| !e.sql.starts_with("--") || e.error.is_none()));
        let old: QuerySnippet = serde_json::from_str(r#"{"prefix":"sel","body":"SELECT 1","enabled":true}"#).unwrap();
        assert_eq!(old.name, "");
    }

    #[test]
    fn retention_is_per_connection_and_applies_when_changed() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path();
        assert_eq!(preferences(path).unwrap().retention, 1000);
        set_preferences(path, QueryPreferences { retention: 2, ..Default::default() }).unwrap();
        for time in 0..4 {
            for id in ["one", "two"] {
                append(path, QueryHistoryEntry { connection_id: id.into(), database: "main".into(), sql: "SELECT 1".into(),
                    time, ms: 0, ok: true, rows: Some(1), error: None }).unwrap();
            }
        }
        let ids = ["one".into(), "two".into()];
        let entries = list(path, &ids).unwrap();
        assert_eq!(entries.iter().map(|e| e.time).collect::<Vec<_>>(), [3, 3, 2, 2]);
        set_preferences(path, QueryPreferences { retention: 1, ..Default::default() }).unwrap();
        assert_eq!(list(path, &ids).unwrap().len(), 2);
        clear(path, &ids[..1]).unwrap();
        assert_eq!(list(path, &ids).unwrap()[0].connection_id, "two");
    }
}

pub fn draft(dir: &Path, id: &str, sql: Option<String>) -> DbResult<String> {
    let path = draft_path(dir, id);
    let Some(sql) = sql else { return load(&path); };
    if sql.len() > super::query_script::MAX_STATEMENT {
        return Err(DbError::new(DbErrorKind::Sql, "The saved query draft is too large."));
    }
    save(&path, &sql)?;
    Ok(sql)
}
