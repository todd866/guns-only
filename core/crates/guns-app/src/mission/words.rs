//! What people say, and choosing what fits. The words themselves are in words.txt.

/// One thing somebody says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Line {
    pub who: &'static str,
    pub text: &'static str,
}

#[derive(Clone, Debug)]
struct Entry {
    moment: &'static str,
    line: Line,
    needs: Vec<&'static str>,
    not: Vec<&'static str>,
    once: bool,
    /// Names the line in a saved game.
    mark: u32,
}

/// Every line, and which have been said lately.
#[derive(Clone, Debug)]
pub struct Words {
    entries: Vec<Entry>,
    /// Marks of lines said, the latest last.
    said: Vec<u32>,
}

const SCRIPT: &str = include_str!("words.txt");
include!(concat!(env!("OUT_DIR"), "/private_words.rs"));
/// Lines remembered from one visit to the next.
const MEMORY: usize = 40;

impl Default for Words {
    fn default() -> Self {
        Words { entries: with(SCRIPT, PRIVATE), said: Vec::new() }
    }
}

/// The script, with what others say instead at the moments that theirs have.
fn with(script: &'static str, theirs: &[&'static str]) -> Vec<Entry> {
    // A moment with nothing under it is one at which nobody speaks.
    let moments: Vec<&str> = theirs.iter().flat_map(|s| s.lines()).filter_map(heading).map(|(name, ..)| name).collect();
    let mut entries = read(script);
    entries.retain(|e| !moments.contains(&e.moment));
    entries.extend(theirs.iter().flat_map(|s| read(s)));
    entries
}

/// The moment, the fact that every line under it needs, and who speaks.
fn heading(line: &'static str) -> Option<(&'static str, Option<&'static str>, &'static str)> {
    let (name, who) = line.strip_prefix('[')?.split_once(']')?;
    let (name, given) = name.split_once(".if-").map_or((name, None), |(name, fact)| (name, Some(fact)));
    Some((name, given, who.trim()))
}

fn read(script: &'static str) -> Vec<Entry> {
    let mut entries = Vec::new();
    let (mut moment, mut who, mut given) = ("", "", None);
    for line in script.lines().filter(|l| !l.starts_with('#') && !l.trim().is_empty()) {
        if let Some(at) = heading(line) {
            (moment, given, who) = at;
        } else if let Some((conditions, text)) = line.split_once('|') {
            let words = || conditions.split_ascii_whitespace();
            let text = text.trim();
            entries.push(Entry {
                moment,
                line: Line { who, text },
                needs: given.into_iter().chain(words().filter(|w| !w.starts_with('!') && *w != "once")).collect(),
                not: words().filter_map(|w| w.strip_prefix('!')).collect(),
                once: words().any(|w| w == "once"),
                mark: mark(moment, text),
            });
        }
    }
    entries
}

/// FNV-1a: short, and the same on every machine and in every version.
fn mark(moment: &str, text: &str) -> u32 {
    moment.bytes().chain(text.bytes()).fold(0x811c_9dc5, |h, b| (h ^ u32::from(b)).wrapping_mul(0x0100_0193))
}

impl Words {
    /// Something to say at this moment, when `facts` are what is true. Remembers having said it.
    pub fn say(&mut self, moment: &str, facts: &[&str]) -> Option<Line> {
        let entry = self.fitting(moment, facts)?;
        let (line, mark) = (entry.line, entry.mark);
        self.said.retain(|m| *m != mark);
        self.said.push(mark);
        // Lines that are said once are never forgotten; of the rest only the latest matter.
        while self.said.len() > MEMORY {
            let Some(old) = self.said.iter().position(|m| !self.entries.iter().any(|e| e.once && e.mark == *m)) else { break };
            self.said.remove(old);
        }
        Some(line)
    }

