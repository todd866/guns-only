//! Words that are not public yet live outside this repository. Name their folder in `GUNS_STORY` and every
//! `words-*.txt` in it is built in, in place of what mission/words.txt says at the same moments, and every
//! `flown-*.txt` in place of scene/words.txt. Without it the missions are the same, and people say something else.

use std::path::{Path, PathBuf};

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-env-changed=GUNS_STORY");
    let folder = std::env::var_os("GUNS_STORY").filter(|f| !f.is_empty()).map(PathBuf::from);
    let mut found = Vec::new();
    if let Some(folder) = &folder {
        println!("cargo:rerun-if-changed={}", folder.display());
        let files = std::fs::read_dir(folder).unwrap_or_else(|e| panic!("GUNS_STORY is {}: {e}", folder.display()));
        found = files.filter_map(|f| Some(f.ok()?.path())).collect();
        found.sort();
    }
    build_in(&found, "words-", "private_words.rs", "PRIVATE");
    build_in(&found, "flown-", "flown.rs", "THEIRS");
}

/// A list of the text of every file whose name begins this way.
fn build_in(found: &[PathBuf], begins: &str, out: &str, name: &str) {
    let ours = |f: &&PathBuf| f.file_name().is_some_and(|n| n.to_string_lossy().starts_with(begins)) && f.extension().is_some_and(|e| e == "txt");
    let include = |file: &PathBuf| {
        println!("cargo:rerun-if-changed={}", file.display());
        format!("include_str!({:?})", file.display().to_string())
    };
    let all: Vec<String> = found.iter().filter(ours).map(include).collect();
    let out = Path::new(&std::env::var_os("OUT_DIR").expect("cargo says where")).join(out);
    std::fs::write(out, format!("const {name}: &[&str] = &[{}];\n", all.join(", "))).expect("a place to write");
}
