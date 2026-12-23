//! People who back up a C-17: some who can, some who cannot, and nobody at all.

use guns_app::back::body::{Drive, Part};
use guns_app::back::{Ask, Back, Crew, Look, Orders, RULE, Stage, Word, crew::{Caller, Seen}, spots::GOES};

/// Somebody who only hears. He takes a while to act on a word.
#[derive(Default)]
struct Driver {
    heard: Vec<(f64, f64)>,
    late: f64,
    lever: f64,
}

impl Driver {
    fn new(late: f64) -> Driver {
        Driver { late, ..Default::default() }
    }
    fn drive(&mut self, b: &Back) -> Drive {
        self.heard.push((b.time, b.told));
        let old = self.heard.iter().rev().find(|h| h.0 <= b.time - self.late).map_or(0.0, |h| h.1);
        let press = b.cleared == b.braked && b.time > 1.0 && b.silent > self.late;
        Drive { steer: old / 40.0, more: self.lever, press, ..Default::default() }
    }
}

/// Plays one go to its end, or for so long.
fn one(b: &mut Back, most: f64, mut who: impl FnMut(&Back) -> Orders) -> f64 {
    let from = b.time;
    while b.stage == Stage::Backing && b.time - from < most {
        let orders = who(b);
        b.step(&orders);
    }
    b.time - from
}

fn say(b: &Back) {
    println!("--- {} ---", GOES[b.go].name);
    b.voice.log.iter().for_each(|l| println!("  {l}"));
    if let Some(w) = b.last() {
        println!("{:?} rule {}", w, w.nearest.0 / RULE);
    }
}

#[test]
fn somebody_who_listens_gets_there_three_times() {
    let mut b = Back::new(Crew::Drives, Stage::Choosing);
    b.start(Crew::Drives);
    for go in 0..3 {
        let mut driver = Driver::new(0.5);
        let long = one(&mut b, 120.0, |b| Orders { drive: driver.drive(b), ..Default::default() });
        println!("{long:.0} s");
        say(&b);
        assert_eq!((b.stage, b.go), (Stage::Over, go));
        b.voice.log.clear();
        b.go_on(false);
    }
    let _ = (Ask::default(), Look::Back, Word::Stop, Part::Tail, Caller::default(), |s: Seen| s.held);
}