    fn fitting(&self, moment: &str, facts: &[&str]) -> Option<&Entry> {
        let lately = |e: &Entry| self.said.iter().rposition(|m| *m == e.mark).map_or(0, |i| i + 1);
        // One said a moment ago gives way to any other that fits, however loosely.
        let fresh = |e: &Entry| lately(e) == 0 || self.said.len() - lately(e) >= 6;
        self.entries
            .iter()
            .enumerate()
            .filter(|(_, e)| e.moment == moment && e.needs.iter().all(|n| facts.contains(n)) && !e.not.iter().any(|n| facts.contains(n)))
            .filter(|(_, e)| !e.once || lately(e) == 0)
            .max_by_key(|(i, e)| (fresh(e), e.once, e.needs.len() + e.not.len(), core::cmp::Reverse(lately(e)), core::cmp::Reverse(*i)))
            .map(|(_, e)| e)
    }

    /// For the saved game.
    pub fn said(&self) -> &[u32] {
        &self.said
    }
    pub fn remember(&mut self, mark: u32) {
        if self.said.len() < MEMORY && !self.said.contains(&mark) && self.entries.iter().any(|e| e.mark == mark) {
            self.said.push(mark);
        }
    }

    /// Finds a line again from what [`Words::mark_of`] gave.
    pub fn find(&self, mark: u32) -> Option<Line> {
        self.entries.iter().find(|e| e.mark == mark).map(|e| e.line)
    }
    pub fn mark_of(&self, line: Line) -> u32 {
        self.entries.iter().find(|e| e.line == line).map_or(0, |e| e.mark)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_script_reads_and_every_line_fits_a_caption() {
        let words = Words::default();
        assert!(words.entries.len() > 60);
        for e in &words.entries {
            assert!(!e.line.who.is_empty() && !e.line.text.is_empty(), "{e:?}");
            assert!(e.line.text.len() < 112, "{}", e.line.text);
        }
    }

    #[test]
    fn the_closest_fit_is_said_and_not_twice_running() {
        let mut words = Words::default();
        let facts = ["good", "top", "look", "near", "ground"];
        let first = words.say("photo", &facts).unwrap();
        assert!(first.text.contains("visor"), "{first:?}");
        assert_ne!(words.say("photo", &facts), Some(first));
        assert!(words.say("photo", &["none"]).unwrap().text.contains("You're not in it."));
        assert!(words.say("photo", &[]).is_some(), "there is always something to say");
        assert!(words.say("no such moment", &[]).is_none());
    }

    #[test]
    fn words_from_outside_take_a_moment_over_or_keep_it_quiet() {
        let ours = "[a] ONE\n | first\n[b] ONE\n | second\n[c.if-late] ONE\n | third\n[c.if-early] TWO\n | fourth\n";
        let mut words = Words { entries: with(ours, &["[a] THREE\n | instead\n[b] THREE\n"]), said: Vec::new() };
        assert_eq!(words.say("a", &[]), Some(Line { who: "THREE", text: "instead" }));
        assert_eq!(words.say("b", &[]), None);
        assert_eq!(words.say("c", &["early"]), Some(Line { who: "TWO", text: "fourth" }));
        assert_eq!(words.say("c", &[]), None);
    }

    /// A joke that contradicts the picture kills the trick.
    #[test]
    fn a_caption_never_claims_what_the_picture_does_not_show() {
        let mut words = Words::default();
        for _ in 0..30 {
            let line = words.say("photo", &["good", "side", "sky"]).unwrap().text;
            for lie in ["look", "Topside", "urner", "Vapour", "river", "wave"] {
                assert!(!line.contains(lie), "{line}");
            }
        }
    }

    #[test]
    fn once_is_once_even_after_a_long_time_and_a_saved_game() {
        let mut words = Words::default();
        assert_eq!(words.say("photo", &["perfect"]).unwrap().text, "Printed it.");
        for _ in 0..200 {
            assert_ne!(words.say("photo", &["perfect", "burner", "look"]).unwrap().text, "Printed it.");
            words.say("crash", &[]);
        }
        let mut again = Words::default();
        words.said().iter().for_each(|m| again.remember(*m));
        assert_ne!(again.say("photo", &["perfect"]).unwrap().text, "Printed it.");
    }
}
