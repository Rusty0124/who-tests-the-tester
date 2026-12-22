//! Corpus discovery: walk directories in a stable order and load files by extension.

use std::path::{Path, PathBuf};

pub struct Item {
    pub name: String,
    pub data: Vec<u8>,
}

/// The repository root: `$env_var` if set, else the nearest ancestor of the current directory containing `marker`
/// (a relative directory path), else `.`.
pub fn find_root(env_var: &str, marker: &str) -> PathBuf {
    if let Ok(r) = std::env::var(env_var) {
        return PathBuf::from(r);
    }
    let mut p = std::env::current_dir().unwrap();
    loop {
        if p.join(marker).is_dir() {
            return p;
        }
        if !p.pop() {
            return PathBuf::from(".");
        }
    }
}

/// Every file under `dir`, recursively, in sorted order.
pub fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    let mut v: Vec<_> = rd.flatten().map(|e| e.path()).collect();
    v.sort();
    for p in v {
        if p.is_dir() {
            walk(&p, out);
        } else {
            out.push(p);
        }
    }
}

/// Every readable file under `dirs` (in that order) whose lower-cased extension is in `exts`, named relative to `root`.
pub fn load_files(root: &Path, dirs: &[PathBuf], exts: &[&str]) -> Vec<Item> {
    let mut files = vec![];
    for d in dirs {
        walk(d, &mut files);
    }
    let mut v = vec![];
    for p in files {
        let ext = p
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if !exts.contains(&ext.as_str()) {
            continue;
        }
        if let Ok(data) = std::fs::read(&p) {
            let name = p
                .strip_prefix(root)
                .unwrap_or(&p)
                .to_string_lossy()
                .to_string();
            v.push(Item { name, data });
        }
    }
    v
}
