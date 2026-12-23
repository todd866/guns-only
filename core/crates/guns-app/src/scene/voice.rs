//! Who is saying what. Two people can be heard, and never at once: the operator, whose line of small numbers grows as she
//! counts, and everybody else, who waits for her to draw breath.

use super::patter::{Call, Way, number};
use super::words::{Said, Words};
use std::collections::VecDeque;

/// A part of the operator's line, and how long ago it was said.
#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    pub text: String,
    pub age: f64,
}

#[derive(Clone, Debug, Default)]
pub struct Voice {
    words: Words,
    /// Her line as it stands, and how long it stays once she has finished.
    pub hers: Vec<Part>,
    who: String,
    left: f64,
    counting: bool,
    next: VecDeque<Said>,
    /// What somebody else is saying, for how long yet, and what they are waiting to say.
    pub other: Option<(Said, f64, f64)>,
    others: VecDeque<Said>,
    /// Put before the name of a moment with a number: whose way of counting it is.
    manner: &'static str,
    /// Seconds since anybody last spoke.
    pub quiet: f64,
    /// Everything said, for tests and for a player who cannot hear.
    pub log: Vec<String>,
}

const NOTICE: f64 = 1.1;
const LETTER: f64 = 0.052;

fn takes(text: &str) -> f64 {
    NOTICE + LETTER * text.len() as f64
}

impl Voice {
    pub fn in_manner(manner: &'static str) -> Voice {
        Voice { manner, ..Default::default() }
    }

    /// Whether everything asked for has been said.
    pub fn is_quiet(&self) -> bool {
        self.left <= 0.0 && self.next.is_empty() && self.other.is_none() && self.others.is_empty()
    }
    /// She has a sentence to finish, or another waiting. Numbers begin when she has.
    pub fn has_more(&self) -> bool {
        !self.next.is_empty() || !self.counting && self.left > 0.3
    }
    pub fn operator(&self) -> &str {
        &self.who
    }

    /// The same voice with another scene's words.
    pub fn with(words: Words) -> Voice {
        Voice { words, ..Default::default() }
    }

    /// Say this at once, whatever was being said. `n` is what `{n}` stands for; `on` is a part of the line before.
    /// Returns how long it takes.
    pub fn now(&mut self, moment: &str, facts: &[&str], n: &str, on: bool) -> f64 {
        let mut long = 0.0;
        for mut said in self.words.find(moment, facts) {
            // A number that is a sentence begins like one.
            let capital = n.chars().next().map(|c| c.to_uppercase().collect::<String>() + &n[c.len_utf8()..]).unwrap_or_default();
            said.text = said.text.replace(". {n}", &format!(". {capital}")).replace("{n}", n);
            said.text = said.text.chars().next().map(|c| c.to_uppercase().collect::<String>() + &said.text[c.len_utf8()..]).unwrap_or_default();
            long += takes(&said.text);
            if !said.operator {
                self.log.push(format!("{}: {}", said.who, said.text));
                self.other = Some((said, 0.0, long));
                continue;
            }
            if !on {
                self.hers.clear();
            }
            self.counting = false;
            self.left = long + 3.0;
            self.speak(said.who, said.text);
        }
        long
    }

    /// Say this when there is room for it.
    pub fn say(&mut self, moment: &str, facts: &[&str]) {
        for said in self.words.find(moment, facts) {
            if said.operator { self.next.push_back(said) } else { self.others.push_back(said) }
        }
    }

    /// Say this at once, in place of whatever the operator was saying or was going to say.
    pub fn cut_in(&mut self, moment: &str) {
        for said in self.words.find(moment, &[]) {
            self.next.retain(|s| !s.operator);
            self.hers.clear();
            self.counting = false;
            self.left = takes(&said.text);
            self.speak(said.who, said.text);
        }
    }

    /// Numbers come before anything that is waiting to be said.
    pub fn call(&mut self, call: Call) {
        let way = |w: Way| match w {
            Way::Forward => "forward",
            Way::Back => "back",
            Way::Left => "left",
            Way::Right => "right",
        };
        let (moment, n) = match call {
            Call::Go(w, n) => (format!("go.{}", way(w)), n),
            Call::Count(n) => ("count".to_string(), n),
            Call::Stop(w) => (format!("stop.{}", way(w)), 0),
            Call::Hold => ("hold".to_string(), 0),
        };
        let begins = matches!(call, Call::Go(..)) || !self.counting && !matches!(call, Call::Hold);
        self.count(&format!("{}{moment}", self.manner), n, begins, matches!(call, Call::Go(..) | Call::Count(_)));
    }

    /// A moment with a number in it, on the line that stands if it does not begin one, and whether more of them follow.
    pub fn count(&mut self, moment: &str, n: u32, begins: bool, more: bool) {
        self.counting = more;
        for said in self.words.find(moment, &[]) {
            let text = said.text.replace("{n}", number(n));
            // A number by itself begins with a capital.
            let text = text.chars().next().map(|c| c.to_uppercase().collect::<String>() + &text[c.len_utf8()..]).unwrap_or_default();
            if begins {
                self.hers.clear();
            }
            self.speak(said.who, text);
            self.left = if self.counting { 8.0 } else { 1.7 };
        }
    }

    fn speak(&mut self, who: String, text: String) {
        self.log.push(format!("{who}: {text}"));
        self.who = who;
        self.hers.push(Part { text, age: 0.0 });
        self.quiet = 0.0;
    }

    /// Stop talking, all of you.
    pub fn hush(&mut self) {
        let (words, log, manner) = (std::mem::take(&mut self.words), std::mem::take(&mut self.log), self.manner);
        *self = Voice { words, log, manner, ..Default::default() };
    }

    pub fn step(&mut self, dt: f64) {
        self.left -= dt;
        self.quiet += dt;
        self.hers.iter_mut().for_each(|p| p.age += dt);
        if self.left <= 0.0 && !self.counting {
            // The end of a count is still on the screen when the next thing is said.
            if let Some(said) = self.next.pop_front() {
                self.hers.clear();
                self.left = takes(&said.text);
                self.speak(said.who, said.text);
            } else if self.left < -0.5 {
                self.hers.clear();
            }
        }
        if let Some((_, age, left)) = &mut self.other {
            *age += dt;
            *left -= dt;
            if *left <= 0.0 {
                self.other = None;
            }
        }
        // They wait for her to finish a count, but not for ever.
        let clear = self.other.is_none() && !self.counting && self.next.is_empty() && self.left < 0.4;
        if let Some(said) = clear.then(|| self.others.pop_front()).flatten() {
            self.log.push(format!("{}: {}", said.who, said.text));
            self.quiet = 0.0;
            let long = takes(&said.text);
            self.other = Some((said, 0.0, long));
        }
    }
}
