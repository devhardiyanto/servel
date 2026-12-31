use super::{LABEL_PREFIX, PathBuf};

/// Label stabil untuk satu folder: membuka folder yang sama memakai jendela yang sama.
pub(super) fn label_for(root: &std::path::Path) -> String {
    label_for_key(&root.to_string_lossy())
}

/// Label workspace: dari daftar folder (urutan tidak berpengaruh).
pub(super) fn label_for_folders(folders: &[PathBuf]) -> String {
    if folders.len() == 1 {
        return label_for(&folders[0]);
    }
    let mut keys: Vec<String> = folders.iter().map(|f| f.to_string_lossy().to_lowercase()).collect();
    keys.sort();
    label_for_key(&format!("workspace|{}", keys.join("|")))
}

fn label_for_key(key: &str) -> String {
    use sha2::{Digest, Sha256};
    let key = key.to_lowercase();
    let h = Sha256::digest(key.as_bytes());
    format!("{}{}", LABEL_PREFIX, h.iter().take(6).map(|b| format!("{:02x}", b)).collect::<String>())
}

pub(super) fn encode_query(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            _ => out.push_str(&format!("%{:02X}", b)),
        }
    }
    out
}

/// Folder yang masih ada, kanonik, tanpa ganda: yang benar-benar dibuka di jendela.
pub(super) fn existing_dirs(folders: &[String]) -> Vec<PathBuf> {
    let mut list: Vec<PathBuf> = Vec::new();
    for p in folders.iter().filter_map(|f| canonical_dir(f).ok()) {
        if !list.contains(&p) {
            list.push(p);
        }
    }
    list
}

pub(super) fn canonical_dir(folder: &str) -> Result<PathBuf, String> {
    let root = std::fs::canonicalize(folder).map_err(|e| format!("{}: {}", folder, e))?;
    if !root.is_dir() {
        return Err(format!("{} is not a folder", folder));
    }
    Ok(root)
}
