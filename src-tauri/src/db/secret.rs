//! Rahasia koneksi (password database, password/passphrase SSH) hanya di
//! keyring OS. Service `kova-database`, akun `<id>:db` atau `<id>:ssh`.
//! Fungsi di sini blocking; panggil lewat `spawn_blocking` dari perintah async.

use super::types::*;

#[cfg_attr(test, allow(dead_code))]
pub const SERVICE: &str = "kova-database";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Which {
    Db,
    Ssh,
}

fn account(id: &str, which: Which) -> String {
    format!("{}:{}", id, if which == Which::Db { "db" } else { "ssh" })
}

fn keyring_err(e: impl std::fmt::Display) -> DbError {
    DbError::new(DbErrorKind::Keyring, super::errors::message(DbErrorKind::Keyring)).with_detail(e.to_string())
}

#[cfg(not(test))]
mod backend {
    use super::*;

    pub fn get(acc: &str) -> DbResult<Option<String>> {
        let e = keyring::Entry::new(SERVICE, acc).map_err(keyring_err)?;
        match e.get_password() {
            Ok(p) => Ok(Some(p)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(err) => Err(keyring_err(err)),
        }
    }

    pub fn set(acc: &str, value: &str) -> DbResult<()> {
        let e = keyring::Entry::new(SERVICE, acc).map_err(keyring_err)?;
        e.set_password(value).map_err(keyring_err)
    }

    pub fn delete(acc: &str) -> DbResult<()> {
        let e = keyring::Entry::new(SERVICE, acc).map_err(keyring_err)?;
        match e.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(err) => Err(keyring_err(err)),
        }
    }
}

/// Keyring palsu di memori untuk unit test (tidak menyentuh keychain mesin).
#[cfg(test)]
mod backend {
    use super::*;
    use std::collections::HashMap;
    use std::sync::Mutex;

    static MEM: Mutex<Option<HashMap<String, String>>> = Mutex::new(None);

    pub fn get(acc: &str) -> DbResult<Option<String>> {
        if acc.starts_with("fail") {
            return Err(keyring_err("Platform secure storage failure: locked"));
        }
        Ok(MEM.lock().unwrap().get_or_insert_with(HashMap::new).get(acc).cloned())
    }
    pub fn set(acc: &str, value: &str) -> DbResult<()> {
        MEM.lock().unwrap().get_or_insert_with(HashMap::new).insert(acc.into(), value.into());
        Ok(())
    }
    pub fn delete(acc: &str) -> DbResult<()> {
        MEM.lock().unwrap().get_or_insert_with(HashMap::new).remove(acc);
        Ok(())
    }
}

pub fn get(id: &str, which: Which) -> DbResult<Option<String>> {
    backend::get(&account(id, which))
}

pub fn set(id: &str, which: Which, value: &str) -> DbResult<()> {
    backend::set(&account(id, which), value)
}

pub fn delete(id: &str, which: Which) -> DbResult<()> {
    backend::delete(&account(id, which))
}

/// Terapkan nilai dari form: `None` = biarkan, `""` = hapus, selain itu simpan.
/// Hasil: apakah rahasia ada setelahnya (`existing` = status sebelumnya).
pub fn apply(id: &str, which: Which, value: &Option<String>, existing: bool) -> DbResult<bool> {
    match value {
        None => Ok(existing),
        Some(v) if v.is_empty() => {
            delete(id, which)?;
            Ok(false)
        }
        Some(v) => {
            set(id, which, v)?;
            Ok(true)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn apply_semantics() {
        assert!(!apply("t1", Which::Db, &None, false).unwrap());
        assert!(apply("t1", Which::Db, &Some("pw".into()), false).unwrap());
        assert_eq!(get("t1", Which::Db).unwrap().as_deref(), Some("pw"));
        assert!(apply("t1", Which::Db, &None, true).unwrap());
        assert!(!apply("t1", Which::Db, &Some(String::new()), true).unwrap());
        assert_eq!(get("t1", Which::Db).unwrap(), None);
        assert_eq!(get("fail", Which::Ssh).unwrap_err().kind, DbErrorKind::Keyring);
    }
}
