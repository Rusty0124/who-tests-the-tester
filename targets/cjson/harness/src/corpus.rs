//! Corpus discovery: cJSON's own test inputs and fuzzing seeds, plus this target's corpus directory.

use std::path::PathBuf;
pub use verimun_diff::corpus::Item;

pub fn repo_root() -> PathBuf {
    verimun_diff::corpus::find_root("CJ_ROOT", "targets/cjson/upstream")
}

/// Every JSON input we have (relative names, sorted). Upstream inputs have no extension (`test1`); their
/// `.expected` printer outputs are not inputs.
pub fn load_corpus() -> Vec<Item> {
    let root = repo_root();
    let t = root.join("targets/cjson");
    let dirs = [
        t.join("upstream/tests/inputs"),
        t.join("upstream/fuzzing/inputs"),
        t.join("corpus"),
    ];
    let mut files = vec![];
    for d in &dirs {
        verimun_diff::corpus::walk(d, &mut files);
    }
    files
        .into_iter()
        .filter(|p| {
            let e = p.extension().and_then(|e| e.to_str()).unwrap_or("");
            e.is_empty() || e == "json"
        })
        .filter_map(|p| {
            let data = std::fs::read(&p).ok()?;
            let name = p.strip_prefix(&root).unwrap_or(&p);
            Some(Item {
                name: name.to_string_lossy().to_string(),
                data,
            })
        })
        .collect()
}
