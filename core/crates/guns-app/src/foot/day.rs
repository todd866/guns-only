//! A day from door to door: `steps: drive gate-road desk; mail; walk own-jet; fly; drive home` in the file of a day. Each step is an
//! errand of its own, begun where the last one ended, so nothing here knows how to walk or to drive.

use super::errand::{self, By, Errand, Gives, How, Place};
use crate::menu::Go;

/// Where a day begins, and the door that the mail is behind, unless it says another.
const HOME: &str = "home";
const DOOR: &str = "door";

#[derive(Clone, Debug, PartialEq)]
pub enum Step {
    /// By truck, through all of these to the last.
    Drive(Vec<String>),
    Walk(String),
    /// To a door, and the mail is behind it.
    Mail(String),
    /// One of the errands there are, by the name of its file.
    Errand(String),
    /// The flight that the mail gives, or this one.
    Fly(Option<String>),
}

/// The steps of a day, with a semicolon between each and the next.
pub fn read(line: &str) -> Result<Vec<Step>, String> {
    let one = |step: &str| {
        let mut words = step.split_ascii_whitespace().map(String::from);
        let kind = words.next().unwrap_or_default();
        let rest: Vec<String> = words.collect();
        match (kind.as_str(), &rest[..]) {
            ("drive", [_, ..]) => Ok(Step::Drive(rest)),
            ("walk", [to]) => Ok(Step::Walk(to.clone())),
            ("mail", []) => Ok(Step::Mail(DOOR.into())),
            ("mail", [door]) => Ok(Step::Mail(door.clone())),
            ("errand", [name]) => Ok(Step::Errand(name.clone())),
            ("fly", []) => Ok(Step::Fly(None)),
            ("fly", [go]) => Ok(Step::Fly(Some(go.clone()))),
            _ => Err(format!("cannot read the step \"{}\"", step.trim())),
        }
    };
    line.split(';').map(one).collect()
}

fn place(name: &str) -> Result<Place, String> {
    errand::all_places().iter().find(|p| p.name == name).cloned().ok_or_else(|| format!("there is no place called {name}"))
}

/// Where he is before a step, and where the truck stands.
#[derive(Clone, Debug, PartialEq)]
pub struct Stands {
    pub here: Place,
    pub truck: Place,
}

/// Where he is before each step, and after the last.
pub fn stands(steps: &[Step], step: usize) -> Result<Stands, String> {
    let first = match steps.first() {
        Some(Step::Errand(name)) => errand::find(name).ok_or_else(|| format!("there is no errand called {name}"))?.from,
        _ => place(HOME)?,
    };
    let mut s = Stands { here: first.clone(), truck: first };
    for step in &steps[..step.min(steps.len())] {
        match step {
            Step::Drive(to) => s.truck = place(to.last().map_or(HOME, |p| p))?,
            Step::Walk(to) | Step::Mail(to) => {
                s.here = place(to)?;
                continue;
            }
            Step::Errand(name) => {
                let e = errand::find(name).ok_or_else(|| format!("there is no errand called {name}"))?;
                if let Some((_, to)) = e.legs.iter().rfind(|(by, _)| *by == By::Truck) {
                    s.truck = to.clone();
                }
                s.here = e.legs.last().map_or(s.here, |l| l.1.clone());
                continue;
            }
            // Wherever the jet comes down, he is brought back to his truck.
            Step::Fly(_) => {}
        }
        s.here = s.truck.clone();
    }
    Ok(s)
}

/// What there is to do in a step, or nothing for one that is flown.
pub fn errand(day: u32, steps: &[Step], step: usize) -> Result<Option<Errand>, String> {
    let Stands { here, truck } = stands(steps, step)?;
    let of = |from: Place, legs: Vec<(By, Place)>, says: &str| {
        let to = &legs.last().expect("it goes somewhere").1.called;
        let says = if to == "HOME" { "Drive home.".into() } else { format!("{says} {to}.") };
        Some(Errand { title: String::new(), asks: format!("DAY {day}"), says, from, legs, gives: Gives::Step })
    };
    Ok(match steps.get(step) {
        None | Some(Step::Fly(_)) => None,
        Some(Step::Drive(to)) => of(truck, to.iter().map(|p| Ok((By::Truck, place(p)?))).collect::<Result<_, String>>()?, "Drive to"),
        Some(Step::Walk(to)) => of(here, vec![(By::Foot, place(to)?)], "Walk to"),
        Some(Step::Mail(door)) => of(here, vec![(By::Foot, place(door)?)], "The mail is behind"),
        Some(Step::Errand(name)) => errand::find(name).map(|e| Errand { gives: Gives::Step, ..e }),
    })
}

