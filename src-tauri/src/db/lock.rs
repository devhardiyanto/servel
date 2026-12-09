//! Kunci production (KD-X1): koneksi `production` menolak semua tulis kecuali
//! dibuka sementara (maks 60 menit). Hanya di memori; restart = terkunci lagi.

use super::types::*;
use std::collections::HashMap;
use std::sync::Mutex;

pub const MAX_UNLOCK_MINUTES: u32 = 60;

#[derive(Default)]
pub struct Locks {
    until: Mutex<HashMap<String, i64>>,
}

pub fn now_ms() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

impl Locks {
    pub fn state_at(&self, id: &str, production: bool, now: i64) -> LockState {
        if !production {
            return LockState { production, unlocked_until: None };
        }
        let mut m = self.until.lock().unwrap_or_else(|e| e.into_inner());
        let until = match m.get(id) {
            Some(&u) if u > now => Some(u),
            Some(_) => {
                m.remove(id);
                None
            }
            None => None,
        };
        LockState { production, unlocked_until: until }
    }

    pub fn unlock_at(&self, id: &str, production: bool, minutes: u32, now: i64) -> LockState {
        if production && minutes > 0 {
            let mins = minutes.min(MAX_UNLOCK_MINUTES) as i64;
            self.until.lock().unwrap_or_else(|e| e.into_inner()).insert(id.to_string(), now + mins * 60_000);
        }
        self.state_at(id, production, now)
    }

    pub fn lock(&self, id: &str, production: bool) -> LockState {
        self.until.lock().unwrap_or_else(|e| e.into_inner()).remove(id);
        LockState { production, unlocked_until: None }
    }

    /// Error `locked` bila production dan tidak sedang dibuka.
    pub fn check_write_at(&self, id: &str, production: bool, now: i64) -> DbResult<()> {
        let st = self.state_at(id, production, now);
        if st.production && st.unlocked_until.is_none() {
            return Err(DbError::new(DbErrorKind::Locked, super::errors::message(DbErrorKind::Locked)));
        }
        Ok(())
    }

    pub fn check_write(&self, id: &str, production: bool) -> DbResult<()> {
        self.check_write_at(id, production, now_ms())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn production_lock_cycle() {
        let l = Locks::default();
        let t0 = 1_000_000;
        // Non-production tidak pernah terkunci.
        assert!(l.check_write_at("dev", false, t0).is_ok());
        assert_eq!(l.state_at("dev", false, t0).unlocked_until, None);
        // Production terkunci sampai di-unlock.
        let e = l.check_write_at("prod", true, t0).unwrap_err();
        assert_eq!(e.kind, DbErrorKind::Locked);
        let st = l.unlock_at("prod", true, 10, t0);
        assert_eq!(st.unlocked_until, Some(t0 + 600_000));
        assert!(l.check_write_at("prod", true, t0 + 599_999).is_ok());
        // Kedaluwarsa.
        assert!(l.check_write_at("prod", true, t0 + 600_000).is_err());
        // Batas 60 menit.
        let st = l.unlock_at("prod", true, 500, t0);
        assert_eq!(st.unlocked_until, Some(t0 + 3_600_000));
        // Lock lagi.
        l.lock("prod", true);
        assert!(l.check_write_at("prod", true, t0 + 1).is_err());
        // Unlock 0 menit tidak membuka.
        assert_eq!(l.unlock_at("prod", true, 0, t0).unlocked_until, None);
    }
}
