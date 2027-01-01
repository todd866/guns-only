//! Playing through the whole app with no display.

use guns_app::flight::Begin;
use guns_app::runway::Runway;
use guns_app::{App, Land, Go, Page, Plain, Way};
use guns_core::{Device, DeviceInput, Frame, button, key, v3};

/// Somebody who has had the first flight, and somebody who wants no help either.
const BEEN: &[u8] = b"begun yes";
const PLAIN: &[u8] = b"begun yes\nhelp off";

mod by_name;
use by_name::Menus;

struct Player {
    app: App,
    time: f64,
}

impl Player {
    /// Flying about over a plain.
    fn new(saved: &[u8]) -> Player {
        Player::over(Box::new(Plain), saved)
    }
    fn over(land: Box<dyn Land>, saved: &[u8]) -> Player {
        let mut app = App::new(land, saved, false);
        app.fly_free();
        Player { app, time: 5.0 }
    }
    fn frames(&mut self, n: u32, input: DeviceInput) {
        for _ in 0..n {
            self.time += 1.0 / 60.0;
            self.app.advance(self.time, &input);
        }
    }
    fn press(&mut self, pressed: u32) {
        self.frames(1, DeviceInput { pressed, buttons: pressed, ..pad() });
        self.frames(20, pad());
    }
}

fn pad() -> DeviceInput {
    DeviceInput { device: Device::Pad as u32, pads: 1, ..Default::default() }
}

#[test]
fn back_pauses_resumes_and_belongs_to_the_system_only_on_the_title() {
    let mut p = Player::new(b"");
    p.frames(5, pad());
    let back = |p: &mut Player| {
        p.time += 1.0 / 60.0;
        p.app.advance(p.time, &pad()).system_back
    };
    // It opens in the air, with nothing to choose first.
    assert_eq!(p.app.page(), Page::Flying);
    assert!(!back(&mut p));
    p.press(button::MENU);
    assert_eq!(p.app.page(), Page::Paused);
    let still = p.app.frame().player.pos;
    p.frames(60, pad());
    assert_eq!(p.app.frame().player.pos, still);
    p.press(button::MENU);
    assert_eq!(p.app.page(), Page::Flying);

    // The main menu is the last line but one of the page, and the ring and the middle reach it.
    p.press(button::MENU);
    for step in p.app.way("end") {
        p.press(if step.is_choose() { button::A } else { step.button() });
    }
    assert_eq!(p.app.page(), Page::Title);
    assert!(back(&mut p));
    p.press(button::A);
    assert_eq!(p.app.page(), Page::Flying);
}

#[test]
fn untouched_it_flies_itself() {
    let mut p = Player::new(b"");
    let height = p.app.frame().player.pos.y;
    p.frames(60 * 60, DeviceInput::default());
    let jet = &p.app.frame().player;
    assert_eq!(p.app.page(), Page::Flying);
    assert!((jet.pos.y - height).abs() < 60.0 && jet.vel.elevation().abs() < 0.02, "{} m", jet.pos.y);
}

#[test]
fn a_new_camera_or_a_new_flight_is_a_cut_and_pausing_is_not() {
    let mut p = Player::new(BEEN);
    assert!(p.app.take_cut());
    p.frames(10, pad());
    p.press(button::MENU);
    p.press(button::MENU);
    assert!(!p.app.take_cut(), "nothing jumped");
    p.press(button::R3);
    assert!(p.app.take_cut() && !p.app.take_cut());
    p.frames(1, DeviceInput { device: Device::Keyboard as u32, keys_pressed: key::R, keys: key::R, ..Default::default() });
    assert!(p.app.take_cut());
}

/// On the web the flight begins before the land has come.
#[test]
fn land_that_arrives_lifts_the_jet_clear_of_it() {
    struct High;
    impl guns_app::Land for High {
        fn height(&self, _: f64, _: f64) -> f64 {
            1_500.0
        }
        fn ceiling(&self, _: f64, _: f64, _: f64) -> f64 {
            1_500.0
        }
    }
    let mut p = Player::new(b"");
    p.frames(30, pad());
    assert!(!p.app.veil());
    p.frames(60, pad());
    assert!(p.app.veil(), "nothing can be seen while the land changes");
    p.app.land_arrives(Box::new(High));
    p.frames(120, pad());
    let jet = &p.app.frame().player;
    assert!(jet.alive && jet.pos.y > 1_600.0 && jet.agl > 100.0, "{}", jet.pos.y);
}

