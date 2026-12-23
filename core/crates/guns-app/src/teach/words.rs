//! The lines of words.txt.

/// One thing somebody says. Nobody at all is the narrator.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Line {
    pub who: &'static str,
    pub text: String,
}

const SCRIPT: &str = include_str!("words.txt");

/// Longer than this is two thoughts.
#[cfg(test)]
const LONGEST: usize = 76;

/// The `turn`th line of a moment, coming round again after the last. `{name}` is filled in from `with`.
pub fn line(moment: &str, turn: usize, with: &[(&str, String)]) -> Option<Line> {
    let (who, lines) = moments().find(|(name, ..)| *name == moment).map(|(_, who, lines)| (who, lines))?;
    let mut text = (*lines.get(turn % lines.len().max(1))?).to_string();
    for (name, value) in with {
        text = text.replace(&format!("{{{name}}}"), value);
    }
    Some(Line { who, text })
}

fn moments() -> impl Iterator<Item = (&'static str, &'static str, Vec<&'static str>)> {
    SCRIPT.split("\n[").skip(1).filter_map(|part| {
        let (name, rest) = part.split_once(']')?;
        let mut lines = rest.lines();
        let who = lines.next()?.trim();
        Some((name, who, lines.map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')).collect()))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_moment_has_a_short_line_and_no_key_is_named() {
        assert!(moments().count() > 30);
        for (name, _, lines) in moments() {
            assert!(!lines.is_empty(), "{name}");
            for l in lines {
                assert!(l.len() <= LONGEST, "{name}: {l}");
                let lower = l.to_lowercase();
                for word in ["press", "button", "stick", "trigger", "well done", "great", "good job", "roger that"] {
                    assert!(!lower.contains(word), "{name}: {l}");
                }
            }
        }
    }

    #[test]
    fn lines_take_turns_and_blanks_are_filled() {
        assert_ne!(line("half", 0, &[]), line("half", 1, &[]));
        assert_eq!(line("half", 0, &[]), line("half", 2, &[]));
        assert!(line("height.ask", 0, &[("height", "3,000".into())]).unwrap().text.contains("3,000, please"));
        assert_eq!(line("play.open", 0, &[]).unwrap().who, "HALO");
        assert_eq!(line("nothing", 0, &[]), None);
    }
}
