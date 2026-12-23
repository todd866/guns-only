//! What is overheard: a radio in a truck, and in time a television in a room. The stations go on whether or not anybody listens,
//! so somebody who comes in hears what is being said by then. A bulletin that he has heard is not sent again.
//!
//! There are no voices yet. [`Radio::speaking`] says which recording belongs here and how far into it we are; until there are
//! some it is only written. programme.rs reads the files and page.rs writes on the screen.

#[allow(clippy::disallowed_methods)] // it only draws
pub mod page;
pub mod programme;

use crate::inbox::Inbox;
use guns_core::{DeviceInput, button, key};
use programme::{Bulletin, Said, Set, Station};

/// Seconds between one bulletin and the next.
const BETWEEN: f64 = 9.0;
/// How much of one somebody has to be there for to have heard it.
const HEARD: f64 = 0.6;
/// Seconds that the control for the view is held to turn the dial.
const HOLD: f64 = 0.45;
/// Seconds that the name of a station stays, and that it takes to come in.
const NAMED: f64 = 5.0;
const COMES_IN: f64 = 0.5;

/// What one station is doing.
#[derive(Clone, Debug, Default)]
struct Air {
    /// The bulletin that is being sent, if one is, when it began, and when it or the gap is over.
    now: Option<usize>,
    from: f64,
    until: f64,
    /// When each was last sent.
    sent: Vec<f64>,
    /// Seconds of this one that somebody has listened to.
    listened: f64,
}

#[derive(Clone, Debug, Default)]
pub struct Radio {
    stations: Vec<Station>,
    air: Vec<Air>,
    /// Which station, by its id, or `off`. Empty is whichever comes first.
    dial: String,
    /// Seconds that the stations have been going.
    clock: f64,
    /// Seconds since the dial was turned or the set came on.
    tuned: f64,
    /// Somebody is there to hear it.
    on: bool,
    /// Seconds that the control has been held.
    held: Option<f64>,
}

impl Radio {
    pub fn read(saved: &[u8]) -> Radio {
        let text = String::from_utf8_lossy(saved);
        let dial = text.lines().find_map(|l| l.strip_prefix("dial ")).unwrap_or("").trim().into();
        Radio { dial, ..Default::default() }
    }
    pub fn write(&self) -> String {
        if self.dial.is_empty() { String::new() } else { format!("dial {}\n", self.dial) }
    }

    pub fn give(&mut self, stations: Vec<Station>) {
        self.air = stations.iter().map(|s| Air { sent: vec![-1.0; s.bulletins.len()], ..Default::default() }).collect();
        self.stations = stations;
    }

    fn on_the_dial(&self) -> impl Iterator<Item = usize> {
        (0..self.stations.len()).filter(|i| self.stations[*i].set == Set::Radio)
    }
    /// The station that it stands at.
    fn at(&self) -> Option<usize> {
        if self.dial == "off" {
            return None;
        }
        self.on_the_dial().find(|i| self.stations[*i].id == self.dial).or_else(|| self.on_the_dial().next())
    }

    /// The next station, and after the last of them it is off.
    pub fn turn(&mut self) {
        let next = match self.at() {
            Some(at) => self.on_the_dial().find(|i| *i > at),
            None => self.on_the_dial().next(),
        };
        self.dial = next.map_or("off".into(), |i| self.stations[i].id.clone());
        self.tuned = 0.0;
        self.on = false;
    }

    /// The control for the view, held, turns the dial, and pressed it is for the view as ever. Until it is let go nobody knows
    /// which, so the press is given then. True when the dial was turned.
    pub fn hands(&mut self, input: &mut DeviceInput, dt: f64) -> bool {
        const VIEW: u32 = button::R3 | button::PLAY_PAUSE;
        if self.on_the_dial().next().is_none() {
            return false;
        }
        if input.pressed & VIEW != 0 || input.keys_pressed & key::C != 0 {
            self.held = Some(0.0);
            input.pressed &= !VIEW;
            input.keys_pressed &= !key::C;
        }
        let Some(held) = &mut self.held else { return false };
        *held += dt;
        if input.buttons & VIEW == 0 && input.keys & key::C == 0 {
            self.held = None;
            input.pressed |= button::R3;
        } else if *held > HOLD {
            self.held = None;
            self.turn();
            return true;
        }
        false
    }

