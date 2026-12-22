//! Corpus discovery: pngsuite, libjpeg-turbo test images, upstream sample images, plus generated files.

pub use verimun_diff::corpus::Item;
use std::path::PathBuf;

pub fn repo_root() -> PathBuf {
    verimun_diff::corpus::find_root("SB_ROOT", "targets/stb_image/upstream")
}

const EXTS: [&str; 16] = [
    "png", "jpg", "jpeg", "gif", "bmp", "tga", "psd", "hdr", "pic", "pgm", "ppm", "pnm", "pbm",
    "dib", "icb", "vda",
];

/// Every image file we have (relative names, sorted).
pub fn load_corpus() -> Vec<Item> {
    let root = repo_root();
    let t = root.join("targets/stb_image");
    let dirs = [
        t.join("upstream/tests/pngsuite"),
        t.join("corpus"),
        t.join("upstream/data"),
        t.join("upstream/tests/pbm"),
        root.join("build/stb_image/gen_corpus"),
    ];
    verimun_diff::corpus::load_files(&root, &dirs, &EXTS)
}
