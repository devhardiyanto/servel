//! `.code-workspace` asal untuk folder-folder yang dibuka: project tunggal (W9) atau grup
//! hasil import (W1). Dicari di sini supaya setting-nya dipakai dari mana pun editor
//! dibuka: Projects, Logs, Recent, atau link.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use crate::commands::config::ConfigState;

/// `None` juga bila lebih dari satu file cocok: folder yang sama bisa diimpor dari dua
/// file, dan menebak salah satunya berarti memakai setting yang salah.
pub fn linked_source(cfg: &ConfigState, folders: &[PathBuf]) -> Option<PathBuf> {
    let real = |p: &str| std::fs::canonicalize(p).ok();
    if let [one] = folders {
        let files = cfg.projects.iter().filter(|p| p.workspace_file.is_some() && real(&p.path).as_ref() == Some(one)).filter_map(|p| p.workspace_file.as_deref());
        let found = valid(files);
        if !found.is_empty() {
            return only(found);
        }
    }
    let wanted: HashSet<&PathBuf> = folders.iter().collect();
    let files = cfg.groups.iter().filter_map(|g| {
        let source = g.source.as_deref()?;
        let members = cfg.projects.iter().filter(|p| p.group_id.as_deref() == Some(g.id.as_str())).map(|p| p.path.as_str());
        let all: HashSet<PathBuf> = members.chain(g.editor_folders.iter().map(String::as_str)).filter_map(real).collect();
        (all.iter().collect::<HashSet<_>>() == wanted).then_some(source)
    });
    only(valid(files))
}

fn valid<'a>(files: impl Iterator<Item = &'a str>) -> HashSet<PathBuf> {
    files.filter(|f| Path::new(f).is_file()).map(PathBuf::from).collect()
}

fn only(found: HashSet<PathBuf>) -> Option<PathBuf> {
    if found.len() == 1 { found.into_iter().next() } else { None }
}
