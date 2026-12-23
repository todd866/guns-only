//! People who back up a C-17: some who can, some who cannot, and nobody at all. They have controllers in their hands and
//! press what a person could.

use guns_app::back::guest::{Guest, Manner};
use guns_app::back::{Back, Crew, RULE, Stage, Went, spots::GOES};
use guns_core::{Device, DeviceInput};

struct Couch {
    back: Back,
    guests: Vec<Guest>,
    seconds: f64,
}

impl Couch {
    fn new(crew: Crew, guests: &[(Device, Manner)]) -> Couch {
        let mut back = Back::new();
        let there = std::array::from_fn(|i| i < guests.len());
        back.meet(there, there);
        back.devices[0] = guests[0].0;
        back.start(crew, 0);
        Couch { back, guests: guests.iter().enumerate().map(|(i, (device, manner))| Guest::new(i, *device, *manner)).collect(), seconds: 0.0 }
    }

    fn picture(&mut self) {
        let mut all: [Option<DeviceInput>; 4] = [None; 4];
        for (i, guest) in self.guests.iter_mut().enumerate() {
            all[i] = Some(guest.input(&self.back));
        }
        self.back.read(&all, 1920.0, None);
        self.back.tick();
        self.back.tick();
        self.seconds += 1.0 / 60.0;
    }

    /// Plays one go to its end, or for so long.
    fn go(&mut self, most: f64) -> Option<Went> {
        self.seconds = 0.0;
        self.back.voice.log.clear();
        while self.back.stage == Stage::Backing && self.seconds < most {
            self.picture();
        }
        println!("--- {}, {:.0} s ---", GOES[self.back.go].name, self.seconds);
        self.back.voice.log.iter().for_each(|l| println!("  {l}"));
        let went = (self.back.stage == Stage::Over).then(|| *self.back.last().unwrap());
        println!("{went:?}");
        went
    }

    fn all_three(&mut self) -> Vec<(Went, f64)> {
        (0..3).map(|go| {
            let went = self.go(120.0).unwrap_or_else(|| panic!("go {go} has no end"));
            assert_eq!(went.go, go);
            self.back.go_on(false);
            (went, self.seconds)
        }).collect()
    }
}

fn well(all: &[(Went, f64)]) {
    for (w, seconds) in all {
        assert!(w.kept_the_rule() && !w.touched(), "{w:?}");
        assert!((15.0..75.0).contains(seconds), "{seconds}");
        assert!(w.cart || w.off[0].abs() < 3.0 && w.off[1].abs() < 2.5, "{w:?}");
        assert_eq!(w.silences, 0);
    }
    assert!(all[2].0.cart && all[1].0.nearest.0 < 1.6 * RULE, "the second is meant to be tight");
}

#[test]
fn somebody_who_listens_gets_there_with_anything_in_their_hands() {
    for device in [Device::Pad, Device::Keyboard, Device::Remote] {
        well(&Couch::new(Crew::Drives, &[(device, Manner::Good)]).all_three());
    }
}

#[test]
fn somebody_who_watches_gets_him_there() {
    for device in [Device::Pad, Device::Keyboard, Device::Remote] {
        well(&Couch::new(Crew::OnTheRamp, &[(device, Manner::Good)]).all_three());
    }
}

#[test]
fn two_do_it_together_and_change_places() {
    let mut c = Couch::new(Crew::Drives, &[(Device::Pad, Manner::Good), (Device::Remote, Manner::Good)]);
    assert_eq!((c.back.pilot, c.back.master), (Some(0), Some(1)));
    well(&c.all_three());
    assert_eq!((c.back.stage, c.back.pilot, c.back.master), (Stage::Done, Some(1), Some(0)));
    well(&Couch::new(Crew::Both, &[(Device::Keyboard, Manner::Good)]).all_three());
}

/// The picture is the other way round. Whoever steers by it ends up somewhere, and nothing explodes.
#[test]
fn the_wrong_way_is_the_wrong_way() {
    let mut c = Couch::new(Crew::Drives, &[(Device::Pad, Manner::WrongWay)]);
    let w = c.go(120.0).expect("it ends");
    assert!(w.off[1].abs() > 3.0 || !w.kept_the_rule(), "{w:?}");
}

