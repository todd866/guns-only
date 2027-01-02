//! Every line the pages can show is shown in sentence case without losing a name. It goes through the words as the
//! code has them, and fails for one that is neither a name the game keeps nor on the list of plain words: a name that nobody kept
//! would be shown in small letters.
//!
//! `words-read.txt` beside this test is the list of plain words the game uses, one a line, in order. A new word goes on it, or, when it
//! is a name, into `guns_app::words`.

use std::collections::BTreeSet;
use std::path::PathBuf;

fn sources() -> Vec<PathBuf> {
    fn walk(folder: &std::path::Path, files: &mut Vec<PathBuf>) {
        for entry in std::fs::read_dir(folder).expect("the game's source") {
            let path = entry.expect("a file").path();
            if path.is_dir() {
                walk(&path, files);
            } else if path.extension().is_some_and(|e| e == "rs") {
                files.push(path);
            }
        }
    }
    let mut files = Vec::new();
    walk(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src"), &mut files);
    assert!(files.len() > 200, "{} files", files.len());
    files
}

/// Every word inside inverted commas in a file of the game's code, without what is said in comments.
fn lines_of_code(path: &std::path::Path) -> Vec<String> {
    let text = std::fs::read_to_string(path).expect("UTF-8");
    let mut lines = Vec::new();
    for line in text.lines() {
        let code = line.trim_start();
        if code.starts_with("//") {
            continue;
        }
        let bytes = code.as_bytes();
        let mut at = 0;
        while at < bytes.len() {
            if bytes[at] == b'"' && (at == 0 || bytes[at - 1] != b'\\') {
                let mut end = at + 1;
                while end < bytes.len() && (bytes[end] != b'"' || bytes[end - 1] == b'\\') {
                    end += 1;
                }
                let inside = &code[at + 1..end.min(code.len())];
                let whole = inside.replace("\\n", " ").replace("\\\"", "\"").replace("\\'", "'").replace('\\', " ");
                lines.extend(whole.split("  ").map(str::to_string).filter(|w| !w.trim().is_empty()));
                at = end + 1;
            } else {
                at += 1;
            }
        }
    }
    lines
}

fn plain() -> BTreeSet<String> {
    std::fs::read_to_string(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests").join("words-read.txt"))
        .expect("the list of plain words")
        .lines()
        .filter(|w| !w.is_empty())
        .map(str::to_string)
        .collect()
}

#[test]
fn every_word_of_the_pages_is_a_name_the_game_keeps_or_a_plain_word() {
    let plain = plain();
    assert!(plain.contains("runway") && plain.contains("photographs") && plain.len() > 1_000);
    let names: BTreeSet<String> = guns_app::words::names().iter().flat_map(|(written, _)| written.to_uppercase().split(' ').map(str::to_string).collect::<Vec<_>>()).chain(guns_app::words::KEPT.iter().map(|k| k.to_string())).collect();
    let mut unknown = BTreeSet::new();
    let mut seen = 0;
    for file in sources() {
        for line in lines_of_code(&file) {
            if !guns_app::words::is_shouted(&line) {
                continue;
            }
            seen += 1;
            for word in line.split_whitespace() {
                let bare = word.trim_matches(|c: char| !c.is_ascii_alphanumeric());
                for part in bare.split(['-', '/']).filter(|p| p.len() >= 2 && p.chars().all(|c| c.is_ascii_alphabetic())) {
                    // Rows of letters that only a test sets, to see that every letter can be drawn.
                    if part.chars().all(|c| c == 'A') || part == "ABCDEFGHIJKLMNOPQRSTUVWXYZ" {
                        continue;
                    }
                    if !names.contains(part) && !plain.contains(part.to_lowercase().as_str()) {
                        unknown.insert(format!("{part}   as in \"{line}\""));
                    }
                }
            }
        }
    }
    for &sign in guns_render::land::SHOP_SIGNS {
        assert!(guns_app::words::is_shouted(sign), "shop sign must be capitals: {sign}");
        for word in sign.split_whitespace() {
            let bare = word.trim_matches(|c: char| !c.is_ascii_alphanumeric());
            if bare.is_empty() {
                continue;
            }
            if !names.contains(bare) && !plain.contains(bare.to_lowercase().as_str()) {
                unknown.insert(format!("{bare}   as in shop sign \"{sign}\""));
            }
        }
    }
    assert!(seen > 3000, "{seen} lines");
    assert!(unknown.is_empty(), "{} words nobody kept:\n{}", unknown.len(), unknown.into_iter().take(80).collect::<Vec<_>>().join("\n"));
}

#[test]
fn what_is_kept_is_shown_in_capitals_and_nothing_else_is() {
    // The units and keys, wherever they stand.
    for kept in guns_app::words::KEPT {
        let line = format!("AND THEN {kept} AGAIN");
        assert!(guns_app::words::shown(&line).contains(kept), "{line}: {}", guns_app::words::shown(&line));
    }
    // Every name, as it is shown.
    for (written, shown) in guns_app::words::names() {
        let line = format!("GO TO {written} NOW");
        assert_eq!(guns_app::words::shown(&line), format!("Go to {shown} now"));
    }
}

#[test]
fn a_word_is_a_name_or_a_plain_word_and_the_list_is_in_order() {
    let text = std::fs::read_to_string(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests").join("words-read.txt")).expect("the list");
    let lines: Vec<&str> = text.lines().collect();
    let names: BTreeSet<&str> = guns_app::words::names().iter().map(|(written, _)| written.as_str()).collect();
    let both: Vec<_> = lines.iter().filter(|w| names.contains(w.to_uppercase().as_str())).collect();
    assert!(both.is_empty(), "a name and a plain word: {both:?}");
    assert!(lines.windows(2).all(|w| w[0] < w[1]), "not in order, or twice: {:?}", lines.windows(2).find(|w| w[0] >= w[1]));
}