/// A finer copy of the land is changed for the old one while the jet flies straight, and never in a roll or a pull.
#[test]
fn land_changes_at_a_quiet_moment() {
    let mut p = Player::new(b"begun yes");
    p.frames(60, pad());
    assert!(p.app.calm(0.0));
    p.frames(20, DeviceInput { left: [1.0, 0.0], ..pad() });
    assert!(!p.app.calm(60.0), "rolling");
    p.frames(60, DeviceInput { left: [0.0, -1.0], ..pad() });
    assert!(!p.app.calm(60.0) && p.app.frame().player.g > 2.0, "pulling");
    p.press(button::MENU);
    assert!(p.app.calm(0.0), "in the menu nobody minds");
}

/// Whoever opened the menu before the land came is still in it afterwards, and the mission waits behind it.
#[test]
fn land_that_arrives_leaves_the_menu_open() {
    struct Field(bool);
    impl guns_app::Land for Field {
        fn height(&self, _: f64, _: f64) -> f64 {
            0.0
        }
        fn ceiling(&self, _: f64, _: f64, _: f64) -> f64 {
            0.0
        }
        fn is_whole(&self) -> bool {
            self.0
        }
    }
    let mut p = Player::new(b"begun yes");
    p.app = App::new(Box::new(Field(false)), b"begun yes", false);
    p.frames(10, pad());
    assert!(p.app.run().is_none(), "it waits for the land");
    p.press(button::MENU);
    AtMenu(&mut p, false).line("else");
    assert_eq!(p.app.page(), Page::Paused);
    p.app.land_arrives(Box::new(Field(true)));
    p.frames(2, pad());
    assert_eq!(p.app.page(), Page::Paused);
    assert!(p.app.run().is_some());
    // Out of the page of things to fly, out of the menu, and the mission has begun.
    p.press(button::MENU);
    assert_eq!(p.app.page(), Page::Paused);
    p.press(button::MENU);
    assert!(p.app.page() == Page::Flying && p.app.run().is_some());
}

#[test]
fn losing_the_controller_in_the_air_pauses() {
    let mut p = Player::new(b"");
    p.frames(2, pad());
    p.frames(2, DeviceInput::default());
    assert_eq!(p.app.page(), Page::Paused);
}

#[test]
fn handling_changes_in_the_air_and_is_remembered() {
    let mut p = Player::new(BEEN);
    p.frames(2, pad());
    assert_eq!(p.app.unsaved(), None);
    // The menu, the settings, and MORE: where the flight model is, for everybody.
    let change = |p: &mut Player| {
        p.press(button::MENU);
        AtMenu(p, false).line("comfort");
        AtMenu(p, false).line("more");
        AtMenu(p, false).line("flight model");
    };
    change(&mut p);
    let saved = p.app.unsaved().expect("a change to keep");
    assert!(saved.contains("laws original"), "{saved}");
    assert_eq!(p.app.unsaved(), None);

    let mut again = Player::new(saved.as_bytes());
    again.frames(2, pad());
    change(&mut again);
    assert!(again.app.unsaved().unwrap().contains("laws corrected"));
}

