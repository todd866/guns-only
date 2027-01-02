//! A flight in the helicopter as the game holds it: the sortie the player chose, their hands, the camera
//! behind it, and what to tell them.

use crate::couch::PLACES;
use crate::crew::Crew;
use crate::hands::Order;
use crate::helo::{Ask, HeloFlight, Job, Sortie};
use crate::helo_hands::HeloHands;
use crate::helo_view::HeloChase;
use crate::land::Land;
use crate::scene::{Kind, Outcome, Push, Scene};
use guns_core::math::wrap_pi;
use guns_core::{Device, DeviceInput, Frame, JetFrame, V3, button, key};
use guns_flight::helo::jobs::Stage;
use guns_flight::helo::{Broken, Help};
use guns_render::land::Visitor;

/// How long another go is offered in the air after someone has been brought aboard, seconds.
const OFFER: f64 = 12.0;
/// The first words stay until the player has moved something for this long.
const LEARNT: f64 = 2.5;
/// The wind the hover practice is flown in, knots.
const LESSON_AIR: f64 = 5.0;

pub struct HeloPlay {
    pub flight: HeloFlight,
    pub front: bool,
    pub pilot: usize,
    pub observer: Option<crate::hands::Look>,
    pub zoom: bool,
    pub(crate) storm: Option<crate::storm::Storm>,
    pub raid: Option<crate::raid::Raid>,
    pub hands: HeloHands,
    pub chase: HeloChase,
    /// Who waits on the ground.
    pub visitors: Vec<Visitor>,
    ask: Ask,
    /// Somebody talks the player through it.
    pub scene: Option<Scene>,
    /// Two people work it, or one and the computer.
    pub crew: Option<Crew>,
    push: Push,
    /// Seconds since the job was done.
    done: Option<f64>,
    /// Seconds that the player has been moving it.
    moved: f64,
    /// What the last input came from: keys, a controller, or one thumb (None). It decides which hover lesson is flown.
    from: Option<bool>,
    /// The lesson was changed under the flight, and the flight has to be given its air again.
    fresh: bool,
}

impl HeloPlay {
    pub fn new(sortie: Sortie, help: Help, land: &dyn Land) -> HeloPlay {
        let mut flight = HeloFlight::new(sortie, land);
        flight.in_rough_air(None);
        HeloPlay {
            storm: None,
            raid: None,
            front: false,
            pilot: 0,
            observer: None,
            zoom: false,
            visitors: sortie.visitors(),
            flight,
            hands: if sortie.job == Job::Gunship { HeloHands::eased(help) } else { HeloHands::with(help) },
            chase: HeloChase::default(),
            ask: Ask::default(),
            scene: None,
            crew: None,
            push: Push::default(),
            done: None,
            moved: 0.0,
            from: None,
            fresh: false,
        }
    }

    /// The hover practice, on keys or on a controller, from its `lesson`th lesson: the first, or the one a crash was in.
    pub fn practice(lesson: usize, keys: bool, help: Help, land: &dyn Land) -> HeloPlay {
        let mut out = HeloPlay { from: Some(keys), ..HeloPlay::scene(Kind::Hover, None, 0.0, help, land) };
        out.scene = Some(Scene::practice(lesson, keys));
        out.flight.in_rough_air(Some(LESSON_AIR));
        out
    }
    /// A scene, with what came of the hover before it and the minutes of daylight already gone.
    pub fn scene(kind: Kind, before: Option<Outcome>, minutes: f64, help: Help, land: &dyn Land) -> HeloPlay {
        let scene = Scene::new(kind, before, minutes);
        HeloPlay { visitors: scene.company(), scene: Some(scene), flight: if matches!(kind, Kind::Snow | Kind::Auto) { HeloFlight::new(Scene::sortie(kind), land) } else { HeloFlight::settled(Scene::sortie(kind), land) }, ..HeloPlay::new(Scene::sortie(kind), help, land) }
    }

    /// For a crew of two.
    pub fn crew(help: Help, land: &dyn Land) -> HeloPlay {
        HeloPlay { crew: Some(Crew::new(help)), ..HeloPlay::new(Crew::sortie(), help, land) }
    }

    /// Somebody joins a rescue that one person began.
    pub fn becomes_a_crew(&mut self) {
        if self.crew.is_none() && self.takes_two() && self.flight.sortie().job != Job::Gunship {
            self.crew = Some(Crew::new(self.hands.help));
            self.done = None;
        }
    }
    /// There is a winch to work, and nobody who talks as if they worked it.
    pub fn takes_two(&self) -> bool {
        self.flight.sortie().job == Job::Gunship || self.crew.is_some() || self.scene.is_none() && matches!(self.flight.sortie().job, Job::Winch { .. }) && self.flight.stage() != Stage::Done
    }

