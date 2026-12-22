//! What is kept between visits, as a few lines of text that a person could read. A line that makes no
//! sense is skipped, so an old or damaged record costs only what it got wrong.

use crate::camera::View;
use crate::comfort::Comfort;
use guns_flight::Handling;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Settings {
    pub handling: Handling,
    pub view: View,
    pub timing: bool,
    /// Marks to fly toward, a line of advice, and the power looked after near the runway.
    pub help: bool,
    pub comfort: Comfort,
}

impl Default for Settings {
    fn default() -> Settings {
        Settings { handling: Handling::Corrected, view: View::default(), timing: false, help: true, comfort: Comfort::default() }
    }
}

const HANDLING: [(&str, Handling); 2] = [("original", Handling::Original), ("corrected", Handling::Corrected)];
const VIEW: [(&str, View); 2] = [("cockpit", View::Cockpit), ("chase", View::Chase)];
const SWITCH: [(&str, bool); 2] = [("off", false), ("on", true)];

impl Settings {
    pub fn read(bytes: &[u8]) -> Settings {
        let mut out = Settings::default();
        for line in String::from_utf8_lossy(bytes).lines() {
            match line.split_once(' ') {
                // Called "handling" while the browser game's laws were what everyone began with; those records say
                // nothing about what the player wants.
                Some(("laws", word)) => pick(&HANDLING, word, &mut out.handling),
                Some(("view", word)) => pick(&VIEW, word, &mut out.view),
                Some(("timing", word)) => pick(&SWITCH, word, &mut out.timing),
                Some(("help", word)) => pick(&SWITCH, word, &mut out.help),
                Some((name, rest)) => out.comfort.read_line(name, rest),
                None => {}
            }
        }
        out
    }

    pub fn write(&self) -> String {
        format!(
            "laws {}\nview {}\ntiming {}\nhelp {}\n{}",
            word(&HANDLING, self.handling),
            word(&VIEW, self.view),
            word(&SWITCH, self.timing),
            word(&SWITCH, self.help),
            self.comfort.write()
        )
    }
}

fn pick<T: Copy>(from: &[(&str, T)], word: &str, into: &mut T) {
    if let Some((_, value)) = from.iter().find(|(w, _)| *w == word) {
        *into = *value;
    }
}

fn word<T: Copy + PartialEq>(from: &[(&'static str, T)], value: T) -> &'static str {
    from.iter().find(|(_, v)| *v == value).map_or("", |(w, _)| w)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_written_is_read_back() {
        for handling in [Handling::Original, Handling::Corrected] {
            for view in [View::Cockpit, View::Chase] {
                let s = Settings { handling, view, timing: view == View::Chase, help: view == View::Chase, ..Default::default() };
                assert_eq!(Settings::read(s.write().as_bytes()), s);
            }
        }
    }

    #[test]
    fn nonsense_leaves_the_defaults() {
        assert_eq!(Settings::read(&[0xff, 0x00, b'\n', b'v']), Settings::default());
        assert_eq!(Settings::read(b"view sideways\nlaws original").handling, Handling::Original);
    }
}