/// What is used is on the first page of the settings, eight lines of it, and the rest is behind MORE. "Marks and advice" and
/// "I already fly" are one line, COACHING, and neither of the old ones is anywhere.
#[test]
fn settings_say_what_is_used_and_the_rest_is_behind_more() {
    let mut p = Player::new(BEEN);
    p.frames(2, pad());
    p.press(button::MENU);
    AtMenu(&mut p, false).line("comfort");
    let names = |p: &Player| p.app.told().into_iter().map(|t| t.name).collect::<Vec<_>>();
    let says = |p: &Player, name: &str| p.app.told().iter().find(|t| t.name == name).map(|t| t.says.clone());
    // The main menu and the credits are the last lines.
    let used = ["back to the menu", "view", "sound", "what everything does", "coaching", "text", "units", "in this game", "more", "credits"];
    assert_eq!(names(&p), used.map(String::from));
    let seat = says(&p, "view").unwrap();
    assert!(seat.starts_with("FROM THE SEAT, ") && says(&p, "coaching").unwrap() == "ON", "{seat}");
    // The view from the seat or from outside by a press, and its width by left and right.
    AtMenu(&mut p, false).line("view");
    assert_eq!(says(&p, "view").unwrap(), "FROM OUTSIDE");
    AtMenu(&mut p, false).line("view");
    p.press(button::RIGHT);
    assert_ne!(says(&p, "view").unwrap(), seat);
    p.press(button::LEFT);
    assert_eq!(says(&p, "view").unwrap(), seat);
    // Coaching off, and on again, by the same line.
    AtMenu(&mut p, false).line("coaching");
    assert!(p.app.unsaved().unwrap().contains("help off\n"));
    assert_eq!(says(&p, "coaching").unwrap(), "OFF");
    AtMenu(&mut p, false).line("coaching");
    assert!(p.app.unsaved().unwrap().contains("help on\n"));
    AtMenu(&mut p, false).line("more");
    let rest = names(&p);
    assert_eq!(rest[0], "back", "{rest:?}");
    let rest_is = ["easy flying", "to climb", "g dims your sight", "look into turns", "ground pull-up", "truck radio, in words", "flight model", "hands", "move a button"];
    for name in rest_is {
        assert!(rest.contains(&name.to_string()), "{rest:?}");
    }
    // Out of it by its own line, with MORE lit, under IN THIS GAME; and so to the menu.
    AtMenu(&mut p, false).line("back");
    assert_eq!(names(&p)[8], "more");
    assert!(p.app.told()[8].lit);
    p.press(button::MENU);
    assert!(p.app.page() == Page::Paused);
}

/// Disabling the effect while blacked out used to freeze the pilot's
/// recovery clock, leaving the stick dead even after resuming play.
#[test]
fn changing_the_blackout_setting_returns_the_stick() {
    let mut p = Player::new(b"begun yes\nblackout on");
    p.app.fly_from(v3(0.0, 7_000.0, 0.0), 0.0, 550.0);
    p.frames(60, pad());
    let stick = |x, y| DeviceInput { left: [x, y], ..pad() };
    for _ in 0..120 {
        if p.app.frame().player.att.up().y < -0.92 { break; }
        p.frames(1, stick(1.0, 0.0));
    }
    for _ in 0..12*60 {
        p.frames(1, stick(0.0, -1.0));
        if p.app.frame().pilot.awake == 0.0 { break; }
    }
    assert_eq!(p.app.frame().pilot.awake, 0.0, "lost consciousness");
    let change = |p: &mut Player, expected: &str| {
        p.press(button::MENU);
        for row in ["comfort", "more", "g dims your sight"] {
            AtMenu(p, false).line(row);
        }
        assert!(p.app.unsaved().unwrap().contains(expected));
        p.press(button::MENU);
        p.press(button::MENU);
        p.press(button::MENU);
        assert_eq!(p.app.page(), Page::Flying);
    };
    change(&mut p, "blackout off");
    assert_eq!(p.app.frame().pilot.awake, 1.0);
    assert_eq!(p.app.frame().pilot.tunnel, 0.0);
    p.frames(24, stick(1.0, 0.0));
    assert!(p.app.frame().player.rates.x > 1.0);
    change(&mut p, "blackout on");
    assert_eq!(p.app.frame().pilot.awake, 1.0);
    assert_eq!(p.app.frame().pilot.grey, 0.0);
}