    /// Everybody's controls, once for each picture.
    pub fn read_crew(&mut self, everybody: &[Option<DeviceInput>; PLACES], dt: f64) -> Vec<(usize, Order)> {
        let Some(crew) = &mut self.crew else { return Vec::new() };
        let orders = crew.read(everybody, &self.flight, dt);
        self.hands.look = crew.pilot.map(|i| crew.hands[i].look).unwrap_or_default();
        orders
    }

    pub fn storm(sortie: Sortie, help: Help, land: &dyn Land) -> Self {
        let mut play = Self::new(sortie, help, land);
        play.flight = HeloFlight::settled(sortie, land);
        play.storm = Some(crate::storm::Storm::new(&play.flight, land));
        play
    }

    /// Attack helicopter raid over Turnagain Arm (engaged immediately or in apron standby).
    pub fn raid(sortie: Sortie, seed: u64, easy: bool, known_lessons: u8, engaged: bool, help: Help, land: &dyn Land) -> Self {
        let mut play = Self::new(sortie, help, land);
        play.raid = Some(if engaged {
            crate::raid::Raid::new(seed, easy, known_lessons, sortie.snow, land)
        } else {
            crate::raid::Raid::standby(seed, easy, known_lessons, sortie.snow, land)
        });
        play
    }

    /// Replay a single part of the Turnagain Arm raid from its place on the map, keeping its best time.
    pub fn raid_part(
        stage: crate::raid::Stage,
        seed: u64,
        easy: bool,
        known_lessons: u8,
        best: Option<f64>,
        help: Help,
        land: &dyn Land,
    ) -> Self {
        let (from, heading) = if land.map().northern {
            stage.checkpoint()
        } else {
            ((0.0, (stage as usize as f64) * 1400.0), 0.0)
        };
        let sortie = Sortie::gunship(from, heading, crate::raid::START_HEIGHT_M);
        let mut play = Self::new(sortie, help, land);
        play.raid = Some(crate::raid::Raid::solo(stage, seed, easy, known_lessons, sortie.snow, best, land));
        play
    }

    /// The same from its beginning.
    pub fn again(&self, help: Help, land: &dyn Land) -> HeloPlay {
        if self.storm.is_some() { return Self::storm(*self.flight.sortie(), help, land); }
        if let Some(raid) = &self.raid {
            if let Some(stage) = raid.solo_stage {
                return Self::raid_part(stage, raid.seed.wrapping_add(1), raid.easy, raid.hands.known, raid.solo_best, help, land);
            }
            return Self::raid(*self.flight.sortie(), raid.seed.wrapping_add(1), raid.easy, raid.hands.known, raid.engaged, help, land);
        }
        if let Some(crew) = &self.crew {
            let (crew, flight) = crew.again(land);
            return HeloPlay { crew: Some(crew), flight, ..HeloPlay::new(Crew::sortie(), help, land) };
        }
        match &self.scene {
            // A crash in the practice begins the lesson it was in again.
            Some(scene) if scene.kind() == Kind::Hover && self.from.is_some() => HeloPlay::practice(scene.lesson().unwrap_or(0), self.from == Some(true), help, land),
            Some(scene) => HeloPlay::scene(scene.kind(), None, 0.0, help, land),
            None => HeloPlay::new(*self.flight.sortie(), help, land),
        }
    }

    pub fn follow(&mut self, shown: &JetFrame, dt: f64) {
        self.chase.follow(shown, dt);
    }

