//! Words that are not public yet live outside this repository: see src/scene/words.rs.

use std::path::PathBuf;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-env-changed=GUNS_STORY");
    let mut files = Vec::new();
    if let Some(folder) = std::env::var_os("GUNS_STORY").filter(|f| !f.is_empty()).map(PathBuf::from) {
        println!("cargo:rerun-if-changed={}", folder.display());
        let all = std::fs::read_dir(&folder).unwrap_or_else(|e| panic!("GUNS_STORY is {}: {e}", folder.display()));
        files = all.flatten().map(|f| f.path()).filter(|f| f.file_name().is_some_and(|n| n.to_string_lossy().starts_with("flown-"))).collect();
        files.sort();
    }
    let include: Vec<String> = files
        .iter()
        .map(|f| {
            println!("cargo:rerun-if-changed={}", f.display());
            format!("include_str!({:?})", f.display().to_string())
        })
        .collect();
    let out = PathBuf::from(std::env::var_os("OUT_DIR").expect("cargo says where")).join("flown.rs");
    std::fs::write(out, format!("const THEIRS: &[&str] = &[{}];\n", include.join(", "))).expect("a place to write");
}