/// Coaching is marks, advice and lessons. The same hands fly the same flight with it on and with it off: in the air, with
/// others about, and on the runway. What is compared is the picture as it is shown, so it is the same to a hair and not to
/// the last bit, which moves with when the picture came.
#[test]
fn coaching_never_touches_how_anything_flies() {
    fn same(flying: fn(&mut Player) -> Vec<f64>) {
        /// Through the menu and the settings, where COACHING is pressed so many times: once and it is off, twice and it is on.
        fn by_its_line(presses: u32) -> Player {
            let mut p = Player::over(Box::new(Field), b"begun yes\nlandings 5");
            p.press(button::MENU);
            AtMenu(&mut p, false).line("comfort");
            for _ in 0..presses {
                AtMenu(&mut p, false).line("coaching");
            }
            AtMenu(&mut p, false).line("back to the menu");
            AtMenu(&mut p, false).line("resume");
            assert_eq!(p.app.unsaved().unwrap().contains("help off\n"), presses == 1);
            p
        }
        fn near(on: Vec<f64>, off: Vec<f64>) {
            assert_eq!(on.len(), off.len());
            for (a, b) in on.iter().zip(&off) {
                assert!((a - b).abs() < 1.0e-6 * 1.0_f64.max(a.abs()), "{a} and {b}");
            }
        }
        // Off by its line, and on: the same presses up to that line.
        near(flying(&mut by_its_line(2)), flying(&mut by_its_line(1)));
        // And off as a record from before kept it.
        let on = flying(&mut Player::over(Box::new(Field), b"begun yes\nlandings 5"));
        let off = flying(&mut Player::over(Box::new(Field), b"begun yes\nlandings 5\nhelp off"));
        near(on, off);
    }
    /// Everything about the aeroplane as the picture shows it.
    fn shown(p: &Player) -> Vec<f64> {
        let f = &p.app.frame().player;
        [f.att.w, f.att.x, f.att.y, f.att.z, f.pos.x, f.pos.y, f.pos.z, f.vel.x, f.vel.y, f.vel.z, f.throttle, f.g, f.rates.x, f.rates.y, f.rates.z, f.alpha, f.cas].to_vec()
    }
    fn in_the_air(p: &mut Player) -> Vec<f64> {
        let stick = |left: [f32; 2], triggers: [f32; 2]| DeviceInput { left, triggers, ..pad() };
        let held = [
            stick([1.0, 0.0], [0.0, 0.0]),
            stick([1.0, 0.6], [0.0, 0.0]),
            stick([0.0, -0.7], [0.0, 1.0]),
            stick([-0.5, 0.2], [1.0, 0.0]),
            pad(),
        ];
        for input in held {
            for _ in 0..90 {
                p.frames(1, input);
            }
            p.app.fill_the_sky(12);
        }
        shown(p)
    }
    fn on_the_runway(p: &mut Player) -> Vec<f64> {
        p.app.start(Begin::StraightIn);
        let keyboard = |keys: u32| DeviceInput { device: Device::Keyboard as u32, keys, ..Default::default() };
        for _ in 0..60 {
            p.frames(1, keyboard(0));
        }
        while p.app.frame().approach.grade.is_none() {
            let held = if p.app.frame().player.on_ground { key::S } else { keys(p.app.frame()) };
            p.frames(15, keyboard(held));
        }
        // And left to roll out with nobody steering.
        p.frames(60 * 6, keyboard(0));
        let frame = p.app.frame().player;
        assert!(frame.on_ground && frame.alive, "{:?}", frame.pos);
        shown(p)
    }
    same(in_the_air);
    same(on_the_runway);
}

#[test]
fn a_crash_is_over_and_flying_again_in_under_two_seconds() {
    let mut p = Player::new(PLAIN);
    let begun_at = p.app.frame().player.pos;
    let keys = |keys: u32| DeviceInput { device: Device::Keyboard as u32, keys, ..Default::default() };
    p.frames(2, keys(0));
    // Push over with the override held (X in the open air, where Space is the gun), which keeps the ground avoidance off, and wait for the ground.
    let mut frames = 0;
    while p.app.frame().player.alive {
        let diving = p.app.frame().player.vel.elevation() < -0.6;
        p.frames(1, keys(key::X | if diving || frames % 3 > 0 { 0 } else { key::UP }));
        frames += 1;
        assert!(frames < 60 * 90, "never reached the ground");
    }
    let mut waited = 0;
    while !p.app.frame().player.alive {
        p.frames(1, keys(0));
        waited += 1;
    }
    assert!(waited < 120, "{waited} pictures");
    assert_eq!(p.app.page(), Page::Flying);
    assert!((p.app.frame().player.pos - begun_at).length() < 100.0);
}

#[test]
fn a_long_sleep_does_not_race_to_catch_up() {
    let mut p = Player::new(b"");
    p.frames(10, pad());
    let before = p.app.frame().time;
    p.time += 3600.0;
    p.frames(1, pad());
    assert!(p.app.frame().time - before < 0.2);
}