    /// Read the controls, once for each picture.
    pub fn read(&mut self, input: &DeviceInput, dt: f64) -> Vec<Order> {
        let device = Device::from_u32(input.device);
        let now = match device {
            Device::Pad => Some(false),
            Device::Keyboard => Some(true),
            _ => None,
        };
        if let Some(scene) = self.scene.as_mut().filter(|s| s.kind() == Kind::Hover)
            && device != Device::None
            && self.from != now
        {
            // Keys or a controller picked up where a thumb was flying, or the other way round: the lesson begins again, the
            // one it was in.
            self.from = now;
            self.fresh = true;
            *scene = match now {
                Some(keys) => Scene::practice(scene.lesson().unwrap_or(0), keys),
                None => Scene::new(Kind::Hover, None, 0.0),
            };
        }
        if let Some(scene) = &self.scene {
            // In the practice the player has the controls the instructor leaves, where the hands have them.
            if scene.kind() == Kind::Hover && self.from.is_some() {
                self.hands.holds(scene.holding());
                self.hands.fixed = scene.steadied().is_some();
                if let Some(on) = scene.steadied() {
                    self.hands.help = if on { Help::Steady } else { Help::None };
                }
                let (ask, orders) = self.hands.fly(input, &self.flight, self.offers_another(), dt);
                self.ask = ask;
                return orders;
            }
            let (push, mut orders) = self.hands.push(input, dt);
            self.push = push;
            let press = input.pressed & (button::A | button::CLICK) != 0 || input.keys_pressed & key::ENTER != 0;
            if press && self.offers_another() {
                orders = vec![Order::Again];
            }
            return orders;
        }
        let mut controls = *input;
        if let Some(storm) = &mut self.storm {
            storm.read(input);
            controls.keys &= !key::SPACE;
            controls.keys_pressed &= !key::SPACE;
            controls.pressed &= !button::A;
            controls.buttons &= !button::A;
        }
        let input = &controls;
        let offered = self.offers_another();
        let (ask, orders) = self.hands.fly(input, &self.flight, offered, dt);
        if ask.moves() {
            self.moved += dt;
        }
        self.ask = ask;
        orders
    }

    /// Read one- or two-player raid controls alongside helicopter flight controls.
    pub fn read_raid(&mut self, pilot: &DeviceInput, gunner: Option<&DeviceInput>, land: &dyn Land, dt: f64) -> Vec<Order> {
        let filtered = if let Some(raid) = &mut self.raid {
            let f = raid.read(pilot, gunner, &self.flight, land, dt);
            if raid.intent.swap_seats && gunner.is_some() {
                self.pilot = 1 - self.pilot;
            }
            f
        } else {
            *pilot
        };
        let offered = self.offers_another();
        let (ask, orders) = self.hands.fly(&filtered, &self.flight, offered, dt);
        if ask.moves() {
            self.moved += dt;
        }
        self.ask = ask;
        orders
    }

    /// Nobody is at the controls: it stays where it is.
    pub fn rest(&mut self) {
        self.ask = Ask::default();
        self.push = Push::default();
        if let Some(raid) = &mut self.raid {
            raid.hands.rest();
        }
    }

    pub fn step(&mut self, land: &dyn Land) {
        if let Some(crew) = &mut self.crew {
            return crew.step(&mut self.flight, land);
        }
        if let Some(scene) = &mut self.scene {
            if self.fresh {
                self.flight.in_rough_air(self.from.map(|_| LESSON_AIR));
                self.fresh = false;
            }
            // The practice takes the player's controls from the hands; the other scenes only what a thumb pushes.
            let player = match &self.ask {
                Ask::Sticks(ask, _) if scene.kind() == Kind::Hover && self.from.is_some() => Some(ask),
                _ => None,
            };
            scene.step(&self.push, player, &mut self.flight, land);
            self.done = match self.done {
                Some(t) => Some(t + guns_core::DT),
                None => scene.outcome().map(|_| 0.0),
            };
            return;
        }
        // Where the boat or the landing spot is from the nose, for a look at it.
        self.hands.glance_at = self.flight.goal(land).map(|at| wrap_pi((at - self.flight.helo.pos).flat().heading() - self.flight.helo.att.heading_pitch_bank().0));
        if let Some(raid) = &self.raid {
            raid.adjust_ask(&mut self.ask, &self.flight, land);
        }
        self.flight.step(&self.ask, land);
        if let Some(raid) = &mut self.raid {
            let look = self.observer.unwrap_or(self.hands.look);
            let sight = (self.flight.helo.att * guns_core::Quat::from_heading_pitch_bank(look.right, look.up, 0.0)).forward();
            raid.step(&mut self.flight, sight, land);
            if raid.wants_retry {
                let sortie = raid.retry_checkpoint(land);
                self.flight = HeloFlight::new(sortie, land);
                self.flight.in_rough_air(None);
                self.ask = Ask::default();
            }
            HeloHands::after_first_tick(&mut self.ask);
            return;
        }
        if let Some(storm) = &mut self.storm {
            if self.flight.crashed.is_none() { storm.step(&self.flight, land); }
            HeloHands::after_first_tick(&mut self.ask);
            return;
        }
        HeloHands::after_first_tick(&mut self.ask);
        self.done = match self.done {
            Some(t) => Some(t + guns_core::DT),
            None => (self.flight.stage() == Stage::Done).then_some(0.0),
        };
    }

