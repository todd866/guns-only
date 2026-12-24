//! An errand is a text file: who asks, from where, to where, by what means, and what comes of it. A new one needs no code.
//!
//! ```text
//! title: TO THE JET          shown in the menu and at the top
//! asks: THE DUTY DESK        who wants it done
//! says: The truck's wanted.  the words, one line
//! from: gate-road            a name in places.txt
//! by: truck                  or foot; for the next `to`
//! to: ramp-road              as many pairs of by and to as there are legs
//! gives: flight alaska-off-24, or nothing
//! ```
//!
//! A line that begins with # is for whoever reads the file. `guns errands` checks that all of it can be done.

use crate::menu::Go;
use std::sync::OnceLock;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum How {
    Road,
    Foot,
    Jet,
    Door,
    Gate,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    pub name: String,
    pub at: [f64; 2],
    pub heading_deg: f64,
    pub how: How,
    pub called: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum By {
    Truck,
    Foot,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gives {
    Nothing,
    Flight(Go),
    /// The next step of a day, and when the rest is left out, the day's flight.
    Step,
    Straight,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Errand {
    pub title: String,
    pub asks: String,
    pub says: String,
    pub from: Place,
    pub legs: Vec<(By, Place)>,
    pub gives: Gives,
}

/// The lines that say something, with their numbers.
fn lines(text: &str) -> impl Iterator<Item = (usize, &str)> {
    text.lines().enumerate().map(|(i, l)| (i + 1, l.trim())).filter(|(_, l)| !l.is_empty() && !l.starts_with('#'))
}

pub fn places(text: &str) -> Result<Vec<Place>, String> {
    let mut all: Vec<Place> = Vec::new();
    for (n, line) in lines(text) {
        let bad = |what: &str| format!("places, line {n}: {what}");
        let parts: Vec<&str> = line.split('|').map(str::trim).collect();
        let [name, at, heading, how, called] = parts[..] else { return Err(bad("wants five parts with | between them")) };
        let number = |s: &str| s.parse::<f64>().ok().filter(|v| v.is_finite());
        let (east, north) = at.split_once(' ').and_then(|(e, n)| Some((number(e)?, number(n.trim())?))).ok_or_else(|| bad("wants east and north"))?;
        let how = match how {
            "road" => How::Road,
            "foot" => How::Foot,
            "jet" => How::Jet,
            "door" => How::Door,
            "gate" => How::Gate,
            _ => return Err(bad("is reached by road, foot, jet, door or gate")),
        };
        if all.iter().any(|p| p.name == name) {
            return Err(bad("has a name that is taken"));
        }
        all.push(Place { name: name.into(), at: [east, north], heading_deg: number(heading).ok_or_else(|| bad("wants a heading"))?, how, called: called.into() });
    }
    Ok(all)
}

impl Errand {
    pub fn read(text: &str, places: &[Place]) -> Result<Errand, String> {
        let (mut title, mut asks, mut says) = (String::new(), String::new(), String::new());
        let (mut from, mut by, mut gives) = (None, None, None);
        let mut legs: Vec<(By, Place)> = Vec::new();
        for (n, line) in lines(text) {
            let bad = |what: &str| format!("line {n}: {what}");
            let (key, value) = line.split_once(':').map(|(k, v)| (k.trim(), v.trim())).ok_or_else(|| bad("wants a word, a colon and the rest"))?;
            let place = || places.iter().find(|p| p.name == value).cloned().ok_or_else(|| bad(&format!("there is no place called {value}")));
            match key {
                "title" => title = value.into(),
                "asks" => asks = value.into(),
                "says" => says = value.into(),
                "from" => from = Some(place()?),
                "by" => by = Some(match value { "truck" => By::Truck, "foot" => By::Foot, _ => return Err(bad("goes by truck or foot")) }),
                "to" => legs.push((by.ok_or_else(|| bad("says nothing yet of how to get there"))?, place()?)),
                "gives" => {
                    gives = Some(match value.split_once(' ') {
                        _ if value == "nothing" => Gives::Nothing,
                        Some(("flight", word)) => Gives::Flight(Go::read(word.trim()).ok_or_else(|| bad("there is no such flight"))?),
                        _ => return Err(bad("gives nothing, or a flight and its name")),
                    });
                }
                _ => return Err(bad(&format!("{key} means nothing here"))),
            }
        }
        for (what, is) in [("title", &title), ("asks", &asks), ("says", &says)] {
            if is.is_empty() {
                return Err(format!("no {what}"));
            }
        }
        if legs.is_empty() {
            return Err("goes nowhere".into());
        }
        Ok(Errand { title, asks, says, from: from.ok_or("no from")?, legs, gives: gives.ok_or("no gives")? })
    }
}

pub const PLACES: &str = include_str!("errands/places.txt");
/// Every errand there is, by the name of its file.
pub const ERRANDS: [(&str, &str); 1] = [("to-the-jet", include_str!("errands/to-the-jet.txt"))];

pub fn all_places() -> &'static [Place] {
    static ALL: OnceLock<Vec<Place>> = OnceLock::new();
    ALL.get_or_init(|| places(PLACES).unwrap_or_default())
}

pub fn find(name: &str) -> Option<Errand> {
    let (_, text) = ERRANDS.iter().find(|(n, _)| *n == name)?;
    Errand::read(text, all_places()).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_errand_can_be_read() {
        let places = places(PLACES).unwrap();
        for (name, text) in ERRANDS {
            Errand::read(text, &places).unwrap_or_else(|e| panic!("{name}: {e}"));
        }
    }

    #[test]
    fn what_is_wrong_is_said_with_its_line() {
        let places = places(PLACES).unwrap();
        let good = ERRANDS[0].1;
        for (from, to, why) in [
            ("to: ramp-road", "to: the-moon", "no place called the-moon"),
            ("by: truck", "by: camel", "truck or foot"),
            ("flight alaska-ramp-06", "flight alaska-moon", "no such flight"),
            ("asks: THE DUTY DESK", "", "no asks"),
            ("gives:", "takes:", "means nothing"),
        ] {
            let e = Errand::read(&good.replace(from, to), &places).unwrap_err();
            assert!(e.contains(why), "{e}");
        }
        assert!(super::places("a | 1 2 | 0 | road").unwrap_err().contains("line 1"));
    }
}