    /// Something else has the controls now.
    pub fn let_go(&mut self) {
        self.held = None;
    }

    /// So much time goes by. `listens` is whether anybody is there. True when something was heard that is to be kept.
    pub fn passes(&mut self, dt: f64, listens: bool, marks: &mut Inbox) -> bool {
        self.clock += dt;
        let at = self.at().filter(|_| listens);
        self.tuned = if self.on && listens { self.tuned + dt } else { 0.0 };
        self.on = listens;
        let Some(at) = at else { return false };
        let (station, air) = (&self.stations[at], &mut self.air[at]);
        while self.clock >= air.until {
            let gone = air.now.take();
            air.from = air.until;
            // The one that has waited longest, of those for today that he has not heard. After each there is a gap.
            let fits = |b: &Bulletin| (b.days[0]..=b.days[1]).contains(&marks.today_is()) && marks.meets(&b.needs) && !marks.did(&token(station, b), u32::MAX);
            let next = if gone.is_some() { None } else { (0..station.bulletins.len()).filter(|i| fits(&station.bulletins[*i])).min_by(|a, b| air.sent[*a].total_cmp(&air.sent[*b])) };
            air.now = next;
            air.listened = 0.0;
            air.until = air.from + next.map_or(BETWEEN, |i| station.bulletins[i].long());
            if let Some(i) = next {
                air.sent[i] = air.from;
            } else if gone.is_none() {
                // There is nothing to send. The rest of the time it was away goes by at once.
                air.until = air.until.max(self.clock);
            }
        }
        let Some(b) = air.now.map(|i| &station.bulletins[i]) else { return false };
        let before = air.listened;
        air.listened += dt;
        let enough = HEARD * b.long();
        if before >= enough || air.listened < enough {
            return false;
        }
        marks.mark(token(station, b));
        b.gives.iter().for_each(|g| marks.mark(g.clone()));
        true
    }

    /// The bulletin that is on, if somebody hears it, and how long it has been.
    fn sends(&self) -> Option<(&Station, &Bulletin, f64)> {
        let at = self.at().filter(|_| self.on && self.tuned >= COMES_IN)?;
        let air = &self.air[at];
        Some((&self.stations[at], &self.stations[at].bulletins[air.now?], self.clock - air.from))
    }
    /// What is being said.
    pub fn says(&self) -> Option<&Said> {
        let (_, b, t) = self.sends()?;
        b.said.iter().find(|s| (s.from..s.until).contains(&t))
    }
    /// The recording of the line that is being said, by its name, and how many seconds into it we are. Nothing plays it yet: a
    /// `Clip` in guns-audio would, begun this far in.
    pub fn speaking(&self) -> Option<(String, f64)> {
        let (station, b, t) = self.sends()?;
        let line = self.says()?.line;
        let from = b.said.iter().find(|s| s.line == line)?.from;
        Some((format!("{}-{}-{line}", station.id, b.id), t - from))
    }
    /// The name on the set, for a little while after it changes.
    pub fn named(&self) -> Option<&str> {
        (self.on && self.tuned < NAMED && self.on_the_dial().next().is_some()).then(|| self.name())
    }
    pub fn name(&self) -> &str {
        self.at().map_or("OFF", |i| &self.stations[i].name)
    }
    /// There is one here, and somebody by it.
    pub fn is_here(&self) -> bool {
        self.on && self.on_the_dial().next().is_some()
    }

    /// How it sounds: 0 for off, 1 for a station that is on and 2 for none yet.
    pub fn sound(&self) -> f32 {
        match self.at().filter(|_| self.on) {
            None => 0.0,
            Some(_) if self.tuned < COMES_IN => 2.0,
            Some(_) => 1.0,
        }
    }
}

