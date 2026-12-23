//! Through the menus by the names of their lines, as a person goes, so that a test does not mind where a line is.

use guns_app::{App, Go, Group};

pub trait Menus {
    fn app(&self) -> &App;
    /// Go to this line of the menu that is open, and choose it: see `App::told`.
    fn line(&mut self, name: &str);

    /// From the pause menu to one of the things there are to fly.
    fn choose(&mut self, go: Go) {
        self.line("else");
        let group = Group::of(go);
        self.line(&group.name().to_lowercase());
        if group != Group::About {
            return self.line(go.word().unwrap());
        }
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
        panic!("no way to {go:?}");
    }
}
