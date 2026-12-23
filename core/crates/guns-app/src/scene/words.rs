//! What is said in the flown scenes. words.txt has plain working words for all of it. A chapter that is not public yet
//! keeps its own outside this repository: name its folder in `GUNS_STORY` when building, and every `flown-*.txt` in it is
//! read after ours. A moment that is there replaces ours whole.
//!
//! ```text
//! [moment] WHO
//! conditions | words
//! ```
//!
//! Every line of a moment whose conditions hold is said, one after another. A `*` after the name marks the operator, whose
//! words share a line with her numbers. `{n}` is a number.

#[derive(Clone, Debug, PartialEq)]
pub struct Said {
    pub who: String,
    pub text: String,
    pub operator: bool,
}

#[derive(Clone, Debug)]
struct Entry {
    moment: String,
    said: Said,
    needs: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct Words {
    entries: Vec<Entry>,
}

include!(concat!(env!("OUT_DIR"), "/flown.rs"));
const OURS: &str = include_str!("words.txt");

impl Default for Words {
    fn default() -> Words {
        let mut words = Words { entries: read(OURS) };
        THEIRS.iter().for_each(|text| words.add(text));
        words
    }
}

fn read(text: &str) -> Vec<Entry> {
    let mut out = Vec::new();
    let (mut moment, mut who, mut operator) = (String::new(), String::new(), false);
    for line in text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')) {
        if let Some((name, speaker)) = line.strip_prefix('[').and_then(|l| l.split_once(']')) {
            operator = speaker.trim().ends_with('*');
            (moment, who) = (name.to_string(), speaker.trim().trim_end_matches('*').trim().to_string());
        } else if let Some((needs, words)) = line.split_once('|') {
            let said = Said { who: who.clone(), text: words.trim().to_string(), operator };
            out.push(Entry { moment: moment.clone(), said, needs: needs.split_whitespace().map(String::from).collect() });
        }
    }
    out
}

impl Words {
    /// Only these.
    pub fn of(text: &str) -> Words {
        Words { entries: read(text) }
    }

    /// Words from elsewhere, in place of ours for every moment that they have.
    pub fn add(&mut self, text: &str) {
        let theirs = read(text);
        self.entries.retain(|e| !theirs.iter().any(|t| t.moment == e.moment));
        self.entries.extend(theirs);
    }

    pub fn find(&self, moment: &str, facts: &[&str]) -> Vec<Said> {
        let holds = |need: &String| match need.strip_prefix('!') {
            Some(not) => !facts.contains(&not),
            None => facts.contains(&need.as_str()),
        };
        self.entries.iter().filter(|e| e.moment == moment && e.needs.iter().all(holds)).map(|e| e.said.clone()).collect()
    }

    pub fn moments(&self) -> impl Iterator<Item = &str> {
        self.entries.iter().map(|e| e.moment.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_from_elsewhere_replace_a_moment_whole() {
        let mut w = Words { entries: read("[a] ONE*\n | First.\nb | Second.\n[c] TWO\n | Third.") };
        assert_eq!(w.find("a", &["b"]).len(), 2);
        assert_eq!(w.find("a", &[]).len(), 1);
        w.add("[a] THREE\n!b | Other.");
        assert_eq!(w.find("a", &[])[0], Said { who: "THREE".into(), text: "Other.".into(), operator: false });
        assert!(w.find("a", &["b"]).is_empty() && w.find("c", &[]).len() == 1);
    }

    /// Words from outside must only be for moments that exist, or they would never be said.
    #[test]
    fn nobody_waits_for_a_moment_that_does_not_come() {
        let ours: Vec<String> = Words { entries: read(OURS) }.moments().map(String::from).collect();
        for m in Words::default().moments() {
            assert!(ours.iter().any(|o| o == m), "[{m}] is not a moment of any scene");
        }
    }
}