    /// One aircraft, one pair of flight controls. The other stick only moves the optics.
    pub fn observe(&mut self, hand: Option<&DeviceInput>, dt: f64) {
        let Some(hand) = hand else { self.observer = None; self.zoom = false; return };
        let look = self.observer.get_or_insert_with(Default::default);
        let axis = |k: usize| {
            let v = if hand.right[k].abs()>0.12 { hand.right[k] } else { hand.left[k] };
            if v.abs()>0.12 { f64::from(v) } else { 0.0 }
        };
        let rate = if self.zoom { 0.55 } else { 1.65 };
        look.right = (look.right + axis(0)*rate*dt).clamp(-1.6,1.6);
        look.up = (look.up + axis(1)*rate*dt).clamp(-0.95,0.3);
        if hand.pressed & (button::A | button::CLICK) != 0 { self.zoom = !self.zoom; }
        if hand.pressed & button::R3 != 0 { *look = Default::default(); }
    }

    pub fn tandem_view(&self, jet: &JetFrame, seat: usize) -> (guns_render::Camera, guns_render::Seat) {
        let (shake_p, shake_r) = self.raid.as_ref().map_or((0.0, 0.0), crate::raid::Raid::camera_shake);
        let zoomed = self.zoom || self.raid.as_ref().is_some_and(|r| r.intent.zoom);
        if seat == self.pilot {
            let (mut cam, s) = crate::helo_view::tandem(jet, self.hands.look, false);
            cam.att = cam.att * guns_core::Quat::from_heading_pitch_bank(0.0, shake_p, shake_r);
            return (cam, s);
        }
        let look = self.observer.unwrap_or_default();
        if !zoomed {
            // Front-seat gunner sits in the forward cockpit station and sees no helmet ahead.
            let (mut cam, s) = crate::helo_view::tandem(jet, look, true);
            cam.att = cam.att * guns_core::Quat::from_heading_pitch_bank(0.0, shake_p, shake_r);
            return (cam, s);
        }
        let att = jet.att * guns_core::Quat::from_heading_pitch_bank(look.right, look.up + shake_p, shake_r);
        let eye = jet.pos + jet.att.rotate(guns_core::v3(0.0, -0.32, 4.52)) + att.forward() * 0.95;
        let fov_y = guns_core::units::deg(19.0);
        (guns_render::Camera { eye, att, fov_y, near: 0.05 }, guns_render::Seat::Outside)
    }

    pub fn frame(&self, land: &dyn Land) -> Frame {
        let mut frame = self.flight.frame(land);
        if self.flight.sortie().job == Job::Gunship {
            if let Some(raid) = &self.raid
                && raid.engaged
            {
                let look = self.observer.unwrap_or(self.hands.look);
                let aim = if raid.arms.locked.is_some() {
                    [raid.arms.turret[0] as f32, raid.arms.turret[1] as f32]
                } else {
                    [look.right.clamp(-1.5, 1.5) as f32, look.up.clamp(-1.05, 0.2) as f32]
                };
                frame.player.surfaces.rotors.look = aim;
                frame.player.surfaces.rotors.flash = raid.arms.flash;
                frame.player.firing = raid.arms.flash > 0.1;
                frame.player.ammo = raid.arms.gun_rounds;
                frame.rounds = raid.rounds(frame.player.id);
            } else {
                let look = self.observer.unwrap_or(self.hands.look);
                frame.player.surfaces.rotors.look = [look.right.clamp(-1.6, 1.6) as f32, look.up.clamp(-0.95, 0.3) as f32];
            }
        }
        frame
    }

    /// The stabilisation as the cross on a controller has just switched it, once.
    pub fn switched(&mut self) -> Option<Help> {
        self.hands.switched.take()
    }

    #[cfg(test)]
    pub fn finish(&mut self) {
        self.done = Some(0.0);
    }

    /// The job is done, and a press begins it again.
    pub fn offers_another(&self) -> bool {
        self.flight.crashed.is_none() && self.done.is_some_and(|t| self.scene.is_some() || t < OFFER || self.flight.helo.on_ground())
    }

    /// How it went, once it is done.
    pub fn result(&self) -> Option<(&'static str, Option<u32>)> {
        if self.crew.is_some() {
            return None;
        }
        if let Some(scene) = &self.scene {
            return self.offers_another().then(|| match scene.kind() {
                Kind::Hover => ("SECONDS INSIDE", scene.outcome().map(|o| o.inside.round() as u32)),
                Kind::Snow => ("THREE CLEARINGS", None),
                Kind::Auto => ("DOWN FIVE TIMES", None),
                _ => ("ABOARD", None),
            });
        }
        self.offers_another().then(|| match self.flight.landing {
            Some(l) => ("DOWN AND SAFE", Some(l.grade(&self.flight.helo))),
            None => ("ABOARD", None),
        })
    }

