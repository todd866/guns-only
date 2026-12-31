//! A course is a text file. A new one needs no code.
//!
//! ```text
//! title: OVER HATCHER PASS      shown at the start and at the finish
//! for: rally                    who goes along it
//! line: gravel                  along loose roads through these places; or `free`, straight from each to the next
//! through: -9898 50929          east and north in metres: a place on the line, as many as it takes, from the start to the finish
//! gates: 300                    one every so many metres of the line, and one at its end
//! wide: 14                      how wide a gate is
//! par: 200                      seconds that somebody takes who has done it a few times
//! hint: THE ROAD IS LOOSE. ...  said at the start, one at a time, in this order
//! ```
//!
//! Something with gates of its own has them one by one, in place of `gates`:
//!
//! ```text
//! at: -35230 -6501 270          where the places below are measured from, and which way it faces
//! gate: 0 0 14.5 180  8 3 both  right, up and ahead of that; which way through; how wide and how high; `both` ways if it says so
//! ```
//!
//! A line that begins with # is for whoever reads the file.

/// One gate that a file has put there: from the `at` of the file.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Put {
    pub at: [f64; 3],
    pub heading_deg: f64,
    pub wide: f64,
    pub high: f64,
    pub both: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Follows {
    /// Roads that nobody has paved.
    Loose,
    Road,
    /// Nothing: straight on.
    Free,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Plan {
    pub title: String,
    pub who: String,
    pub follows: Follows,
    /// East, north and degrees.
    pub at: [f64; 3],
    pub through: Vec<[f64; 2]>,
    pub every: f64,
    pub wide: f64,
    pub gates: Vec<Put>,
    pub par: f64,
    pub hints: Vec<String>,
}

fn numbers<const N: usize>(text: &str) -> Option<[f64; N]> {
    let all: Vec<f64> = text.split_whitespace().map(|w| w.parse().ok().filter(|v: &f64| v.is_finite())).collect::<Option<_>>()?;
    all.try_into().ok()
}

impl Plan {
    pub fn read(text: &str) -> Result<Plan, String> {
        let mut p = Plan { title: String::new(), who: String::new(), follows: Follows::Free, at: [0.0; 3], through: Vec::new(), every: 0.0, wide: 0.0, gates: Vec::new(), par: 0.0, hints: Vec::new() };
        for (n, line) in text.lines().enumerate().map(|(i, l)| (i + 1, l.trim())).filter(|(_, l)| !l.is_empty() && !l.starts_with('#')) {
            let bad = |what: &str| format!("line {n}: {what}");
            let (key, value) = line.split_once(':').map(|(k, v)| (k.trim(), v.trim())).ok_or_else(|| bad("wants a word, a colon and the rest"))?;
            let size = || numbers::<1>(value).map(|[v]| v).filter(|v| *v > 0.0).ok_or_else(|| bad("wants one number, more than nothing"));
            match key {
                "title" => p.title = value.into(),
                "for" => p.who = value.into(),
                "line" => p.follows = match value { "gravel" => Follows::Loose, "road" => Follows::Road, "free" => Follows::Free, _ => return Err(bad("the line is gravel, road or free")) },
                "at" => p.at = numbers(value).ok_or_else(|| bad("wants east, north and degrees"))?,
                "through" => p.through.push(numbers(value).ok_or_else(|| bad("wants east and north"))?),
                "gates" => p.every = size()?,
                "wide" => p.wide = size()?,
                "par" => p.par = size()?,
                "hint" => p.hints.push(value.into()),
                "gate" => {
                    let (value, both) = value.strip_suffix("both").map_or((value, false), |v| (v, true));
                    let [x, y, z, heading_deg, wide, high] = numbers(value).filter(|v: &[f64; 6]| v[4] > 0.0 && v[5] > 0.0).ok_or_else(|| bad("wants six numbers: right, up, ahead, degrees, wide and high"))?;
                    p.gates.push(Put { at: [x, y, z], heading_deg, wide, high, both });
                }
                _ => return Err(bad(&format!("{key} means nothing here"))),
            }
        }
        if p.title.is_empty() || p.who.is_empty() {
            return Err("wants a title, and who it is for".into());
        }
        if p.par == 0.0 {
            return Err("no par".into());
        }
        match (p.through.len(), p.gates.len(), p.every > 0.0 && p.wide > 0.0) {
            (0, 1.., _) | (2.., 0, true) => Ok(p),
            (0, 0, _) => Err("goes nowhere".into()),
            (1, ..) => Err("a line wants two places or more".into()),
            (_, 1.., _) => Err("has a line and gates of its own: one or the other".into()),
            _ => Err("wants gates, and how wide they are".into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_wrong_is_said_with_its_line() {
        let good = "title: A\nfor: b\nline: gravel\nthrough: 1 2\nthrough: 3 4\ngates: 100\nwide: 10\npar: 60\nhint: GO";
        assert_eq!(Plan::read(good).unwrap().through, [[1.0, 2.0], [3.0, 4.0]]);
        for (from, to, why) in [
            ("gravel", "ice", "line 3: the line is"),
            ("3 4", "3", "line 5: wants east and north"),
            ("3 4", "3 nan", "line 5"),
            ("through: 3 4\n", "", "two places"),
            ("gates: 100", "gates: -1", "line 6: wants one number"),
            ("gates: 100\n", "", "wants gates"),
            ("par: 60", "", "no par"),
            ("title: A\n", "", "a title"),
            ("hint: GO", "gate: 0 0 0 0 1 1", "one or the other"),
            ("hint: GO", "gate: 0 0 0 0 1", "six numbers"),
            ("hint:", "tip:", "means nothing"),
            ("hint: GO", "GO", "a colon"),
        ] {
            let e = Plan::read(&good.replace(from, to)).unwrap_err();
            assert!(e.contains(why), "{e}");
        }
    }
}
