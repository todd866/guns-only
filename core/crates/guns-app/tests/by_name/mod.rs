//! Through the menus by the names of their lines, as a person goes, so that a test does not mind where a line is.

use guns_app::{App, Go, Group};

/// The lines of the page of everything there is to fly that have a shorter list behind them.
const DOORS: [&str; 3] = ["free flight", "helicopter", "ground"];

pub trait Menus {
    fn app(&self) -> &App;
    /// Go to this line of the menu that is open, and choose it: see `App::told`.
    fn line(&mut self, name: &str);
    /// Go to this line, and press left on it, as somebody does who turns it. By default it is touched again, which is how a
    /// finger turns a line.
    fn left(&mut self, name: &str) {
        self.line(name);
    }

    /// From the pause menu to one of the things there are to fly.
    fn choose(&mut self, go: Go) {
        self.line("else");
        let group = Group::of(go);
        self.line(&group.name().to_lowercase());
        let word = go.word().expect("everything there is to fly has a word");
        for _ in 0..4 {
            let told = self.app().told();
            // On a line of its own.
            if told.iter().any(|t| t.column == 1 && t.name == word) {
                return self.line(word);
            }
            // Behind a line of what is open: one press opens that list, with what is wanted lit in it.
            if let Some(door) = told.iter().find(|t| t.column == 1 && DOORS.contains(&t.name.as_str()) && t.rest.iter().any(|r| r == word)).map(|t| t.name.clone()) {
                self.line(&door);
                continue;
            }
            // A near duplicate: turned, a press at a time, until it is the one that is wanted.
            if told.iter().any(|t| t.column == 1 && t.rest.iter().any(|r| r == word)) {
                for _ in 0..8 {
                    let told = self.app().told();
                    match told.iter().find(|t| t.column == 1 && (t.name == word || t.rest.iter().any(|r| r == word))).map(|t| t.name.clone()) {
                        Some(now) if now == word => return self.line(word),
                        Some(now) => self.left(&now),
                        None => break,
                    }
                }
                panic!("no way to turn to {go:?}");
            }
            break;
        }
        // A way to begin with nothing to do.
        if self.app().told().iter().any(|t| t.name == "free flight") {
            self.line("free flight");
            let here = |s: &Self| s.app().told().iter().find(|t| t.name == "here").and_then(|t| Go::read(&t.says)).unwrap();
            for _ in 0..4 {
                if here(self).craft() == go.craft() {
                    break;
                }
                self.line("in");
            }
            for turn in 0..24 {
                if here(self) == go {
                    return self.line("here");
                }
                self.line(if turn % 8 == 7 { "over" } else { "from" });
            }
        }
        panic!("no way to {go:?}");
    }
}