    /// Height of the sea it flies over, if it is out at sea.
    pub fn sea(&self) -> Option<f64> {
        self.flight.sortie().ship.map(|s| s.from.y)
    }

    /// Where the ground or the sea is under a place.
    pub fn floor(&self, land: &dyn Land, at: V3) -> f64 {
        self.sea().unwrap_or_else(|| land.height(at.x, at.z))
    }

    /// What broke it.
    pub fn fault(&self) -> Option<&'static str> {
        Some(match self.flight.helo.broken? {
            Broken::Landing => "TOO HARD: THE WHEELS GAVE WAY",
            Broken::Rotor => "THE ROTOR HIT SOMETHING",
            Broken::Body => "IT ROLLED OVER",
            Broken::Water => "IT FILLED WITH WATER",
        })
    }

    /// The one thing to do next, and whether it is urgent.
    pub fn advice(&self, device: Device, land: &dyn Land) -> Option<(&'static str, bool)> {
        if self.storm.is_some() || self.raid.as_ref().is_some_and(|r| r.engaged) { return None; }
        let f = &self.flight;
        let per = |pad: &'static str, remote: &'static str, touch: [&'static str; 2], keys: &'static str| match device {
            Device::Pad => pad,
            Device::Remote => remote,
            // With a thumb, and tilted.
            Device::Touch => touch[usize::from(self.hands.tilted)],
            _ => keys,
        };
        // Somebody else is talking.
        if f.crashed.is_some() || self.scene.is_some() || self.crew.is_some() {
            return None;
        }
        if let Some((words, _)) = self.hands.said {
            return Some((words, false));
        }
        if f.helo.afloat > 0.0 {
            let words = per("ON THE WATER: RIGHT STICK UP TO CLIMB", "ON THE WATER: HOLD THE MIDDLE", ["ON THE WATER: HOLD +", "ON THE WATER: LEVER UP"], "ON THE WATER: HOLD W TO CLIMB");
            return Some((words, true));
        }
        if device == Device::Pad || device == Device::Keyboard {
            // What a controller or keys do is said once, at the beginning, and after that the cross on the glass says it.
            if self.moved < LEARNT && f.helo.on_ground() {
                let words = if device == Device::Pad { "RIGHT STICK UP TO LIFT OFF, AND FORWARD WITH THE LEFT TO GET GOING" } else { "HOLD W TO LIFT OFF" };
                return Some((words, false));
            }
        } else if self.moved < LEARNT {
            let words = if f.helo.on_ground() {
                per("", "HOLD THE MIDDLE TO LIFT OFF", ["HOLD + TO LIFT OFF", "LEVER UP TO LIFT OFF"], "")
            } else {
                per("", "RING: GO THAT WAY. LET GO: STOP", ["SLIDE TO GO, LIFT TO STOP", "TILT TO GO. IT LEVELS WITH THE PHONE"], "")
            };
            return Some((words, false));
        }
        let goal = f.goal(land)?;
        let away = (goal - f.helo.pos).flat().length();
        let words = match (f.sortie().job, f.stage()) {
            (_, Stage::Done | Stage::Failed) | (Job::None | Job::Gunship, _) => return None,
            (Job::Winch { .. }, Stage::Working) => "ON THE HOOK: HOLD STILL",
            (Job::Winch { .. }, _) if away < 9.0 => {
                per("HOLD D-PAD DOWN: THE HOOK", "PLAY / PAUSE: LOWER THE HOOK", ["TAP TO LOWER THE HOOK"; 2], "HOLD G TO LOWER THE HOOK")
            }
            (Job::Winch { .. }, _) => "STOP OVER THE SWIMMER",
            (_, Stage::Working) => "DOWN: LET IT SETTLE",
            // The middle moves least, and the top of the swell is where the deck is stillest.
            (Job::Deck, _) if away < 6.0 && f.helo.height < 6.0 => "LAND AT THE TOP OF THE SWELL",
            (Job::Deck, _) if (6.0..25.0).contains(&away) => "LOOK AT THE MIDDLE OF THE SHIP",
            _ if away < 6.0 => per("RIGHT STICK DOWN TO COME DOWN", "HOLD PLAY / PAUSE TO COME DOWN", ["HOLD - TO COME DOWN", "LEVER DOWN TO COME DOWN"], "HOLD S TO COME DOWN"),
            _ => "STOP OVER THE CIRCLE",
        };
        Some((words, false))
    }
}
