//! One observer's evidence about a single place and simulation tick.
//! The simulation owns the fact. A caller supplies only that observer's report.
//! See core/lean/Observation.lean for the corresponding proofs and fixtures.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Evidence<T> {
    Unknown,
    Heard(T),
    Seen(T),
}

/// Direct access means the observer can actually sense this fact here and now.
/// Reports stay attributed as hearsay even when they happen to be correct.
pub fn observe<T>(fact: T, present: bool, report: Option<T>) -> Evidence<T> {
    if present { Evidence::Seen(fact) } else { report.map_or(Evidence::Unknown, Evidence::Heard) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::when::{DriveSky, WeatherMood};

    #[test]
    fn lean_observation_vectors() {
        let mut rows = String::new();
        for fact in [false, true] {
            for present in [false, true] {
                for report in [None, Some(false), Some(true)] {
                    rows.push_str(&match observe(fact, present, report) {
                        Evidence::Unknown => "unknown".to_owned(),
                        Evidence::Heard(x) => format!("heard {x}"),
                        Evidence::Seen(x) => format!("seen {x}"),
                    });
                    rows.push('\n');
                }
            }
        }
        assert_eq!(rows, include_str!("../../../lean/vectors/observation.txt"));
    }

    #[test]
    fn two_people_one_pass() {
        let sky = DriveSky { phase: 3.5, ..DriveSky::default() };
        let from_base = observe(sky.mood(), false, Some(WeatherMood::Clear));
        let at_pass = observe(sky.mood(), true, Some(WeatherMood::Clear));
        assert_eq!(from_base, Evidence::Heard(WeatherMood::Clear));
        assert_eq!(at_pass, Evidence::Seen(WeatherMood::PassingSquall));
        assert_eq!(observe(sky.mood(), false, None), Evidence::Unknown);
        assert_eq!(sky.mood(), WeatherMood::PassingSquall);
    }
}