#[test]
fn a_flight_is_heard_from_where_it_is_seen_and_a_pause_is_not() {
    let mut p = Player::new(BEEN);
    p.frames(30, pad());
    let heard = p.app.heard();
    assert!(heard.playing == 1.0 && heard.outside == 0.0 && heard.volume == 1.0);
    // 400 knots at 3,000 feet.
    assert!((24_000.0..29_000.0).contains(&heard.q), "{}", heard.q);
    p.press(button::R3);
    let heard = p.app.heard();
    assert!(heard.outside == 1.0 && heard.ahead < -0.9, "{}", heard.ahead);

    p.press(button::MENU);
    assert_eq!(p.app.heard().playing, 0.0);
    p.press(button::MENU);
    assert_eq!(p.app.heard().playing, 1.0);
    p.app.suspend();
    assert_eq!(p.app.heard().playing, 0.0);

    // The title shows a jet flying, until the app is left.
    p.frames(2, pad());
    // The last line but one of the page.
    for step in p.app.way("end") {
        p.press(if step.is_choose() { button::A } else { step.button() });
    }
    assert_eq!((p.app.page(), p.app.heard().playing), (Page::Title, 1.0));
    p.app.suspend();
    assert_eq!(p.app.heard().playing, 0.0);
}

#[test]
fn the_volume_is_in_the_menu_and_is_remembered() {
    let mut p = Player::new(BEEN);
    p.frames(2, pad());
    p.press(button::MENU);
    // Sound is on the first page of settings now.
    let way = p.app.way("sound");
    for step in &way[..way.len() - 1] {
        p.press(if step.is_choose() { button::A } else { step.button() });
    }
    p.press(button::LEFT);
    p.press(button::LEFT);
    assert!((p.app.heard().volume - 0.64).abs() < 1e-6);
    p.press(button::A);
    assert_eq!(p.app.heard().volume, 0.0);
    let saved = p.app.unsaved().expect("a change to keep");
    assert!(saved.contains("sound off\nvolume 8"), "{saved}");
    // Louder is another way to switch it on.
    p.press(button::RIGHT);
    assert!((0.0..0.1).contains(&p.app.heard().volume) && p.app.heard().volume > 0.0);

    let mut again = Player::new(saved.as_bytes());
    again.frames(2, pad());
    assert_eq!(again.app.heard().volume, 0.0);
}

#[test]
fn the_wheels_are_heard_to_let_go_and_to_lock() {
    use guns_app::guns_audio::Cue;
    let mut p = Player::new(BEEN);
    p.frames(2, pad());
    let count = |p: &Player, cue: Cue| p.app.heard().counts[cue as usize];
    p.press(button::DOWN);
    p.frames(120, pad());
    assert_eq!((count(&p, Cue::GearUnlocked), count(&p, Cue::GearLocked)), (1.0, 0.0));
    assert_eq!(p.app.heard().gear_moving, 1.0);
    p.frames(420, pad());
    assert_eq!((count(&p, Cue::GearUnlocked), count(&p, Cue::GearLocked)), (1.0, 1.0));
    assert!(p.app.heard().gear_moving == 0.0 && p.app.heard().gear == 1.0);
}

/// Level ground with a runway on it, a long way from the canyon.
struct Field;
const RUNWAY: Runway = Runway {
    threshold: v3(33_000.0, 335.8, 29_700.0),
    heading: 5.934,
    length: 2_800.0,
    width: 45.0,
    break_left: true,
    circuit: 457.2,
};
impl Land for Field {
    fn height(&self, _: f64, _: f64) -> f64 {
        RUNWAY.threshold.y
    }
    fn ceiling(&self, _: f64, _: f64, _: f64) -> f64 {
        RUNWAY.threshold.y
    }
    fn runway(&self) -> Option<Runway> {
        Some(RUNWAY)
    }
}

/// Someone at a keyboard who looks four times a second and holds one arrow or lets go of it.
fn keys(frame: &Frame) -> u32 {
    let (a, jet) = (&frame.approach, &frame.player);
    let height = jet.pos.y - RUNWAY.threshold.y - 2.0;
    let climb = if a.flare { -0.015 - 0.0045 * height.max(0.0) } else { -0.0436 - (a.vertical / 300.0).clamp(-0.05, 0.05) };
    let off = climb - jet.vel.elevation();
    let bank =
        (-0.003 * a.lateral - 1.6 * RUNWAY.off_heading(jet.vel.heading())).clamp(-0.3, 0.3) - jet.att.heading_pitch_bank().2;
    let mut held = 0;
    held |= if off > 0.012 {
        key::DOWN
    } else if off < -0.012 {
        key::UP
    } else {
        0
    };
    // The lever stays where it is put, so it is his to move.
    held |= if a.flare || a.fast > 3.0 && jet.throttle > 0.05 { key::S } else if a.fast < -1.5 && jet.throttle < 0.7 { key::W } else { 0 };
    held | if bank > 0.05 {
        key::RIGHT
    } else if bank < -0.05 {
        key::LEFT
    } else {
        0
    }
}

