//! Where the game opens and where a flight ends: a short list of things to do, one press each, straight into play.

use guns_app::mission::Stage;
use guns_app::scripted::{self, Skill};
use guns_app::{App, Craft, Go, Page, Terrain, Way};
use guns_core::{Device, DeviceInput, button, key};
use guns_render::guns_world::{Ground, Pack, roads::Roads, towns::Towns};
use std::sync::{Arc, LazyLock};

static LAND: LazyLock<Terrain> = LazyLock::new(|| {
    let read = |name: &str| std::fs::read(format!("{}/../../assets/world/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap();
    let ground = Arc::new(Ground::read(&Pack::open(&read("alaska.gwp")).unwrap()).unwrap());
    let towns = Arc::new(Towns::read(&read("alaska.gwt")).unwrap());
    Terrain::new(ground, Some(towns)).with_roads(Some(Arc::new(Roads::read(&read("alaska.gwr")).unwrap())))
});

struct Player {
    app: App,
    time: f64,
    device: Device,
}

impl Player {
    fn new(saved: &str) -> Player {
        Player::with(saved, Device::Pad)
    }
    fn with(saved: &str, device: Device) -> Player {
        let mut app = App::new(Box::new(LAND.clone()), format!("begun yes\nview chase\nover alaska-knik\n{saved}").as_bytes(), false);
        app.set_far(true);
        app.set_shape((1_920, 1_080));
        for craft in [Craft::Heron, Craft::Swift, Craft::Cub] {
            app.arrives(craft, true);
        }
        app.open_front();
        let mut p = Player { app, time: 0.0, device };
        p.wait(4);
        assert_eq!(p.app.page(), Page::Flying);
        if saved.contains("going on") { return p; }
        assert!(p.app.dogfight().phase.is_on());
        p.app.pause();
        p.line("end");
        p
    }
    fn frame(&mut self, input: DeviceInput) {
        self.time += 1.0 / 60.0;
        self.app.advance(self.time, &DeviceInput { device: self.device as u32, pads: 1, ..input });
    }
    fn wait(&mut self, frames: usize) {
        (0..frames).for_each(|_| self.frame(DeviceInput::default()));
    }
    fn press(&mut self, b: u32) {
        self.frame(DeviceInput { buttons: b, pressed: b, ..Default::default() });
        self.wait(20);
    }
    fn choose_button(&self) -> u32 {
        if self.device == Device::Remote { button::CLICK } else { button::A }
    }
    fn line(&mut self, name: &str) {
        // With the ring and the middle alone: through settings, where some of the lines are now.
        for step in self.app.way(name) {
            self.press(if step.is_choose() { self.choose_button() } else { step.button() });
        }
    }
    /// Through FLY AND MORE, by the lines named: a group at the left first, or else a line of the group that is lit.
    fn list(&mut self, names: &[&str]) {
        self.line("else");
        if !["fly", "learn", "two players"].contains(&names[0]) {
            self.press(button::RIGHT);
        }
        for name in names {
            self.line(name);
        }
    }
    fn says(&self) -> String {
        self.app.told().first().map_or(String::new(), |t| t.says.clone())
    }
    fn names(&self) -> Vec<String> {
        self.app.told().into_iter().map(|t| t.name).collect()
    }
}

/// The main menu is a short list of things to do (<= 8 rows), one press each straight into play, working with a
/// television remote alone and with a controller alone.
#[test]
fn every_verb_on_the_main_menu_launches_in_one_press_on_remote_and_pad() {
    for device in [Device::Pad, Device::Remote] {
        let p = Player::with("", device);
        assert_eq!(p.app.page(), Page::Front);
        assert_eq!(p.says(), "GUNS ONLY");
        let names = p.names();
        assert!(names.len() <= 6, "{device:?}: too many rows: {names:?}");
        assert_eq!(names, ["dogfight", "drive", "free", "explore", "else", "settings"], "{device:?}");

        // Dogfight: one press straight into a fight.
        let mut p = Player::with("", device);
        p.line("dogfight");
        assert!(p.app.page() == Page::Flying && p.app.dogfight().phase.is_on(), "{device:?} dogfight");

        // Fly: under FLY AND MORE.
        let mut p = Player::with("", device);
        p.list(&["learn", "alaska-eagle"]);
        assert!(p.app.page() == Page::Flying && p.app.run().is_none() && p.app.driving().is_none() && p.app.helicopter().is_none(), "{device:?} fly");

        // Drive: one press straight into a vehicle on the ground.
        let mut p = Player::with("", device);
        p.line("drive");
        assert!(p.app.page() == Page::Flying && p.app.driving().is_some(), "{device:?} drive");

        let mut p = Player::with("", device);
        p.line("explore");
        assert!(p.app.driving().unwrap().is_walking());

        // Free flight: one press, in the jet, and nobody to fight.
        let mut p = Player::with("", device);
        p.line("free");
        assert!(p.app.page() == Page::Flying && p.app.run().is_none() && p.app.driving().is_none() && !p.app.dogfight().phase.is_on(), "{device:?} free flight");

        // Rally: under FLY AND MORE, and the sign by the road in Free Drive.
        let mut p = Player::with("", device);
        p.list(&["ground", "alaska-rally"]);
        // Hatcher Pass is a place in Free Drive now: one press is the rally car rolling up to its arch.
        assert!(p.app.page() == Page::Flying && p.app.rally().is_none() && p.app.driving().is_some_and(|w| w.which == guns_app::wheels::Which::Rally), "{device:?} rally");

        // Rescue: under FLY AND MORE.
        let mut p = Player::with("", device);
        p.list(&["helicopter", "alaska-heli-winch"]);
        assert!(p.app.page() == Page::Flying && p.app.helicopter().is_some(), "{device:?} rescue");

        // Mine: under FLY AND MORE.
        let mut p = Player::with("", device);
        p.list(&["space-rock"]);
        assert!(p.app.page() == Page::Flying && p.app.in_space(), "{device:?} mine");

        // Something else: opens the chooser, and back returns to the front door.
        let mut p = Player::with("", device);
        p.line("else");
        assert_eq!(p.app.page(), Page::Paused, "{device:?} else");
        p.press(if device == Device::Remote { button::MENU } else { button::B });
        assert_eq!(p.app.page(), Page::Front, "{device:?} back to front");
    }
}

/// The day from door to door is one of the things there are to do, for somebody who has only the menus.
#[test]
fn the_day_can_be_begun_from_the_main_menu() {
    for device in [Device::Pad, Device::Remote] {
        let mut p = Player::with("", device);
        p.line("else");
        p.press(button::RIGHT);
        p.line("ground");
        p.line("alaska-day");
        let foot = p.app.on_foot().unwrap_or_else(|| panic!("{device:?}: {:?}", p.names()));
        assert!(foot.drives && p.app.page() == Page::Flying, "{device:?}: from home, in the truck");
        p.press(button::MENU);
        // The day's lines are in settings now, behind IN THIS GAME.
        let kept = p.app.menu_kept();
        assert!(["flight", "endday", "mail"].iter().all(|l| kept.contains(&l.to_string())), "{device:?}: {kept:?}");
        // Something else in between, and then on with it.
        p.app.fly_to(Go::KnikArm, &DeviceInput::default());
        p.wait(60);
        p.press(button::MENU);
        p.line("end");
        p.line("else");
        p.press(button::RIGHT);
        if !p.names().contains(&"alaska-day".to_string()) { p.line("ground"); }
        p.line("alaska-day");
        assert!(p.app.on_foot().is_some(), "{device:?}");
    }
}

/// A mission has results, and the first thing under them is another go. The front door is in the menu.
#[test]
fn results_lead_on_too() {
    let mut p = Player::new("");
    // The practice with a camera is a mission with a page of results of its own.
    p.app.fly_to(Go::Duel, &DeviceInput::default());
    let mut pilot = scripted::Player::new(Device::Pad, Skill::Regular);
    pilot.easy = true;
    for _ in 0..60 * 400 {
        if p.app.page() != Page::Flying {
            break;
        }
        let input = pilot.input(&p.app, 1.0 / 60.0);
        p.frame(input);
    }
    assert_eq!(p.app.page(), Page::Viewing);
    assert!(p.app.run().is_some_and(|r| r.stage == Stage::Done));
    // A press in the first half second was meant for the jet.
    p.wait(60);
    p.press(button::A);
    assert!(p.app.page() == Page::Flying && p.app.run().is_some_and(|r| r.stage == Stage::Fly), "one press and it is on again");
    p.press(button::MENU);
    p.line("end");
    assert_eq!((p.app.page(), p.says().as_str()), (Page::Front, "GUNS ONLY"));
}

/// The web page begins again on the way from one country to the other. What was chosen there is flown here, and nothing is asked twice.
#[test]
fn a_page_that_begins_again_on_the_way_flies() {
    let mut p = Player::new("over alaska-low\ngoing on\n");
    assert!(p.app.page() == Page::Flying && p.app.run().is_some());
    assert!(p.app.unsaved().is_some_and(|s| !s.contains("going")));
    // The next visit reaches the main menu from the dogfight.
    assert_eq!(Player::new("over alaska-low\n").app.page(), Page::Front);
}

/// Flying free is left alone; pausing and ending returns cleanly to the front door.
#[test]
fn flying_free_is_left_alone_and_end_returns_to_front() {
    let mut p = Player::new("");
    p.line("else");
    assert_eq!(p.app.page(), Page::Paused);
    p.press(button::B);
    assert_eq!(p.app.page(), Page::Front);
    p.app.fly_to(Go::KnikArm, &DeviceInput::default());
    p.wait(60 * 90);
    assert_eq!(p.app.page(), Page::Flying, "nobody asks him anything");
    p.press(button::MENU);
    p.line("end");
    assert_eq!((p.app.page(), p.says().as_str()), (Page::Front, "GUNS ONLY"));
}

/// Actual couch arbitration, rather than injecting two actions into the same seat.
struct Team {
    p: Player,
    devices: [Device; 2],
    connected: [bool; 2],
    ids: [u32; 2],
}

impl Team {
    fn frame(&mut self, press: [u32; 2], sticks: [[f32; 2]; 2]) {
        self.drive_frame(press, sticks, [0.0; 2]);
    }

    fn drive_frame(&mut self, press: [u32; 2], sticks: [[f32; 2]; 2], gas: [f32; 2]) {
        self.pedal_frame(press, sticks, gas.map(|g| [0., g]));
    }

    fn pedal_frame(&mut self, press: [u32; 2], sticks: [[f32; 2]; 2], triggers: [[f32; 2]; 2]) {
        self.physical_frame(press,press,sticks,triggers);
    }

    fn physical_frame(&mut self, press:[u32;2], held_buttons:[u32;2], sticks:[[f32;2];2], triggers:[[f32;2];2]) {
        let pads = (0..2).filter(|&i| self.connected[i] && self.devices[i] == Device::Pad).count() as u32;
        let held: Vec<_> = (0..2).filter(|&i| self.connected[i]).map(|i| {
            let input = DeviceInput {
                device: self.devices[i] as u32, pads, pressed: press[i], buttons: held_buttons[i], left: sticks[i], triggers: triggers[i],
                touching: if self.devices[i] == Device::Remote { guns_app::remote::TURNED } else { 0 },
                ..Default::default()
            };
            guns_core::Held { id: self.ids[i], model: 3 + i as u32, input }
        }).collect();
        self.p.time += 1.0 / 60.0;
        self.p.app.advance_all(self.p.time, &held);
    }

    fn wait(&mut self, n: usize) {
        for _ in 0..n { self.frame([0; 2], [[0.0; 2]; 2]); }
    }

    fn press(&mut self, seat: usize, bit: u32) {
        let mut press = [0; 2];
        press[seat] = match (self.devices[seat], bit) {
            (Device::Remote, button::X) => button::PLAY_PAUSE,
            (Device::Remote, button::A) => button::CLICK,
            _ => bit,
        };
        self.frame(press, [[0.0; 2]; 2]);
        self.wait(12);
    }

    fn together(devices: [Device; 2]) -> Self {
        let mut p = Player::with("", devices[0]);
        p.line("explore");
        let mut t = Team { p, devices, connected: [true, false], ids: [41, 42] };
        t.frame([button::L3, 0], [[0.0; 2]; 2]);
        t.wait(5);
        t.connected[1] = true;
        t.press(1, button::A);
        assert_eq!(t.p.app.panes(), 2);
        assert!(t.p.app.driving().unwrap().is_walking());
        assert!(t.p.app.driving().unwrap().companion().unwrap().person().is_some());
        t
    }

    fn leave_game(&mut self) {
        self.press(0, button::MENU);
        assert_eq!(self.p.app.page(), Page::Paused);
        for step in self.p.app.way("end") {
            self.press(0, if step.is_choose() { button::A } else { step.button() });
        }
        assert_eq!(self.p.app.page(), Page::Flying);
        assert_eq!(self.p.app.panes(), 2);
    }
}

#[test]
fn parked_pair_can_drive_and_get_out_separately() {
    let mut team = Team::together([Device::Pad; 2]);
    for (seat, expected) in [(1, [true, false]), (0, [false, false]), (1, [false, true]), (0, [true, true])] {
        team.press(seat, button::A);
        let w = team.p.app.driving().unwrap();
        assert_eq!([w.is_walking(), w.companion().unwrap().person().is_some()], expected);
    }
}

#[test]
fn independent_walks_and_two_way_invitations_keep_the_world() {
    for devices in [[Device::Pad, Device::Pad], [Device::Remote, Device::Pad], [Device::Pad, Device::Remote]] {
        let mut team = Team::together(devices);
        let spots = |t: &Team| t.p.app.driving().unwrap().positions();
        let start = spots(&team);
        for _ in 0..60 { team.frame([0; 2], [[0.0, 1.0], [0.0, -1.0]]); }
        team.wait(60);
        let at = spots(&team);
        assert!((at[0] - start[0]).length() > 0.8, "{devices:?} first");
        assert!((at[1] - start[1]).length() > 0.8, "{devices:?} second");
        assert!((at[0] - start[0]).dot(at[1] - start[1]) < 0.0);
        let w = team.p.app.driving().unwrap();
        assert_ne!(w.camera_for(0, &*LAND).eye, w.camera_for(1, &*LAND).eye);
        team.press(1, button::X);
        team.press(1, button::A);
        assert_eq!(team.p.app.driving().unwrap().invitation(), Some((1, Go::AirRace)));
        team.press(0, button::X);
        assert_eq!(team.p.app.driving().unwrap().invitation(), None);
        for (index, (seat, game)) in [(1, Go::AirRace), (0, Go::Tow), (1, Go::Back), (0, Go::SpaceCoop)].into_iter().enumerate() {
            for _ in 0..=index {
                team.press(seat, button::X);
            }
            team.press(seat, button::A);
            assert_eq!(team.p.app.driving().unwrap().invitation(), Some((seat, game)));
            team.press(1 - seat, button::A);
            assert!(match game {
                Go::AirRace => team.p.app.race().is_some() && team.p.app.panes() == 2,
                Go::Tow => team.p.app.towing().is_some(),
                Go::Back => team.p.app.backing().is_some(),
                _ => team.p.app.space().is_some_and(|s| s.is_coop()),
            }, "{devices:?} {game:?}");
            team.leave_game();
            assert_eq!(spots(&team), at);
            assert_eq!([team.p.app.place_of(41), team.p.app.place_of(42)], [Some(0), Some(1)]);
        }
    }
}

#[test]
fn simultaneous_requests_keep_both_choices_until_one_player_asks_again() {
    for host in 0..2 {
        let mut t = Team::together([Device::Pad; 2]);
        let at = t.p.app.driving().unwrap().positions();
        t.frame([button::X; 2], [[0.; 2]; 2]);
        t.wait(5);
        t.frame([button::DOWN, button::UP], [[0.; 2]; 2]);
        t.wait(5);
        t.frame([button::A; 2], [[0.; 2]; 2]);
        t.wait(30);
        let w = t.p.app.driving().unwrap();
        assert_eq!(w.invitation(), None);
        assert!(w.is_walking() && w.companion().unwrap().person().is_some());
        assert_eq!(w.positions(), at);
        t.press(host, button::A);
        let game = [Go::Tow, Go::Alyeska][host];
        assert_eq!(t.p.app.driving().unwrap().invitation(), Some((host,game)));
        t.press(1-host, button::X);
        assert_eq!(t.p.app.driving().unwrap().invitation(), None);
        assert_eq!(t.p.app.driving().unwrap().positions(), at);
    }
}

#[test]
fn either_walker_can_invite_the_other_to_alyeska_and_come_back_on_foot() {
    for host in 0..2 {
        let mut t = Team::together([Device::Pad; 2]);
        let at = t.p.app.driving().unwrap().positions();
        for accept in [false, true] {
            if accept {
                for key in [button::X, button::LEFT, button::RIGHT, button::LEFT] { t.press(host, key); }
            } else {
                for _ in 0..14 { t.press(host, button::X); }
            }
            t.frame([button::A; 2], [[0.; 2]; 2]);
            assert_eq!(t.p.app.driving().unwrap().invitation(), Some((host, Go::Alyeska)));
            assert!(!t.p.app.in_resort());
            t.wait(8);
            t.press(1 - host, if accept { button::A } else { button::X });
            assert_eq!(t.p.app.in_resort(), accept);
            if accept {
                use guns_app::diagram::PadSlot;
                let menu = t.p.app.diagram_mapped();
                assert_eq!(menu.pad[PadSlot::Dpad as usize].as_deref(), Some("GEAR AND RUN"));
                t.press(0, button::A);
                let riding = t.p.app.diagram_mapped();
                assert_eq!(riding.pad[PadSlot::Rt as usize].as_deref(), Some("TUCK"));
                assert_eq!(riding.pad[PadSlot::Lt as usize].as_deref(), Some("BRAKE"));
                t.press(host, button::B);
                assert!(!t.p.app.in_resort());
            }
            let w = t.p.app.driving().unwrap();
            assert!(w.is_walking() && w.companion().unwrap().person().is_some());
            assert_eq!(w.positions(), at);
            assert_eq!(w.invitation(), None);
            assert_eq!([t.p.app.place_of(41), t.p.app.place_of(42)], [Some(0), Some(1)]);
        }
    }
}

#[test]
fn losing_a_controller_releases_its_stick_and_cancels_the_offer() {
    let mut team = Team::together([Device::Pad, Device::Pad]);
    team.press(0, button::X);
    team.press(0, button::A);
    team.frame([0; 2], [[0.0; 2], [0.0, 1.0]]);
    team.connected[1] = false;
    team.wait(90);
    let before = team.p.app.driving().unwrap().positions();
    team.wait(360);
    assert_eq!(before, team.p.app.driving().unwrap().positions());
    assert_eq!(team.p.app.driving().unwrap().invitation(), None);
    team.connected[1] = true;
    team.wait(2);
    assert_eq!(team.p.app.place_of(42), Some(1));
    team.press(1, button::A);
    assert!(team.p.app.driving().is_some());
}

#[test]
fn the_fourth_line_starts_on_foot_and_solo_flight_returns_to_the_ramp() {
    for device in [Device::Remote, Device::Pad] {
        let mut p = Player::with("", device);
        // Under DOGFIGHT, FREE DRIVE and FREE FLIGHT, which are one order on every screen.
        for _ in 0..3 { p.press(button::DOWN); }
        p.press(p.choose_button());
        let w = p.app.driving().unwrap();
        assert!(w.is_walking());
        let start = w.positions();
        assert!((start[0] - guns_core::v3(-35_222.0, start[0].y, -6_436.0)).length() < 30.0);
        if device==Device::Pad {
            use guns_app::diagram::PadSlot;
            let map = p.app.diagram_mapped();
            assert_eq!(map.pad[PadSlot::X as usize].as_deref(),Some("FLY"));
            assert_eq!(map.pad[PadSlot::Y as usize].as_deref(),Some("4X4"));
        }
        p.press(if device == Device::Remote { button::PLAY_PAUSE } else { button::X });
        assert_eq!(p.app.page(), Page::Flying);
        assert!(p.app.driving().is_none() && p.app.helicopter().is_none() && p.app.race().is_none());
        p.press(button::MENU);
        p.line("end");
        assert_eq!(p.app.driving().unwrap().positions(), start);
    }
}

#[test]
fn fresh_tv_opens_at_the_base_without_a_lesson() {
    let mut app = App::new(Box::new(LAND.clone()), b"", false);
    app.set_far(true);
    app.set_shape((1920, 1080));
    app.open_base();
    assert!(app.driving().is_some_and(|w| w.is_walking()));
}

#[test]
fn idle_first_pad_cannot_claim_the_driver_and_swap_keeps_both_cars() {
    let mut t = Team { p: Player::with("", Device::Pad), devices: [Device::Pad; 2], connected: [true; 2], ids: [41, 42] };
    t.wait(20);
    for _ in 0..3 { t.press(1, button::DOWN); }
    t.press(1, button::A);
    assert!(t.p.app.driving().unwrap().is_walking());
    assert_eq!(t.p.app.panes(), 1);
    t.press(0, button::A);
    assert_eq!(t.p.app.panes(), 2);
    t.press(0, button::A);
    assert!(t.p.app.driving().unwrap().is_walking());
    assert!(t.p.app.driving().unwrap().companion().unwrap().person().is_none());
    t.press(0, button::MENU);
    assert_eq!(t.p.app.page(), Page::Paused);
    t.wait(400);
    t.frame([button::A, button::DOWN], [[0.0; 2]; 2]);
    t.wait(15);
    assert_eq!(t.p.app.page(), Page::Paused);
    // Down went one line; the seats are in settings now, behind IN THIS GAME, and the ring and the middle reach them.
    let way = t.p.app.way("seats");
    assert_eq!(way.first(), Some(&Way::Down), "{way:?}");
    for step in &way[..way.len() - 1] { t.press(1, if step.is_choose() { button::A } else { step.button() }); }
    assert!(t.p.app.told().iter().any(|t| t.name == "players" && t.lit), "{:?}", t.p.app.told());
    let before = t.p.app.driving().unwrap().positions();
    t.press(0, button::A);
    assert_eq!(t.p.app.page(), Page::Flying);
    for (p, q) in t.p.app.driving().unwrap().positions().iter().zip(before) { assert!((*p - q).length() < 0.5); }
    t.press(0, button::A);
    assert!(!t.p.app.driving().unwrap().is_walking());
    assert!(t.p.app.driving().unwrap().companion().unwrap().person().is_none());
}

#[test]
fn drive_from_the_front_each_trigger_moves_only_its_car() {
    for driver in 0..2 {
        let mut t = Team { p: Player::with("", Device::Pad), devices: [Device::Pad; 2], connected: [true; 2], ids: [41, 42] };
        t.wait(12);
        t.press(0, button::DOWN);
        t.press(0, button::A);
        t.press(1, button::A);
        assert_eq!(t.p.app.panes(), 2);
        assert!(!t.p.app.driving().unwrap().is_walking());
        let before = t.p.app.driving().unwrap().positions();
        let car = &t.p.app.driving().unwrap().car;
        let gap = before[1] - before[0];
        assert!(gap.dot(car.att.right()) < -3. && gap.dot(car.att.forward()).abs() < 1.,
            "expected separate lanes at departure: {before:?}");
        let mut gas = [0.0; 2];
        gas[driver] = 1.0;
        for _ in 0..90 { t.drive_frame([0; 2], [[0.0; 2]; 2], gas); }
        let after = t.p.app.driving().unwrap().positions();
        let moved = [0, 1].map(|i| (after[i] - before[i]).length());
        assert!(moved[driver] > 1.0 && moved[1 - driver] < 0.5, "driver {driver}: {moved:?} from {before:?} to {after:?}");
    }
}

#[test]
fn both_triggers_stop_only_their_own_car_and_cannot_prime_reverse() {
    for driver in 0..2 {
        let mut team = Team::together([Device::Pad; 2]);
        for seat in 0..2 { team.press(seat, button::A); }
        for _ in 0..80 { team.drive_frame([0; 2], [[0.; 2]; 2], [1.; 2]); }
        let w = team.p.app.driving().unwrap();
        let before = [&w.car, &w.companion().unwrap().car].map(|c| c.speed());
        assert!(before.iter().all(|&v| v > 1.), "{before:?}");
        let mut triggers = [[0., 1.]; 2];
        triggers[driver] = [0.35, 1.];
        for _ in 0..12 { team.pedal_frame([0; 2], [[0.; 2]; 2], triggers); }
        let w = team.p.app.driving().unwrap();
        let cars = [&w.car, &w.companion().unwrap().car];
        assert!((cars[driver].pressure - 0.35).abs() < 0.001 && cars[driver].push > 0.5);
        assert_eq!(cars[1-driver].pressure, 0.);
        triggers[driver] = [1., 1.];
        for _ in 0..120 { team.pedal_frame([0; 2], [[0.; 2]; 2], triggers); }
        let w = team.p.app.driving().unwrap();
        let cars = [&w.car, &w.companion().unwrap().car];
        assert!(cars[driver].speed().abs() < 0.25 && cars[driver].pressure > 0.99);
        assert!(cars[1-driver].speed() > before[1-driver] && cars[1-driver].pressure == 0.);
        triggers[driver] = [1., 0.];
        for _ in 0..20 { team.pedal_frame([0; 2], [[0.; 2]; 2], triggers); }
        let w = team.p.app.driving().unwrap();
        assert!([&w.car, &w.companion().unwrap().car][driver].pressure > 0.99);
    }
}

#[test]
fn either_controller_can_start_two_cars_go_solo_and_rejoin() {
    for driver in 0..2 {
        let mut t = Team::together([Device::Pad; 2]);
        for action in ["restart", "leave"] {
            t.press(driver, button::MENU);
            assert_eq!(t.p.app.page(), Page::Paused);
            for step in t.p.app.way(action) {
                t.press(driver, if step.is_choose() { button::A } else { step.button() });
            }
            assert_eq!(t.p.app.page(), Page::Flying);
            assert!(!t.p.app.driving().unwrap().is_walking());
            if action == "restart" {
                assert_eq!(t.p.app.panes(), 2);
                assert!(t.p.app.driving().unwrap().companion().unwrap().person().is_none());
            }
        }
        assert_eq!(t.p.app.panes(), 1);
        assert_eq!(t.p.app.place_of(41 + driver as u32), Some(0));
        t.press(1 - driver, button::A);
        assert_eq!(t.p.app.panes(), 2);
        assert_eq!(t.p.app.place_of(42 - driver as u32), Some(1));
    }
}

#[test]
fn either_player_can_back_out_of_settings_and_return_through_the_front_to_drive() {
    for devices in [[Device::Pad; 2], [Device::Pad, Device::Remote], [Device::Remote, Device::Pad]] {
        for opener in 0..2 {
            let other = 1 - opener;
            let mut t = Team::together(devices);
            let choose = |t: &mut Team, who: usize, action: &str| {
                for step in t.p.app.way(action) {
                    t.press(who, if step.is_choose() { button::A } else { step.button() });
                }
            };
            t.press(opener, button::MENU);
            let paused = t.p.names();
            // The pause page is the same for whoever opens it; the seats are one line of settings.
            assert!(paused.iter().any(|name| name == "comfort") && t.p.app.way("seats").len() > 1, "{paused:?}");
            choose(&mut t, other, "comfort");
            assert_ne!(t.p.names(), paused);
            t.press(opener, button::MENU);
            assert_eq!(t.p.names(), paused);
            t.press(other, button::MENU);
            assert_eq!(t.p.app.page(), Page::Flying);
            t.press(opener, button::MENU);
            choose(&mut t, other, "end");
            assert_eq!(t.p.app.page(), Page::Front);
            choose(&mut t, opener, "drive");
            assert_eq!(t.p.app.panes(), 2);
            assert!(!t.p.app.driving().unwrap().is_walking());
            assert_eq!([t.p.app.place_of(41), t.p.app.place_of(42)], [Some(0), Some(1)]);
        }
    }
}

/// A clean television has neither saved settings nor the Cub model in memory. A controller
/// that comes back gets a new number from the shell, even if it is the very same one.
#[test]
fn fresh_tv_keeps_both_players_from_the_ramp_to_the_race_and_back() {
    for devices in [[Device::Remote, Device::Pad], [Device::Pad, Device::Remote]] {
        let mut app = App::new(Box::new(LAND.clone()), b"", false);
        app.set_far(true);
        app.set_shape((1920, 1080));
        app.open_base();
        let p = Player { app, time: 0.0, device: devices[0] };
        let mut team = Team { p, devices, connected: [true, false], ids: [41, 42] };
        let check = |team: &Team, step: &str, expected: [Option<usize>; 2]| {
            let app = &team.p.app;
            let seats = team.ids.map(|id| app.place_of(id));
            println!("{devices:?} {step}: {:?}, {} views, seats {seats:?}", app.page(), app.panes());
            assert_eq!(seats, expected, "{step}");
        };
        let both = [Some(0), Some(1)];
        team.frame([0; 2], [[0.25, 0.0], [0.0; 2]]);
        team.wait(30);
        assert_eq!(team.p.app.page(), Page::Flying);
        assert_eq!(team.p.app.panes(), 1);
        check(&team, "base", [Some(0), None]);
        assert!(team.p.app.driving().unwrap().is_walking());
        team.connected[1] = true;
        team.press(1, button::A);
        check(&team, "join", both);
        assert_eq!(team.p.app.panes(), 2);
        assert!(team.p.app.driving().unwrap().companion().unwrap().person().is_some());

        // Watch the other player for longer than the solo handover delay.
        team.wait(420);
        team.press(0, button::X);
        team.press(0, button::A);
        assert_eq!(team.p.app.driving().unwrap().invitation(), Some((0, Go::AirRace)));
        team.connected[1] = false;
        team.wait(12);
        check(&team, "battery", [Some(0), None]);
        assert_eq!(team.p.app.panes(), 2);
        assert_eq!(team.p.app.driving().unwrap().invitation(), None);
        team.ids[1] = 43;
        team.connected[1] = true;
        team.press(1, button::A);
        check(&team, "replacement", both);
        assert_eq!(team.p.app.place_of(42), None);
        let w = team.p.app.driving().unwrap();
        assert!(w.is_walking() && w.companion().unwrap().person().is_some());
        let start = w.positions();
        team.press(1, button::X);
        team.press(1, button::A);
        assert_eq!(team.p.app.driving().unwrap().invitation(), Some((1, Go::AirRace)));
        team.press(0, button::A);
        assert!(team.p.app.race().is_none());
        assert_eq!(team.p.app.wants(), Some(Craft::Cub));
        team.p.app.arrives(Craft::Cub, true);
        team.wait(30);
        check(&team, "race", both);
        let race = team.p.app.race().unwrap();
        assert_eq!(race.racers.iter().map(|r| r.seat).collect::<Vec<_>>(), [0, 1]);
        assert_eq!(team.p.app.panes(), 2);
        // Losing the first controller mid-race must not give its plane to the other player.
        team.connected[0] = false;
        team.wait(30);
        check(&team, "lead lost", [None, Some(1)]);
        assert_eq!(team.p.app.race().unwrap().racers.len(), 2);
        team.ids[0] = 44;
        team.connected[0] = true;
        team.wait(12);
        check(&team, "lead back", both);
        assert_eq!(team.p.app.place_of(41), None);
        team.press(1, button::MENU);
        check(&team, "pause", both);
        assert_eq!(team.p.app.page(), Page::Paused);
        team.wait(20);
        team.press(1, button::MENU);
        assert_eq!(team.p.app.page(), Page::Flying);
        assert!(team.p.app.race().is_some());
        team.wait(20);
        team.leave_game();
        check(&team, "return", both);
        assert!(team.p.app.race().is_none());
        assert_eq!(team.p.app.driving().unwrap().positions(), start);
    }
}

#[test]
fn pausing_consumes_the_other_players_gameplay_press() {
    let mut team = Team::together([Device::Pad; 2]);
    team.frame([button::A, button::MENU], [[0.0; 2]; 2]);
    team.wait(12);
    assert_eq!(team.p.app.page(), Page::Paused);
    assert!(team.p.app.driving().unwrap().is_walking());
}

#[test]
fn either_driver_can_pass_under_power_without_losing_their_car() {
    for driver in 0..2 {
        let mut team = Team::together([Device::Pad; 2]);
        let host = 1 - driver;
        team.press(driver, button::A);
        team.press(host, button::X);
        team.press(host, button::A);
        let mut gas = [0.; 2];
        gas[driver] = 0.8;
        let before = team.p.app.driving().unwrap().positions();
        for _ in 0..60 { team.drive_frame([0; 2], [[0.; 2]; 2], gas); }
        let mut buttons = [0; 2];
        buttons[driver] = button::X;
        team.drive_frame(buttons, [[0.; 2]; 2], gas);
        let w = team.p.app.driving().unwrap();
        assert_eq!(w.invitation(), Some((host, Go::AirRace)));
        let at = w.positions();
        assert!((at[driver] - before[driver]).length() > 0.5);
        buttons[driver] = button::B;
        team.drive_frame(buttons, [[0.; 2]; 2], gas);
        assert_eq!(team.p.app.driving().unwrap().invitation(), None);
        for _ in 0..30 { team.drive_frame([0; 2], [[0.; 2]; 2], gas); }
        let w = team.p.app.driving().unwrap();
        assert!(![w.is_walking(), w.companion().unwrap().person().is_some()][driver]);
        assert!((w.positions()[driver] - at[driver]).length() > 0.5);
        assert_eq!(w.positions()[host], before[host]);
        assert_eq!(team.p.app.place_of(team.ids[driver]), Some(driver));
    }
}

#[test]
fn an_invitation_cannot_take_the_pedals_or_turn_getting_out_into_joining() {
    for driver in 0..2 {
        for device in [Device::Pad, Device::Remote] {
            let mut devices = [Device::Pad; 2];
            devices[driver] = device;
            let host = 1 - driver;
            let mut team = Team::together(devices);
            team.press(driver, button::A);
            team.press(host, button::X);
            team.press(host, button::X);
            team.press(host, button::A);
            let offer = Some((host, Go::Tow));
            assert_eq!(team.p.app.driving().unwrap().invitation(), offer);
            team.press(driver, button::X); // Brake on the remote, horn on the pad.
            assert_eq!(team.p.app.driving().unwrap().invitation(), offer);
            team.press(driver, if device == Device::Remote { button::UP } else { button::A });
            let world = team.p.app.driving().unwrap();
            assert!(world.is_walking() && world.companion().unwrap().person().is_some());
            assert_eq!(world.invitation(), offer);
            let at = world.positions();
            team.press(driver, button::A);
            assert!(team.p.app.towing().is_some());
            team.leave_game();
            assert_eq!(team.p.app.driving().unwrap().positions(), at);
        }
    }
}

#[test]
fn parked_drivers_can_take_each_detour_and_resume_their_climb_then_return_home() {
    use guns_app::wheels::{Which,save::DriveSave};
    for host in 0..2 {
        let mut t = Team::together([Device::Pad;2]);
        t.p.app.set_far(true);
        let guest = 1-host;
        let base = t.p.app.driving().unwrap().positions();
        t.press(guest,button::Y);
        t.press(guest,button::A);
        t.press(host,button::A);
        let pass = t.p.app.driving().unwrap().positions();
        let routes = t.p.app.driving().unwrap().road_distances();
        assert!(routes.iter().all(Option::is_some));
        for (up,game) in [(1,Go::Alyeska),(2,Go::KartSprint),(3,Go::Rally),(4,Go::GoldRun)] {
            t.press(host,button::DOWN);
            for _ in 0..up { t.press(host,button::UP); }
            t.press(host,button::A);
            assert_eq!(t.p.app.driving().unwrap().invitation(),Some((host,game)));
            t.press(guest,button::DOWN);
            match game {
                Go::Alyeska => {
                    assert!(t.p.app.in_resort());
                    t.press(guest,button::B);
                    assert!(!t.p.app.in_resort());
                }
                Go::KartSprint | Go::Rally | Go::GoldRun => {
                    if game==Go::KartSprint { assert_eq!(t.p.app.driving().unwrap().which,Which::Kart); }
                    // Hatcher Pass is a place in Free Drive now: both in the rally car before its arch.
                    else if game==Go::Rally { let w = t.p.app.driving().unwrap(); assert!(t.p.app.rally().is_none() && w.panes()==2 && w.which==Which::Rally && w.companion().is_some_and(|c| c.which==Which::Rally)); }
                    else { assert!(t.p.app.space().is_some_and(|s| s.is_gold_run())); }
                    t.press(guest,button::MENU);
                    // The way back to the pass stands where the main menu does, called that.
                    let way = t.p.app.way("end");
                    for step in &way[..way.len() - 1] { t.press(guest,if step.is_choose() {button::A} else {step.button()}); }
                    assert!(t.p.app.told().iter().any(|r|r.name=="end" && r.says=="BACK TO HATCHER PASS"), "{:?}", t.p.app.told());
                    if game == Go::KartSprint {
                        for size in [(390,844),(320,568),(1280,720)] {
                            let [left,top,right,bottom] = t.p.app.overlay(size).text_bounds();
                            assert!(left>0. && top>0. && right>left && right<size.0 as f32 && bottom<size.1 as f32,
                                "pause at {size:?}: {left} {top} {right} {bottom}");
                        }
                    }
                    for step in t.p.app.way("end") { t.press(guest,if step.is_choose() {button::A} else {step.button()}); }
                }
                _ => unreachable!(),
            }
            let w = t.p.app.driving().unwrap();
            assert_eq!(w.pass_arrivals(),Some([false;2]));
            assert_eq!(w.invitation(),None);
            for i in 0..2 {
                assert!((w.positions()[i]-pass[i]).length()<1.);
                assert!((w.road_distances()[i].unwrap()-routes[i].unwrap()).abs()<1.);
                assert_eq!(t.p.app.place_of(t.ids[i]),Some(i));
            }
            let saved = DriveSave::read(t.p.app.unsaved().unwrap().as_bytes());
            assert!((saved.at[0]-base[0].x).abs()<1.);
        }
        t.leave_game();
        assert_eq!(t.p.app.driving().unwrap().positions(),base);
    }
}

#[test]
fn solo_from_a_kart_heat_on_the_pass_keeps_the_same_driver_for_both_returns() {
    for who in 0..2 {
        let mut t = Team::together([Device::Pad;2]);
        t.p.app.set_far(true);
        let base = t.p.app.driving().unwrap().positions()[who];
        t.press(0,button::Y);
        t.press(0,button::A);
        t.press(1,button::A);
        let pass = t.p.app.driving().unwrap().positions()[who];
        for key in [button::DOWN,button::UP,button::UP,button::A] { t.press(1,key); }
        t.press(0,button::DOWN);
        assert_eq!(t.p.app.driving().unwrap().which,guns_app::wheels::Which::Kart);
        keep_one(&mut t,who);
        for expected in [pass,base] {
            pause_choice(&mut t,who,"end");
            assert_eq!(t.p.app.place_of(t.ids[who]),Some(0));
            assert!((t.p.app.driving().unwrap().positions()[0]-expected).length()<1.);
        }
    }
}

#[test]
fn four_wheel_drive_from_the_base_and_a_game_on_the_pass_have_separate_returns() {
    use guns_app::wheels::{Which, save::DriveSave};
    for host in 0..2 {
        let mut team = Team::together([Device::Pad; 2]);
        let guest = 1 - host;
        let here = |team: &Team| team.p.app.driving().unwrap().positions();
        let base = here(&team);
        let invite = |team: &mut Team, seat: usize, presses: usize| {
            for _ in 0..presses { team.press(seat, button::X); }
            team.press(seat, button::A);
        };
        invite(&mut team, host, 5);
        assert_eq!(here(&team), base);
        assert_eq!(team.p.app.driving().unwrap().invitation(), Some((host, Go::Drive)));
        team.press(guest, button::X);
        assert_eq!(here(&team), base);
        invite(&mut team, host, 5);
        team.press(guest, button::A);
        let w = team.p.app.driving().unwrap();
        let other = w.companion().unwrap();
        assert_eq!([w.which, other.which], [Which::Buggy; 2]);
        // The paint identifies the owner, independent of whose camera draws the pair.
        let panels = |pane| w.bodies_for(pane).into_iter()
            .filter(|b| b.shape == guns_render::guns_life::Shape::HarePanels)
            .map(|b| (b.at, b.tint)).collect::<Vec<_>>();
        let pair = panels(0);
        assert_eq!(pair, panels(1));
        assert_eq!(pair.len(), 2);
        assert!(pair[0].1[2] > pair[0].1[0] && pair[1].1[0] > pair[1].1[2]);
        assert!(w.road_distance().unwrap() > 1000.0);
        let pass = here(&team);
        assert!((pass[0] - pass[1]).length() > 8.0);
        assert!(pass.iter().all(|p| (p.x + 9522.0).abs() < 80.0 && (p.z - 51406.0).abs() < 80.0));
        for seat in 0..2 { team.press(seat, button::A); }
        let parked = here(&team);
        invite(&mut team, guest, 2);
        team.press(host, button::A);
        assert!(team.p.app.towing().is_some());
        team.leave_game();
        assert_eq!(here(&team), parked);
        let saved = DriveSave::read(team.p.app.unsaved().unwrap().as_bytes());
        assert!((saved.at[0] - base[0].x).abs() < 1.0);
        team.leave_game();
        assert_eq!(here(&team), base);
        assert_eq!(team.ids.map(|id| team.p.app.place_of(id)), [Some(0), Some(1)]);
    }
}

#[test]
fn parked_4x4_shortcut_keeps_the_selected_cars_and_requires_a_fresh_reply() {
    use guns_app::wheels::Which;
    for host in 0..2 {
        let mut t = Team::together([Device::Pad;2]);
        let guest = 1-host;
        let cars = |t: &Team| {
            let w = t.p.app.driving().unwrap();
            [w.which,w.companion().unwrap().which]
        };
        t.press(host,button::A);
        let original = cars(&t);
        t.press(host,button::Y);
        let chosen = cars(&t);
        assert_ne!(chosen[host],original[host]);
        assert_eq!(chosen[guest],original[guest]);
        for cancel in [Some(host),Some(guest),None] {
            t.press(host,button::DOWN);
            t.press(host,button::Y | button::A);
            assert_eq!(t.p.app.driving().unwrap().invitation(),None);
            assert_eq!(cars(&t),chosen);
            t.frame([button::A;2],[[0.;2];2]);
            t.wait(5);
            assert_eq!(t.p.app.driving().unwrap().invitation(),Some((host,Go::Drive)));
            if let Some(seat) = cancel {
                t.press(seat,button::B);
                assert_eq!(t.p.app.driving().unwrap().invitation(),None);
                assert_eq!(cars(&t),chosen);
                assert!(t.p.app.driving().unwrap().wingman().is_none());
            }
        }
        t.press(guest,button::A);
        assert_eq!(cars(&t),[Which::Buggy;2]);
        t.leave_game();
        let w = t.p.app.driving().unwrap();
        assert_eq!(cars(&t),chosen);
        assert_eq!(w.is_walking(),guest==0);
        assert_eq!(w.companion().unwrap().person().is_some(),guest==1);
        assert_eq!(t.ids.map(|id| t.p.app.place_of(id)),[Some(0),Some(1)]);
    }
}

#[test]
fn pad_shortcut_drives_solo_but_waits_for_a_partner_in_split_screen() {
    use guns_app::wheels::Which;
    let mut p = Player::with("", Device::Pad);
    p.line("explore");
    let base = p.app.driving().unwrap().positions();
    p.press(button::Y);
    assert_eq!(p.app.driving().unwrap().which, Which::Buggy);
    assert_eq!(p.app.panes(), 1);
    p.press(button::MENU);
    p.line("end");
    assert_eq!(p.app.driving().unwrap().positions(), base);
    let mut t = Team::together([Device::Remote, Device::Pad]);
    t.press(1, button::Y);
    t.press(1, button::A);
    assert_eq!(t.p.app.driving().unwrap().invitation(), Some((1, Go::Drive)));
    t.press(0, button::A);
    assert_eq!(t.p.app.driving().unwrap().which, Which::Buggy);
    assert_eq!(t.p.app.panes(), 2);
    t.leave_game();
}

#[test]
fn a_late_join_gets_a_second_buggy_and_returns_to_the_same_base() {
    use guns_app::wheels::Which;
    let mut p = Player::with("", Device::Pad);
    p.line("explore");
    let start = p.app.driving().unwrap().positions()[0];
    let mut t = Team { p, devices: [Device::Pad; 2], connected: [true, false], ids: [41, 42] };
    t.press(0, button::Y);
    t.connected[1] = true;
    t.press(1, button::A);
    let w = t.p.app.driving().unwrap();
    assert_eq!([w.which, w.companion().unwrap().which], [Which::Buggy; 2]);
    assert!((w.positions()[0] - w.positions()[1]).length() > 5.0);
    t.leave_game();
    let w = t.p.app.driving().unwrap();
    assert!(w.is_walking() && w.companion().unwrap().person().is_some());
    assert_eq!(w.positions()[0], start);
}

#[test]
fn route_selection_never_loads_a_walker_into_a_car_or_treats_sonar_as_join() {
    use guns_app::wheels::explore::MapView;
    for sea in [false, true] {
        let mut t = Team::together([Device::Pad; 2]);
        t.press(0, button::A);
        let second = |t: &Team| {
            let c = t.p.app.driving().unwrap().companion().unwrap();
            (c.person().unwrap().pos, c.car.pos)
        };
        let start = second(&t);
        for _ in 0..2 {
            if t.p.app.driving().unwrap().explore.map_view != MapView::Full { t.press(0, button::UP); }
        }
        assert_eq!(t.p.app.driving().unwrap().explore.map_view, MapView::Full);
        t.press(1, button::X);
        t.press(1, button::A);
        assert_eq!(t.p.app.driving().unwrap().invitation(), None);
        if sea { for _ in 0..2 { t.press(0, button::LB); } }
        t.press(0, button::A);
        assert_eq!(second(&t), start);
        let w = t.p.app.driving().unwrap();
        assert_eq!(w.cutaway(), sea);
        assert!((w.frame_for(0).player.pos - w.frame_for(1).player.pos).length() > 1000.0);
        for _ in 0..90 { t.frame([0; 2], [[0.0; 2], [0.0, 1.0]]); }
        t.wait(45);
        assert!((second(&t).0 - start.0).length() > 1.0, "sea={sea} {start:?} -> {:?}", second(&t));
        assert_eq!(second(&t).1, start.1);
        if !sea { continue }
        t.press(1, button::X);
        t.press(1, button::A);
        t.press(0, button::A);
        let w = t.p.app.driving().unwrap();
        assert!(w.cutaway());
        assert_eq!(w.invitation(), Some((1, Go::AirRace)));
        t.press(0, button::Y);
        assert!(t.p.app.driving().unwrap().craft().is_none());
        t.press(0, button::A);
        assert!(t.p.app.driving().unwrap().is_walking());
        let at = second(&t);
        t.press(0, button::A);
        assert!(t.p.app.race().is_some());
        t.leave_game();
        assert_eq!(second(&t), at);
    }
}

#[test]
fn a_held_walk_stays_on_the_original_camera_bearing_while_the_other_player_browses() {
    for seat in 0..2 {
        for stick in [[0., -1.], [1., 0.], [-0.7, 0.7]] {
            let mut t = Team::together([Device::Pad; 2]);
            t.press(1-seat, button::X);
            let w = t.p.app.driving().unwrap();
            let start = w.positions();
            let forward = w.camera_for(seat, &*LAND).att.forward().flat().unit();
            let mut sticks = [[0.; 2]; 2];
            sticks[seat] = stick;
            for _ in 0..240 { t.frame([0; 2], sticks); }
            let w = t.p.app.driving().unwrap();
            let after = w.camera_for(seat, &*LAND).att.forward().flat().unit();
            let delta = w.positions()[seat] - start[seat];
            assert!((after-forward).length() < 1e-6, "seat {seat} stick {stick:?}: {forward:?} to {after:?}, moved {delta:?}");
            if stick[1] == -1. {
                assert!(delta.dot(forward) < -10., "seat {seat} backpedal: {delta:?}");
            }
            assert!((w.positions()[1-seat]-start[1-seat]).length() < 0.15);
        }
    }
}

#[test]
fn both_players_can_walk_straight_ahead_from_their_doors() {
    let mut t = Team::together([Device::Pad; 2]);
    let start = t.p.app.driving().unwrap().positions();
    for _ in 0..60 { t.frame([0; 2], [[0.0, 1.0]; 2]); }
    let end = t.p.app.driving().unwrap().positions();
    for i in 0..2 {
        assert!(start[i].x - end[i].x > 1.0, "seat {i}: {start:?} -> {end:?}");
    }
}

/// A pair of identical pads can arrive in either order on every native frame.
/// Use the simulator's 24 Hz input cadence and let P2 navigate both pause menus.
#[test]
fn same_model_pads_keep_their_people_through_two_games_at_tv_cadence() {
    use button::{A, MENU, RB, X};
    let mut app = App::new(Box::new(LAND.clone()), b"", false);
    app.set_far(true);
    app.set_shape((1920, 1080));
    app.open_base();
    let mut frame = 0;
    let mut run = |app: &mut App, id: u32, count: usize, presses: [u32; 2], held: [u32; 2], walk: [f32; 2], gas: [f32; 2]| {
        for tick in 0..count {
            frame += 1;
            let mut pads = [41, id].map(|n| {
                let i = usize::from(n != 41);
                let pressed = if tick == 0 { presses[i] } else { 0 };
                let input = DeviceInput {
                    device: Device::Pad as u32, pads: if id == 0 { 1 } else { 2 },
                    buttons: held[i] | pressed, pressed, triggers: [0.0, gas[i]],
                    left: [if frame <= 3 && i == 0 { 0.22 } else { 0.0 }, walk[i]], ..Default::default()
                };
                guns_core::Held { id: n, model: 7, input }
            });
            if id != 0 && frame % 2 == 1 { pads.reverse(); }
            app.advance_all(f64::from(frame) / 24.0, if id == 0 { &pads[..1] } else { &pads });
            assert_eq!(app.place_of(41), Some(0), "lead frame {frame}");
            if frame > 3 && id != 0 { assert_eq!(app.place_of(id), Some(1), "partner frame {frame}"); }
        }
    };
    let mut second = 42;
    macro_rules! press {
        ($a:expr, $b:expr) => { run(&mut app, second, 3, [$a, $b], [0; 2], [0.0; 2], [0.0; 2]) };
    }
    press!(0, 0);
    press!(0, A);
    assert_eq!(app.panes(), 2);
    press!(A, A);
    let positions = |app: &App| app.driving().unwrap().positions();
    let moved = |app: &App, before: &[guns_core::V3]| {
        for (i, p) in positions(app).iter().enumerate() {
            assert!((*p - before[i]).length() > 0.5, "seat {i}: {:?} -> {p:?}", before[i]);
        }
    };
    let cars = positions(&app);
    run(&mut app, second, 36, [0; 2], [0; 2], [0.0; 2], [0.85, 0.65]);
    moved(&app, &cars);
    run(&mut app, second, 72, [0; 2], [RB; 2], [0.0; 2], [0.0; 2]);
    press!(A, A);
    for game in [Go::Tow, Go::AirRace] {
        let w = app.driving().unwrap();
        assert!(w.is_walking() && w.companion().unwrap().person().is_some());
        let at = positions(&app);
        if game == Go::Tow {
            press!(X, 0);
            press!(X, 0);
            press!(A, 0);
            assert_eq!(app.driving().unwrap().invitation(), Some((0, game)));
            press!(0, A);
            assert!(app.towing().is_some());
        } else {
            press!(0, X);
            press!(0, A);
            assert_eq!(app.driving().unwrap().invitation(), Some((1, game)));
            second = 0;
            press!(0, 0);
            assert_eq!(app.place_of(42), None);
            second = 43;
            press!(0, A);
            assert_eq!(app.driving().unwrap().invitation(), None);
            press!(0, X);
            press!(0, A);
            press!(A, 0);
            assert_eq!(app.wants(), Some(Craft::Cub));
            app.arrives(Craft::Cub, true);
            press!(0, 0);
            assert!(app.race().is_some());
        }
        press!(A, MENU);
        assert_eq!(app.page(), Page::Paused);
        // The main menu is a line of the page: every press but the last is on the way there.
        for step in &app.way("end")[..app.way("end").len() - 1] {
            press!(0, if step.is_choose() { button::A } else { step.button() });
        }
        assert!(app.told().iter().any(|t| t.lit && t.name == "end"), "{:?}", app.told());
        press!(0, A);
        assert_eq!(app.page(), Page::Flying);
        assert_eq!(positions(&app), at);
        if game == Go::Tow {
            run(&mut app, second, 24, [0; 2], [0; 2], [1.0, -1.0], [0.0; 2]);
            moved(&app, &at);
            run(&mut app, second, 24, [0; 2], [0; 2], [0.0; 2], [0.0; 2]);
        }
    }
}

#[test]
fn head_tracking_moves_the_view_independently_in_both_circuits() {
    for go in [Go::Eagle, Go::Viper] { check_circuit_view(go); }
}

fn check_circuit_view(go: Go) {
    use guns_core::{frame::Leg, key, units::KT};
    let mut p = Player::with("",Device::Keyboard);
    p.app.fly_to(go,&DeviceInput::default());
    p.wait(60);
    assert_eq!(p.app.frame().approach.leg,Leg::Initial);
    assert_eq!(p.app.scene().seat,guns_render::Seat::Cockpit);
    let start = p.app.frame().player;
    assert!((start.cas/KT-300.).abs()<0.2,"{}",start.cas/KT);
    let ahead = p.app.scene().camera.att.forward();
    p.app.head_pose(0.,0.,false);
    for _ in 0..40 {
        p.app.head_pose(0.32,0.,false);
        p.wait(1);
    }
    assert!(p.app.scene().camera.att.forward().dot(ahead)<0.7);
    let jet = &p.app.frame().player;
    assert!(jet.att.forward().dot(start.att.forward())>0.9999);
    assert!((jet.pos-start.pos).length()>95.);
    p.app.head_pose(0.,0.,true);
    p.wait(40);
    assert!(p.app.scene().camera.att.forward().dot(ahead)>0.99);
    p.frame(DeviceInput { keys:key::G,keys_pressed:key::G,..Default::default() });
    p.wait(380);
    assert_eq!(p.app.frame().player.surfaces.gear,1.);
    p.frame(DeviceInput { keys:key::R,keys_pressed:key::R,..Default::default() });
    p.wait(10);
    assert_eq!(p.app.frame().player.surfaces.gear,0.);
    assert_eq!(p.app.frame().approach.leg,Leg::Initial);
    for _ in 0..35 { p.frame(DeviceInput { keys:key::LEFT|key::DOWN,..Default::default() }); }
    let jet = &p.app.frame().player;
    assert!(jet.att.heading_pitch_bank().2 < -0.1 && jet.g > 1.5,"{:?} {}",jet.att,jet.g);
    p.app.fly_to(Go::Drive,&DeviceInput::default());
    p.wait(10);
    assert!(p.app.driving().is_some());
}

#[test]
fn viper_assisted_circuit_returns_to_elmendorf() {
    fly_circuit(Go::Viper, Device::Remote);
}

#[test]
fn eagle_assisted_circuit_returns_to_elmendorf() {
    fly_circuit(Go::Eagle, Device::Remote);
}

fn fly_circuit(go: Go, device: Device) {
    use guns_core::frame::Leg;
    let mut p = Player::with("",device);
    p.app.fly_to(go,&DeviceInput::default());
    p.wait(3);
    let mut saw_lock = false;
    let mut legs = Vec::new();
    for i in 0..(240*60) {
        p.wait(1);
        let f = p.app.frame();
        if matches!(f.approach.leg,Leg::Initial | Leg::Final | Leg::RollOut) {
            assert!(!p.app.padlocked());
        }
        if f.approach.leg == Leg::Downwind && !saw_lock {
            assert!(p.app.padlocked());
            p.app.head_pose(0.,0.,false);
            assert!(!p.app.padlocked());
            p.app.head_pose(0.,0.,true);
            assert!(p.app.padlocked());
            saw_lock = true;
        }
        let f = p.app.frame();
        if legs.last() != Some(&f.approach.leg) {
            legs.push(f.approach.leg);
            println!("{:.1} {:?} {:.1} kt {:.1} m {:.1} m/s gear {:.1}",f.time,f.approach.leg,
                f.player.cas/guns_core::units::KT,f.player.agl,f.player.vel.y,f.player.surfaces.gear);
        }
        if !f.player.alive || f.player.on_ground && f.player.vel.length()<1. || i==240*60-1 {
            assert!(f.player.alive && f.player.on_ground && f.player.vel.length()<1.,
                "t={} leg={:?} pos={:?} velocity={:?} gear={} note={:?}",f.time,f.approach.leg,
                f.player.pos,f.player.vel,f.player.surfaces.gear,p.app.note());
            break;
        }
    }
    assert!(saw_lock);
    assert_eq!(legs,[Leg::Initial,Leg::Break,Leg::Downwind,Leg::Base,Leg::Final,Leg::RollOut]);
}

/// Fly the Palmer straight-in using the same digital inputs as a keyboard.
#[test]
fn keyboard_straight_in_keeps_trim_and_can_land_at_palmer() {
    use guns_core::{frame::Leg, key, math::{remainder, TAU}};
    let saved = b"begun yes\npilot yes\nflying stick\nview cockpit\nover alaska-knik\nfight-cockpit on\nhandling corrected\n";
    let mut app = App::new(Box::new(LAND.clone()), saved, false);
    app.set_shape((1024,576));
    app.fly_to(Go::Palmer, &DeviceInput::default());
    let trim = app.frame().player.throttle;
    assert!(trim > 0. && trim < 1.);
    let (mut keys, mut previous) = (0,0);
    let mut flare = false;
    for i in 0..90*60 {
        let f = app.frame();
        let (j,a) = (&f.player,&f.approach);
        assert!(j.alive && !j.surfaces.viper_panel);
        if i <= 6 {
            assert!((j.throttle-trim).abs()<1e-6, "neutral keyboard changed power to {}",j.throttle);
            assert_eq!(a.leg,Leg::Final);
        }
        if a.leg == Leg::RollOut && j.vel.length()<1. {
            assert!(flare && j.on_ground && a.grade.is_some_and(|grade|grade>0));
            return;
        }
        // Sample the displayed guidance ten times per second. Only the
        // keys below reach the app. Never write a control axis or jet state.
        if i>0 && i%6==0 {
            keys = 0;
            match a.leg {
                Leg::Final => {
                    flare |= a.flare;
                    let target = (0.30-0.020*a.fast).clamp(0.,0.55);
                    if a.flare && j.agl<8. || j.throttle>target+0.044 { keys |= key::S; }
                    else if j.throttle<target-0.044 { keys |= key::W; }
                    let turn = remainder(a.steer.heading()-j.vel.heading(),TAU);
                    let bank = guns_core::math::atan(j.vel.length()*turn/31.4).clamp(-0.4,0.4);
                    let roll = bank-j.att.heading_pitch_bank().2-0.26*j.rates.x;
                    if roll.abs()>0.018 { keys |= if roll>0. {key::RIGHT} else {key::LEFT}; }
                    let climb = if a.flare { -0.012-0.0045*(j.pos.y-a.threshold.y-2.5).max(0.) }
                        else { a.steer.elevation() };
                    let pitch = climb-j.vel.elevation();
                    if pitch.abs()>0.004 { keys |= if pitch>0. {key::DOWN} else {key::UP}; }
                }
                Leg::RollOut => keys = key::S,
                leg => panic!("left approach at {i} on {leg:?}"),
            }
        }
        app.advance(f64::from(i+1)/60., &DeviceInput {
            device: Device::Keyboard as u32, keys, keys_pressed: keys & !previous, ..Default::default()
        });
        previous = keys;
    }
    panic!("did not stop at Palmer");
}

#[test]
fn direct_circuit_entry_has_flight_instruments_before_any_lesson() {
    for go in [Go::Viper, Go::Eagle] {
        // Player::with opens a dogfight first, teaching the pilot the HUD.
        let saved = b"begun yes\nflying stick\nview cockpit\nover alaska-knik\nfight-cockpit on\n";
        let app = App::new(Box::new(LAND.clone()), saved, false);
        let mut p = Player { app, time: 0., device: Device::Keyboard };
        p.app.set_shape((1024, 576));
        p.app.fly_to(go, &DeviceInput::default());
        p.wait(56);
        let glass = p.app.overlay((1024, 576));
        assert!(glass.projected_lines().next().is_some());
        let has = |value: &str| glass.labels().iter().any(|(word, _)| word == value);
        let jet = &p.app.frame().player;
        if jet.surfaces.viper_panel {
            assert!(has("KT") && has("FT"));
            assert!(glass.labels().iter().any(|(word, _)| word.starts_with("RUNWAY ")));
        } else {
            use guns_core::units::{to_ft, to_kt};
            assert!(has(&format!("{:.0}",to_kt(jet.cas))));
            assert!(has(&format!("{:.0}",(to_ft(jet.pos.y)/10.).round()*10.)));
            assert!(glass.labels().iter().any(|(word, _)| word.ends_with(" NM")));
            assert!(!has("GEAR") && !has("KT") && !has("FT"));
        }
    }
}

#[test]
fn a_new_player_can_go_from_the_main_menu_to_the_circuit_and_to_the_road() {
    use guns_app::Plain;
    use guns_core::{key,frame::Leg};
    for drive in [false,true] {
        let mut app = App::new(Box::new(Plain),b"",false);
        app.set_shape((1366,768));
        app.open_front();
        let mut p = Player { app,time:0.,device:Device::Keyboard };
        p.wait(5);
        assert!(p.app.page()==Page::Flying && p.app.dogfight().phase.is_on());
        p.app.pause();
        p.line("end");
        let way: &[&str] = if drive { &["drive"] } else { &["else", "learn", "alaska-eagle"] };
        for (i, choice) in way.iter().enumerate() {
            while !p.app.told().iter().any(|line| line.name==*choice && line.lit) { p.press(button::DOWN); }
            if i + 1 < way.len() { p.press(button::A); }
        }
        p.frame(DeviceInput { keys:key::ENTER,keys_pressed:key::ENTER,..Default::default() });
        p.wait(3);
        assert!(p.app.bound_for().is_some_and(|m| m.northern));
        p.app.land_arrives(Box::new(LAND.clone()));
        p.wait(90);
        if drive {
            assert!(p.app.driving().is_some());
        } else {
            assert_eq!(p.app.frame().approach.leg,Leg::Initial);
            assert_eq!(p.app.scene().seat,guns_render::Seat::Cockpit);
            let fuel = p.app.frame().sortie.fuel;
            assert!((3900.0..4000.0).contains(&fuel), "Eagle recovery fuel {fuel}");
            assert!(p.app.on_the_radio().0.is_some_and(|line| line.text.contains("wind") && line.text.contains(" at ")));
        }
    }
}

#[test]
fn closing_the_planner_never_spends_the_other_players_press() {
    use guns_app::wheels::explore::MapView;
    for disconnect in [false, true] {
        let mut t = Team::together([Device::Pad; 2]);
        t.press(0, button::A);
        for _ in 0..2 {
            if t.p.app.driving().unwrap().explore.map_view != MapView::Full { t.press(0, button::UP); }
        }
        t.press(0, button::X);
        let w = t.p.app.driving().unwrap();
        assert_eq!(w.explore.map_view, MapView::Full);
        let at = w.companion().unwrap().person().unwrap().pos;
        t.connected[0] = !disconnect;
        t.frame([button::B, button::A], [[0.0; 2]; 2]);
        t.wait(12);
        let w = t.p.app.driving().unwrap();
        assert_eq!(w.explore.map_view, MapView::Mini, "disconnect={disconnect}");
        assert_eq!(w.companion().unwrap().person().map(|p| p.pos), Some(at), "disconnect={disconnect}");
        assert_eq!(t.p.app.place_of(42), Some(1));
        t.press(1, button::A);
        assert!(t.p.app.driving().unwrap().companion().unwrap().person().is_none());
    }
}

fn keep_one(t: &mut Team, who: usize) {
    pause_choice(t, who, "leave");
    assert_eq!(t.p.app.panes(), 1);
    assert_eq!(t.p.app.place_of(t.ids[who]), Some(0));
    assert_eq!(t.p.app.place_of(t.ids[1 - who]), None);
}

#[test]
fn solo_keeps_the_choosers_walker_or_vehicle() {
    for who in 0..2 {
        for driver in 0..2 {
            let mut t = Team::together([Device::Pad; 2]);
            t.press(driver, button::A);
            let w = t.p.app.driving().unwrap();
            let at = w.positions()[who];
            let which = if who == 0 { w.which } else { w.companion().unwrap().which };
            keep_one(&mut t, who);
            let w = t.p.app.driving().unwrap();
            assert_eq!(w.which, which, "driver {driver} kept {who}");
            assert_eq!(w.is_walking(), who != driver);
            assert!((w.positions()[0] - at).length() < 0.25);
            t.press(who, button::A);
            assert_eq!(t.p.app.driving().unwrap().is_walking(), who == driver);
        }
    }
}

#[test]
fn either_driver_can_rejoin_in_their_chosen_vehicle_after_solo() {
    use guns_app::wheels::Which;
    for who in 0..2 {
        let mut t = Team::together([Device::Pad; 2]);
        for seat in 0..2 { t.press(seat, button::A); }
        t.press(1, button::Y);
        let cars = [Which::Truck, Which::Rally];
        for kept in [who, 0] {
            let controller = t.ids.iter().position(|&id| t.p.app.place_of(id) == Some(kept)).unwrap();
            keep_one(&mut t, controller);
            t.press(1 - controller, button::A);
            let w = t.p.app.driving().unwrap();
            let guest = w.companion().unwrap();
            assert_eq!([w.which, guest.which], [cars[who], cars[1 - who]]);
            let gap = (guest.car.pos - w.car.pos).length();
            assert!((3.0..=23.0).contains(&gap), "guest joined {gap} m away");
            assert_eq!(t.p.app.place_of(t.ids[1 - controller]), Some(1));
        }
    }
}

#[test]
fn solo_on_the_pass_returns_to_the_choosers_own_parking_place() {
    for who in 0..2 {
        let mut t = Team::together([Device::Pad; 2]);
        let base = t.p.app.driving().unwrap().positions()[who];
        t.press(1, button::Y);
        t.press(1, button::A);
        t.press(0, button::A);
        let pass = t.p.app.driving().unwrap().positions()[who];
        assert!((pass - base).length() > 1000.0);
        keep_one(&mut t, who);
        assert!((t.p.app.driving().unwrap().positions()[0] - pass).length() < 0.5);
        let save = guns_app::wheels::save::DriveSave::read(t.p.app.unsaved().unwrap().as_bytes());
        assert!((save.at[0] - base.x).abs() < 0.1 && (save.at[1] - base.z).abs() < 0.1);
        pause_choice(&mut t, who, "end");
        assert_eq!(t.p.app.driving().unwrap().positions(), vec![base]);
        t.press(1 - who, button::A);
        assert_eq!(t.p.app.panes(), 2);
        assert_eq!(t.p.app.driving().unwrap().positions()[0], base);
    }
}

fn pause_choice(t: &mut Team, who: usize, name: &str) {
    t.press(who, button::MENU);
    assert_eq!(t.p.app.page(), Page::Paused);
    for step in t.p.app.way(name) {
        t.press(who, if step.is_choose() { button::A } else { step.button() });
    }
    assert_eq!(t.p.app.page(), Page::Flying);
}

#[test]
fn leaving_the_tug_on_the_mountain_keeps_the_other_players_two_returns() {
    for leaving in 0..2 {
        let keep = 1 - leaving;
        let mut t = Team::together([Device::Pad; 2]);
        let base = t.p.app.driving().unwrap().positions()[keep];
        t.press(0, button::Y);
        t.press(0, button::A);
        t.press(1, button::A);
        for who in 0..2 { t.press(who, button::A); }
        let pass = t.p.app.driving().unwrap().positions()[keep];
        t.press(1, button::X);
        t.press(1, button::X);
        t.press(1, button::A);
        t.press(0, button::A);
        assert!(t.p.app.towing().is_some());
        pause_choice(&mut t, leaving, "leave");
        assert_eq!(t.p.app.place_of(t.ids[keep]), Some(0));
        for destination in [pass, base] {
            pause_choice(&mut t, keep, "end");
            assert_eq!(t.p.app.driving().unwrap().positions(), vec![destination]);
        }
    }
}

#[test]
fn first_pilot_keeps_the_truck_while_the_second_explorer_walks_or_drives() {
    for driver in [false, true] {
        let mut t = Team::together([Device::Pad; 2]);
        t.press(0, button::A);
        t.press(0, button::R3);
        if driver { t.press(1, button::A); }
        t.wait(36);
        let w = t.p.app.driving().unwrap();
        let (truck, start) = (w.car.pos, w.positions()[1]);
        t.press(0, button::B);
        let w = t.p.app.driving().unwrap();
        assert_eq!(w.pilot_seat(), Some(0));
        let launch = w.frame_for(0).player.pos;
        assert_eq!(w.frame_for(1).others[0].pos, launch);
        assert_eq!(w.frame_for(0).player.kind, guns_core::JetKind::F22);
        let eye = w.camera_for(0, &*LAND).eye;
        assert!((eye - launch).length() < 10.);
        t.press(0, button::R3);
        let w = t.p.app.driving().unwrap();
        assert!((w.camera_for(0, &*LAND).eye - w.wingman().unwrap().pos).length() > 10.);
        for _ in 0..90 { t.drive_frame([0; 2], [[0.25,0.],[0.,1.]], [0.,0.8]); }
        let w = t.p.app.driving().unwrap();
        assert_eq!(w.car.pos, truck);
        assert!((w.wingman().unwrap().pos-launch).length() > 120.);
        assert!((w.positions()[1]-start).length() > 1.);
        t.connected[0] = false;
        let held = w.wingman().unwrap().pos;
        t.wait(30);
        assert_eq!(t.p.app.driving().unwrap().wingman().unwrap().pos, held);
        t.connected[0] = true;
        t.ids[0] = 47;
        t.press(0, button::UP);
        assert_eq!(t.p.app.driving().unwrap().pilot_seat(), Some(0));
        t.press(0, button::UP);
        let w = t.p.app.driving().unwrap();
        assert!(w.wingman().is_none() && w.inside && w.panes()==2);
        assert!((w.car.pos-truck).length() < 0.15);
        assert_eq!(w.companion().unwrap().person().is_some(), !driver);
        assert_eq!(t.ids.map(|id| t.p.app.place_of(id)), [Some(0),Some(1)]);
    }
}

#[test]
fn either_driver_can_join_in_the_air_and_return_to_their_own_car_before_a_game() {
    for first in 0..2 {
        let mut t = Team::together([Device::Pad; 2]);
        t.frame([button::A; 2], [[0.; 2]; 2]);
        t.wait(40);
        let parked = t.p.app.driving().unwrap().positions();
        t.press(first, button::B);
        t.wait(20);
        t.press(1-first, button::B);
        let w = t.p.app.driving().unwrap();
        let starts = [0,1].map(|i| w.jet_for(i).unwrap().pos);
        for i in 0..2 {
            let frame = w.frame_for(i);
            assert_eq!(frame.others[0].pos, starts[1-i]);
            assert_ne!(frame.others[0].id, frame.player.id);
            assert!((w.camera_for(i, &*LAND).eye - starts[i]).length() < 10.);
        }
        t.press(first, button::R3);
        for _ in 0..45 { t.frame([0; 2], [[-0.35,0.],[0.35,0.]]); }
        let w = t.p.app.driving().unwrap();
        let flown = [0,1].map(|i| w.jet_for(i).unwrap().pos);
        for i in 0..2 {
            assert!((flown[i]-starts[i]).length() > 80.);
            assert_eq!((w.camera_for(i, &*LAND).eye - flown[i]).length() > 10., i == first);
        }
        t.connected[first] = false;
        t.wait(30);
        let w = t.p.app.driving().unwrap();
        assert_eq!(w.jet_for(first).unwrap().pos, flown[first]);
        assert!((w.jet_for(1-first).unwrap().pos - flown[1-first]).length() > 40.);
        t.connected[first] = true;
        t.ids[first] = 47;
        t.press(first, button::UP);
        assert!(t.p.app.driving().unwrap().jet_for(first).is_some());
        t.press(first, button::UP);
        assert_eq!(t.p.app.driving().unwrap().pilot_seat(), Some(1-first));
        t.press(1-first, button::UP);
        let w = t.p.app.driving().unwrap();
        assert!(w.wingman().is_none() && w.panes() == 2);
        for (p,q) in w.positions().iter().zip(parked) { assert!((*p-q).length() < 0.25); }
        assert_eq!(t.ids.map(|id| t.p.app.place_of(id)), [Some(0),Some(1)]);
        t.frame([button::A; 2], [[0.; 2]; 2]);
        t.wait(6);
        t.press(first, button::X);
        t.press(first, button::A);
        t.press(1-first, button::A);
        assert!(t.p.app.race().is_some());
        t.leave_game();
        assert_eq!(t.p.app.driving().unwrap().panes(), 2);
    }
}

#[test]
fn tied_flight_requests_and_closing_games_do_not_launch() {
    let mut t = Team::together([Device::Pad; 2]);
    t.frame([button::A; 2], [[0.; 2]; 2]);
    t.wait(40);
    for b in [button::B, button::UP] {
        t.frame([button::B,b], [[0.; 2]; 2]);
        assert!(t.p.app.driving().unwrap().wingman().is_none());
        t.wait(5);
    }
    for i in [0,1] {
        t.press(i, button::DOWN);
        t.press(i, button::B);
        assert!(t.p.app.driving().unwrap().wingman().is_none());
        t.press(i, button::B);
        assert_eq!(t.p.app.driving().unwrap().pilot_seat(), Some(i));
        t.press(i, button::UP);
        assert!(t.p.app.driving().unwrap().wingman().is_none());
    }
    t.press(0, button::B);
    let truck = t.p.app.driving().unwrap().car.pos;
    keep_one(&mut t, 0);
    let w = t.p.app.driving().unwrap();
    assert!(w.wingman().is_none() && !w.is_walking() && w.panes()==1);
    assert!((w.car.pos-truck).length()<0.15);
}

#[test]
fn a_pilot_going_solo_returns_to_their_own_car() {
    let mut t = Team::together([Device::Pad; 2]);
    t.press(1, button::A);
    let c = t.p.app.driving().unwrap().companion().unwrap();
    let (car, at) = (c.which, c.car.pos);
    t.press(1, button::UP);
    assert!(t.p.app.driving().unwrap().wingman().is_some());
    keep_one(&mut t, 1);
    let w = t.p.app.driving().unwrap();
    assert!(!w.is_walking() && w.wingman().is_none());
    assert_eq!(w.which, car);
    assert!((w.car.pos - at).length() < 0.25);
}

#[test]
fn spare_remote_can_pause_or_replace_a_missing_pad_but_cannot_join_a_full_world() {
    let mut t = Team::together([Device::Pad; 2]);
    t.p.app.set_far(true);
    let mut frame = |second: bool, pressed| {
        let pad = |id| guns_core::Held { id, model: id - 38, input: DeviceInput { device: Device::Pad as u32, ..Default::default() } };
        let remote = guns_core::Held { id: 43, model: 0, input: DeviceInput {
            device: Device::Remote as u32, pressed, buttons: pressed, ..Default::default()
        }};
        let mut held = vec![remote, pad(41)];
        if second { held.push(pad(42)); }
        t.p.time += 1.0 / 60.0;
        t.p.app.advance_all(t.p.time, &held);
        ([41, 42, 43].map(|id| t.p.app.place_of(id)), t.p.app.page())
    };
    let pair = [Some(0), Some(1), None];
    assert_eq!(frame(true, button::CLICK), (pair, Page::Flying));
    frame(true, 0);
    assert_eq!(frame(true, button::MENU), (pair, Page::Paused));
    frame(true, 0);
    assert_eq!(frame(true, button::CLICK), (pair, Page::Paused));
    frame(false, 0);
    assert_eq!(frame(false, button::CLICK), ([Some(0), None, Some(1)], Page::Paused));
}

#[test]
fn pause_identifies_the_opener_then_the_hand_moving_the_highlight() {
    for devices in [[Device::Pad; 2], [Device::Remote, Device::Pad], [Device::Pad, Device::Remote]] {
        let mut t = Team::together(devices);
        t.press(1, button::MENU);
        assert_eq!(t.p.app.chooser(), 1);
        t.press(1, button::A);
        assert_eq!(t.p.app.page(), Page::Flying);
        t.press(0, button::MENU);
        assert_eq!(t.p.app.page(), Page::Paused);
        assert_eq!(t.p.app.chooser(), 0, "{devices:?}");
        t.press(1, button::DOWN);
        assert_eq!(t.p.app.chooser(), 1);
        t.press(0, button::UP);
        assert_eq!(t.p.app.chooser(), 0);
    }
}

#[test]
fn alyeska_requires_a_fresh_reply_and_keeps_each_return() {
    use guns_app::wheels::explore::MapView;
    for guest in [Device::Pad, Device::Remote] {
        let mut t = Team::together([Device::Pad, guest]);
        t.press(0, button::A);
        let parked = t.p.app.driving().unwrap().positions();
        for attempt in 0..3 {
            for _ in 0..2 {
                if t.p.app.driving().unwrap().explore.map_view != MapView::Full { t.press(0, button::UP); }
            }
            if attempt == 0 { t.press(0, button::LB); }
            let yes = if guest == Device::Remote { button::CLICK } else { button::A };
            t.frame([button::A, yes], [[0.; 2]; 2]);
            t.wait(4);
            assert!(!t.p.app.in_resort());
            assert_eq!(t.p.app.driving().unwrap().explore.map_view, MapView::Full);
            match attempt {
                0 => t.press(1, button::X),
                1 => {
                    t.connected[1] = false;
                    t.wait(3);
                    t.connected[1] = true;
                    t.ids[1] = 43;
                    t.press(1, button::A);
                }
                _ => t.press(1, button::A),
            }
            assert_eq!(t.p.app.in_resort(), attempt == 2, "{guest:?} attempt {attempt}");
            assert_eq!(t.p.app.driving().unwrap().explore.map_view, MapView::Mini);
        }
        let frozen = t.p.app.driving().unwrap().positions();
        t.press(1, button::RIGHT);
        t.press(0, button::A);
        t.press(1, button::A);
        t.wait(50);
        assert_eq!(t.p.app.driving().unwrap().positions(), frozen);
        assert_eq!(t.p.app.panes(), 2);
        assert!(t.p.app.in_resort());
        if guest == Device::Pad { pause_choice(&mut t, 1, "restart"); }
        else { t.press(0, button::B); }
        assert!(!t.p.app.in_resort());
        let after = t.p.app.driving().unwrap().positions();
        // The parked truck suspension settles again on the frames after returning.
        assert!((after[0] - parked[0]).length() < 0.01);
        assert_eq!(after[1], parked[1]);
        assert_eq!(t.ids.map(|id| t.p.app.place_of(id)), [Some(0), Some(1)]);
        assert!(t.p.app.driving().unwrap().companion().unwrap().person().is_some());
    }
}

#[test]
fn the_tv_opens_local_mining_and_linked_mining_separately_then_returns_to_the_base() {
    for device in [Device::Pad, Device::Remote] {
        let mut p = Player::with("mine-bank 38\nalpine1 0 62 1 2 3 4\nalpine1 1 32 2 1 0 0\n", device);
        p.list(&["space-rock"]);
        assert!(p.app.in_space());
        assert_eq!(p.app.link_id(), 0);
        p.press(button::MENU);
        p.line("end");
        assert_eq!(p.app.page(), Page::Front);
        p.line("else");
        p.press(button::DOWN);
        p.press(button::DOWN);
        p.press(p.choose_button());
        assert_eq!(p.app.link_id(), 0);
        p.press(p.choose_button());
        assert_ne!(p.app.link_id(), 0);
        assert_eq!(p.app.panes(), 1);
        assert!(p.app.in_space());
        p.press(button::MENU);
        p.line("end");
        assert_eq!(p.app.page(), Page::Front);
        assert_eq!(p.app.link_id(), 0);
        p.line("explore");
        assert!(p.app.driving().unwrap().is_walking());
        p.press(button::MENU);
        let saved = p.app.unsaved().unwrap();
        assert!(saved.lines().any(|line| line.starts_with("drive-at ")));
        assert_eq!(saved.lines().filter(|line| line.starts_with("mine-bank ")).collect::<Vec<_>>(), ["mine-bank 38"]);
        assert_eq!(saved.lines().filter(|l| l.starts_with("alpine1 ")).count(), 2);
        assert!(saved.lines().any(|l| l.starts_with("alpine1 0 62 1 2 3 4 ")));
        assert!(saved.lines().any(|l| l.starts_with("alpine1 1 32 2 1 0 0 ")));
    }
}

#[test]
fn mine_rescue_releases_a_lost_pad_and_returns_both_walkers_to_their_own_places() {
    for lost in 0..2 {
        let mut t = Team::together([Device::Pad; 2]);
        let other = 1 - lost;
        let base = t.p.app.driving().unwrap().positions();
        for _ in 0..4 { t.press(other, button::X); }
        t.press(other, button::A);
        assert_eq!(t.p.app.driving().unwrap().invitation(), Some((other, Go::SpaceCoop)));
        t.press(lost, button::A);
        assert_eq!(t.p.app.link_id(), 0);
        let start = t.p.app.space().unwrap().pods[lost].ship.pos;
        let mut sticks = [[0.0; 2]; 2];
        sticks[lost] = [0.0, 1.0];
        let mut triggers = [0.0; 2];
        triggers[lost] = 1.0;
        for _ in 0..20 { t.drive_frame([0; 2], sticks, triggers); }
        let pods = &t.p.app.space().unwrap().pods;
        assert_eq!(pods.len(), 2);
        assert!((pods[lost].ship.pos - start).length() > 0.1);
        assert!(pods[lost].fire_held && !pods[other].fire_held);
        t.connected[lost] = false;
        sticks[other] = [-1.0, 0.0];
        for _ in 0..6 { t.frame([0; 2], sticks); }
        let pods = &t.p.app.space().unwrap().pods;
        assert!(!pods[lost].fire_held && pods[lost].hands == Default::default(), "stale P{} input", lost + 1);
        assert!(pods[other].hands.wish.right < -0.5);
        assert_eq!(t.p.app.panes(), 2);
        assert_eq!(t.p.app.space().unwrap().pad_hint(lost), Some("RECONNECT OR PRESS A ON A SPARE"));
        assert_eq!(t.p.app.space().unwrap().pad_hint(other), None);
        let old = t.ids[lost];
        t.ids[lost] = 51;
        t.connected[lost] = true;
        let mut claim = [0; 2];
        claim[lost] = button::A;
        t.drive_frame(claim, sticks, triggers);
        assert_eq!(t.p.app.place_of(old), None);
        assert_eq!(t.p.app.place_of(51), Some(lost));
        for frame in 0..16 {
            if frame == 8 { triggers[lost] = 0.0; }
            t.drive_frame([0; 2], sticks, triggers);
            let pods = &t.p.app.space().unwrap().pods;
            assert_eq!(t.p.app.space().unwrap().pad_hint(lost), Some("RELEASE CONTROLS"));
            assert_eq!(t.p.app.space().unwrap().pad_hint(other), None);
            assert!(!pods[lost].fire_held && pods[lost].hands == Default::default(),
                    "P{} moved or fired before release at {frame}", lost + 1);
            assert!(pods[other].hands.wish.right < -0.5);
        }
        sticks[lost] = [0.; 2];
        t.frame([0; 2], sticks);
        assert_eq!(t.p.app.space().unwrap().pad_hint(lost), None);
        triggers[lost] = 1.;
        t.drive_frame([0; 2], sticks, triggers);
        let pods = &t.p.app.space().unwrap().pods;
        assert!(pods[lost].fire_held && !pods[other].fire_held);
        t.leave_game();
        assert_eq!(t.p.app.driving().unwrap().positions(), base);
        for i in 0..2 { assert_eq!(t.p.app.place_of(t.ids[i]), Some(i)); }
    }
}

#[test]
fn a_moving_guest_cannot_launch_or_veto_the_parked_drivers_flight() {
    for airborne in [false,true] {
        for launch in [button::UP,button::B] {
            let mut t = Team::together([Device::Pad;2]);
            t.press(0,button::A);
            t.press(1,button::A);
            if airborne { t.press(0,button::B); }
            for _ in 0..90 { t.drive_frame([0;2],[[0.;2];2],[0.,0.8]); }
            let w = t.p.app.driving().unwrap();
            let guest = w.companion().unwrap();
            assert!(guest.car.vel.length()>1.);
            let start = guest.car.pos;
            let model = guest.which;
            t.drive_frame([if airborne { 0 } else { button::B },launch],[[0.;2];2],[0.,0.8]);
            for _ in 0..30 { t.drive_frame([0;2],[[0.;2];2],[0.,0.8]); }
            let w = t.p.app.driving().unwrap();
            assert!(w.jet_for(0).is_some(), "moving guest vetoed the parked pilot");
            assert!(w.jet_for(1).is_none(), "moving guest lost the car");
            let guest = w.companion().unwrap();
            assert_eq!(guest.which,model);
            assert!((guest.car.pos-start).flat().length()>1.);
            assert_eq!(t.ids.map(|id| t.p.app.place_of(id)),[Some(0),Some(1)]);
        }
    }
}

#[test]
fn landing_with_power_keeps_only_the_returning_pilots_car_parked() {
    for pilot in 0..2 {
        let other = 1 - pilot;
        let mut t = Team::together([Device::Pad; 2]);
        for seat in 0..2 { t.press(seat, button::A); }
        t.wait(45);
        let parked = t.p.app.driving().unwrap().positions();
        t.press(pilot, button::B);
        let mut gas = [0.; 2];
        gas[pilot] = 1.;
        for _ in 0..30 { t.drive_frame([0; 2], [[0.; 2]; 2], gas); }
        assert!(t.p.app.driving().unwrap().jet_for(pilot).is_some());
        let mut land = [0; 2];
        land[pilot] = button::UP;
        t.drive_frame(land, [[0.; 2]; 2], [1.; 2]);
        for _ in 0..70 { t.drive_frame([0; 2], [[0.; 2]; 2], [1.; 2]); }
        let w = t.p.app.driving().unwrap();
        assert!(w.wingman().is_none());
        let moved = [0, 1].map(|i| (w.positions()[i] - parked[i]).length());
        assert!(moved[pilot] < 0.5 && moved[other] > 1., "pilot={pilot}, travel={moved:?}");
        t.wait(5);
        for _ in 0..70 { t.drive_frame([0; 2], [[0.; 2]; 2], gas); }
        assert!((t.p.app.driving().unwrap().positions()[pilot] - parked[pilot]).length() > 1.);
    }
}

#[test]
fn air_base_pilot_returns_to_the_same_cabin_while_the_partner_explores() {
    for driver in [false, true] {
        let mut t = Team::together([Device::Pad; 2]);
        if driver { t.press(0, button::A); }
        t.press(1, button::A);
        t.press(1, button::R3);
        t.wait(30);
        let w = t.p.app.driving().unwrap();
        let car = w.companion().unwrap();
        let (which, parked, start) = (car.which, car.car.pos, w.positions()[0]);
        assert!(car.inside);
        t.press(1, button::UP);
        let launch = t.p.app.driving().unwrap().wingman().unwrap().pos;
        for _ in 0..120 {
            t.drive_frame([0; 2], [[0., 1.], [0.35, 0.]], [0.8, 0.]);
        }
        let w = t.p.app.driving().unwrap();
        assert!((w.wingman().unwrap().pos - launch).length() > 150.0);
        assert!((w.positions()[0] - start).length() > 1.0);
        assert_eq!(w.is_walking(), !driver);
        let partner = w.positions()[0];
        t.press(1, button::UP);
        let w = t.p.app.driving().unwrap();
        assert!(w.wingman().is_none() && w.panes() == 2);
        let c = w.companion().unwrap();
        assert_eq!(c.which, which);
        assert!(c.person().is_none() && c.inside, "pilot must return to the cabin, driver={driver}");
        assert!((c.car.pos - parked).length() < 0.1);
        assert_eq!(w.is_walking(), !driver);
        assert!((w.positions()[0] - partner).length() < 5.0);
        assert_eq!(t.ids.map(|id| t.p.app.place_of(id)), [Some(0), Some(1)]);
        t.press(1, button::A);
        assert!(t.p.app.driving().unwrap().companion().unwrap().person().is_some());
        if !driver {
            t.wait(60); // Let the other walker come to rest before measuring the round trip.
            let at = t.p.app.driving().unwrap().positions();
            t.press(1, button::X);
            t.press(1, button::A);
            t.press(0, button::A);
            assert!(t.p.app.race().is_some());
            t.leave_game();
            assert_eq!(t.p.app.driving().unwrap().positions(), at);
        }
    }
}

#[test]
fn a_replacement_remote_can_leave_the_jet_and_then_get_out_of_the_car() {
    let mut t = Team::together([Device::Pad; 2]);
    t.press(1, button::A);
    let parked = t.p.app.driving().unwrap().companion().unwrap().car.pos;
    t.press(1, button::UP);
    t.connected[1] = false;
    t.wait(15);
    t.devices[1] = Device::Remote;
    t.ids[1] = 53;
    t.connected[1] = true;
    t.press(1, button::A);
    assert_eq!(t.p.app.place_of(53), Some(1));
    assert!(t.p.app.driving().unwrap().wingman().is_some());
    t.press(1, button::UP);
    let w = t.p.app.driving().unwrap();
    let c = w.companion().unwrap();
    assert!(w.wingman().is_none() && c.person().is_none());
    assert!((c.car.pos - parked).length() < 0.1);
    t.press(1, button::UP);
    assert!(t.p.app.driving().unwrap().companion().unwrap().person().is_some());
}

#[test]
fn either_kart_driver_can_park_for_a_game_and_get_back_in_the_same_kart() {
    use guns_app::wheels::Which;
    use guns_render::guns_life::Shape;
    for driver in 0..2 {
        let mut t = Team::together([Device::Pad; 2]);
        let host = 1 - driver;
        t.press(driver, button::A);
        for _ in 0..(5 - driver) { t.press(driver, button::Y); }
        let kart = |t: &Team| {
            let w = t.p.app.driving().unwrap();
            if driver == 0 { w.which } else { w.companion().unwrap().which }
        };
        assert_eq!(kart(&t), Which::Kart);
        t.press(host, button::X);
        t.press(host, button::A);
        let offer = Some((host, Go::AirRace));
        assert_eq!(t.p.app.driving().unwrap().invitation(), offer);
        t.press(driver, button::A);
        t.wait(60);
        let w = t.p.app.driving().unwrap();
        assert_eq!(w.invitation(), offer);
        let parked = w.positions();
        for i in 0..2 {
            let bodies = w.bodies_for(i);
            assert!(bodies.iter().any(|b| b.shape == Shape::Kart));
            assert!(!bodies.iter().any(|b| b.shape == Shape::Racer));
        }
        t.press(driver, button::A);
        assert!(t.p.app.race().is_some());
        t.leave_game();
        assert_eq!(t.p.app.driving().unwrap().positions(), parked);
        t.press(driver, button::A);
        assert_eq!(kart(&t), Which::Kart);
        let w = t.p.app.driving().unwrap();
        assert_eq!(w.is_walking(), driver == 1);
        assert_eq!(w.companion().unwrap().person().is_some(), driver == 0);
        assert!(w.bodies_for(host).iter().any(|b| b.shape == Shape::Racer));
    }
}

#[test]
fn each_controller_moves_only_its_own_walker_in_both_views() {
    use guns_render::guns_life::Shape;
    let mut team = Team::together([Device::Pad; 2]);
    let walkers = |team: &Team| {
        let world = team.p.app.driving().unwrap();
        let view = |pane| {
            let mut pair: Vec<_> = world.bodies_for(pane).into_iter()
                .filter(|body| body.shape == Shape::Explorer)
                .map(|body| (body.tint, body.at, body.pose)).collect();
            pair.sort_by_key(|(rgb, _, _)| rgb[0] > rgb[2]);
            assert_eq!(pair.len(), 2);
            assert_ne!(pair[0].0, pair[1].0);
            pair
        };
        let pair = view(0);
        assert_eq!(pair, view(1));
        pair
    };
    for seat in 0..2 {
        team.wait(80);
        let start = walkers(&team);
        let mut sticks = [[0.; 2]; 2];
        sticks[seat][1] = 1.;
        for _ in 0..105 { team.frame([0; 2], sticks); }
        let running = walkers(&team);
        let resting = 1 - seat;
        assert!((start[resting].1 - running[resting].1).length() < 0.001);
        assert_eq!(start[resting].2[0], running[resting].2[0]);
        assert_eq!(running[resting].2[1], 0.);
        assert!((running[seat].1 - start[seat].1).length() > 1.);
        assert!(running[seat].2[1] > 0.5 && running[seat].2[2] > 0.8);
        team.frame([0; 2], sticks);
        assert_ne!(running[seat].2[0], walkers(&team)[seat].2[0]);
    }
}

#[test]
fn pickup_and_rally_cameras_are_independent_after_a_shared_race() {
    use guns_app::wheels::Which;
    use guns_render::guns_life::Shape;
    let mut t = Team::together([Device::Pad; 2]);
    for seat in 0..2 { t.press(seat, button::A); }
    t.press(1, button::Y);
    let check = |t: &Team, inside: [bool; 2]| {
        let w = t.p.app.driving().unwrap();
        let guest = w.companion().unwrap();
        assert_eq!([w.which, guest.which], [Which::Truck, Which::Rally]);
        assert_eq!([w.inside, guest.inside], inside);
        assert_eq!(t.ids.map(|id| t.p.app.place_of(id)), [Some(0), Some(1)]);
        for pane in 0..2 {
            let all = w.bodies_for(pane);
            let at = |shape, seat: usize| {
                let centre = [w.car.floor(), guest.car.floor()][seat];
                all.iter().filter(|b| b.shape == shape && (b.at - centre).length() < 1.0).count()
            };
            let cab = pane == 0 && inside[0];
            assert_eq!(at(Shape::TruckCab, 0), usize::from(cab));
            assert_eq!(at(Shape::TruckInstruments, 0), usize::from(cab));
            assert_eq!(at(Shape::TruckGlass, 0), usize::from(!cab));
            assert_eq!(at(Shape::TruckFittings, 0), usize::from(!cab));
            assert_eq!(at(Shape::TruckBed, 0), 1);
            assert_eq!(at(Shape::RallyCab, 1), 1);
            let cockpit = pane == 1 && inside[1];
            assert_eq!(at(Shape::RallyGlass, 1), usize::from(!cockpit));
            assert_eq!(at(Shape::WorksBinnacle, 1), usize::from(cockpit));
            assert_eq!(all.iter().any(|b| b.shape == Shape::WorksPointer), cockpit);
            assert_eq!(all.iter().any(|b| b.shape == Shape::WorksSegment), cockpit || cab);
            assert_eq!(all.iter().filter(|b| b.shape == Shape::Needle).count(), if cab { 2 } else { 0 });
        }
    };
    let mut inside = [false; 2];
    check(&t, inside);
    for seat in [1, 0, 1, 0] {
        t.press(seat, button::R3);
        inside[seat] = !inside[seat];
        check(&t, inside);
    }
    for seat in 0..2 { t.press(seat, button::A); }
    t.wait(60);
    let parked = t.p.app.driving().unwrap().positions();
    t.press(1, button::X);
    t.press(1, button::A);
    t.press(0, button::A);
    assert!(t.p.app.race().is_some());
    t.leave_game();
    assert_eq!(t.p.app.driving().unwrap().positions(), parked);
    for seat in [1, 0] { t.press(seat, button::A); }
    check(&t, inside);
    let start = t.p.app.driving().unwrap().positions();
    for _ in 0..90 { t.drive_frame([0; 2], [[0.; 2]; 2], [0.85, 0.65]); }
    let finish = t.p.app.driving().unwrap().positions();
    for i in 0..2 { assert!((finish[i] - start[i]).length() > 0.5); }
}

#[test]
fn two_rally_drivers_can_invite_change_their_own_view_and_return_to_base() {
    for host in 0..2 {
        let mut t = Team::together([Device::Pad; 2]);
        let base = t.p.app.driving().unwrap().positions();
        for key in [button::X, button::UP, button::UP, button::UP, button::A] { t.press(host,key); }
        assert_eq!(t.p.app.driving().unwrap().invitation(), Some((host, Go::Rally)));
        t.press(1-host,button::A);
        assert_eq!(t.p.app.panes(),2);
        // Hatcher Pass is a place in Free Drive now: no game of its own, but both in the rally car before its arch.
        assert!(t.p.app.rally().is_none());
        let views = |t: &Team| { let w = t.p.app.driving().unwrap(); (w.inside, w.companion().unwrap().inside) };
        assert_eq!(views(&t), (false, false));
        {
            let w = t.p.app.driving().unwrap();
            assert_eq!((w.which, w.companion().unwrap().which), (guns_app::wheels::Which::Rally, guns_app::wheels::Which::Rally));
            assert!((w.positions()[0]-w.positions()[1]).flat().length() > 8.0, "the two cars stand on top of each other");
        }
        t.press(1,button::R3);
        assert_eq!(views(&t), (false, true), "the second driver's view changed alone");
        t.press(0,button::R3);
        assert_eq!(views(&t), (true, true), "the first driver's view changed alone");
        t.press(1,button::R3);
        t.press(0,button::R3);
        for _ in 0..120 { t.drive_frame([0;2],[[0.;2];2],[0.5,0.5]); }
        let w = t.p.app.driving().unwrap();
        assert!(w.car.speed() > 3. && w.companion().unwrap().car.speed() > 3., "both should be rolling");
        t.leave_game();
        assert_eq!(t.p.app.driving().unwrap().positions(),base);
    }
}

#[test]
fn two_rally_times_survive_the_first_finish_then_restart_together() {
    use guns_app::rally::guest::{Guest,GOOD};
    let mut t = Team::together([Device::Pad; 2]);
    // No menu leads to the rally game now: what it does with two drivers is tried by its own door.
    t.p.app.start_old_rally(&DeviceInput::default());
    let mut drivers = [GOOD,GOOD].map(|skill| Guest::new(Device::Pad,skill));
    let mut first = None;
    for frame in 0..60*300 {
        let r = t.p.app.rally().unwrap();
        let other = r.rival.as_ref().unwrap();
        if let Some(done) = &r.finish {
            if let Some(second) = &other.finish {
                assert_eq!(first,Some(done.seconds));
                assert!(second.seconds > done.seconds);
                break;
            }
            first = Some(done.seconds);
        }
        let a = if first.is_some() { DeviceInput { pressed: button::A, ..Default::default() } } else { drivers[0].input(r) };
        let b = if frame < 360 { DeviceInput::default() } else { drivers[1].input(other) };
        t.pedal_frame([a.pressed|a.buttons,b.pressed|b.buttons],[a.left,b.left],[a.triggers,b.triggers]);
    }
    let r = t.p.app.rally().unwrap();
    assert!(first.is_some() && r.rival.as_ref().unwrap().finish.is_some());
    assert!(t.p.app.career.run_of(Go::Rally).is_none());
    t.wait(3);
    t.press(0,button::A);
    let r = t.p.app.rally().unwrap();
    assert!(r.waits>0. && r.waits == r.rival.as_ref().unwrap().waits);
}

#[test]
fn two_rally_late_join_and_reconnection_preserve_the_leaders_run() {
    let mut t = Team { p: Player::with("", Device::Pad), devices: [Device::Pad;2], connected: [true,false], ids: [41,42] };
    t.p.line("explore");
    t.press(0,button::L3);
    t.p.app.start_old_rally(&DeviceInput::default());
    t.wait(360);
    let before = t.p.app.rally().unwrap().own.run.clock();
    assert!(before>0.);
    t.connected[1] = true;
    t.press(1,button::A);
    let r = t.p.app.rally().unwrap();
    assert!(r.own.run.clock()>=before && r.rival.as_ref().unwrap().waits>0.);
    t.wait(300);
    t.connected[1] = false;
    t.wait(10);
    t.connected[1] = true;
    t.press(1,button::R3);
    let r = t.p.app.rally().unwrap();
    assert!(r.rival.as_ref().unwrap().waits <= 0. && r.own.run.clock()>before);
    t.press(1,button::MENU);
    assert_eq!(t.p.app.page(), Page::Paused);
}

#[test]
fn runway_karts_show_each_drivers_braking_in_both_views() {
    use guns_render::guns_life::Shape;
    let mut t = Team::together([Device::Pad; 2]);
    for key in [button::X, button::UP, button::UP, button::A] { t.press(0,key); }
    t.press(1,button::A);
    for _ in 0..280 { t.drive_frame([0;2], [[0.;2];2], [1.;2]); }
    for braking in [Some(0), Some(1), None] {
        let pedals = [0,1].map(|i| if Some(i) == braking { [1.,0.] } else { [0.,1.] });
        for _ in 0..12 { t.pedal_frame([0;2], [[0.;2];2], pedals); }
        let race = t.p.app.driving().unwrap();
        for pane in 0..2 {
            let bodies = race.bodies_for(pane);
            let tails: Vec<_> = bodies.iter().filter(|b| b.shape == Shape::KartTail).collect();
            assert_eq!(tails.len(),2);
            for tail in tails {
                let seat = usize::from(tail.tint[0] > tail.tint[2]);
                assert_eq!(-tail.pose[2], f32::from(braking == Some(seat)), "pane {pane}, kart {seat}");
            }
        }
    }
}

#[test]
fn runway_karts_share_a_start_score_both_lanes_and_restore_the_walkers() {
    for host in 0..2 {
        let mut t = Team::together([Device::Pad; 2]);
        let base = t.p.app.driving().unwrap().positions();
        let best = t.p.app.driving().unwrap().explore.best;
        for key in [button::X, button::UP, button::UP, button::A] { t.press(host, key); }
        assert_eq!(t.p.app.driving().unwrap().invitation(), Some((host, Go::KartSprint)));
        t.press(1-host, button::A);
        let start = t.p.app.driving().unwrap().positions();
        assert!(((start[0]-start[1]).length()-4.).abs() < 0.1);
        for pane in 0..2 {
            use guns_render::guns_life::Shape;
            let bodies = t.p.app.driving().unwrap().bodies_for(pane);
            let colors = |shape| bodies.iter().filter(|b| b.shape==shape).map(|b| b.tint).collect::<Vec<_>>();
            let teams = colors(Shape::Racer);
            assert_eq!(teams.len(),2);
            assert!(teams[0][2]>teams[0][0] && teams[1][0]>teams[1][2]);
            assert_eq!(colors(Shape::KartTail),colors(Shape::Kart));
            assert_eq!(colors(Shape::KartTail).len(),2);
        }
        let mut gas = [0.72; 2];
        gas[host] = 1.;
        for _ in 0..100 { t.drive_frame([0; 2], [[0.; 2]; 2], gas); }
        assert_eq!(t.p.app.driving().unwrap().positions(), start);
        t.frame([button::UP | button::Y; 2], [[0.; 2]; 2]);
        for _ in 0..1200 {
            t.drive_frame([0; 2], [[0.; 2]; 2], gas);
            if t.p.app.driving().unwrap().sprint_times().iter().all(Option::is_some) { break; }
        }
        let w = t.p.app.driving().unwrap();
        let times = w.sprint_times();
        assert!(times.iter().all(Option::is_some), "{times:?} {start:?} {:?}", w.positions());
        assert!(times[host] < times[1-host], "{host} {times:?}");
        assert_eq!(w.explore.best, best);
        t.press(host, button::A);
        t.press(host, button::A); // withdraw
        t.press(1-host, button::A);
        assert_eq!(t.p.app.driving().unwrap().sprint_times(), times);
        t.connected[host] = false;
        t.wait(3);
        t.connected[host] = true;
        t.wait(3);
        t.press(host, button::A);
        assert_eq!(t.p.app.driving().unwrap().sprint_times(), times);
        t.press(1-host, button::A);
        assert_eq!(t.p.app.driving().unwrap().sprint_times(), [None; 2]);
        assert_eq!(t.p.app.driving().unwrap().positions(), start);
        pause_choice(&mut t, 1-host, "end");
        assert_eq!(t.p.app.driving().unwrap().positions(), base);
        assert_eq!([t.p.app.place_of(41), t.p.app.place_of(42)], [Some(0), Some(1)]);
    }
}

#[test]
fn runway_karts_pair_each_gate_once_and_start_a_fresh_team_score_on_rematch() {
    for lead in 0..2 {
        let mut t = Team::together([Device::Pad; 2]);
        let base = t.p.app.driving().unwrap().positions();
        for key in [button::X, button::UP, button::UP, button::A] { t.press(lead, key); }
        t.press(1-lead, button::A);
        for (delay, target) in [(0,3), (100,0), (24,3)] {
            let w = t.p.app.driving().unwrap();
            let start = w.positions();
            assert_eq!(w.kart_stars(), 0);
            let mut moving = 0;
            let mut stars = vec![0];
            for _ in 0..1100 {
                let mut gas = [1.;2];
                if moving < delay { gas[1-lead] = 0.; }
                t.drive_frame([0;2], [[0.;2];2], gas);
                let w = t.p.app.driving().unwrap();
                if (w.positions()[lead]-start[lead]).length() > 0.1 { moving += 1; }
                if stars.last() != Some(&w.kart_stars()) { stars.push(w.kart_stars()); }
                if w.sprint_times().iter().all(Option::is_some) { break; }
            }
            let w = t.p.app.driving().unwrap();
            assert!(w.sprint_times().iter().all(Option::is_some));
            assert_eq!(stars, (0..=target).collect::<Vec<_>>(), "lead {lead} delay {delay}");
            if delay == 24 { break; }
            t.press(lead, button::A);
            assert_eq!(t.p.app.driving().unwrap().kart_stars(),target);
            t.press(1-lead, button::A);
        }
        t.leave_game();
        assert_eq!(t.p.app.driving().unwrap().positions(), base);
        assert_eq!(t.p.app.driving().unwrap().kart_stars(), 0);
        assert_eq!(t.ids.map(|id| t.p.app.place_of(id)), [Some(0),Some(1)]);
    }
}

#[test]
fn runway_karts_recover_one_lane_without_erasing_a_finish_or_its_clock() {
    for lane in 0..2 {
        let mut t = Team::together([Device::Pad; 2]);
        for key in [button::X, button::UP, button::UP, button::A] { t.press(lane,key); }
        t.press(1-lane,button::A);
        let grid = t.p.app.driving().unwrap().positions();
        t.press(lane,button::R3);
        let distance = |t:&Team,i:usize| (t.p.app.driving().unwrap().positions()[i]-grid[i]).length();
        for _ in 0..800 {
            t.drive_frame([0;2],[[0.;2];2],[1.;2]);
            if distance(&t,lane)>85. { break; }
        }
        assert!((85.0..86.).contains(&distance(&t,lane)));
        assert_eq!(t.p.app.driving().unwrap().kart_stars(),1);
        let mut sticks = [[0.;2];2];
        sticks[lane][0] = if lane==0 { -0.8 } else { 0.8 };
        for _ in 0..90 { t.drive_frame([0;2],sticks,[1.;2]); }
        let mut gas = [1.;2];
        gas[lane] = 0.;
        for _ in 0..450 {
            t.drive_frame([0;2],[[0.;2];2],gas);
            if t.p.app.driving().unwrap().sprint_times()[1-lane].is_some() { break; }
        }
        let result = t.p.app.driving().unwrap().sprint_times();
        assert!(result[lane].is_none() && result[1-lane].is_some());
        t.frame([button::LB;2],[[0.;2];2]);
        let w = t.p.app.driving().unwrap();
        assert!((distance(&t,lane)-60.).abs()<0.1);
        assert!(distance(&t,1-lane)>199.);
        assert_eq!(w.sprint_times(),result);
        assert_eq!(w.kart_stars(),1);
        assert_eq!([w.inside,w.companion().unwrap().inside],[lane==0,lane==1]);
        for _ in 0..800 {
            t.drive_frame([0;2],[[0.;2];2],[1.;2]);
            if t.p.app.driving().unwrap().sprint_times()[lane].is_some() { break; }
        }
        let times = t.p.app.driving().unwrap().sprint_times();
        assert_eq!(times[1-lane],result[1-lane]);
        assert!(times[lane].unwrap()>times[1-lane].unwrap());
        assert_eq!(t.p.app.driving().unwrap().kart_stars(),1);
        t.leave_game();
        assert!(t.p.app.driving().unwrap().is_walking());
    }
}

#[test]
fn runway_karts_brake_one_missing_hand_and_require_a_released_replacement() {
    for lost in 0..2 {
        let other = 1-lost;
        let mut t = Team::together([Device::Pad; 2]);
        for key in [button::X, button::UP, button::UP, button::A] { t.press(lost,key); }
        t.press(other,button::A);
        let grid = t.p.app.driving().unwrap().positions();
        let distance = |t:&Team,i:usize| (t.p.app.driving().unwrap().positions()[i]-grid[i]).length();
        for _ in 0..600 {
            t.drive_frame([0;2],[[0.;2];2],[1.;2]);
            if distance(&t,lost)>30. { break; }
        }
        let release = distance(&t,lost);
        assert!((30.0..31.).contains(&release));
        t.connected[lost] = false;
        for _ in 0..300 { t.drive_frame([0;2],[[0.;2];2],[1.;2]); }
        let stopped = distance(&t,lost);
        assert!((release+1.0..release+35.0).contains(&stopped), "P{lost} coasted to {stopped}");
        assert!(distance(&t,other)>120.);
        let old = t.ids[lost];
        t.ids[lost] = 53;
        t.connected[lost] = true;
        let mut press = [0;2];
        press[lost] = button::A;
        t.drive_frame(press,[[0.;2];2],[1.;2]);
        for _ in 0..150 { t.drive_frame([0;2],[[0.;2];2],[1.;2]); }
        assert_eq!(t.p.app.place_of(53),Some(lost));
        assert_eq!(t.p.app.place_of(old),None);
        assert!((distance(&t,lost)-stopped).abs()<0.3, "held throttle escaped after replacement");
        let finish = t.p.app.driving().unwrap().sprint_times();
        assert!(finish[other].is_some() && finish[lost].is_none());
        t.wait(3);
        for _ in 0..900 { t.drive_frame([0;2],[[0.;2];2],[1.;2]); }
        let w = t.p.app.driving().unwrap();
        assert_eq!(w.sprint_times()[other],finish[other]);
        assert!(w.sprint_times()[lost].is_some());
        assert_eq!(w.kart_stars(), 0, "a coasting kart cannot earn a team star");
        let parked = w.positions();
        for _ in 0..120 { t.drive_frame([0;2],[[0.;2];2],[1.;2]); }
        let after = t.p.app.driving().unwrap().positions();
        assert_eq!((parked.len(),after.len()),(2,2));
        for (i,at) in parked.into_iter().enumerate() {
            assert!((after[i]-at).length()<0.3);
            assert!((200.0..270.).contains(&distance(&t,i)));
        }
        t.leave_game();
        assert_eq!(t.p.app.place_of(53),Some(lost));
    }
}

#[test]
fn boarding_a_car_requires_fresh_pedals_only_for_the_player_holding_them() {
    for seat in 0..2 {
        for enter in [button::A,button::LB] {
            for pedal in 0..2 {
                let mut t = Team::together([Device::Pad;2]);
                let mut feet = [[0.;2];2];
                feet[seat][pedal] = 1.;
                t.pedal_frame([enter;2],[[0.;2];2],feet);
                let w = t.p.app.driving().unwrap();
                assert!(!w.is_walking() && w.companion().unwrap().person().is_none());
                let start = w.positions();
                feet[1-seat][1] = 1.;
                for _ in 0..90 { t.pedal_frame([0;2],[[0.;2];2],feet); }
                let w = t.p.app.driving().unwrap();
                let travel = [0,1].map(|i| (w.positions()[i]-start[i]).flat().length());
                assert!(travel[seat]<0.2 && travel[1-seat]>1.,"{seat} {enter} {pedal} {travel:?}");
                assert_eq!(w.pad_hint(seat),Some("RELEASE TRIGGERS"));
                assert_eq!(w.pad_hint(1-seat),None);
                feet[seat] = [1.;2];
                t.pedal_frame([0;2],[[0.;2];2],feet);
                feet[seat][pedal] = 0.;
                t.pedal_frame([0;2],[[0.;2];2],feet);
                assert_eq!(t.p.app.driving().unwrap().pad_hint(seat),Some("RELEASE TRIGGERS"));
                t.wait(1);
                assert_eq!(t.p.app.driving().unwrap().pad_hint(seat),None);
                feet[seat] = [0.,1.];
                for _ in 0..90 { t.pedal_frame([0;2],[[0.;2];2],feet); }
                assert!((t.p.app.driving().unwrap().positions()[seat]-start[seat]).flat().length()>1.);
            }
        }
    }
}

#[test]
fn either_walker_can_catch_up_on_foot_and_still_recall_their_original_car() {
    for seat in 0..2 {
        for driver in [false,true] {
            let other = 1-seat;
            let mut t = Team::together([Device::Pad;2]);
            let cars = |t: &Team| {
                let w = t.p.app.driving().unwrap();
                [w.car.pos,w.companion().unwrap().car.pos]
            };
            let home = cars(&t);
            if driver { t.press(other,button::A); }
            let mut sticks = [[0.;2];2];
            sticks[seat] = [0.,1.];
            for _ in 0..420 { t.frame([0;2],sticks); }
            t.wait(60);
            let apart = t.p.app.driving().unwrap().positions();
            assert!((apart[0]-apart[1]).flat().length()>=15.,"{seat} {driver} {apart:?}");
            t.press(seat,button::RB);
            t.press(seat,button::X);
            t.press(other,if driver { button::DOWN } else { button::X });
            t.press(other,button::RIGHT);
            let mut both = [button::RB;2];
            if driver { both[other] = button::X; }
            t.frame(both,[[0.;2];2]);
            t.wait(6);
            assert!((t.p.app.driving().unwrap().positions()[seat]-apart[seat]).length()<0.1);
            t.press(seat,button::RB);
            let w = t.p.app.driving().unwrap();
            let here = w.positions();
            assert!((here[other]-apart[other]).length()<0.1);
            assert!((2.0..4.5).contains(&(here[0]-here[1]).flat().length()),"{seat} {driver} {here:?}");
            let camera = w.camera_for(seat,&*LAND);
            let angle = camera.att.forward().flat().angle_to((here[other]-camera.eye).flat());
            assert!((0.08..0.28).contains(&angle),"partner obscured or off screen: {angle}");
            assert!([w.is_walking(),w.companion().unwrap().person().is_some()][seat]);
            assert_eq!(cars(&t)[seat],home[seat]);
            assert_eq!(t.ids.map(|id|t.p.app.place_of(id)),[Some(0),Some(1)]);
            t.press(other,button::A);
            assert_eq!(t.p.app.driving().unwrap().invitation(),Some((other,Go::Tow)));
            t.press(seat,button::B);
            t.press(seat,button::LB);
            assert!((t.p.app.driving().unwrap().positions()[seat]-home[seat]).length()<0.5);
        }
    }
}

#[test]
fn either_parked_driver_can_catch_up_without_moving_the_other_car_or_closing_its_list() {
    for seat in 0..2 {
        let mut t = Team::together([Device::Pad; 2]);
        for i in 0..2 { t.press(i,button::A); }
        t.press(1,button::Y);
        for i in 0..2 { t.press(i,button::R3); }
        for _ in 0..240 { t.drive_frame([0;2],[[0.;2];2],[0.85,0.]); }
        for _ in 0..210 { t.pedal_frame([0;2],[[0.;2];2],[[1.;2];2]); }
        t.wait(20);
        let old = t.p.app.driving().unwrap().positions();
        assert!((old[0]-old[1]).flat().length()>15.,"{old:?}");
        for i in 0..2 { t.press(i,button::DOWN); }
        t.press(1-seat,button::RIGHT);
        t.frame([button::X;2],[[0.;2];2]);
        t.wait(8);
        for (p,q) in t.p.app.driving().unwrap().positions().iter().zip(&old) { assert!((*p-*q).length()<0.5); }
        let mut keys = [0;2];
        keys[seat] = button::X;
        let mut gas = [0.;2];
        gas[seat] = 1.;
        t.drive_frame(keys,[[0.;2];2],gas);
        for _ in 0..75 { t.drive_frame([0;2],[[0.;2];2],gas); }
        let w = t.p.app.driving().unwrap();
        let new = w.positions();
        let distance = (new[0]-new[1]).flat().length();
        assert!((6.0..14.5).contains(&distance),"{seat}: {old:?} -> {new:?}");
        assert!((new[1-seat]-old[1-seat]).length()<0.5);
        assert!(w.inside && w.companion().unwrap().inside);
        assert_eq!(w.pad_hint(seat),Some("RELEASE TRIGGERS"));
        assert_eq!(t.ids.map(|id|t.p.app.place_of(id)),[Some(0),Some(1)]);
        t.wait(5);
        t.press(1-seat,button::A);
        assert_eq!(t.p.app.driving().unwrap().invitation(),Some((1-seat,Go::Tow)));
    }
}

#[test]
fn distant_walkers_can_return_to_their_own_cars_without_pulling_a_partner_out_of_games() {
    for first in 0..2 {
        let mut t = Team::together([Device::Pad;2]);
        let cars = |t: &Team| {
            let w = t.p.app.driving().unwrap();
            [w.car.pos,w.companion().unwrap().car.pos]
        };
        let grid = cars(&t);
        for _ in 0..165 { t.frame([0;2],[[0.,1.];2]); }
        t.wait(30);
        let far = t.p.app.driving().unwrap().positions();
        for i in 0..2 { assert!((far[i]-grid[i]).length()>5.); }
        t.press(1-first,button::X);
        t.press(1-first,button::LB);
        t.press(first,button::LB);
        let w = t.p.app.driving().unwrap();
        assert_eq!([w.is_walking(),w.companion().unwrap().person().is_some()],[first!=0,first!=1]);
        assert!((w.positions()[1-first]-far[1-first]).length()<0.1);
        assert!((w.positions()[first]-grid[first]).length()<1.);
        t.press(1-first,button::B);
        t.press(1-first,button::LB);
        let w = t.p.app.driving().unwrap();
        assert!(!w.is_walking() && w.companion().unwrap().person().is_none());
        for _ in 0..120 { t.drive_frame([0;2],[[0.;2];2],[1.;2]); }
        for (i,p) in cars(&t).into_iter().enumerate() { assert!((p-grid[i]).length()>2.); }
    }
}

#[test]
fn a_walker_and_a_parked_buggy_can_each_catch_up_on_the_pass() {
    let mut t = Team::together([Device::Pad;2]);
    t.press(0,button::Y);
    t.press(0,button::A);
    t.press(1,button::A);
    for _ in 0..155 { t.drive_frame([0;2],[[0.;2];2],[0.95,0.]); }
    for _ in 0..160 { t.frame([button::RB;2],[[0.;2];2]); }
    let w = t.p.app.driving().unwrap();
    assert!(w.road_lead().is_some_and(|m|m>=25));
    let before = w.positions();
    let routes = w.road_distances();
    t.press(1,button::A);
    t.press(1,button::X);
    t.press(1,button::RB);
    let w = t.p.app.driving().unwrap();
    let guest = w.companion().unwrap();
    assert!((guest.person().unwrap().pos-before[0]).flat().length()<5.);
    assert!((guest.car.pos-before[1]).flat().length()<0.2);
    assert_eq!(w.road_distances()[1],routes[1]);
    t.press(1,button::LB);
    assert!((t.p.app.driving().unwrap().positions()[1]-before[1]).flat().length()<0.2);
    t.press(1,button::R3);
    t.press(1,button::DOWN);
    t.drive_frame([0,button::X],[[0.;2];2],[0.,1.]);
    for _ in 0..60 { t.drive_frame([0;2],[[0.;2];2],[0.,1.]); }
    let w = t.p.app.driving().unwrap();
    assert_eq!(w.pad_hint(1),Some("RELEASE TRIGGERS"));
    assert!(w.companion().unwrap().inside);
    assert!((w.positions()[0]-before[0]).flat().length()<0.3);
    let gap = (w.positions()[1]-w.positions()[0]).flat().length();
    assert!((8.5..18.5).contains(&gap),"gap {gap}");
    let [Some(a),Some(b)] = w.road_distances() else { panic!("lost route") };
    assert!(a<b && b<routes[1].unwrap());
    assert_eq!(w.pass_arrivals(),Some([false;2]));
    assert_eq!(t.ids.map(|id|t.p.app.place_of(id)),[Some(0),Some(1)]);
}

#[test]
fn turning_around_on_hatcher_pass_keeps_the_original_return_to_base() {
    use guns_app::course::{self,Course};
    use guns_core::math::{atan2,wrap_pi};
    let mut line = Course::lay(&course::find("hatcher-pass").unwrap(),&*LAND).unwrap().line;
    let mut t = Team::together([Device::Pad;2]);
    let base = t.p.app.driving().unwrap().positions();
    t.press(0,button::Y);
    t.press(0,button::A);
    t.press(1,button::A);
    for host in [1,0] {
        // Follow the entire surveyed road using just two sticks and four triggers.
        // Aim six metres ahead, and let the second driver ease off to keep a gap.
        let mut along = [16.,4.];
        for _ in 0..42000 {
            let w = t.p.app.driving().unwrap();
            let cars = [&w.car,&w.companion().unwrap().car];
            let arrivals = w.pass_arrivals().unwrap();
            if arrivals == [true;2] { break }
            let mut sticks = [[0.;2];2];
            let mut pedals = [[0.;2];2];
            for (i,c) in cars.into_iter().enumerate() {
                let (m,off) = line.nearest([c.pos.x,c.pos.z],along[i],24.);
                along[i] = m;
                assert!(off.abs()<7., "left the road at {along:?}, offset {off}");
                if arrivals[i] { pedals[i]=[1.;2]; continue }
                let [x,z] = line.at(m+6.).0;
                let err = wrap_pi(atan2(x-c.pos.x,z-c.pos.z)-c.att.forward().heading());
                let steer = (err*2.1).clamp(-1.,1.);
                sticks[i][0] = (steer.signum()*(0.1+0.9*steer.abs().sqrt())) as f32;
                let target = if i==1 && !arrivals[0] { (8.+0.25*(along[0]-m-15.)).clamp(4.,9.) } else { 8. };
                let go = ((target-c.speed())*0.38).clamp(-0.7,1.) as f32;
                pedals[i] = [(-go).max(0.),go.max(0.)];
            }
            t.pedal_frame([0;2],sticks,pedals);
        }
        assert_eq!(t.p.app.driving().unwrap().pass_arrivals(),Some([true;2]));
        assert!(along.iter().all(|&m| m>line.length()-30.));
        for _ in 0..540 { t.frame([button::RB;2],[[0.;2];2]); }
        assert_eq!(t.p.app.driving().unwrap().pass_arrivals(),None);
        let ask = |t: &mut Team| {
            t.press(host,button::DOWN);
            t.press(host,button::A);
            assert_eq!(t.p.app.driving().unwrap().invitation(),Some((host,Go::Drive)));
        };
        ask(&mut t);
        t.press(1-host,button::B);
        assert_eq!(t.p.app.driving().unwrap().invitation(),None);
        ask(&mut t);
        t.press(1-host,button::DOWN);
        let w = t.p.app.driving().unwrap();
        assert_eq!(w.pass_arrivals(),Some([false;2]));
        assert!(w.road_distances().iter().all(|m|m.is_some_and(|x|x>1000.)));
        line.points.reverse();
        let start = w.positions();
        for (i,metres) in [16.,4.].into_iter().enumerate() {
            let (at,_) = line.at(metres);
            assert!((start[i]-guns_core::v3(at[0],0.,at[1])).flat().length()<0.5);
        }
        assert_eq!(t.ids.map(|id|t.p.app.place_of(id)),[Some(0),Some(1)]);
    }
    t.leave_game();
    assert_eq!(t.p.app.driving().unwrap().positions(),base);
}

#[test]
fn a_flyover_keeps_both_pass_routes_and_the_parked_buggy() {
    for (pilot,key,duration) in [(1,button::UP,100),(0,button::B,65),(0,button::B,100),(1,button::B,100)] {
        let driver = 1-pilot;
        let mut t = Team::together([Device::Pad;2]);
        t.press(0,button::Y);
        t.press(0,button::A);
        t.press(1,button::A);
        t.wait(30);
        t.press(pilot,button::R3);
        let w = t.p.app.driving().unwrap();
        let parked = w.positions()[pilot];
        let routes = w.road_distances();
        assert!(routes.iter().all(Option::is_some));
        t.press(pilot,key);
        let w = t.p.app.driving().unwrap();
        assert_eq!(w.pilot_seat(),Some(pilot));
        assert_eq!(w.pass_arrivals(),Some([false;2]));
        let mut gas = [0.;2];
        gas[driver] = 0.8;
        for tick in 0..duration {
            let mut press = [0;2];
            if tick==60 { press[driver] = if driver==1 { button::UP } else { button::B }; }
            t.drive_frame(press,[[0.;2];2],gas);
        }
        let w = t.p.app.driving().unwrap();
        assert_eq!(w.pilot_seat(),Some(pilot));
        let now = w.road_distances();
        assert_eq!(now[pilot],routes[pilot]);
        assert!(now[driver].unwrap()<routes[driver].unwrap()-1.,"{pilot} {routes:?} {now:?}");
        let mut land = [0;2];
        land[pilot] = button::UP;
        t.frame(land,[[0.;2];2]);
        let w = t.p.app.driving().unwrap();
        assert!(w.wingman().is_none() && w.panes()==2);
        assert!((w.positions()[pilot]-parked).flat().length()<0.5,"pilot {pilot} from {parked:?} to {:?}",w.positions());
        assert!([w.inside,w.companion().unwrap().inside][pilot]);
        assert_eq!(w.pass_arrivals(),Some([false;2]));
        assert!(w.road_distances().iter().all(Option::is_some));
        let approach = [&w.car,&w.companion().unwrap().car][driver].speed();
        t.wait(12);
        let w = t.p.app.driving().unwrap();
        let cars = [&w.car,&w.companion().unwrap().car];
        assert_eq!(cars[pilot].push,0.);
        if pilot == 0 && duration == 100 {
            // P2 catches P1 just after landing. Both buggies share the impact.
            assert!(cars[pilot].speed() > 1.);
            assert!(cars[driver].speed() < approach * 0.8);
        } else {
            assert!((w.positions()[pilot]-parked).flat().length() < 0.05);
        }
    }
}

#[test]
fn either_walker_can_stop_on_the_pass_while_the_other_follows_their_route() {
    for walker in 0..2 {
        let driver = 1-walker;
        let mut t = Team::together([Device::Pad;2]);
        let base = t.p.app.driving().unwrap().positions();
        t.press(walker,button::Y);
        t.press(walker,button::A);
        t.press(driver,button::A);
        let route = |t:&Team| t.p.app.driving().unwrap().road_distances();
        let start = route(&t);
        assert!(start.iter().all(|d|d.is_some_and(|m|m>1000.)));
        t.press(walker,button::A);
        let w = t.p.app.driving().unwrap();
        assert_eq!([w.is_walking(),w.companion().unwrap().person().is_some()],[walker==0,walker==1]);
        assert_eq!(route(&t)[walker],start[walker]);
        t.press(walker,button::UP);
        assert_eq!(t.p.app.driving().unwrap().explore.map_view,guns_app::wheels::explore::MapView::Mini);
        let mut gas = [0.;2];
        gas[driver] = 0.75;
        for _ in 0..112 { t.drive_frame([0;2],[[0.;2];2],gas); }
        let after = route(&t);
        assert_eq!(after[walker],start[walker]);
        assert!(after[driver].unwrap()<start[driver].unwrap()-1., "{start:?} to {after:?}");
        t.press(walker,button::LB);
        assert!(route(&t).iter().all(Option::is_some));
        t.leave_game();
        assert_eq!(t.p.app.driving().unwrap().positions(),base);
    }
}

#[test]
fn a_matching_return_keeps_its_driver_even_when_a_spare_claims_first() {
    for reverse in [true,false] {
        for matched in 0..2 {
            let spare = 1-matched;
            let mut t = Team::together([Device::Pad;2]);
            for i in 0..2 { t.press(i,button::A); }
            t.connected = [false;2];
            t.wait(12);
            let parked = t.p.app.driving().unwrap().positions();
            let poll = |t: &mut Team, press: Option<usize>, gas: [f32;2]| {
                let mut hands = [0,1].map(|i| {
                    let key = if press == Some(i) { button::A } else { 0 };
                    let input = DeviceInput { device:Device::Pad as u32, pads:2, buttons:key,
                        pressed:key, triggers:[0.,gas[i]], ..Default::default() };
                    guns_core::Held { id:51+i as u32, model:if i == matched {3+i as u32} else {99}, input }
                });
                if reverse { hands.reverse(); }
                t.p.time += 1./60.;
                t.p.app.advance_all(t.p.time,&hands);
            };
            poll(&mut t,Some(spare),[1.;2]);
            assert_eq!([51,52].map(|id|t.p.app.place_of(id)),[Some(0),Some(1)]);
            for _ in 0..45 { poll(&mut t,None,[1.;2]); }
            let w = t.p.app.driving().unwrap();
            assert!(!w.is_walking() && w.companion().unwrap().person().is_none());
            for (i,at) in parked.iter().enumerate() {
                assert_eq!(w.pad_hint(i),Some("RELEASE CONTROLS"));
                assert!((w.positions()[i]-*at).flat().length()<0.2);
            }
            assert_eq!(t.p.app.page(),Page::Paused);
            let mut pedals = [1.;2];
            pedals[matched] = 0.;
            for _ in 0..5 { poll(&mut t,None,pedals); }
            poll(&mut t,Some(matched),pedals);
            for _ in 0..5 { poll(&mut t,None,pedals); }
            assert_eq!(t.p.app.page(),Page::Flying);
            for _ in 0..90 { poll(&mut t,None,[1.;2]); }
            let w = t.p.app.driving().unwrap();
            assert!((w.positions()[matched]-parked[matched]).flat().length()>1., "P{} could not drive after resuming",matched+1);
            assert!((w.positions()[spare]-parked[spare]).flat().length()<0.2);
            assert_eq!(w.pad_hint(spare),Some("RELEASE CONTROLS"));
        }
    }
}

#[test]
fn a_fast_reconnect_requires_neutral_only_on_the_returning_driver() {
    for seat in 0..2 {
        for pedal in [[0., 1.], [1., 0.]] {
            let mut t = Team::together([Device::Pad; 2]);
            for i in 0..2 { t.press(i, button::A); }
            let start = t.p.app.driving().unwrap().positions();
            t.p.app.controller_returned(t.ids[seat]);
            let mut pedals = [[0., 1.]; 2];
            pedals[seat] = pedal;
            for _ in 0..90 { t.pedal_frame([0; 2], [[0.; 2]; 2], pedals); }
            let w = t.p.app.driving().unwrap();
            assert_eq!(w.pad_hint(seat), Some("RELEASE CONTROLS"));
            assert_eq!(w.pad_hint(1-seat), None);
            assert!((w.positions()[seat]-start[seat]).flat().length() < 0.3);
            assert!((w.positions()[1-seat]-start[1-seat]).flat().length() > 1.);
            assert_eq!(t.p.app.place_of(t.ids[seat]), Some(seat));
            t.wait(1);
            for _ in 0..90 { t.drive_frame([0; 2], [[0.; 2]; 2], [1.; 2]); }
            let w = t.p.app.driving().unwrap();
            assert_eq!(w.pad_hint(seat), None);
            assert!((w.positions()[seat]-start[seat]).flat().length() > 1.);
        }
    }
}

#[test]
fn returning_pad_cannot_move_a_walker_or_drive_until_released() {
    for lost in 0..2 {
        for drive in [false, true] {
            let mut t = Team::together([Device::Pad; 2]);
            let other = 1 - lost;
            if drive { t.press(lost, button::A); }
            t.connected[lost] = false;
            t.wait(12);
            let start = t.p.app.driving().unwrap().positions();
            t.ids[lost] = 54;
            t.connected[lost] = true;
            let mut claim = [0; 2];
            claim[lost] = button::A;
            let mut gas = [0.; 2];
            gas[lost] = 1.;
            let mut sticks = [[0., -1.]; 2];
            sticks[lost] = [0., 1.];
            for frame in 0..90 {
                t.drive_frame(if frame == 0 { claim } else { [0; 2] }, sticks, gas);
            }
            let w = t.p.app.driving().unwrap();
            assert_eq!(t.p.app.place_of(54), Some(lost));
            let after = w.positions();
            assert!((after[lost]-start[lost]).length() < 0.3, "stale movement on P{} drive={drive}",lost+1);
            assert!((after[other]-start[other]).length() > 1.);
            assert_eq!(w.invitation(), None);
            t.wait(3);
            for _ in 0..90 { t.drive_frame([0; 2], sticks, gas); }
            let resumed = t.p.app.driving().unwrap().positions();
            assert!((resumed[lost]-after[lost]).length() > 1.);
        }
    }
}

#[test]
fn moving_car_brakes_on_pad_loss_even_when_partner_is_on_foot() {
    for driver in 0..2 {
        let mut t = Team::together([Device::Pad; 2]);
        t.press(driver, button::A);
        let speed = |t: &Team| {
            let w = t.p.app.driving().unwrap();
            if driver == 0 { w.car.speed().abs() } else { w.companion().unwrap().car.speed().abs() }
        };
        let mut gas = [0.; 2];
        gas[driver] = 1.;
        for _ in 0..80 { t.drive_frame([0; 2], [[0.; 2]; 2], gas); }
        assert!(speed(&t) > 2.);
        t.connected[driver] = false;
        t.wait(150);
        let w = t.p.app.driving().unwrap();
        assert_eq!(w.pad_hint(driver), Some("RECONNECT OR PRESS A ON A SPARE"));
        assert_eq!(w.pad_hint(1-driver), None);
        assert!(speed(&t) < 0.3, "P{} still moving at {}", driver+1, speed(&t));
        let stopped = w.positions()[driver];
        t.connected[driver] = true;
        for _ in 0..40 { t.drive_frame([0; 2], [[0.; 2]; 2], gas); }
        let w = t.p.app.driving().unwrap();
        assert_eq!(w.pad_hint(driver), Some("RELEASE CONTROLS"));
        assert!((w.positions()[driver]-stopped).length() < 0.3);
        t.wait(3);
        assert_eq!(t.p.app.driving().unwrap().pad_hint(driver), None);
    }
}

#[test]
fn a_held_replacement_cannot_take_the_pause_menu_or_move_either_return() {
    for lost in 0..2 {
        let other = 1 - lost;
        let mut t = Team::together([Device::Pad; 2]);
        t.p.app.set_far(true);
        let base = t.p.app.driving().unwrap().positions();
        t.press(0, button::Y);
        t.press(0, button::A);
        t.press(1, button::A);
        for who in 0..2 { t.press(who, button::A); }
        let pass = t.p.app.driving().unwrap().positions();
        for _ in 0..4 { t.press(other, button::X); }
        t.press(other, button::A);
        t.press(lost, button::A);
        assert!(t.p.app.space().is_some());
        t.connected[lost] = false;
        t.wait(6);
        t.ids[lost] = 55;
        t.connected[lost] = true;
        let mut sticks = [[0.; 2]; 2];
        sticks[lost] = [0., 1.];
        let mut claim = [0; 2];
        claim[lost] = button::A;
        t.frame(claim, sticks);
        let press = |t: &mut Team, key| {
            let mut buttons = [0; 2];
            buttons[other] = key;
            t.frame(buttons, sticks);
            for _ in 0..12 { t.frame([0; 2], sticks); }
        };
        for expected in [pass, base] {
            press(&mut t, button::MENU);
            assert_eq!(t.p.app.page(), Page::Paused);
            for step in t.p.app.way("end") {
                press(&mut t, if step.is_choose() { button::A } else { step.button() });
            }
            assert_eq!(t.p.app.page(), Page::Flying);
            for _ in 0..60 { t.frame([0; 2], sticks); }
            let w = t.p.app.driving().unwrap();
            assert_eq!(w.pad_hint(lost), Some("RELEASE CONTROLS"));
            assert_eq!(w.pad_hint(other), None);
            assert_eq!(w.positions(), expected);
            assert_eq!(t.p.app.place_of(55), Some(lost));
        }
        t.wait(5);
        let start = t.p.app.driving().unwrap().positions();
        for _ in 0..60 { t.frame([0; 2], sticks); }
        let w = t.p.app.driving().unwrap();
        assert_eq!(w.pad_hint(lost), None);
        assert!((w.positions()[lost] - start[lost]).length() > 1.);
    }
}

#[test]
fn either_parked_driver_can_invite_and_return_without_getting_out() {
    for host in 0..2 {
        let mut team = Team::together([Device::Pad; 2]);
        for seat in 0..2 { team.press(seat, button::A); }
        let at = team.p.app.driving().unwrap().positions();
        // Up must stay in the list, away from the planner and jet.
        for key in [button::DOWN, button::UP, button::DOWN, button::DOWN, button::A] {
            team.press(host, key);
        }
        assert_eq!(team.p.app.driving().unwrap().invitation(), Some((host, Go::Tow)));
        team.press(1-host, button::DOWN);
        assert!(team.p.app.towing().is_some());
        team.leave_game();
        let w = team.p.app.driving().unwrap();
        assert!(!w.is_walking() && w.companion().unwrap().person().is_none());
        assert_eq!(w.invitation(), None);
        for (p, q) in w.positions().into_iter().zip(at) { assert!((p-q).length() < 0.5); }
    }
}

#[test]
fn closing_games_with_a_held_pedal_only_brakes_the_parked_browser() {
    for host in 0..2 {
        for (ask, cancel) in [(false, host), (true, host), (true, 1-host)] {
            let mut t = Team::together([Device::Pad; 2]);
            for seat in 0..2 { t.press(seat, button::A); }
            t.press(host, button::DOWN);
            if ask { t.press(host, button::A); }
            let at = t.p.app.driving().unwrap().positions();
            let mut press = [0; 2];
            press[cancel] = button::B;
            t.drive_frame(press, [[0.; 2]; 2], [1.; 2]);
            for _ in 0..80 { t.drive_frame([0; 2], [[0.; 2]; 2], [1.; 2]); }
            let w = t.p.app.driving().unwrap();
            let travel = [0,1].map(|i| (w.positions()[i]-at[i]).length());
            assert!(w.invitation().is_none() && w.wingman().is_none());
            assert!(travel[host]<0.5 && travel[1-host]>1., "host={host} ask={ask} cancel={cancel} travel={travel:?}");
            assert_eq!(w.pad_hint(host), Some("RELEASE TRIGGERS"));
            assert_eq!(w.pad_hint(1-host), None);
            t.wait(3);
            assert_eq!(t.p.app.driving().unwrap().pad_hint(host), None);
            for _ in 0..80 { t.drive_frame([0; 2], [[0.; 2]; 2], [1.; 2]); }
            assert!((t.p.app.driving().unwrap().positions()[host]-at[host]).length()>1.);
        }
    }
}

#[test]
fn releasing_a_brake_after_games_preserves_the_other_players_selection() {
    for host in 0..2 {
        let mut t = Team::together([Device::Pad; 2]);
        for seat in 0..2 {
            t.press(seat, button::A);
            t.press(seat, button::DOWN);
        }
        t.press(1-host, button::RIGHT);
        let mut pedals = [[0.; 2]; 2];
        pedals[host] = [1., 0.];
        let mut cancel = [0; 2];
        cancel[host] = button::B;
        t.pedal_frame(cancel, [[0.; 2]; 2], pedals);
        for _ in 0..40 { t.pedal_frame([0; 2], [[0.; 2]; 2], pedals); }
        assert_eq!(t.p.app.driving().unwrap().pad_hint(host), Some("RELEASE TRIGGERS"));
        t.wait(3);
        t.press(1-host, button::A);
        assert_eq!(t.p.app.driving().unwrap().invitation(), Some((1-host, Go::Tow)));
    }
}

#[test]
fn a_remote_driver_can_join_without_leaving_or_recovering_the_car() {
    for driver in 0..2 {
        let host = 1-driver;
        let mut devices = [Device::Pad; 2];
        devices[driver] = Device::Remote;
        let mut t = Team::together(devices);
        t.press(driver,button::A);
        t.press(driver,button::X); // Play stops automatic driving.
        let parked = t.p.app.driving().unwrap().positions();
        let offer = Some((host,Go::Drive));
        let both = |ask| {
            let mut keys = [button::DOWN; 2];
            keys[host] = ask;
            keys
        };
        let check = |t: &Team, expected| {
            let w = t.p.app.driving().unwrap();
            assert_eq!(w.invitation(),expected);
            assert_eq!(w.pass_arrivals(),None);
            assert_eq!(w.is_walking(),driver != 0);
            assert_eq!(w.companion().unwrap().person().is_some(),driver != 1);
            assert!((w.positions()[driver]-parked[driver]).flat().length() < 0.3);
        };
        t.press(host,button::Y);
        t.frame(both(button::A),[[0.;2];2]); // Down cannot answer an unseen offer.
        t.wait(6);
        check(&t,offer);
        t.frame(both(button::B),[[0.;2];2]); // The host withdrew on the reply frame.
        t.wait(6);
        check(&t,None);
        t.press(host,button::Y);
        t.press(host,button::A);
        check(&t,offer);
        // A left turn already held when the car stops is not a fresh reply.
        let held = [0, 1].map(|i| {
            let input = DeviceInput {
                device: devices[i] as u32, pads: 1,
                buttons: if i == driver { button::LEFT } else { 0 },
                touching: if i == driver { guns_app::remote::TURNED } else { 0 },
                ..Default::default()
            };
            guns_core::Held { id: t.ids[i], model: 3+i as u32, input }
        });
        t.p.time += 1. / 60.;
        t.p.app.advance_all(t.p.time, &held);
        check(&t,offer);
        t.wait(3);
        for press in [button::LEFT, button::LEFT | button::DOWN, button::LEFT | button::UP] {
            t.press(driver,press);
            check(&t,None);
            t.press(host,button::Y);
            t.press(host,button::A);
            check(&t,offer);
        }
        t.press(driver,button::DOWN);
        let w = t.p.app.driving().unwrap();
        assert_eq!(w.pass_arrivals(),Some([false;2]));
        assert_eq!([41,42].map(|id| t.p.app.place_of(id)),[Some(0),Some(1)]);
        t.leave_game();
        check(&t,None);
    }
}

#[test]
fn remote_brake_stays_stopped_through_an_invitation_and_withdrawal() {
    for driver in 0..2 {
        let host = 1-driver;
        let mut devices = [Device::Pad; 2];
        devices[driver] = Device::Remote;
        let mut t = Team::together(devices);
        t.press(driver, button::A);
        t.wait(110);
        t.press(host, button::Y);
        t.press(host, button::A);
        let speed = |t: &Team| {
            let w = t.p.app.driving().unwrap();
            if driver == 0 { w.car.speed() } else { w.companion().unwrap().car.speed() }
        };
        assert!(speed(&t) > 1., "remote never drove");
        let offer = Some((host, Go::Drive));
        assert_eq!(t.p.app.driving().unwrap().invitation(), offer);
        let mut early = [0; 2];
        early[driver] = button::LEFT;
        let mut steering = [[0.; 2]; 2];
        steering[driver] = [-1., 0.];
        t.frame(early, steering);
        assert_eq!(t.p.app.driving().unwrap().invitation(), offer);
        early[driver] = button::DOWN;
        let start = t.p.app.driving().unwrap().positions()[driver];
        t.frame(early, [[0.; 2]; 2]);
        let w = t.p.app.driving().unwrap();
        assert_eq!(w.invitation(), offer);
        assert!((w.positions()[driver]-start).flat().length() < 1.);
        assert!(speed(&t) > 1.);
        let mut stopped = None;
        for tick in 0..300 {
            let held = [0, 1].map(|i| {
                let buttons = if i == driver { button::PLAY_PAUSE } else if tick == 180 { button::B } else { 0 };
                let input = DeviceInput {
                    device: devices[i] as u32, pads: 1, buttons,
                    pressed: if i == host || tick == 0 { buttons } else { 0 },
                    touching: if i == driver { guns_app::remote::TURNED } else { 0 },
                    ..Default::default()
                };
                guns_core::Held { id: t.ids[i], model: 3+i as u32, input }
            });
            t.p.time += 1. / 60.;
            t.p.app.advance_all(t.p.time, &held);
            let w = t.p.app.driving().unwrap();
            assert_eq!(w.invitation(), if tick < 180 { offer } else { None });
            if tick == 120 { stopped = Some(w.positions()[driver]); }
            if let Some(at) = stopped {
                assert!(speed(&t).abs() < 0.25, "P{} still holding Play at {tick}: {}", driver+1, speed(&t));
                assert!((w.positions()[driver]-at).flat().length() < 0.2);
            }
        }
        t.wait(8);
        assert!(speed(&t).abs() < 0.25);
        t.press(driver, button::A);
        t.wait(60);
        assert!(speed(&t) > 1., "fresh centre click should drive away");
    }
}

#[test]
fn an_invited_driver_can_hold_the_brake_until_ready_to_join() {
    for driver in 0..2 {
        for reverse in [false,true] {
            let host = 1-driver;
            let mut t = Team::together([Device::Pad;2]);
            t.press(driver,button::A);
            t.wait(50);
            let speed = |t:&Team| {
                let w = t.p.app.driving().unwrap();
                if driver == 0 { w.car.speed() } else { w.companion().unwrap().car.speed() }
            };
            let mut feet = [[0.;2];2];
            feet[driver][usize::from(!reverse)] = 1.;
            for tick in 0..90 {
                let mut press = [0;2];
                press[host] = match tick { 55 => button::Y, 75 => button::A, _ => 0 };
                t.pedal_frame(press,[[0.;2];2],feet);
            }
            let offer = Some((host,Go::Drive));
            assert_eq!(t.p.app.driving().unwrap().invitation(),offer);
            let sign = if reverse { -1. } else { 1. };
            assert!(speed(&t)*sign > 1., "P{driver} approach {}", speed(&t));
            feet[driver].reverse();
            for _ in 0..180 { t.pedal_frame([0;2],[[0.;2];2],feet); }
            let parked = t.p.app.driving().unwrap().positions()[driver];
            assert!(speed(&t).abs()<0.25,"P{driver} reverse={reverse} speed={}",speed(&t));
            for _ in 0..120 { t.pedal_frame([0;2],[[0.;2];2],feet); }
            let w = t.p.app.driving().unwrap();
            assert!((w.positions()[driver]-parked).flat().length()<0.2);
            assert_eq!(w.invitation(),offer);
            let mut join = [0;2];
            join[driver] = button::DOWN;
            t.pedal_frame(join,[[0.;2];2],feet);
            let w = t.p.app.driving().unwrap();
            assert_eq!(w.pass_arrivals(),Some([false;2]));
            let start = w.positions()[driver];
            for _ in 0..90 { t.pedal_frame([0;2],[[0.;2];2],feet); }
            assert!((t.p.app.driving().unwrap().positions()[driver]-start).flat().length()<0.2);
            t.wait(5);
            t.leave_game();
            assert!((t.p.app.driving().unwrap().positions()[driver]-parked).flat().length()<0.3);
        }
    }
}

#[test]
fn games_brakes_only_the_browser_and_moving_down_cannot_accept() {
    for host in 0..2 {
        let guest = 1-host;
        let mut team = Team::together([Device::Pad; 2]);
        for seat in 0..2 { team.press(seat, button::A); }
        let at = team.p.app.driving().unwrap().positions();
        team.press(host, button::DOWN);
        for tick in 0..72 {
            let mut buttons = [0; 2];
            if tick == 36 { buttons[host] = button::A; }
            if tick == 68 { buttons[guest] = button::DOWN; }
            team.drive_frame(buttons, [[0.; 2]; 2], [0.8; 2]);
        }
        let w = team.p.app.driving().unwrap();
        assert_eq!(w.invitation(), Some((host, Go::AirRace)));
        assert!((w.positions()[host]-at[host]).length() < 0.5);
        assert!((w.positions()[guest]-at[guest]).length() > 1.);
        team.press(guest, button::B);
        assert_eq!(team.p.app.driving().unwrap().invitation(), None);
        team.press(host, button::DOWN);
        team.press(host, button::B);
        team.press(host, button::A);
        let w = team.p.app.driving().unwrap();
        assert_eq!(w.is_walking(), host == 0);
        assert_eq!(w.companion().unwrap().person().is_some(), host == 1);
    }
}

#[test]
fn pickup_and_rally_steer_independently_from_their_own_cabins_after_towing() {
    use guns_render::guns_life::Shape;
    let mut team = Team::together([Device::Pad; 2]);
    for seat in 0..2 { team.press(seat, button::A); }
    team.press(1, button::Y);
    for seat in 0..2 { team.press(seat, button::R3); }
    for key in [button::DOWN, button::DOWN, button::A] { team.press(0, key); }
    team.press(1, button::DOWN);
    assert!(team.p.app.towing().is_some());
    team.leave_game();
    for dir in [-1., 1.] {
        for _ in 0..90 { team.frame([0; 2], [[dir, 0.], [-dir, 0.]]); }
        let w = team.p.app.driving().unwrap();
        let c = w.companion().unwrap();
        assert!(w.inside && c.inside);
        assert_eq!(team.ids.map(|id| team.p.app.place_of(id)), [Some(0), Some(1)]);
        assert!(w.car.steer * f64::from(dir) > 0.1 && c.car.steer * f64::from(dir) < -0.1);
        let views = [w.bodies_for(0), w.bodies_for(1)];
        for (pane, parts) in views.iter().enumerate() {
            let count = |shape| parts.iter().filter(|b| b.shape == shape).count();
            assert_eq!(count(Shape::PickupDriver), pane);
            assert_eq!(count(Shape::Racer), 1-pane);
            assert_eq!(count(Shape::RaceSleeve), 2);
            assert_eq!(count(Shape::RaceCuff), 4);
            let rim = parts.iter().find(|b| b.shape == Shape::HandWheel && (b.at-w.car.floor()).length() < 1.6).unwrap();
            for (side, shape) in [(-1., Shape::LeftGlove), (1., Shape::RightGlove)] {
                assert_eq!(count(shape), 2);
                let glove = parts.iter().find(|b| b.shape == shape && (b.at-rim.at).length() < 0.25).unwrap();
                assert!((glove.at - rim.at - glove.turn.right() * (side * 0.19)).length() < 1e-5);
                assert!(glove.turn.right().dot(w.car.att.right()) > 0.4);
                assert!(views[1-pane].iter().any(|b| b.shape == shape && b.at == glove.at));
            }
        }
    }
}

#[test]
fn a_distant_walker_and_a_driver_can_share_the_ramp_then_resume_separately() {
    use guns_app::back::Stage;
    for driver in 0..2 {
        let walker = 1-driver;
        let mut team = Team::together([Device::Pad; 2]);
        team.press(driver, button::A);
        let mut sticks = [[0.;2];2];
        sticks[walker] = [0.,1.];
        for _ in 0..280 { team.frame([0;2],sticks); }
        team.wait(48);
        let start = team.p.app.driving().unwrap().positions();
        assert!((start[0]-start[1]).flat().length() >= 15.);
        for key in [button::DOWN,button::DOWN,button::DOWN,button::A] { team.press(driver, key); }
        assert_eq!(team.p.app.driving().unwrap().invitation(), Some((driver,Go::Back)));
        team.press(walker, button::A);
        assert_eq!(team.p.app.backing().unwrap().stage, Stage::Choosing);
        team.press(driver, button::A);
        let back = team.p.app.backing().unwrap();
        assert_eq!((back.stage,back.pilot,back.master),(Stage::Backing,Some(walker),Some(driver)));
        team.press(driver, button::Y);
        assert!(team.p.app.backing().is_some_and(|b| b.cleared && b.body.stopped()));
        team.press(walker, button::A);
        // The brakes release before reverse thrust builds up.
        for _ in 0..180 {
            if !team.p.app.backing().unwrap().body.stopped() { break }
            team.wait(1);
        }
        assert!(!team.p.app.backing().unwrap().body.stopped());
        team.press(driver, button::A);
        team.wait(300);
        assert!(team.p.app.backing().is_some_and(|b| !b.cleared && b.body.stopped()));
        team.leave_game();
        let w = team.p.app.driving().unwrap();
        assert_eq!([w.is_walking(),w.companion().unwrap().person().is_some()], [walker==0,walker==1]);
        for (a,b) in start.iter().zip(w.positions()) { assert!((*a-b).length() < 0.5); }
        assert_eq!(team.ids.map(|id|team.p.app.place_of(id)),[Some(0),Some(1)]);
        let mut gas = [0.;2];
        gas[driver] = 0.8;
        for _ in 0..90 { team.drive_frame([0;2],sticks,gas); }
        for (a,b) in start.iter().zip(team.p.app.driving().unwrap().positions()) {
            assert!((*a-b).flat().length() > 1.);
        }
    }
}

#[test]
fn two_local_pods_cut_separate_pockets_deliver_together_and_return_to_the_base() {
    for host in 0..2 {
        let mut t = Team::together([Device::Pad; 2]);
        let guest = 1-host;
        let base = t.p.app.driving().unwrap().positions();
        for _ in 0..10 { t.press(host, button::X); }
        t.press(host, button::A);
        assert_eq!(t.p.app.driving().unwrap().invitation(), Some((host, Go::GoldRun)));
        t.press(guest, button::A);
        assert_eq!((t.p.app.panes(), t.p.app.link_id()), (2,0));
        let mine = t.p.app.space().unwrap();
        assert!(mine.is_gold_run() && mine.shift.is_none() && mine.pods.iter().all(|p|p.human));
        assert_ne!(mine.objective_for(0).0, mine.objective_for(1).0);
        let mut loaded = false;
        for frame in 0..900 {
            let mine = t.p.app.space().unwrap();
            let distance = (mine.pods[0].ship.pos - mine.objective_for(0).0).length();
            let ahead = if loaded { -0.38 } else if frame >= 30 && distance > 24. { 0.27 } else { 0. };
            let cut = f32::from((6..30).contains(&frame));
            t.drive_frame([0;2], [[0.,ahead];2], [cut;2]);
            let mine = t.p.app.space().unwrap();
            if !loaded && mine.pods.iter().all(|p| p.cargo_ore == 6) {
                assert_eq!(mine.banked_ore, 0);
                assert_eq!([0,1].map(|i| mine.objective_for(i).1), ["HOME";2]);
                loaded = true;
            }
            if mine.banked_ore == 12 { break; }
        }
        let mine = t.p.app.space().unwrap();
        assert!(loaded && mine.rock.carve_count() > 0);
        assert_eq!(mine.banked_ore, 12);
        assert_eq!(mine.contract.unwrap().number, 2);
        assert!(mine.pods.iter().all(|p| p.cargo_ore == 0));
        t.leave_game();
        assert_eq!(t.p.app.driving().unwrap().positions(), base);
        assert_eq!(t.ids.map(|id| t.p.app.place_of(id)), [Some(0), Some(1)]);
        if let Some(save) = t.p.app.unsaved() {
            assert!(save.lines().any(|line| line == "mine-bank 0"));
        }
    }
}

#[test]
fn losing_a_partner_cannot_turn_ask_or_join_into_boarding_or_getting_out() {
    for seat in 0..2 {
        for parked in [false, true] {
            for answering in [false, true] {
                let other = 1 - seat;
                let mut t = Team::together([Device::Pad; 2]);
                if parked { t.press(seat, button::A); }
                if answering {
                    t.press(other, button::X);
                    t.press(other, button::A);
                    assert_eq!(t.p.app.driving().unwrap().invitation(), Some((other, Go::AirRace)));
                } else {
                    t.press(seat, if parked { button::DOWN } else { button::X });
                }
                let confirm = if parked && answering { button::DOWN } else { button::A };
                t.connected[other] = false;
                t.press(seat, confirm);
                let w = t.p.app.driving().unwrap();
                assert_eq!(w.invitation(), None);
                assert_eq!(t.p.app.panes(), 2);
                let on_foot = |team: &Team| {
                    let w = team.p.app.driving().unwrap();
                    [w.is_walking(), w.companion().unwrap().person().is_some()][seat]
                };
                assert_ne!(on_foot(&t), parked, "P{seat}, parked={parked}, answering={answering}");
                // A fresh press belongs to the world again, even while the other pad is absent.
                t.press(seat, button::A);
                assert_eq!(on_foot(&t), parked);
            }
        }
    }
}

#[test]
fn lost_sender_leaves_the_invited_drivers_exit_and_accelerator_live() {
    for driver in 0..2 {
        for leave in [false, true] {
            let mut t = Team::together([Device::Pad; 2]);
            let host = 1 - driver;
            t.press(driver, button::A);
            t.press(host, button::X);
            t.press(host, button::A);
            assert_eq!(t.p.app.driving().unwrap().invitation(), Some((host, Go::AirRace)));
            t.connected[host] = false;
            let mut gas = [0.; 2];
            let mut press = [0; 2];
            if leave { press[driver] = button::A; } else { gas[driver] = 1.; }
            t.drive_frame(press, [[0.; 2]; 2], gas);
            let w = t.p.app.driving().unwrap();
            assert_eq!(w.invitation(), None);
            let c = w.companion().unwrap();
            assert_eq!([w.is_walking(), c.person().is_some()][driver], leave);
            if !leave { assert!([w.car.push, c.car.push][driver] > 0.); }
        }
    }
}

#[test]
fn held_throttle_cannot_follow_a_controller_swap_or_a_return_to_the_pass() {
    for (swap,ski) in [(true,false),(false,false),(false,true)] {
        for held in 0..2 {
            let mut t = Team::together([Device::Pad;2]);
            t.p.app.set_far(true);
            let other = 1-held;
            for seat in 0..2 { t.press(seat,button::A); }
            let base = t.p.app.driving().unwrap().positions();
            for key in [button::DOWN,button::Y,button::A] { t.press(other,key); }
            t.press(held,button::DOWN);
            let parked = t.p.app.driving().unwrap().positions();
            assert_eq!(t.p.app.driving().unwrap().pass_arrivals(),Some([false;2]));
            if !swap {
                t.press(other,button::DOWN);
                t.press(other,button::UP);
                if !ski { t.press(other,button::UP); }
                t.press(other,button::A);
                t.press(held,button::DOWN);
                if ski { assert!(t.p.app.in_resort()); }
                else { assert_eq!(t.p.app.driving().unwrap().which,guns_app::wheels::Which::Kart); }
            }
            if !ski {
                t.press(other,button::MENU);
                // Only the way there: the press that does it is made below, with the pedals.
                let way = t.p.app.way(if swap {"seats"} else {"end"});
                for step in &way[..way.len() - 1] { t.press(other,if step.is_choose() {button::A} else {step.button()}); }
            }
            let mut gas = [0.;2];
            gas[held] = 1.;
            let mut confirm = [0;2];
            confirm[other] = if ski {button::B} else {button::A};
            t.drive_frame(confirm,[[0.;2];2],gas);
            for _ in 0..12 { t.drive_frame([0;2],[[0.;2];2],gas); }
            assert_eq!(t.p.app.page(),Page::Flying);
            let seat = if swap { other } else { held };
            assert_eq!(t.p.app.place_of(t.ids[held]),Some(seat));
            assert_eq!(t.p.app.place_of(t.ids[other]),Some(1-seat));
            gas[other] = 0.9;
            for _ in 0..80 { t.drive_frame([0;2],[[0.;2];2],gas); }
            let w = t.p.app.driving().unwrap();
            let travel = [0,1].map(|i| (w.positions()[i]-parked[i]).length());
            assert!(travel[seat]<0.5 && travel[1-seat]>1.,"swap={swap} ski={ski} held={held} travel={travel:?}");
            assert_eq!(w.pad_hint(seat),Some("RELEASE CONTROLS"));
            assert_eq!(w.pad_hint(1-seat),None);
            t.wait(4);
            gas[other] = 0.;
            for _ in 0..80 { t.drive_frame([0;2],[[0.;2];2],gas); }
            let w = t.p.app.driving().unwrap();
            assert_eq!(w.pad_hint(seat),None);
            assert!((w.positions()[seat]-parked[seat]).length()>1.);
            pause_choice(&mut t,other,"end");
            assert_eq!(t.p.app.place_of(t.ids[held]),Some(seat));
            for (p,q) in t.p.app.driving().unwrap().positions().iter().zip(&base) {
                assert!((*p-*q).length()<0.5);
            }
        }
    }
}

#[test]
fn waking_with_a_held_trigger_cannot_drive_when_the_other_player_resumes() {
    for held in 0..2 {
        let other = 1 - held;
        let mut t = Team::together([Device::Pad; 2]);
        for seat in 0..2 { t.press(seat, button::A); }
        let parked = t.p.app.driving().unwrap().positions();
        t.p.app.suspend();
        t.p.time += 60.;
        let mut gas = [0.; 2];
        gas[held] = 1.;
        for _ in 0..15 { t.drive_frame([0; 2], [[0.; 2]; 2], gas); }
        assert_eq!(t.p.app.page(), Page::Paused);
        let mut resume = [0; 2];
        resume[other] = button::A;
        t.drive_frame(resume, [[0.; 2]; 2], gas);
        gas[other] = 0.85;
        for _ in 0..90 { t.drive_frame([0; 2], [[0.; 2]; 2], gas); }
        assert_eq!(t.p.app.page(), Page::Flying);
        let w = t.p.app.driving().unwrap();
        let moved = [0, 1].map(|i| (w.positions()[i] - parked[i]).length());
        assert!(moved[held] < 0.5 && moved[other] > 1., "held seat {held}, travel {moved:?}");
        assert_eq!(w.pad_hint(held), Some("RELEASE CONTROLS"));
        assert_eq!(w.pad_hint(other), None);
        t.wait(4);
        assert_eq!(t.p.app.driving().unwrap().pad_hint(held), None);
        for _ in 0..90 { t.drive_frame([0; 2], [[0.; 2]; 2], gas); }
        assert!((t.p.app.driving().unwrap().positions()[held] - parked[held]).length() > 1.);
        assert_eq!(t.ids.map(|id| t.p.app.place_of(id)), [Some(0), Some(1)]);
    }
}

fn games_keep_the_driver_in_place(driver: usize) {
    use guns_app::wheels::explore::MapView;
    let host = 1 - driver;
    let mut t = Team::together([Device::Pad; 2]);
    t.press(driver, button::A);
    t.wait(40);
    t.press(host, button::X);
    for asking in [false, true] {
        if asking { t.press(host, button::A); }
        t.press(driver, button::UP);
        let w = t.p.app.driving().unwrap();
        assert_eq!(w.explore.map_view, MapView::Off);
        assert!(w.wingman().is_none());
        assert_eq!(w.invitation(), asking.then_some((host, Go::AirRace)));
    }
    t.press(driver, button::B);
    assert_eq!(t.p.app.driving().unwrap().invitation(), None);
    t.press(driver, button::UP);
    let w = t.p.app.driving().unwrap();
    if driver == 0 {
        assert_eq!(w.explore.map_view, MapView::Mini);
        t.press(driver, button::UP);
        assert_eq!(t.p.app.driving().unwrap().explore.map_view, MapView::Full);
    } else { assert!(w.wingman().is_some()); }
}

#[test]
fn games_keep_the_routes_shortcut_from_dismissing_the_other_list() { games_keep_the_driver_in_place(0); }

#[test]
fn games_keep_the_jet_shortcut_from_dismissing_the_other_list() { games_keep_the_driver_in_place(1); }

#[test]
fn games_keep_the_remote_out_of_routes_until_the_walker_closes_the_list() {
    use guns_app::wheels::explore::MapView;
    let mut t = Team::together([Device::Remote, Device::Pad]);
    t.press(0, button::A);
    t.press(0, button::X); // Play brakes the remote's automatic drive before it rolls away.
    for other in [button::X, button::A, button::B] {
        t.frame([button::RIGHT, other], [[0.; 2]; 2]);
        t.wait(12);
        let w = t.p.app.driving().unwrap();
        assert!(!w.is_walking() && w.car.speed().abs() < 0.6);
        assert_eq!(w.explore.map_view, MapView::Off);
        assert_eq!(w.invitation(), (other == button::A).then_some((1, Go::AirRace)));
    }
    t.press(0, button::RIGHT);
    assert_eq!(t.p.app.driving().unwrap().explore.map_view, MapView::Full);
}

#[test]
fn lunar_field_trip_keeps_both_drivers_and_returns_the_walkers() {
    for host in 0..2 {
        let mut t=Team::together([Device::Pad;2]);
        let at=t.p.app.driving().unwrap().positions();
        for _ in 0..6 {t.press(host,button::X);}
        t.press(host,button::A);
        assert_eq!(t.p.app.driving().unwrap().invitation(),Some((host,Go::Lunar)));
        t.press(1-host,button::A);
        assert_eq!(t.p.app.panes(),1);
        assert!(t.p.app.moon().unwrap().altitude()>50.);
        t.wait(1350);
        assert!(t.p.app.moon().unwrap().on_surface());
        assert_eq!(t.p.app.panes(),2);
        let start=t.p.app.moon().unwrap().positions();
        for _ in 0..120 {t.drive_frame([0;2],[[0.;2];2],[0.9,0.]);}
        let pos=t.p.app.moon().unwrap().positions();
        assert!((pos[0]-start[0]).length()>1. && (pos[1]-start[1]).length()<0.1);
        if host==0 {
            t.leave_game();
        } else {
            for (keys,n) in [([button::X;2],1500),([button::A;2],90),([0;2],6)] {
                for _ in 0..n { t.frame(keys,[[0.;2];2]); }
            }
            assert_eq!(t.p.app.moon().unwrap().cargo(),[Some(0),Some(1)]);
            for (keys,n) in [([button::X;2],1800),([button::A;2],90),([0;2],6)] {
                for _ in 0..n {t.frame(keys,[[0.;2];2]);}
            }
            let moon=t.p.app.moon().unwrap();
            assert_eq!(moon.samples(),2,"{:?}",moon.positions());
            for _ in 0..2 {
                for (keys,n) in [([button::X,0],2600),([button::A,0],90),([0;2],6)] {
                    for _ in 0..n {t.frame(keys,[[0.;2];2]);}
                }
            }
            let moon=t.p.app.moon().unwrap();
            assert_eq!(moon.samples(),3,"{:?}",moon.positions());
            for _ in 0..90 {t.frame([button::A;2],[[0.;2];2]);}
            assert!(!t.p.app.moon().unwrap().on_surface());
            t.wait(450);
        }
        assert_eq!(t.p.app.driving().unwrap().positions(),at);
        assert_eq!(t.ids.map(|id|t.p.app.place_of(id)),[Some(0),Some(1)]);
    }
}

#[test]
fn lunar_solo_trip_from_fly_returns_to_the_front_door() {
    for (offset,world) in [Go::Lunar,Go::Mars,Go::Venus,Go::Astronaut].into_iter().enumerate() {
        solo_trip(offset,world);
    }
}

fn solo_trip(offset:usize,world:Go) {
    for device in [Device::Pad, Device::Remote] {
        let mut p = Player::with("", device);
        p.line("else");
        p.press(p.choose_button());
        for _ in 0..7 {
            p.press(button::DOWN);
        }
        p.press(p.choose_button());
        for _ in 0..offset {p.press(button::DOWN);}
        p.press(p.choose_button());
        assert_eq!(p.app.moon().unwrap().destination(),world);
        assert!(p.app.moon().unwrap().altitude() > 50.);
        p.wait(1350);
        assert!(p.app.moon().unwrap().on_surface());
        assert_eq!(p.app.panes(), 1);
        p.press(button::MENU);
        p.line("end");
        assert_eq!(p.app.page(), Page::Front);
        assert!(p.app.moon().is_none());
    }
}

#[test]
fn space_trip_handoff_keeps_the_sample_but_requires_a_new_boarding_press() {
    for (offset, world) in [Go::Lunar, Go::Mars, Go::Venus, Go::Astronaut].into_iter().enumerate() {
        for lost in 0..2 {
            let mut t = Team::together([Device::Pad; 2]);
            let base = t.p.app.driving().unwrap().positions();
            let other = 1 - lost;
            let only = |seat: usize, key| std::array::from_fn(|i| if i == seat { key } else { 0 });
            let hold = |t: &mut Team, keys, frames| {
                for _ in 0..frames { t.frame(keys, [[0.; 2]; 2]); }
                t.wait(6);
            };
            for _ in 0..6 + offset { t.press(other, button::X); }
            t.press(other, button::A);
            t.press(lost, button::A);
            t.wait(1350);
            assert_eq!(t.p.app.moon().unwrap().destination(), world);
            hold(&mut t, [button::X; 2], 1500);
            hold(&mut t, [button::A; 2], 90);
            let samples = [Some(0), Some(1)];
            assert_eq!(t.p.app.moon().unwrap().cargo(), samples);

            // Only the connected player can unload. A spare claiming the other
            // seat with A held must not operate its drill, hop or take off.
            let old = t.ids[lost];
            t.connected[lost] = false;
            hold(&mut t, only(other, button::X), 1800);
            hold(&mut t, only(other, button::A), 90);
            let trip = t.p.app.moon().unwrap();
            assert_eq!(trip.samples(), 1);
            assert_eq!(trip.cargo()[lost], samples[lost]);
            let position = trip.positions()[lost];
            t.ids[lost] = 71;
            t.connected[lost] = true;
            hold(&mut t, only(lost, button::A | button::Y | button::X), 110);
            assert_eq!(t.p.app.place_of(old), None);
            assert_eq!(t.p.app.place_of(71), Some(lost));
            let trip = t.p.app.moon().unwrap();
            assert_eq!(trip.cargo()[lost], samples[lost]);
            assert!((trip.positions()[lost] - position).length() < 0.1);

            hold(&mut t, only(lost, button::X), 1800);
            hold(&mut t, only(lost, button::A), 90);
            for _ in 0..2 {
                hold(&mut t, only(other, button::X), 2600);
                hold(&mut t, only(other, button::A), 90);
            }
            assert_eq!(t.p.app.moon().unwrap().samples(), 3);
            hold(&mut t, only(lost, button::A), 90);
            t.connected[lost] = false;
            hold(&mut t, only(other, button::A), 90);
            assert!(t.p.app.moon().unwrap().on_surface(), "{world:?} launched without P{}", lost + 1);
            t.ids[lost] = 72;
            t.connected[lost] = true;
            hold(&mut t, only(lost, button::A), 100);
            assert!(t.p.app.moon().unwrap().on_surface(), "a claim is not consent to board");
            hold(&mut t, only(lost, button::A), 90);
            assert!(!t.p.app.moon().unwrap().on_surface());
            t.wait(450);
            assert_eq!(t.p.app.driving().unwrap().positions(), base);
            assert_eq!(t.ids.map(|id| t.p.app.place_of(id)), [Some(0), Some(1)]);
        }
    }
}

#[test]
fn rover_work_can_go_straight_to_follow_without_a_blank_frame() {
    for offset in 0..4 {
        let mut t=Team::together([Device::Pad;2]);
        for _ in 0..6+offset {t.press(0,button::X);}
        t.press(0,button::A);
        t.press(1,button::A);
        t.wait(1350);
        let hold=|t:&mut Team,keys,n| {
            for _ in 0..n {t.frame(keys,[[0.;2];2]);}
        };
        hold(&mut t,[button::X;2],1500);
        hold(&mut t,[button::A;2],90);
        assert_eq!(t.p.app.moon().unwrap().cargo(),[Some(0),Some(1)]);
        hold(&mut t,[button::X;2],1800);
        hold(&mut t,[button::A;2],90);
        let trip=t.p.app.moon().unwrap();
        assert_eq!(trip.samples(),2,"{:?} {:?}",trip.destination(),trip.positions());
        let parked=trip.positions()[1];
        hold(&mut t,[button::X,button::A],2600);
        assert!((t.p.app.moon().unwrap().positions()[1]-parked).length()<0.1);
        hold(&mut t,[button::A;2],90);
        assert_eq!(t.p.app.moon().unwrap().cargo(),[Some(2),None]);
        hold(&mut t,[button::X,button::A],2600);
        hold(&mut t,[button::A;2],220);
        let trip=t.p.app.moon().unwrap();
        assert_eq!(trip.samples(),3);
        assert!(trip.on_surface(),"holding unload also boarded the crew");
        t.wait(6);
        hold(&mut t,[button::A;2],90);
        assert!(!t.p.app.moon().unwrap().on_surface());
    }
}

#[test]
fn rover_solo_keeps_the_choosing_controller_cargo_and_return() {
    for offset in 0..4 {
        for keep in 0..2 {
            let mut t=Team::together([Device::Pad;2]);
            let home=t.p.app.driving().unwrap().positions()[keep];
            for _ in 0..6+offset {t.press(0,button::X);}
            t.press(0,button::A);
            t.press(1,button::A);
            t.wait(1350);
            for (key,n) in [(button::X,1500),(button::A,90)] {
                for _ in 0..n {t.frame([key;2],[[0.;2];2]);}
            }
            t.wait(6);
            let trip=t.p.app.moon().unwrap();
            assert_eq!(trip.cargo(),[Some(0),Some(1)]);
            let diagram=t.p.app.diagram_mapped();
            for label in ["STEER","LOOK","GO","REVERSE","BRAKE","HOP","HOLD FOLLOW","HOLD ACTION"] {
                assert!(diagram.pad.iter().any(|word|word.as_deref()==Some(label)),"missing {label}");
            }
            let pos=trip.positions()[keep];
            t.connected[1-keep]=false;
            t.wait(6);
            keep_one(&mut t,keep);
            let trip=t.p.app.moon().unwrap();
            assert_eq!(trip.cargo(),[Some(keep),None]);
            assert!((trip.positions()[0]-pos).length()<0.5);
            t.press(keep,button::MENU);
            assert_eq!(t.p.app.page(),Page::Paused);
            assert!(!t.p.app.told().iter().any(|row|row.name=="leave"));
            t.wait(6); // Outside the quarter-second duplicate Menu press guard.
            t.press(keep,button::MENU);
            assert_eq!(t.p.app.page(),Page::Flying);
            for (key,n) in [(button::X,1800),(button::A,90)] {
                let mut keys=[0;2];
                keys[keep]=key;
                for _ in 0..n {t.frame(keys,[[0.;2];2]);}
            }
            let trip=t.p.app.moon().unwrap();
            assert_eq!(trip.samples(),1,"{:?} P{} {pos:?} -> {:?} {:?}",trip.destination(),keep+1,trip.positions(),t.p.app.page());
            t.wait(6);
            pause_choice(&mut t,keep,"end");
            assert_eq!(t.p.app.driving().unwrap().positions(),vec![home]);
            t.connected[1-keep]=true;
            t.press(1-keep,button::A);
            assert_eq!(t.p.app.panes(),2);
            assert_eq!(t.p.app.place_of(t.ids[keep]),Some(0));
            assert_eq!(t.p.app.place_of(t.ids[1-keep]),Some(1));
        }
    }
}

#[test]
fn direct_rover_trip_has_two_places_even_when_three_pads_join() {
    for tv in [true,false] {
        let mut p=Player::with("",Device::Pad);
        p.line("else");
        p.press(p.choose_button());
        for _ in 0..7 {p.press(button::DOWN);}
        p.press(p.choose_button());
        p.press(p.choose_button());
        assert_eq!(p.app.moon().unwrap().destination(),Go::Lunar);
        p.app.set_far(tv);
        let hands=[41,42,43].map(|id| guns_core::Held {
            id,model:id,input:DeviceInput{device:Device::Pad as u32,pads:3,
                pressed:button::A,buttons:button::A,..Default::default()}
        });
        p.time+=1./60.;
        p.app.advance_all(p.time,&hands);
        assert_eq!(p.app.couch().people(),2);
        assert_eq!(p.app.place_of(41),Some(0));
        assert_eq!(p.app.place_of(42),Some(1));
        assert_eq!(p.app.place_of(43),None);
    }
}

#[test]
fn rover_rejoin_during_delivery_keeps_cargo_and_requires_neutral() {
    for offset in 0..4 {
        let mut t=Team::together([Device::Pad;2]);
        for _ in 0..6+offset {t.press(0,button::X);}
        t.press(0,button::A);
        t.press(1,button::A);
        t.wait(1350);
        for (key,n) in [(button::X,1500),(button::A,90)] {
            for _ in 0..n {t.frame([key;2],[[0.;2];2]);}
        }
        keep_one(&mut t,1);
        for _ in 0..300 {t.frame([0,button::X],[[0.;2];2]);}
        let before=t.p.app.moon().unwrap().positions()[0];
        let held=[button::A|button::Y,button::X];
        t.drive_frame(held,[[0.;2];2],[1.,0.]);
        let joined=t.p.app.moon().unwrap();
        assert_eq!(joined.panes(),2);
        let guest=joined.positions()[1];
        for _ in 0..120 {t.drive_frame(held,[[0.;2];2],[1.,0.]);}
        let trip=t.p.app.moon().unwrap();
        assert_eq!(trip.cargo(),[Some(1),None]);
        assert_eq!(trip.positions()[1],guest);
        assert!((trip.positions()[0]-before).length()>1.);
        assert_eq!(t.ids.map(|id|t.p.app.place_of(id)),[Some(1),Some(0)]);
        for _ in 0..1600 {t.frame([0,button::X],[[0.;2];2]);}
        for _ in 0..90 {t.frame([0,button::A],[[0.;2];2]);}
        assert_eq!(t.p.app.moon().unwrap().samples(),1);
        for _ in 0..120 {t.drive_frame([0;2],[[0.;2];2],[1.,0.]);}
        assert!((t.p.app.moon().unwrap().positions()[1]-guest).length()>1.);
    }
}

#[test]
fn drive_together_keeps_both_cars_and_views_and_waits_for_held_pedals() {
    for chooser in 0..2 {
        let mut t=Team::together([Device::Pad;2]);
        for seat in 0..2 {t.press(seat,button::A);}
        t.press(1,button::Y);
        t.press(1,button::R3);
        let w=t.p.app.driving().unwrap();
        let cars=[w.which,w.companion().unwrap().which];
        assert_eq!(cars[1],guns_app::wheels::Which::Rally);
        assert!(w.companion().unwrap().inside);
        t.press(chooser,button::MENU);
        // Only the way there: the press that does it is made below, with the pedals.
        let way = t.p.app.way("restart");
        for step in &way[..way.len() - 1] { t.press(chooser,if step.is_choose() {button::A} else {step.button()}); }
        let mut confirm=[0;2];
        confirm[chooser]=button::A;
        let mut gas=[0.;2];
        gas[1-chooser]=1.;
        t.drive_frame(confirm,[[0.;2];2],gas);
        assert_eq!(t.p.app.page(),Page::Flying);
        assert_eq!(t.p.app.panes(),2,"the split disappeared for the first frame");
        let start=t.p.app.driving().unwrap().positions();
        for _ in 0..90 {t.drive_frame([0;2],[[0.;2];2],gas);}
        let w=t.p.app.driving().unwrap();
        let guest=w.companion().unwrap();
        assert_eq!([w.which,guest.which],cars);
        assert!(guest.inside && !w.inside);
        assert_eq!(t.ids.map(|id|t.p.app.place_of(id)),[Some(0),Some(1)]);
        for (i,p) in w.positions().iter().enumerate() {
            assert!((*p-start[i]).flat().length()<0.5,"P{} moved on a held trigger",i+1);
        }
        t.wait(6);
        for _ in 0..90 {t.drive_frame([0;2],[[0.;2];2],gas);}
        let end=t.p.app.driving().unwrap().positions();
        assert!((end[1-chooser]-start[1-chooser]).flat().length()>1.);
        assert!((end[chooser]-start[chooser]).flat().length()<0.5);
    }
}

#[test]
fn drive_together_restarts_both_kart_lanes_and_keeps_both_mountain_routes() {
    use guns_app::wheels::Which;
    let mut t = Team::together([Device::Pad; 2]);
    for key in [button::X, button::UP, button::UP, button::A] { t.press(0, key); }
    t.press(1, button::A);
    let grid = t.p.app.driving().unwrap().positions();
    pause_choice(&mut t, 1, "restart");
    let w = t.p.app.driving().unwrap();
    assert_eq!([w.which, w.companion().unwrap().which], [Which::Kart; 2]);
    for (p, start) in w.positions().iter().zip(grid) { assert!((*p-start).flat().length() < 0.1); }

    let mut t = Team::together([Device::Pad; 2]);
    for _ in 0..5 { t.press(1, button::X); }
    t.press(1, button::A);
    t.press(0, button::A);
    pause_choice(&mut t, 0, "restart");
    let w = t.p.app.driving().unwrap();
    assert_eq!([w.which, w.companion().unwrap().which], [Which::Buggy; 2]);
    assert_eq!(w.pass_arrivals(), Some([false; 2]));
    assert!(w.road_distances().iter().all(Option::is_some));
}

#[test]
fn matching_invitations_start_once_and_restore_each_original_seat() {
    for parked in [[false,false],[false,true],[true,false],[true,true]] {
        let mut t=Team::together([Device::Pad;2]);
        for (i,driving) in parked.into_iter().enumerate() {
            if driving {t.press(i,button::A);}
        }
        t.wait(30);
        let start=t.p.app.driving().unwrap().positions();
        let open=parked.map(|driving|if driving {button::DOWN} else {button::X});
        t.frame(open,[[0.;2];2]);
        t.wait(5);
        t.frame([button::DOWN;2],[[0.;2];2]);
        t.wait(5);
        t.frame([button::A;2],[[0.;2];2]);
        assert!(t.p.app.towing().is_some(),"both chose Tow, parked={parked:?}");
        t.wait(12);
        t.leave_game();
        let w=t.p.app.driving().unwrap();
        assert_eq!(w.invitation(),None);
        assert_eq!([!w.is_walking(),w.companion().unwrap().person().is_none()],parked);
        for (p,q) in w.positions().iter().zip(start) {assert!((*p-q).flat().length()<0.5);}
        assert_eq!(t.ids.map(|id|t.p.app.place_of(id)),[Some(0),Some(1)]);
    }
}

#[test]
fn matching_invitations_keep_confirm_for_a_parked_player_a_few_frames_later() {
    for guest in 0..2 {
        for delay in [1, 9, 75] {
            for host_parked in [false,true] {
                let host=1-guest;
                let mut t=Team::together([Device::Pad;2]);
                t.press(guest,button::A);
                if host_parked {t.press(host,button::A);}
                t.wait(30);
                let start=t.p.app.driving().unwrap().positions();
                let mut open=[button::DOWN;2];
                if !host_parked {open[host]=button::X;}
                t.frame(open,[[0.;2];2]);
                t.wait(5);
                t.frame([button::DOWN;2],[[0.;2];2]);
                t.wait(5);
                let mut ask=[0;2];
                ask[host]=button::A;
                t.frame(ask,[[0.;2];2]);
                t.wait(delay-1);
                assert_eq!(t.p.app.driving().unwrap().invitation(),Some((host,Go::Tow)));
                t.press(guest,button::A);
                assert!(t.p.app.towing().is_some(),"P{} delayed {delay} frames",guest+1);
                t.leave_game();
                let w=t.p.app.driving().unwrap();
                assert_eq!(w.invitation(),None);
                assert_eq!([!w.is_walking(),w.companion().unwrap().person().is_none()],
                    [0,1].map(|seat|seat==guest || host_parked));
                for (p,q) in w.positions().iter().zip(start) {assert!((*p-q).flat().length()<0.5);}
            }
        }
    }
}

#[test]
fn matching_invitations_keep_both_cars_braked_until_the_menu_releases_them() {
    for guest in 0..2 {
        for cancel in 0..2 {
            let mut t=Team::together([Device::Pad;2]);
            for i in 0..2 {t.press(i,button::A);}
            t.wait(30);
            t.frame([button::DOWN;2],[[0.;2];2]);
            t.wait(5);
            let mut ask=[0;2];
            ask[1-guest]=button::A;
            t.frame(ask,[[0.;2];2]);
            let start=t.p.app.driving().unwrap().positions();
            for _ in 0..70 {t.drive_frame([0;2],[[0.;2];2],[1.;2]);}
            let mut back=[0;2];
            back[cancel]=button::B;
            t.drive_frame(back,[[0.;2];2],[1.;2]);
            for _ in 0..70 {t.drive_frame([0;2],[[0.;2];2],[1.;2]);}
            let w=t.p.app.driving().unwrap();
            assert_eq!(w.invitation(),None);
            for (i,p) in start.iter().enumerate() {
                assert!((w.positions()[i]-*p).flat().length()<0.5);
                assert_eq!(w.pad_hint(i),Some("RELEASE TRIGGERS"));
            }
            t.wait(5);
            t.press(guest,button::A);
            let w=t.p.app.driving().unwrap();
            assert_eq!([w.is_walking(),w.companion().unwrap().person().is_some()],[guest==0,guest==1]);
        }
    }
}

#[test]
fn returning_to_the_pass_keeps_both_drivers_away_from_the_start() {
    let mut t = Team::together([Device::Pad;2]);
    let enter = |t: &mut Team| {
        t.press(1,button::Y);
        t.press(1,button::A);
        t.press(0,button::A);
    };
    let here = |t: &Team| t.p.app.driving().unwrap().positions();
    let base = here(&t);
    enter(&mut t);
    let start = here(&t);
    for i in 0..210 {
        let turn = if (55..135).contains(&i) { 0.85 } else { 0. };
        t.drive_frame([0;2],[[turn,0.],[-turn,0.]],[0.9,0.8]);
    }
    for _ in 0..150 { t.pedal_frame([0;2],[[0.;2];2],[[1.,0.];2]); }
    let left = here(&t);
    let heading = t.p.app.driving().unwrap().car.att.forward();
    for i in 0..2 { assert!((left[i]-start[i]).flat().length() > 10.); }
    t.leave_game();
    assert_eq!(here(&t),base);
    enter(&mut t);
    for i in 0..2 { assert!((here(&t)[i]-left[i]).flat().length() < 4.,"{left:?} {:?}",here(&t)); }
    assert!(heading.dot(t.p.app.driving().unwrap().car.att.forward()) > 0.95);
}

#[test]
fn the_front_door_keeps_an_off_road_truck_and_its_heading() {
    let mut p = Player::new("");
    p.line("drive");
    let mut w = guns_app::wheels::Wheels::free_drive(&*LAND,None);
    w.stand([-9_350.,51_600.],1.37,&*LAND);
    p.app.drive(w);
    p.wait(2);
    let here = p.app.driving().unwrap().car.clone();
    p.press(button::MENU);
    p.line("end");
    assert_eq!(p.app.page(),Page::Front);
    p.line("drive");
    let back = &p.app.driving().unwrap().car;
    assert!((back.pos-here.pos).flat().length() < 1.);
    assert!(back.att.forward().dot(here.att.forward()) > 0.95);
    assert_eq!(back.make.name,here.make.name);
}

#[test]
fn base_tank_shortcuts_allow_a_real_hold_before_the_second_button() {
    for devices in [[Device::Pad;2],[Device::Pad,Device::Remote],[Device::Remote,Device::Pad]] {
        for host in 0..2 {
            let mut t = Team::together(devices);
            let mut feet = [[0.;2];2];
            let mut keys = [0;2];
            let remote = devices[host] == Device::Remote;
            if remote { keys[host]=button::LEFT; } else { feet[host][0]=1.; }
            for tick in 0..18 {
                t.physical_frame(if tick==0 {keys} else {[0;2]},keys,[[0.;2];2],feet);
                let w = t.p.app.driving().unwrap();
                assert!(w.is_walking() && w.companion().unwrap().person().is_some());
                assert!(w.invitation().is_none());
            }
            let mut press = [0;2];
            press[host] = if remote { button::PLAY_PAUSE } else { button::Y };
            keys[host] |= press[host];
            t.physical_frame(press,keys,[[0.;2];2],feet);
            assert_eq!(t.p.app.driving().unwrap().invitation(),Some((host,Go::Marines)));
            t.wait(2);
            t.press(1-host,button::A);
            assert_eq!(t.p.app.driving().unwrap().landing_stage(),Some(0));
        }
    }
}

#[test]
fn base_tank_invitation_from_games_returns_walkers_and_drivers_to_their_own_places() {
    for parked in [false,true] {
        for host in 0..2 {
            let mut t = Team::together([Device::Pad;2]);
            if parked { for i in 0..2 { t.press(i,button::A); } }
            let start = t.p.app.driving().unwrap().positions();
            t.press(host,if parked {button::DOWN} else {button::X});
            for _ in 0..4 { t.press(host,button::UP); }
            t.press(host,button::A);
            assert_eq!(t.p.app.driving().unwrap().invitation(),Some((host,Go::Marines)));
            t.press(1-host,if parked {button::DOWN} else {button::A});
            assert_eq!(t.p.app.driving().unwrap().landing_stage(),Some(0));
            t.leave_game();
            let w = t.p.app.driving().unwrap();
            assert_eq!(w.is_walking(),!parked);
            assert_eq!(w.companion().unwrap().person().is_some(),!parked);
            for (p,q) in w.positions().iter().zip(start) { assert!((*p-q).length()<0.5); }
        }
    }
}

#[test]
fn matching_tank_shortcuts_join_on_the_same_or_the_next_frame() {
    for devices in [[Device::Pad;2],[Device::Pad,Device::Remote],[Device::Remote,Device::Pad]] {
        let keys = devices.map(|d| if d==Device::Pad {button::LB|button::Y} else {button::DOWN|button::PLAY_PAUSE});
        for first in [None,Some(0),Some(1)] {
            let mut t = Team::together(devices);
            let mut press = keys;
            if let Some(i) = first {
                press[1-i] = 0;
                t.frame(press,[[0.;2];2]);
                assert_eq!(t.p.app.driving().unwrap().invitation(),Some((i,Go::Marines)));
                press[i] = 0;
                press[1-i] = keys[1-i];
            }
            t.frame(press,[[0.;2];2]);
            let w = t.p.app.driving().unwrap();
            assert_eq!(w.landing_stage(),Some(0),"{devices:?} {first:?}");
            assert_eq!(w.panes(),2);
        }
    }
}

#[test]
fn tank_shortcuts_cannot_replace_either_players_opening_or_visible_list() {
    for device in [Device::Pad,Device::Remote] {
        let key = if device==Device::Pad {button::LB|button::Y} else {button::DOWN|button::PLAY_PAUSE};
        for browser in [0,1] {
            let mut t = Team::together([Device::Pad,device]);
            if browser==0 { t.frame([button::X,key],[[0.;2];2]); t.wait(3); }
            else { t.press(browser,button::X); }
            t.press(1,key);
            assert_eq!(t.p.app.driving().unwrap().invitation(),None);
            t.press(browser,button::A);
            assert_eq!(t.p.app.driving().unwrap().invitation(),Some((browser,Go::AirRace)));
        }
    }
}

#[test]
fn tank_recovery_distinguishes_a_lost_pad_from_a_held_trigger_in_both_seats() {
    for lost in 0..2 {
        let mut t = Team::together([Device::Pad;2]);
        t.press(0,button::LB|button::Y);
        t.press(1,button::A);
        t.connected[lost]=false;
        t.wait(3);
        let w = t.p.app.driving().unwrap();
        assert_eq!(w.panes(),2);
        assert_eq!(w.pad_hint(lost),Some("RECONNECT OR PRESS A ON A SPARE"));
        assert_eq!(w.pad_hint(1-lost),None);
        t.connected[lost]=true;
        let mut gas = [0.;2];
        gas[lost]=1.;
        for _ in 0..15 {
            t.drive_frame([0;2],[[0.;2];2],gas);
            let w = t.p.app.driving().unwrap();
            assert_eq!(w.pad_hint(lost),Some("RELEASE CONTROLS"));
            assert_eq!(w.pad_hint(1-lost),None);
        }
        t.wait(1);
        assert_eq!(t.p.app.driving().unwrap().pad_hint(lost),None);
        assert_eq!(t.p.app.place_of(t.ids[lost]),Some(lost));
        t.leave_game();
        assert_eq!(t.p.app.driving().unwrap().panes(),2);
    }
}

#[test]
fn robot_marines_share_a_hull_then_return_to_both_walkers() {
    let mut t = Team::together([Device::Pad;2]);
    let start = t.p.app.driving().unwrap().positions();
    t.press(1,button::LB|button::Y);
    assert_eq!(t.p.app.driving().unwrap().invitation(),Some((1,Go::Marines)));
    t.press(0,button::A);
    let w = t.p.app.driving().unwrap();
    assert_eq!(w.landing_stage(),Some(0));
    assert_eq!(w.panes(),2);
    assert!(w.car.make.tracked && w.companion().is_none());
    let at = w.car.pos;
    for _ in 0..90 { t.drive_frame([0;2],[[0.,0.],[1.,0.]],[0.,1.]); }
    let w = t.p.app.driving().unwrap();
    assert!((w.car.pos-at).flat().length()<1.);
    assert_eq!(w.frame_for(0).player.pos,w.frame_for(1).player.pos);
    for _ in 0..150 { t.drive_frame([0;2],[[0.;2];2],[1.,0.]); }
    assert!((t.p.app.driving().unwrap().car.pos-at).flat().length()>3.);
    t.leave_game();
    assert_eq!(t.p.app.driving().unwrap().positions(),start);
}

#[test]
fn marines_tv_trial_uses_the_same_two_inputs_and_finishes() {
    let mut app = App::new(Box::new(LAND.clone()),b"",false);
    app.set_far(true);
    app.open_base();
    for step in 0..3000 {
        let w = app.driving().unwrap();
        if w.landing_stage()==Some(3) { return; }
        let pads = w.landing_pads(step);
        app.advance_all(step as f64/50.,&pads);
        if step==30 {
            assert_eq!(app.driving().unwrap().landing_stage(),Some(0));
            assert_eq!(app.panes(),2);
        }
    }
    let w = app.driving().unwrap();
    panic!("stopped at {:?} {:?}",w.landing_stage(),w.car.pos);
}

/// Who has taken the stick in the fight that the game opens with is no beginner: to fly about is to fly about.
#[test]
fn the_first_lesson_does_not_come_after_a_fight() {
    let mut app = App::new(Box::new(LAND.clone()), b"", false);
    let mut input = DeviceInput { device: Device::Pad as u32, pads: 1, ..Default::default() };
    app.advance(0.0, &input);
    app.open_front();
    for frame in 1..180 {
        input.left = if frame > 60 { [0.8, 0.0] } else { [0.0; 2] };
        app.advance(f64::from(frame) / 60.0, &input);
    }
    assert!(app.dogfight().phase.is_on());
    let saved = app.unsaved().expect("something to keep");
    let read = |name: &str| std::fs::read(format!("{}/../../assets/world/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap();
    let valley = || Box::new(Terrain::new(Arc::new(Ground::read(&Pack::open(&read("world.gwp")).unwrap()).unwrap()), None));
    let lesson = |saved: &str| {
        let mut app = App::new(valley(), saved.as_bytes(), false);
        let still = DeviceInput { device: Device::Pad as u32, pads: 1, ..Default::default() };
        app.advance(0.0, &still);
        app.fly_to(Go::About, &still);
        app.first_flight()
    };
    assert!(lesson(""), "a beginner has the lesson");
    assert!(!lesson(&saved), "after a fight it is not forced on anybody");
}

#[test]
fn circuit_cues_never_fly_the_keyboard_pilots_aircraft() {
    for go in [Go::Eagle, Go::Viper] { compare_circuit_inputs(go); }
}

fn compare_circuit_inputs(go: Go) {
    use guns_core::{frame::Leg,key};
    let make = || {
        let mut p = Player::with("",Device::Keyboard);
        p.app.fly_to(go,&DeviceInput::default());
        p.wait(6);
        p
    };
    let (mut on,mut off) = (make(),make());
    for i in 0..3100 {
        let keys = match i { 2330..2370 => key::LEFT, 2380..2430 => key::S, _ => 0 };
        on.frame(DeviceInput { keys,..Default::default() });
        off.frame(DeviceInput { keys,keys_pressed:if i==1 {key::X} else {0},..Default::default() });
        let (a,b) = (&on.app.frame().player,&off.app.frame().player);
        assert_eq!((a.pos,a.vel,a.att,a.throttle,a.surfaces.gear),(b.pos,b.vel,b.att,b.throttle,b.surfaces.gear));
        if i==2300 {
            assert_eq!(on.app.frame().approach.leg,Leg::Break);
            assert!(a.att.heading_pitch_bank().2.abs()<0.01);
            assert!(!on.app.padlocked());
        }
    }
    assert!(on.app.frame().player.alive);
}

#[test]
fn every_verb_on_the_first_screen_launches_in_one_press_on_remote_and_pad() {
    for device in [Device::Pad, Device::Remote] {
        let p = Player::with("", device);
        assert_eq!(p.app.page(), Page::Front);
        assert_eq!(p.says(), "GUNS ONLY");
        let names = p.names();
        assert!(names.len() <= 6, "{device:?}: too many rows: {names:?}");
        assert_eq!(names, ["dogfight", "drive", "free", "explore", "else", "settings"], "{device:?}");

        // Dogfight: one press straight into a fight.
        let mut p = Player::with("", device);
        p.line("dogfight");
        assert!(p.app.page() == Page::Flying && p.app.dogfight().phase.is_on(), "{device:?} dogfight");

        // Fly: under FLY AND MORE.
        let mut p = Player::with("", device);
        p.list(&["learn", "alaska-eagle"]);
        assert!(p.app.page() == Page::Flying && p.app.run().is_none() && p.app.driving().is_none() && p.app.helicopter().is_none(), "{device:?} fly");

        // Drive: one press straight into a vehicle on the ground.
        let mut p = Player::with("", device);
        p.line("drive");
        assert!(p.app.page() == Page::Flying && p.app.driving().is_some(), "{device:?} drive");

        // Free flight: one press, in the jet, and nobody to fight.
        let mut p = Player::with("", device);
        p.line("free");
        assert!(p.app.page() == Page::Flying && p.app.run().is_none() && p.app.driving().is_none() && !p.app.dogfight().phase.is_on(), "{device:?} free flight");

        // Rally: under FLY AND MORE, and the sign by the road in Free Drive.
        let mut p = Player::with("", device);
        p.list(&["ground", "alaska-rally"]);
        // Hatcher Pass is a place in Free Drive now: one press is the rally car rolling up to its arch.
        assert!(p.app.page() == Page::Flying && p.app.rally().is_none() && p.app.driving().is_some_and(|w| w.which == guns_app::wheels::Which::Rally), "{device:?} rally");

        // Rescue: under FLY AND MORE.
        let mut p = Player::with("", device);
        p.list(&["helicopter", "alaska-heli-winch"]);
        assert!(p.app.page() == Page::Flying && p.app.helicopter().is_some(), "{device:?} rescue");

        // Mine: under FLY AND MORE.
        let mut p = Player::with("", device);
        p.list(&["space-rock"]);
        assert!(p.app.page() == Page::Flying && p.app.in_space(), "{device:?} mine");

        // Something else: opens the chooser, and back returns to the front door.
        let mut p = Player::with("", device);
        p.line("else");
        assert_eq!(p.app.page(), Page::Paused, "{device:?} else");
        p.press(if device == Device::Remote { button::MENU } else { button::B });
        assert_eq!(p.app.page(), Page::Front, "{device:?} back to front");
    }
}


/// Settings are a line of the main menu too: every way out of them, and out of the cards behind them, is the main menu again.
#[test]
fn settings_from_the_main_menu_lead_back_to_it() {
    for device in [Device::Pad, Device::Remote] {
        let back = if device == Device::Remote { button::MENU } else { button::B };
        let mut p = Player::with("", device);
        p.line("settings");
        assert!(p.names().contains(&"credits".to_string()) && !p.names().contains(&"in this game".to_string()), "{device:?}: {:?}", p.names());
        p.press(back);
        assert_eq!((p.app.page(), p.names().len()), (Page::Front, 6), "{device:?}");
        for card in ["credits", "what everything does"] {
            p.line("settings");
            p.line(card);
            assert!(p.app.page() == Page::Paused && p.names().is_empty(), "{device:?} {card}");
            p.press(back);
            assert_eq!((p.app.page(), p.names().len()), (Page::Front, 6), "{device:?} {card}");
        }
        p.line("dogfight");
        assert!(p.app.page() == Page::Flying && p.app.dogfight().phase.is_on());
    }
}

/// A fight is over as soon as something else has begun, wherever that was chosen.
#[test]
fn a_fight_is_left_behind_by_the_next_flight() {
    let mut p = Player::with("", Device::Pad);
    p.line("dogfight");
    assert!(p.app.dogfight().phase.is_on());
    p.app.fly_to(Go::KnikArm, &DeviceInput::default());
    p.wait(5);
    assert!(!p.app.dogfight().phase.is_on());
    p.app.pause();
    assert!(!p.names().contains(&"newfight".to_string()), "{:?}", p.names());
}

/// Whoever pauses as the opening is still swinging round and chooses the car sees the car's page, and not the one that waits for
/// the first press of the fight. A loading note of what the page had begun with is gone as well.
#[test]
fn the_opening_leaves_nothing_behind_on_what_is_chosen() {
    for device in [Device::Pad, Device::Remote, Device::Keyboard] {
        for go in [Go::Drive, Go::Rally, Go::KnikArm] {
            let mut app = App::new(Box::new(LAND.clone()), b"begun yes\n", false);
            app.set_far(true);
            app.set_shape((1_920, 1_080));
            app.open_front();
            let mut p = Player { app, time: 0.0, device };
            p.wait(4);
            assert!(p.app.dogfight().waits, "{device:?}");
            let input = if device == Device::Keyboard { DeviceInput { keys: key::ESCAPE, keys_pressed: key::ESCAPE, ..Default::default() } } else { DeviceInput { buttons: button::MENU, pressed: button::MENU, ..Default::default() } };
            p.frame(input);
            p.wait(2);
            assert_eq!(p.app.page(), Page::Paused, "{device:?}");
            p.app.fly_to(go, &DeviceInput::default());
            p.wait(30);
            assert!(p.app.page() == Page::Flying && !p.app.dogfight().waits && !p.app.dogfight().phase.is_on(), "{device:?} {go:?}");
        }
    }
}
