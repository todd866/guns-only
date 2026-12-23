//! People who back up a C-17: some who can, some who cannot, and nobody at all. They have controllers in their hands and
//! press what a person could.

use guns_app::back::guest::{Guest, Manner};
use guns_app::back::{Back, Crew, RULE, Stage, Went, spots::GOES};
use guns_app::runway::Runway;
use guns_app::{App, Glass, Go, Land, Page};
use guns_core::{Device, DeviceInput, Held, V3, button};
use guns_render::guns_world::{Map, maps};

struct Couch {
    back: Back,
    guests: Vec<Guest>,
    seconds: f64,
    glass: Option<(f32, Glass)>,
}

impl Couch {
    fn new(crew: Crew, guests: &[(Device, Manner)]) -> Couch {
        let mut back = Back::new();
        let there = std::array::from_fn(|i| i < guests.len());
        back.meet(there, there);
        back.devices[0] = guests[0].0;
        back.start(crew, 0);
        Couch { back, guests: guests.iter().enumerate().map(|(i, (device, manner))| Guest::new(i, *device, *manner)).collect(), seconds: 0.0, glass: None }
    }

    fn picture(&mut self) {
        let mut all: [Option<DeviceInput>; 4] = [None; 4];
        for (i, guest) in self.guests.iter_mut().enumerate() {
            all[i] = Some(guest.input(&self.back));
        }
        self.back.read(&all, self.glass.map_or(1920.0, |g| g.0), self.glass.map(|g| g.1));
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

/// With taps on the words, on a phone held either way.
#[test]
fn a_finger_can_say_all_of_it() {
    for (wide, tall, edges) in [(499.0, 844.0, [0.0, 47.0, 0.0, 34.0]), (2_337.0, 390.0, [47.0, 0.0, 47.0, 21.0])] {
        for crew in [Crew::OnTheRamp, Crew::Drives] {
            let mut c = Couch::new(crew, &[(Device::Touch, Manner::Good)]);
            c.glass = Some((wide, Glass { tall, edges }));
            c.guests[0].touches = c.glass;
            well(&c.all_three());
        }
    }
}

struct Apron;
impl Land for Apron {
    fn height(&self, _: f64, _: f64) -> f64 {
        65.0
    }
    fn ceiling(&self, _: f64, _: f64, _: f64) -> f64 {
        80.0
    }
    fn map(&self) -> &'static Map {
        &maps::ALASKA
    }
    fn runways(&self) -> &[Runway] {
        &[Runway { threshold: V3::ZERO, heading: 0.0, length: 2_800.0, width: 45.0, break_left: true, circuit: 457.0 }]
    }
}

/// From the menu, through the game itself: one begins, another joins with a press in the middle, the menu is everybody's.
#[test]
fn somebody_joins_in_the_middle_and_takes_what_the_game_did() {
    let mut app = App::new(Box::new(Apron), b"begun yes\nover alaska-knik", false);
    let pad = |id, pressed| Held { id, model: 7, input: DeviceInput { device: Device::Pad as u32, pads: 2, pressed, buttons: pressed, ..Default::default() } };
    let mut time = 1.0;
    let mut show = |app: &mut App, one: u32, two: u32, pictures: usize| {
        for i in 0..pictures {
            time += 1.0 / 60.0;
            let first = |b| if i == 0 { b } else { 0 };
            app.advance_all(time, &[pad(1, first(one)), pad(2, first(two))]);
        }
    };
    show(&mut app, button::UP, 0, 30);
    app.fly_to(Go::Back, &DeviceInput::default());
    show(&mut app, 0, 0, 30);
    assert_eq!(app.backing().unwrap().stage, Stage::Choosing);
    // The first line is the ramp.
    show(&mut app, button::A, 0, 30);
    let b = app.backing().unwrap();
    assert_eq!((b.stage, b.pilot, b.master), (Stage::Backing, None, Some(0)));
    show(&mut app, 0, button::B, 30);
    let b = app.backing().unwrap();
    assert_eq!((b.pilot, b.master), (Some(1), Some(0)));
    // One says it, the other lets it roll.
    show(&mut app, button::Y, 0, 60);
    show(&mut app, 0, button::A, 120);
    assert!(app.backing().unwrap().body.speed < -0.2);
    show(&mut app, 0, button::MENU, 60);
    assert_eq!(app.page(), Page::Paused);
    let at = app.backing().unwrap().body.at;
    show(&mut app, 0, 0, 60);
    assert_eq!(app.backing().unwrap().body.at, at);
    show(&mut app, button::B, 0, 30);
    assert_eq!(app.page(), Page::Flying);
    show(&mut app, button::A, 0, 240);
    let b = app.backing().unwrap();
    assert!(b.body.stopped() && b.braked && !b.cleared, "stop means now");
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
    let (s, k) = guns_core::math::sin_cos(c.back.body.heading);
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

/// Select, in anybody's hands, brings up what the buttons do here and not what they do in a jet.
#[test]
fn anybody_can_ask_what_the_buttons_do() {
    let mut app = App::new(Box::new(Apron), b"begun yes\nover alaska-knik", false);
    let pad = |id, pressed| Held { id, model: 7, input: DeviceInput { device: Device::Pad as u32, pads: 2, pressed, buttons: pressed, ..Default::default() } };
    let mut time = 1.0;
    let mut show = |app: &mut App, one: u32, two: u32| {
        for i in 0..30 {
            time += 1.0 / 60.0;
            let first = |b| if i == 0 { b } else { 0 };
            app.advance_all(time, &[pad(1, first(one)), pad(2, first(two))]);
        }
    };
    show(&mut app, button::UP, 0);
    app.fly_to(Go::Back, &DeviceInput::default());
    show(&mut app, 0, 0);
    show(&mut app, button::A, 0);
    // The press that sits somebody down is only that.
    show(&mut app, 0, button::OPTIONS);
    assert_eq!((app.page(), app.backing().unwrap().pilot), (Page::Flying, Some(1)));
    for (one, two) in [(button::OPTIONS, 0), (0, button::OPTIONS)] {
        show(&mut app, one, two);
        assert_eq!(app.page(), Page::Paused);
        show(&mut app, button::B, 0);
        assert_eq!(app.page(), Page::Flying);
    }
}

/// Two scripted people back it up through the game itself, and change places. Each has their own few things to try, in
/// each seat, once.
#[test]
fn each_of_two_has_a_few_things_to_try_and_only_the_first_time() {
    use guns_app::teach::play::Seat;
    let mut app = App::new(Box::new(Apron), b"begun yes\nover alaska-knik", false);
    let mut time = 1.0;
    let mut show = |app: &mut App, inputs: [DeviceInput; 2]| {
        time += 1.0 / 60.0;
        let held: Vec<Held> = inputs.iter().enumerate().map(|(i, input)| Held { id: i as u32 + 1, model: 7, input: *input }).collect();
        app.advance_all(time, &held);
    };
    let pad = |pressed| DeviceInput { device: Device::Pad as u32, pads: 2, pressed, buttons: pressed, ..Default::default() };
    show(&mut app, [pad(button::UP), pad(0)]);
    show(&mut app, [pad(0), pad(button::A)]);
    let mut had = Vec::new();
    for flight in 0..2 {
        app.fly_to(Go::Back, &DeviceInput::default());
        for _ in 0..40 {
            show(&mut app, [pad(0); 2]);
        }
        show(&mut app, [pad(button::A), pad(0)]);
        let mut guests = [0, 1].map(|i| Guest::new(i, Device::Pad, Manner::Good));
        for go in 0..3 {
            while app.backing().unwrap().stage == Stage::Backing {
                let inputs = guests.each_mut().map(|g| g.input(app.backing().unwrap()));
                show(&mut app, inputs);
                for place in 0..2 {
                    if let Some(play) = app.tries_together(place) {
                        let b = app.backing().unwrap();
                        assert_eq!(play.seat, if b.pilot == Some(place) { Seat::Back } else { Seat::Ramp });
                        assert!((3..=4).contains(&play.marks().len()));
                        if !had.contains(&(flight, go, place, play.seat)) {
                            had.push((flight, go, place, play.seat));
                        }
                    }
                }
            }
            assert!(app.backing().unwrap().last().unwrap().kept_the_rule(), "it stopped somebody");
            show(&mut app, [pad(0); 2]);
            app.back_on();
        }
    }
    println!("{had:?}");
    // The first go and the second, and nothing after that.
    assert_eq!(had, [(0, 0, 0, Seat::Ramp), (0, 0, 1, Seat::Back), (0, 1, 0, Seat::Back), (0, 1, 1, Seat::Ramp)]);
    let saved = app.unsaved().expect("something to keep");
    assert!(saved.lines().any(|l| l == "sat back ramp"), "{saved}");
}
