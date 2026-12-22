//! What is being said. One line at a time, and nothing waits for it.

use crate::mission::words::Line;
use std::collections::VecDeque;

#[derive(Clone, Debug, Default)]
pub struct Speech {
    now: Option<Line>,
    age: f64,
    left: f64,
    next: VecDeque<Line>,
    /// Lines begun since they were last asked for.
    begun: Vec<Line>,
}

/// Time to notice a line, and then to read each letter of it. Slower than people read at a desk, because
/// their eyes are on a hillside.
const NOTICE: f64 = 1.3;
const LETTER: f64 = 0.055;

impl Speech {
    /// Say this when whoever is speaking has finished.
    pub fn say(&mut self, line: Option<Line>) {
        self.next.extend(line);
    }

    /// Say this now, and forget whatever was waiting.
    pub fn cut_in(&mut self, line: Option<Line>) {
        if let Some(line) = line {
            self.next.clear();
            self.start(line);
        }
    }

    pub fn hush(&mut self) {
        self.next.clear();
        self.now = None;
    }

    fn start(&mut self, line: Line) {
        (self.now, self.age, self.left) = (Some(line), 0.0, NOTICE + LETTER * line.text.len() as f64);
        self.begun.push(line);
    }

    pub fn pass_time(&mut self, dt: f64) {
        self.age += dt;
        self.left -= dt;
        if self.left <= 0.0 {
            self.now = None;
            if let Some(line) = self.next.pop_front() {
                self.start(line);
            }
        }
    }

    /// Seconds since the line now said was begun.
    pub fn age(&self) -> f64 {
        self.age
    }

    pub fn is_quiet(&self) -> bool {
        self.now.is_none() && self.next.is_empty()
    }

    /// The line to show, and how solid, 0..1.
    pub fn showing(&self) -> Option<(Line, f32)> {
        self.now.map(|line| (line, ((self.age / 0.15).min(self.left / 0.3)).clamp(0.0, 1.0) as f32))
    }

    pub fn take_begun(&mut self) -> Vec<Line> {
        std::mem::take(&mut self.begun)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: Line = Line { who: "DOT", text: "Usable." };
    const B: Line = Line { who: "DOT", text: "Again, please." };

    #[test]
    fn lines_wait_their_turn_and_an_urgent_one_does_not() {
        let mut s = Speech::default();
        s.say(Some(A));
        s.say(Some(B));
        s.pass_time(0.0);
        s.pass_time(0.5);
        assert_eq!(s.showing().unwrap().0, A);
        (0..200).for_each(|_| s.pass_time(0.01));
        assert_eq!(s.showing().unwrap().0, B);
        s.say(Some(A));
        s.cut_in(Some(A));
        assert_eq!(s.showing().unwrap().0, A);
        (0..400).for_each(|_| s.pass_time(0.01));
        assert!(s.is_quiet() && s.showing().is_none());
        assert_eq!(s.take_begun(), [A, B, A]);
        assert!(s.take_begun().is_empty());
    }
}
