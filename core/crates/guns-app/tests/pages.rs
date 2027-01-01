//! Every activity there is, paused: the page has at most five lines, each with its picture, and everything that stood on it
//! can still be reached with the ring and the middle of a remote alone.

use guns_app::{App, Go, Page, Plain, Way};
use guns_core::{Device, DeviceInput, button};

/// The ring and the middle of a remote, and nothing else: what each press of the way is.
fn press(step: Way) -> u32 {
    match step {
        Way::Down => button::DOWN,
        Way::Up => button::UP,
        Way::Right => button::RIGHT,
        Way::Choose => button::CLICK,
        Way::Back => button::MENU,
    }
}

struct Hand {
    app: App,
    time: f64,
}

impl Hand {
    fn new(saved: &[u8]) -> Hand {
        let mut app = App::new(Box::new(Plain), saved, false);
        app.advance(0.0, &DeviceInput { device: Device::Pad as u32, pads: 1, ..Default::default() });
        Hand { app, time: 0.0 }
    }
    fn frames(&mut self, n: usize, pressed: u32) {
        for i in 0..n {
            self.time += 1.0 / 60.0;
            let held = if i == 0 { pressed } else { 0 };
            self.app.advance(self.time, &DeviceInput { device: Device::Remote as u32, pressed: held, buttons: held, ..Default::default() });
        }
    }
    /// One press of the remote: down for a picture, then let go.
    fn press(&mut self, b: u32) {
        self.frames(4, b);
    }
    fn lit(&self) -> Vec<String> {
        self.app.told().iter().filter(|t| t.lit).map(|t| t.name.clone()).collect()
    }
}

#[test]
fn every_activity_has_five_lines_and_loses_nothing_with_the_ring_and_the_middle() {
    let saved = b"begun yes\nlandings 1\npilot yes\nmet speed height ring compass power ground load runway ladder\n";
    let (mut looked_at, mut reached) = (0, 0);
    for go in Go::all() {
        let word = go.word().unwrap_or("unnamed");
        let mut h = Hand::new(saved);
        h.app.fly_to(go, &DeviceInput::default());
        h.frames(90, 0);
        if h.app.page() != Page::Flying {
            // A flight that is over shows what it made: there is no page of ours on it.
            continue;
        }
        h.app.pause();
        if h.app.page() != Page::Paused || h.app.told().is_empty() {
            continue;
        }
        looked_at += 1;
        let page: Vec<String> = h.app.told().iter().map(|t| t.name.clone()).collect();
        assert!(page.len() <= 5, "{word}: {} lines: {page:?}", page.len());
        assert_eq!((&page[0], &page[page.len() - 1]), (&"resume".to_string(), &"comfort".to_string()), "{word}: {page:?}");
        // The way to something else is always the last line but one.
        assert_eq!(page[page.len() - 2], "end", "{word}: {page:?}");
        // Everything that stood on the page is on it, or in settings.
        let (kept, before) = (h.app.menu_kept(), h.app.menu_before());
        for old in &before {
            let somewhere = match old.as_str() {
                // Lines of the first page of settings.
                "sound" | "credits" | "view" => true,
                // What else there is to fly is a line of the main menu, where that is the way out.
                "else" => kept.contains(old) || page.iter().any(|p| p == "end"),
                "seats" | "leave" => kept.iter().any(|k| k == "players"),
                "restart" => page.iter().any(|p| p == "restart" || p == "newfight") || kept.contains(old),
                _ => page.contains(old) || kept.contains(old),
            };
            assert!(somewhere, "{word}: {old} is nowhere. Page {page:?}, settings {kept:?}");
        }
        // And the ring and the middle reach each of them: down the page, into SETTINGS, into IN THIS GAME, and down to the line.
        let lines: Vec<String> = page.iter().filter(|p| *p != "comfort").cloned().chain(kept.iter().cloned()).chain(before.iter().filter(|b| **b == "seats").cloned()).collect();
        for line in &lines {
            let line = line.as_str();
            let way = h.app.way(line);
            assert!(way.last() == Some(&Way::Choose) && !way.contains(&Way::Back), "{word}: {line}: {way:?}");
            for step in &way[..way.len() - 1] {
                h.press(press(*step));
            }
            let lit = h.lit();
            let wanted = if matches!(line, "seats" | "leave") { "players" } else { line }.to_string();
            assert!(lit.contains(&wanted), "{word}: the way to {line} lit {lit:?} instead");
            reached += 1;
            // Back to the pause page, for the next line: out of the part for this, out of settings.
            while h.app.told().iter().any(|t| t.name == "back to the settings" || t.name == "in this game") {
                h.press(button::MENU);
            }
            assert!(h.app.told().iter().any(|t| t.name == "comfort"), "{word}: {line}: back did not reach the pause page: {:?}", h.app.told());
        }
    }
    assert!(looked_at >= 45 && reached >= 150, "{looked_at} activities, {reached} lines reached");
}
