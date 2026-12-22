//! Words that are not public yet live outside this repository. Name their folder in `GUNS_STORY` and every
//! `words-*.txt` in it is built in, in place of what words.txt says at the same moments. Without it the
//! missions are the same, and people say something else.

use std::path::PathBuf;

fn main() {
    println!("cargo:rerun-if-env-changed=GUNS_STORY");
    let mut found = Vec::new();
    if let Some(folder) = std::env::var_os("GUNS_STORY").filter(|f| !f.is_empty()).map(PathBuf::from) {
        println!("cargo:rerun-if-changed={}", folder.display());
        let files = std::fs::read_dir(&folder).unwrap_or_else(|e| panic!("GUNS_STORY is {}: {e}", folder.display()));
        found = files.filter_map(|f| Some(f.ok()?.path())).collect();
        found.retain(|f| f.file_name().is_some_and(|n| n.to_string_lossy().starts_with("words-")) && f.extension().is_some_and(|e| e == "txt"));
        found.sort();
    }
    let include = |file: &PathBuf| {
        println!("cargo:rerun-if-changed={}", file.display());
        format!("include_str!({:?})", file.display().to_string())
    };
    let all: Vec<String> = found.iter().map(include).collect();
    let out = PathBuf::from(std::env::var_os("OUT_DIR").expect("cargo says where")).join("private_words.rs");
    std::fs::write(out, format!("const PRIVATE: &[&str] = &[{}];\n", all.join(", "))).expect("a place to write");
}