/// Quiet for four seconds and it stops, whoever drives, and it stays stopped.
#[test]
fn a_loadmaster_who_says_nothing_stops_it() {
    for guests in [vec![(Device::Pad, Manner::Silent)], vec![(Device::Pad, Manner::Silent), (Device::Pad, Manner::NoBrake)]] {
        let mut c = Couch::new(Crew::OnTheRamp, &guests);
        let from = c.back.body.at;
        assert_eq!(c.go(60.0), None);
        let far = guns_core::v3(c.back.body.at[0] - from[0], 0.0, c.back.body.at[1] - from[1]).length();
        assert!(c.back.nobody && c.back.body.stopped() && (0.5..9.0).contains(&far), "{far}");
    }
}

/// It is meant to be tight: the same words to somebody slow, and it comes too near.
#[test]
fn a_lazy_pilot_breaks_the_rule_somewhere() {
    let mut c = Couch::new(Crew::Drives, &[(Device::Pad, Manner::Lazy)]);
    let kept: Vec<bool> = (0..3).map(|_| {
        let went = c.go(120.0).expect("it ends");
        c.back.go_on(false);
        went.kept_the_rule()
    }).collect();
    assert!(kept.contains(&false), "{kept:?}");
}

/// On the line and never told to stop, it goes over the cones and on to the grass.
#[test]
fn past_the_mark_there_are_cones_and_then_grass() {
    let mut c = Couch::new(Crew::OnTheRamp, &[(Device::Pad, Manner::Useless)]);
    let right = GOES[0].off(&c.back.body).0[1];
    let (s, k) = c.back.body.heading.sin_cos();
    c.back.body.at = [c.back.body.at[0] - k * right, c.back.body.at[1] + s * right];
    let w = c.go(120.0).expect("it ends");
    assert!(w.cone && w.grass && !w.touched() && !w.kept_the_rule(), "{w:?}");
}

/// "Stop" is obeyed even by somebody who does not.
#[test]
fn stop_means_now() {
    let mut c = Couch::new(Crew::Drives, &[(Device::Pad, Manner::NoBrake)]);
    let w = c.go(120.0).expect("it ends");
    assert!(w.ran_on < 7.0 && !w.touched(), "{w:?}");
    let good = Couch::new(Crew::Drives, &[(Device::Pad, Manner::Good)]).go(120.0).unwrap();
    assert!(w.ran_on > good.ran_on + 0.5, "{} {}", w.ran_on, good.ran_on);
}

/// He never looks at the wing, so the pilot does as he is told and hits the cart. Then it is the same go again.
#[test]
fn a_loadmaster_who_only_says_straight_back_finds_the_cart() {
    let mut c = Couch::new(Crew::OnTheRamp, &[(Device::Pad, Manner::Useless)]);
    c.back.begin(2);
    let w = c.go(120.0).expect("it ends");
    assert!(w.touched() && w.nearest.1 == "the light cart", "{w:?}");
    assert!(c.back.body.stopped() && c.back.bump.is_some());
    c.back.go_on(true);
    assert_eq!((c.back.go, c.back.stage, c.back.went.len(), c.back.bump), (2, Stage::Backing, 0, None));
}

#[test]
fn nobody_at_the_controls_is_nobody_hurt() {
    let mut c = Couch::new(Crew::Drives, &[(Device::Pad, Manner::Asleep)]);
    let from = c.back.body.at;
    assert_eq!(c.go(60.0), None);
    assert_eq!(c.back.body.at, from);
    assert!(c.back.voice.log.len() < 16, "he does not nag: {}", c.back.voice.log.len());
}

/// A battery dies in the middle of it. The game takes that job and gives it back.
#[test]
fn when_a_controller_goes_the_game_does_that_job() {
    let mut c = Couch::new(Crew::Drives, &[(Device::Pad, Manner::Good), (Device::Pad, Manner::Asleep)]);
    let both = [true, true, false, false];
    c.back.meet(both, both);
    (0..60 * 5).for_each(|_| c.picture());
    assert!(c.back.voice.log.is_empty());
    c.back.meet(both, [true, false, false, false]);
    assert!(c.go(120.0).is_some_and(|w| w.kept_the_rule()));
}

#[test]
fn the_same_hands_back_it_up_the_same() {
    let run = || {
        let mut c = Couch::new(Crew::Drives, &[(Device::Keyboard, Manner::Good)]);
        c.go(120.0);
        (c.back.body, c.back.voice.log.clone())
    };
    assert_eq!(run(), run());
}
