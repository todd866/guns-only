//! Two people who hold a conversation with their hands, by script: clear ones, one in a hurry, one who misreads, one who
//! asks again, and one who is asleep.

use guns_app::nordo::guest::{Guest, Hands, Manner};
use guns_app::nordo::home::Leg;
use guns_app::nordo::hand::Keys;
use guns_app::nordo::signs::Sign;
use guns_app::nordo::talk::{Line, ORDER, Said, Talk, Turn};
use guns_app::runway::Runway;
use guns_app::{App, Craft, Glass, Go, Land, Page};
use guns_core::{Device, DeviceInput, Held, V3, button};

fn talked(one: Manner, two: Manner, wants: Said, most: f64) -> Talk {
    let mut talk = Talk::new(3);
    let mut pair = [Guest::new(0, one, &[wants, Said::Number(2, 3)]), Guest::new(1, two, &[Said::Number(2, 4), Said::Sign(Sign::Gear)])];
    while talk.turn != Turn::Over && talk.time < most {
        let keys = [pair[0].keys(&talk), pair[1].keys(&talk)];
        talk.step(&keys);
        talk.read_back();
    }
    talk
}

const GEAR: Said = Said::Sign(Sign::Gear);
const NOW: Said = Said::Sign(Sign::LandNow);

fn pairs(talk: &Talk) -> Vec<(Said, Said)> {
    talk.lines.iter().map(|l: &Line| (l.said, l.took)).collect()
}

#[test]
fn two_who_are_clear_understand_each_other() {
    for wants in [GEAR, NOW] {
        let talk = talked(Manner::Clear, Manner::Clear, wants, 120.0);
        assert_eq!(pairs(&talk), [wants, Said::Number(2, 3), Said::Number(2, 4), GEAR].map(|s| (s, s)));
        assert_eq!(talk.lines.len(), ORDER.len());
        assert!((35.0..100.0).contains(&talk.time), "{}", talk.time);
    }
}

/// He wants the wheels down and is in a hurry. His fist says something else, and it is read rightly.
#[test]
fn a_fist_in_a_hurry_says_land_now() {
    let talk = talked(Manner::Hurried, Manner::Clear, GEAR, 120.0);
    assert_eq!(pairs(&talk)[0], (NOW, NOW));
}

#[test]
fn two_thousand_three_hundred_is_taken_as_three_thousand_two_hundred() {
    let talk = talked(Manner::Clear, Manner::Slips, GEAR, 120.0);
    assert_eq!(pairs(&talk)[..2], [(GEAR, NOW), (Said::Number(2, 3), Said::Number(3, 2))]);
    assert_eq!(talk.lines.iter().filter(|l| l.is_right()).count(), 2);
}

#[test]
fn somebody_who_is_not_sure_is_shown_it_again() {
    let talk = talked(Manner::Clear, Manner::Unsure, GEAR, 160.0);
    assert!(talk.lines.iter().all(Line::is_right) && talk.lines[..2].iter().all(|l| l.again == 1));
}

#[test]
fn nobody_says_anything_for_somebody_who_is_asleep() {
    let talk = talked(Manner::Asleep, Manner::Clear, GEAR, 60.0);
    assert!(talk.lines.is_empty() && talk.turn == Turn::Signs(None) && talk.idle > 50.0);
}

/// Every hand is seen again as it was, and then what it was taken for.
#[test]
fn it_is_all_gone_through_again() {
    let mut talk = Talk::new(3);
    let mut pair = [Guest::new(0, Manner::Clear, &[GEAR, Said::Number(2, 3)]), Guest::new(1, Manner::Slips, &[Said::Number(2, 4), GEAR])];
    let (mut first, mut second) = (Vec::new(), Vec::new());
    while talk.turn != Turn::Over && talk.time < 120.0 {
        let keys = [pair[0].keys(&talk), pair[1].keys(&talk)];
        talk.step(&keys);
        talk.read_back();
        let who = talk.looked_at();
        let list = match talk.turn {
            Turn::Signs(_) => &mut first,
            Turn::ReadBack(..) => &mut second,
            _ => continue,
        };
        let pose = talk.hand(who).pose([1.2, 0.0]);
        if pose.hand.is_some() && list.last() != Some(&pose) {
            list.push(pose);
        }
    }
    // Tapping at an ear goes by its own time; nobody did that here.
    assert!(first.len() > 400 && first.len().abs_diff(second.len()) < 40, "{} {}", first.len(), second.len());
}

/// Buttons pressed out of turn do nothing, and all of them at once break nothing.
#[test]
fn hands_that_press_everything_come_to_no_harm() {
    let mut talk = Talk::new(1);
    let all = Keys { finger: true, side: true, thumb: true, flat: true, ear: true, drink: true, push: true, nod: true, again: true };
    for i in 0..120 * 90 {
        let on = (i / 9) % 2 == 0;
        talk.step(&[if on { all } else { Keys::default() }; 2]);
    }
    assert!(talk.lines.iter().all(|l| !matches!(l.said, Said::Number(a, b) if a > 9 || b > 9)));
}

struct Field;
impl Land for Field {
    fn height(&self, _: f64, _: f64) -> f64 {
        0.0
    }
    fn ceiling(&self, _: f64, _: f64, _: f64) -> f64 {
        0.0
    }
    fn runways(&self) -> &[Runway] {
        &[Runway { threshold: V3::ZERO, heading: 0.4, length: 2_800.0, width: 45.0, break_left: true, circuit: 457.0 }]
    }
}

struct Sofa {
    app: App,
    time: f64,
    people: Vec<Hands>,
}