/// Somebody at a menu, with buttons or with keys.
struct AtMenu<'a>(&'a mut Player, bool);
impl Menus for AtMenu<'_> {
    fn app(&self) -> &App {
        &self.0.app
    }
    fn line(&mut self, name: &str) {
        self.to(name);
        self.push((key::ENTER, button::A));
    }
    fn left(&mut self, name: &str) {
        self.to(name);
        self.push((key::LEFT, button::LEFT));
    }
}
impl AtMenu<'_> {
    /// However many lines down it is, up to it and no further.
    fn to(&mut self, name: &str) {
        // The line may be on a page behind this one: in settings. Every press but the last is on the way.
        let way = self.0.app.way(name);
        for step in &way[..way.len() - 1] {
            self.push(match step {
                Way::Down => (key::DOWN, button::DOWN),
                Way::Up => (key::UP, button::UP),
                Way::Right => (key::RIGHT, button::RIGHT),
                Way::Back => (key::ESCAPE, button::B),
                Way::Choose => (key::ENTER, button::A),
            });
        }
    }
    fn push(&mut self, (k, b): (u32, u32)) {
        if !self.1 {
            return self.0.press(b);
        }
        let keyboard = |keys: u32| DeviceInput { device: Device::Keyboard as u32, keys, ..Default::default() };
        self.0.frames(1, DeviceInput { keys_pressed: k, ..keyboard(k) });
        self.0.frames(3, keyboard(0));
    }
}

#[test]
fn landing_practice_can_be_flown_from_the_keyboard_and_again() {
    let mut p = Player::over(Box::new(Field), BEEN);
    let keyboard = |keys: u32| DeviceInput { device: Device::Keyboard as u32, keys, ..Default::default() };
    let press = |p: &mut Player, k: u32| {
        p.frames(1, DeviceInput { keys_pressed: k, ..keyboard(k) });
        p.frames(3, keyboard(0));
    };
    p.frames(5, keyboard(0));
    press(&mut p, key::ESCAPE);
    AtMenu(&mut p, true).choose(Go::StraightIn);
    assert!(p.app.page() == Page::Flying && p.app.frame().approach.active);

    let down = guns_app::guns_audio::Cue::Touchdown as usize;
    assert_eq!(p.app.heard().counts[down], 0.0);
    let mut looks = 0;
    while p.app.frame().approach.grade.is_none() {
        let held = if p.app.frame().player.on_ground { key::S } else { keys(p.app.frame()) };
        p.frames(15, keyboard(held));
        looks += 1;
        assert!(looks < 4 * 120, "{:?}", p.app.frame().approach);
    }
    let grade = p.app.frame().approach.grade.unwrap();
    println!("keyboard: {grade}");
    assert!(grade >= 70, "{grade}");
    // It was heard to touch down once, and the wheels are heard while they roll.
    assert!(p.app.heard().counts[down] == 1.0 && p.app.heard().firmness > 0.0 && p.app.heard().rolling > 0.0);
    // The power is off: it slows down and stays down.
    p.frames(60 * 40, keyboard(0));
    assert!(p.app.frame().player.on_ground && p.app.frame().player.vel.length() < 0.1);
    assert!(p.app.heard().rolling < 0.1);
    press(&mut p, key::ENTER);
    assert!(p.app.frame().approach.active && !p.app.frame().player.on_ground);
}

#[test]
fn enter_does_nothing_in_the_air_and_the_menu_goes_back_to_free_flight() {
    let mut p = Player::over(Box::new(Field), BEEN);
    p.frames(60, pad());
    let before = p.app.frame().player.pos;
    p.press(button::A);
    assert!((p.app.frame().player.pos - before).length() < 100.0);
    for (go, active) in [(Go::StraightIn, true), (Go::About, false)] {
        p.press(button::MENU);
        AtMenu(&mut p, false).choose(go);
        assert_eq!((p.app.page(), p.app.frame().approach.active), (Page::Flying, active));
    }
}
