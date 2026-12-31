//! One go at a course: the clock, which gate is next, and where a mistake is made good.
//!
//! Three rules, and core/lean/PutBack.lean proves what follows from them:
//!
//! 1. A gate counts when it is the next one, and never stops counting.
//! 2. Whoever makes a mistake is put back at the last good place, standing still.
//! 3. The clock runs on, or for something short it goes back to what it was there.
//!
//! So nobody can be worse off than before the last gate, and from wherever anybody is there is a way to the finish.

use guns_core::DT;

/// How many ticks a good place has to have been one before anybody is put back there, about.
const SOON: u32 = 120;

/// `S` is whatever is needed to begin again from a place.
#[derive(Clone, Debug, PartialEq)]
pub struct Run<S> {
    gates: usize,
    /// Which gate is next. After the last it is over.
    pub next: usize,
    ticks: u32,
    kept: (S, u32),
    /// Good so far, but he may already be on his way off the road.
    soon: Option<(S, u32)>,
    rewinds: bool,
    pub mistakes: u32,
    /// Seconds since the last of them.
    pub since: f64,
    /// Ticks at each gate.
    pub splits: Vec<u32>,
}

impl<S: Clone> Run<S> {
    /// `rewinds`: a mistake gives back the time that it took.
    pub fn new(gates: usize, start: S, rewinds: bool) -> Run<S> {
        Run { gates, next: 0, ticks: 0, kept: (start, 0), soon: None, rewinds, mistakes: 0, since: 99.0, splits: Vec::new() }
    }

    pub fn is_over(&self) -> bool {
        self.next >= self.gates
    }
    pub fn ticks(&self) -> u32 {
        self.ticks
    }
    /// Seconds.
    pub fn clock(&self) -> f64 {
        f64::from(self.ticks) * DT
    }
    pub fn kept(&self) -> &S {
        &self.kept.0
    }

    /// Once for each tick. `goes` once he has set off.
    pub fn tick(&mut self, goes: bool) {
        self.since += DT;
        if goes && !self.is_over() {
            self.ticks += 1;
        }
    }

    /// He is somewhere that he could begin again from. It is kept once he has been well for another second.
    pub fn good(&mut self, here: impl FnOnce() -> S) {
        match &self.soon {
            Some((_, since)) if self.ticks < since + SOON => {}
            _ => {
                if let Some(was) = self.soon.replace((here(), self.ticks)) {
                    self.kept = was;
                }
            }
        }
    }
    /// He has gone through the next gate, and this is where he would begin again.
    pub fn pass(&mut self, here: S) {
        if !self.is_over() {
            self.pass_on();
            (self.kept, self.soon) = ((here, self.ticks), None);
        }
    }
    /// The same without a new place to begin from: the one that is kept is good enough.
    pub fn pass_on(&mut self) {
        if !self.is_over() {
            self.next += 1;
            self.splits.push(self.ticks);
        }
    }
    /// Where he begins again after a mistake.
    pub fn put_back(&mut self) -> S {
        self.mistakes += 1;
        self.since = 0.0;
        self.soon = None;
        if self.rewinds {
            self.ticks = self.kept.1;
        }
        self.kept.0.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The cases of core/lean/PutBack.lean: `+` a gate, `!` a mistake, `.` a tick, and after each which gate is next and where he is.
    #[test]
    fn it_does_as_the_proof_says() {
        let vectors = include_str!("../../../../lean/vectors/put_back.txt");
        let mut cases = 0;
        for line in vectors.lines().filter(|l| !l.starts_with('#') && !l.is_empty()) {
            let (moves, nexts) = line.split_once(" => ").expect("moves => nexts");
            let (gates, moves) = moves.split_once(' ').expect("gates moves");
            let mut run = Run::new(gates.parse().unwrap(), 0u32, false);
            let mut at = 0;
            let got: Vec<String> = moves.chars().map(|m| {
                match m {
                    '+' => { at += 100; run.pass(at) }
                    '!' => at = run.put_back(),
                    _ => { at += 1; run.tick(true) }
                }
                format!("{}@{at}", run.next)
            }).collect();
            assert_eq!(got.join(" "), nexts, "{line}");
            cases += 1;
        }
        assert!(cases > 3);
    }

    #[test]
    fn a_place_is_good_once_he_has_been_well_for_a_while() {
        let mut run = Run::new(3, 0.0, false);
        for k in 1..=400 {
            run.tick(true);
            run.good(|| f64::from(k));
        }
        let kept = run.put_back();
        assert!((160.0..=280.0).contains(&kept), "{kept}");
        // At once again: no further back, and no further on.
        run.tick(true);
        run.good(|| 401.0);
        assert_eq!(run.put_back(), kept);
        assert_eq!((run.mistakes, run.ticks()), (2, 401));
    }

    #[test]
    fn a_short_one_gives_the_time_back() {
        let mut run = Run::new(2, 'a', true);
        (0..50).for_each(|_| run.tick(true));
        run.pass('b');
        (0..70).for_each(|_| run.tick(true));
        assert_eq!((run.put_back(), run.ticks(), run.next), ('b', 50, 1));
        run.pass('c');
        run.tick(true);
        assert_eq!((run.is_over(), run.ticks(), &run.splits[..]), (true, 50, &[50, 50][..]));
    }
}