impl Sofa {
    fn new(device: Device, two: bool, round: u64) -> Sofa {
        let mut app = App::new(Box::new(Field), b"begun yes", false);
        app.fly_free();
        let glass = (device == Device::Touch).then_some(Glass { tall: 390.0, edges: [47.0, 0.0, 47.0, 21.0] });
        let shape = (844, 390);
        if let Some(glass) = glass {
            app.set_glass(Some(glass));
            app.set_shape(shape);
        }
        let wide = if glass.is_some() { 844.0 / 390.0 * 1_080.0 } else { 1_920.0 };
        let mut out = Sofa { app, time: 1.0, people: (0..1 + usize::from(two)).map(|i| Hands::new(i, device, round, wide, glass)).collect() };
        out.show(&[DeviceInput { device: device as u32, pressed: button::UP, ..Default::default() }]);
        out.app.fly_to(Go::NoRadio, &DeviceInput::default());
        assert_eq!(out.app.wants(), Some(Craft::Swift));
        out.app.arrives(Craft::Swift, true);
        assert!(out.app.nordo().is_some());
        out.app.talk_with_hands(round, [Some(0), None]);
        if two {
            out.show(&[DeviceInput { device: device as u32, ..Default::default() }, DeviceInput { device: device as u32, pressed: button::A | button::CLICK, ..Default::default() }]);
            assert_eq!(out.app.nordo().unwrap().seats, [Some(0), Some(1)]);
        }
        out
    }

    fn show(&mut self, inputs: &[DeviceInput]) {
        self.time += 1.0 / 60.0;
        let held: Vec<Held> = inputs.iter().enumerate().map(|(i, input)| Held { id: i as u32 + 1, model: 7, input: *input }).collect();
        self.app.advance_all(self.time, &held);
    }

    /// Plays to the end of a round, and says how long it took and what the legs of it were.
    fn round(&mut self, most: f64) -> (f64, Vec<&'static str>) {
        let (from, mut legs) = (self.time, Vec::new());
        while self.app.nordo().unwrap().talk.turn != Turn::Over {
            let n = self.app.nordo().unwrap();
            let leg = match n.home.leg {
                Leg::Joining(_) => "joining",
                Leg::Beside => "beside",
                Leg::Down => "down",
                Leg::Alone => "alone",
                Leg::Rolled(_) => "rolled",
            };
            if legs.last() != Some(&leg) {
                legs.push(leg);
            }
            let inputs: Vec<DeviceInput> = self.people.iter_mut().map(|p| p.input(n)).collect();
            self.show(&inputs);
            assert!(self.time - from < most, "{:?} {:?}", self.app.nordo().unwrap().home.leg, self.app.nordo().unwrap().talk.turn);
        }
        (self.time - from, legs)
    }
}

/// In the game itself, from the menu to the last word, with anything in their hands. Then they change places.
#[test]
fn a_whole_round_and_then_the_other_way_round() {
    for (device, two) in [(Device::Pad, true), (Device::Remote, true), (Device::Keyboard, false), (Device::Remote, false), (Device::Touch, false)] {
        for round in [1, 2, 5] {
            let mut sofa = Sofa::new(device, two, round);
            let (seconds, legs) = sofa.round(200.0);
            assert_eq!(legs, ["joining", "beside", "down", "alone", "rolled", "beside"], "{device:?}");
            assert!((80.0..190.0).contains(&seconds), "{seconds}");
            let n = sofa.app.nordo().unwrap();
            assert_eq!(n.talk.lines.len(), ORDER.len());
            let seats = n.seats;
            // Whoever taps now goes on.
            let on = DeviceInput { device: device as u32, pressed: button::A | button::CLICK, keys_pressed: guns_core::key::J, ..Default::default() };
            let none = DeviceInput { device: device as u32, ..Default::default() };
            for i in 0..12 {
                let inputs = vec![if i == 5 { on } else { none }; if two { 2 } else { 1 }];
                sofa.show(&inputs);
            }
            let n = sofa.app.nordo().unwrap();
            assert_eq!((n.seats, n.talk.turn.clone()), ([seats[1], seats[0]], Turn::Signs(None)), "{device:?}");
            sofa.round(200.0);
        }
    }
}

/// The wrong thing put down is seen and never spoken of: he lands without his wheels, and there is no word about it.
#[test]
fn somewhere_somebody_lands_on_his_belly() {
    let mut seen = [false; 2];
    for round in 0..40 {
        let mut sofa = Sofa::new(Device::Pad, true, round);
        sofa.round(200.0);
        let n = sofa.app.nordo().unwrap();
        let last = &n.talk.lines[3];
        let gear = Said::Sign(Sign::Gear);
        if last.said == gear && last.took != gear {
            assert!(!n.home.wheels(0) && n.home.wheels(1));
            seen[0] = true;
        }
        seen[1] |= !last.is_right() || !n.talk.lines[0].is_right();
        if seen == [true; 2] {
            return;
        }
    }
    panic!("nobody ever gets it wrong: {seen:?}");
}

#[test]
fn a_menu_stops_it_and_losing_a_controller_does_not() {
    let mut sofa = Sofa::new(Device::Pad, true, 3);
    let none = DeviceInput { device: Device::Pad as u32, ..Default::default() };
    (0..200).for_each(|_| sofa.show(&[none, none]));
    // The second one's battery dies, and the game leads.
    (0..60 * 20).for_each(|_| sofa.show(&[none]));
    assert_eq!(sofa.app.page(), Page::Flying);
    assert_eq!(sofa.app.nordo().unwrap().seats, [Some(0), Some(1)]);
    sofa.show(&[DeviceInput { pressed: button::MENU, ..none }]);
    let at = sofa.app.nordo().unwrap().home.time;
    (0..60).for_each(|_| sofa.show(&[none]));
    assert_eq!(sofa.app.page(), Page::Paused);
    assert_eq!(sofa.app.nordo().unwrap().home.time, at);
}