fn token(station: &Station, b: &Bulletin) -> String {
    format!("heard:{}/{}", station.id, b.id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use programme::station;

    const A: &str = "name: A RADIO\n[one]\n\nDEE: Number one is a line that takes some seconds to say.\nDEE: And there is a second.\n[two]\nneeds: heard:a/one\ngives: told\n\nDEE: This comes only after the first.\n[late]\ndays: 9\n\nDEE: This is for another day.\n";
    const B: &str = "name: B RADIO\n[x]\n\nMAN: Something else is on here, and it is nothing much.\n";

    fn set() -> (Radio, Inbox) {
        let mut radio = Radio::default();
        radio.give([("a", A), ("b", B)].map(|(id, text)| station(Set::Radio, id, text, 0).expect("it is sound")).into());
        (radio, Inbox::default())
    }
    /// Everything that is said in so many seconds, once each.
    fn hear(radio: &mut Radio, marks: &mut Inbox, seconds: f64, listens: bool) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for _ in 0..(seconds * 60.0) as usize {
            radio.passes(1.0 / 60.0, listens, marks);
            if let Some(s) = radio.says().filter(|s| out.last() != Some(&s.words)) {
                out.push(s.words.clone());
            }
        }
        out
    }

    #[test]
    fn nothing_is_said_twice() {
        let (mut radio, mut marks) = set();
        let said = hear(&mut radio, &mut marks, 200.0, true);
        assert_eq!(said.len(), 3, "{said:?}");
        assert!(said[2].contains("only after"));
        assert!(marks.did("told", u32::MAX) && marks.did("heard:a/two", u32::MAX));
        assert_eq!(radio.sound(), 1.0, "the station is still there");
        // Nor the next time the game is begun.
        let (mut again, _) = set();
        assert!(hear(&mut again, &mut marks, 60.0, true).is_empty());
    }

    #[test]
    fn it_goes_on_without_him() {
        let (mut radio, mut marks) = set();
        assert!(hear(&mut radio, &mut marks, 4.6, false).is_empty());
        assert_eq!(hear(&mut radio, &mut marks, 1.0, true), ["And there is a second."], "it is in the middle of it by now");
        assert!(!marks.did("heard:a/one", u32::MAX), "he came in at the end");
        // So he may hear all of it another time.
        assert_eq!(hear(&mut radio, &mut marks, 30.0, true).len(), 1 + 3);
        // After hours away it is not hours behind.
        let (mut radio, mut marks) = set();
        radio.passes(50_000.0, false, &mut marks);
        assert!(!hear(&mut radio, &mut marks, 30.0, true).is_empty());
        radio.passes(50_000.0, false, &mut marks);
        radio.passes(0.01, true, &mut marks);
        assert!(radio.air[0].until > radio.clock);
    }

    #[test]
    fn a_recording_is_known_by_its_line() {
        let (mut radio, mut marks) = set();
        hear(&mut radio, &mut marks, 6.0, true);
        let (name, into) = radio.speaking().expect("somebody speaks");
        assert!(name == "a-one-2" && (0.0..2.0).contains(&into), "{name} {into}");
    }

    #[test]
    fn holding_the_view_turns_the_dial_and_a_press_is_for_the_view() {
        let (mut radio, mut marks) = set();
        radio.passes(0.1, true, &mut marks);
        let feel = |radio: &mut Radio, seconds: f64, down: DeviceInput| {
            let (mut turned, mut views) = (0, 0);
            for i in 0..(seconds * 60.0) as usize + 3 {
                let on = (i as f64) < seconds * 60.0;
                let mut input = if on { DeviceInput { pressed: if i == 0 { down.buttons } else { 0 }, keys_pressed: if i == 0 { down.keys } else { 0 }, ..down } } else { DeviceInput::default() };
                turned += u32::from(radio.hands(&mut input, 1.0 / 60.0));
                views += u32::from(input.pressed & button::R3 != 0 || input.keys_pressed & key::C != 0);
            }
            (turned, views)
        };
        for down in [DeviceInput { buttons: button::R3, ..Default::default() }, DeviceInput { buttons: button::PLAY_PAUSE, ..Default::default() }, DeviceInput { keys: key::C, ..Default::default() }] {
            assert_eq!(feel(&mut radio, 0.1, down), (0, 1));
            assert_eq!(feel(&mut radio, 1.5, down), (1, 0));
        }
        // Two stations and off: three turns, and it is where it began.
        assert_eq!(radio.name(), "A RADIO");
        radio.turn();
        assert_eq!((radio.name(), radio.write().as_str()), ("B RADIO", "dial b\n"));
        radio.turn();
        assert_eq!((radio.name(), Radio::read(radio.write().as_bytes()).dial.as_str()), ("OFF", "off"));
        assert!(hear(&mut radio, &mut marks, 60.0, true).is_empty() && radio.sound() == 0.0);
    }
}