/// Which step is the flight.
pub fn flight(steps: &[Step]) -> Option<usize> {
    steps.iter().position(|s| matches!(s, Step::Fly(_)))
}

/// What cannot be done, as far as the words of it tell: whether there is a way is for `check::day`.
pub fn faults(day: u32, steps: &[Step]) -> Vec<String> {
    let mut wrong = Vec::new();
    if steps.is_empty() {
        return wrong;
    }
    match steps.iter().filter(|s| matches!(s, Step::Fly(_))).count() {
        1 => {}
        n => wrong.push(format!("its steps have {n} flights, and a day has one")),
    }
    for (k, step) in steps.iter().enumerate() {
        let mut say = |what: String| wrong.push(format!("step {}: {what}", k + 1));
        let e = match errand(day, steps, k) {
            Ok(e) => e,
            Err(why) => {
                say(why);
                // Nothing after this can be told.
                break;
            }
        };
        match step {
            Step::Drive(_) => e.iter().flat_map(|e| &e.legs).filter(|l| l.1.how != How::Road).for_each(|l| say(format!("{} is no place for a truck", l.1.name))),
            Step::Mail(door) if e.as_ref().is_some_and(|e| e.legs[0].1.how != How::Door) => say(format!("{door} is not a door")),
            Step::Walk(to) if e.as_ref().is_some_and(|e| !matches!(e.legs[0].1.how, How::Foot | How::Jet | How::Door)) => say(format!("{to} is no place to walk to")),
            Step::Errand(name) => {
                if let (Some(e), Ok(s)) = (e, stands(steps, k)) {
                    let from = if e.legs[0].0 == By::Truck { &s.truck } else { &s.here };
                    if *from != e.from {
                        say(format!("{name} begins at {}, and he is at {}", e.from.name, from.name));
                    }
                }
            }
            Step::Fly(Some(go)) if Go::read(go).is_none_or(|g| g == Go::Day) => say(format!("there is no flight called {go}")),
            _ => {}
        }
    }
    wrong
}

#[cfg(test)]
mod tests {
    use super::*;

    const WHOLE: &str = "drive gate-road desk; mail; walk own-jet; fly; drive home";

    #[test]
    fn each_step_begins_where_the_last_one_ended() {
        let steps = read(WHOLE).unwrap();
        let at = |k: usize| { let s = stands(&steps, k).unwrap(); (s.here.name, s.truck.name) };
        let names: Vec<_> = (0..=5).map(at).collect();
        let want = [("home", "home"), ("desk", "desk"), ("door", "desk"), ("own-jet", "desk"), ("desk", "desk"), ("home", "home")];
        assert_eq!(names, want.map(|(a, b)| (a.to_string(), b.to_string())));
        assert_eq!(flight(&steps), Some(3));
        assert!(faults(1, &steps).is_empty());
        assert_eq!(errand(1, &steps, 3), Ok(None));
        assert_eq!(errand(1, &steps, 0).unwrap().unwrap().legs.len(), 2);
    }

    #[test]
    fn what_cannot_be_done_is_said() {
        for bad in ["drive", "walk a b", "fly a b", "swim lake", "drive home;"] {
            assert!(read(bad).is_err(), "{bad}");
        }
        for (steps, why) in [
            ("drive home", "0 flights"),
            ("fly; fly", "2 flights"),
            ("drive moon; fly", "step 1: there is no place called moon"),
            ("drive own-jet; fly", "no place for a truck"),
            ("mail desk; fly", "not a door"),
            ("walk desk; fly", "no place to walk to"),
            ("errand nothing; fly", "no errand called nothing"),
            ("drive home; errand to-the-jet; fly", "begins at gate-road, and he is at home"),
            ("fly alaska-moon", "no flight called alaska-moon"),
            ("fly alaska-day", "no flight called alaska-day"),
        ] {
            let said = faults(1, &read(steps).unwrap()).join("; ");
            assert!(said.contains(why), "{steps}: {said}");
        }
        assert!(faults(1, &read("errand to-the-jet; fly; drive home").unwrap()).is_empty());
    }
}
