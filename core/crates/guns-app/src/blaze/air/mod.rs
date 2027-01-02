//! From above: a helicopter with a 1,200-litre bucket on a 30-metre long line, and a 17-tonne twin-turboprop
//! scooping aeroplane that skims the lake for ten seconds and drops six tonnes at once.
//!
//! Two players can fly both over the same fire in split screen. Alone, the player flies one aircraft (and can
//! swap between them) while the computer flies the other slowly and a little clumsily so the sky is busy
//! while the player's own loads decide the fire.

#[allow(clippy::disallowed_methods)] // only draws
pub mod page;
pub mod pilot;

use crate::blaze::{Blaze, hillside};
use crate::couch::PLACES;
use crate::hands::Order;
use crate::helo_hands::HeloHands;
use crate::helo_view;
use crate::land::Land;
use guns_core::frame::{Rotors, Surfaces};
use guns_core::math::{atan2, cos, lag, sin, smoothstep, wrap_pi};
use guns_core::units::{KT, deg};
use guns_core::{DT, Device, DeviceInput, Frame, JetFrame, JetId, JetKind, Livery, Quat, V3, v3};
use guns_flight::Atmosphere;
use guns_flight::helo::bucket::{self, Bucket};
use guns_flight::helo::{Ask as HeloAsk, Hands as HeloLaw, Helo, Help as HeloHelp, Start as HeloStart};
use guns_flight::scooper::{Autopilot, Hands as ScooperHands, HULL_STEP, Scooper, Start as ScooperStart};
use guns_render::guns_life::fire::{Jet, Stream};
use guns_render::guns_life::{Body, Puff, Shape};
use guns_render::{Camera, Seat};
use pilot::{AirBelow, HeloPilot, ScooperPilot};

pub const CRAFT_HELO: usize = 0;
pub const CRAFT_SCOOPER: usize = 1;

/// Seconds to hold after a bad water touch or hill collision before resetting cleanly over the lake.
const RESET_SECONDS: f64 = 3.0;
/// Seconds to drift over the steaming hill after the fire is out before showing the one-line summary.
const STEAM_SECONDS: f64 = 3.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum HeloView {
    #[default]
    Chase,
    /// Looking straight down the 30 m line from the open right-hand cabin door.
    Door,
    Cockpit,
}

impl HeloView {
    pub fn next(self) -> HeloView {
        match self {
            HeloView::Chase => HeloView::Door,
            HeloView::Door => HeloView::Cockpit,
            HeloView::Cockpit => HeloView::Chase,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ScooperView {
    #[default]
    Chase,
    /// Off the wing and a little above, where the hull, the floats and the water it lifts are seen.
    Wing,
}

impl ScooperView {
    /// The view button goes between two views from outside. There is no seat view: nobody is to sit in this
    /// aeroplane until its cockpit has been built in the workshop (see `work/fire-from-the-air.md`).
    pub fn next(self) -> ScooperView {
        match self {
            ScooperView::Chase => ScooperView::Wing,
            ScooperView::Wing => ScooperView::Chase,
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct SmoothChase {
    heading: f64,
    begun: bool,
}

pub struct HeloUnit {
    pub helo: Helo,
    pub bucket: Bucket,
    pub law: HeloLaw,
    pub hands: HeloHands,
    pub ask: HeloAsk,
    pub lever: f64,
    pub view: HeloView,
    chase: SmoothChase,
    pub bot: HeloPilot,
    pub broken_for: f64,
    pub drops: u32,
    pub before: Frame,
    pub now: Frame,
    pub shown: Frame,
}

pub struct ScooperUnit {
    pub scooper: Scooper,
    pub ap: Autopilot,
    pub hands: ScooperHands,
    pub throttle: f64,
    pub view: ScooperView,
    chase: SmoothChase,
    pub bot: ScooperPilot,
    pub broken_for: f64,
    pub drops: u32,
    pub before_pos: V3,
    pub before_att: Quat,
    pub shown_pos: V3,
    pub shown_att: Quat,
}

pub struct AirFire {
    pub helo: HeloUnit,
    pub scooper: ScooperUnit,
    /// Couch seat index (`0..PLACES`) flying `[CRAFT_HELO, CRAFT_SCOOPER]`, or `None` for the computer wingman.
    pub seats: [Option<usize>; 2],
    pub easy: [bool; PLACES],
    pub devices: [Device; PLACES],
    people: [bool; PLACES],
    /// Control hint shown once in a player's life when first loaded over the fire, and never again.
    pub drop_known: bool,
    hint_timer: f64,
    hint_craft: Option<usize>,
    /// Seconds elapsed since the fire reached an outcome.
    pub end_age: Option<f64>,
    pub time: f64,
    pub wants_again: bool,
    pub wants_leave: bool,
    cut: bool,
    /// Last burnt cell count pushed to the landscape renderer (throttles tree-square rebuilds).
    burnt_sent: usize,
    burnt_tick: u32,
}

impl AirFire {
    pub fn new(land: &dyn Land, easy: bool, drop_known: bool) -> AirFire {
        let helo = spawn_helo(land);
        let scooper = spawn_scooper(land);
        AirFire {
            helo,
            scooper,
            seats: [Some(0), None],
            easy: std::array::from_fn(|i| if i == 0 { easy } else { true }),
            devices: [Device::None; PLACES],
            people: [true, false, false, false],
            drop_known,
            hint_timer: 0.0,
            hint_craft: None,
            end_age: None,
            time: 0.0,
            wants_again: false,
            wants_leave: false,
            cut: true,
            burnt_sent: 0,
            burnt_tick: 0,
        }
    }

    pub fn take_cut(&mut self) -> bool {
        std::mem::take(&mut self.cut)
    }

    pub fn rest(&mut self) {
        self.helo.ask = HeloAsk { help: self.helo.hands.help, ..Default::default() };
    }

    /// Force 1 (solo) or 2 (split-screen helicopter + scooper) panes directly for tools & tests.
    pub fn set_panes(&mut self, panes: usize) {
        self.seats = if panes >= 2 { [Some(0), Some(1)] } else { [Some(0), None] };
        self.people = [true, panes >= 2, false, false];
        self.cut = true;
    }

    pub fn end_ready(&self) -> bool {
        self.end_age.is_some_and(|t| t >= STEAM_SECONDS)
    }

    /// Which aircraft indices are shown on screen (1 in solo, 2 in split screen).
    pub fn panes(&self) -> Vec<usize> {
        let mut seated: Vec<(usize, usize)> = [CRAFT_HELO, CRAFT_SCOOPER]
            .into_iter()
            .filter_map(|c| Some((self.seats[c]?, c)))
            .collect();
        seated.sort_unstable();
        if seated.is_empty() {
            vec![CRAFT_HELO]
        } else {
            seated.into_iter().map(|(_, c)| c).collect()
        }
    }

    pub fn craft_of(&self, seat: usize) -> Option<usize> {
        if self.seats[CRAFT_HELO] == Some(seat) {
            Some(CRAFT_HELO)
        } else if self.seats[CRAFT_SCOOPER] == Some(seat) {
            Some(CRAFT_SCOOPER)
        } else {
            None
        }
    }

    /// Update couch seats when a second player joins or leaves.
    pub fn meet(&mut self, people: [bool; PLACES]) {
        if people == self.people {
            return;
        }
        self.people = people;
        for slot in &mut self.seats {
            *slot = slot.filter(|&p| people[p]);
        }
        for p in (0..PLACES).filter(|&p| people[p]) {
            if self.craft_of(p).is_none() {
                if self.seats[CRAFT_HELO].is_none() {
                    self.seats[CRAFT_HELO] = Some(p);
                } else if self.seats[CRAFT_SCOOPER].is_none() {
                    self.seats[CRAFT_SCOOPER] = Some(p);
                }
            }
        }
        if self.seats[CRAFT_HELO].is_none() && self.seats[CRAFT_SCOOPER].is_none() {
            self.seats[CRAFT_HELO] = Some(0);
        }
        self.cut = true;
    }

    /// Swap seats (in solo: jump between helicopter and scooping aeroplane; in co-op: trade aircraft).
    pub fn swap_craft(&mut self) {
        self.seats.swap(CRAFT_HELO, CRAFT_SCOOPER);
        self.cut = true;
    }

    /// Change camera view for the given couch player.
    pub fn change_view(&mut self, seat: usize) {
        match self.craft_of(seat) {
            Some(CRAFT_HELO) => {
                self.helo.view = self.helo.view.next();
                self.cut = true;
            }
            Some(CRAFT_SCOOPER) => {
                self.scooper.view = self.scooper.view.next();
                self.cut = true;
            }
            _ => {}
        }
    }

    /// Active one-time drop control hint for `craft`, or `None` once learnt.
    pub fn active_hint(&self, craft: usize) -> Option<&'static str> {
        if self.hint_timer <= 0.0 || self.hint_craft != Some(craft) {
            return None;
        }
        let dev = self.seats[craft].map_or(Device::Keyboard, |s| self.devices[s]);
        Some(match dev {
            Device::Pad => "PRESS A TO DROP",
            Device::Remote => "CLICK TO DROP",
            Device::Touch => "TAP TO DROP",
            Device::Keyboard | Device::None => "PRESS SPACE TO DROP",
        })
    }

    /// Read controls for every seated player on this picture.
    pub fn read(&mut self, everybody: &[Option<DeviceInput>; PLACES], land: &dyn Land, dt: f64) -> Vec<(usize, Order)> {
        let mut orders = Vec::new();
        for (seat, input) in everybody.iter().enumerate() {
            let Some(input) = input else { continue };
            self.devices[seat] = Device::from_u32(input.device);
            let Some(craft) = self.craft_of(seat) else { continue };
            let easy = self.easy[seat];
            let act = if craft == CRAFT_HELO {
                let (ask, act) = pilot::read_helo(&mut self.helo, input, easy, dt);
                self.helo.ask = ask;
                act
            } else {
                let (hands, act) = pilot::read_scooper(&mut self.scooper, input, easy, land, dt);
                self.scooper.hands = hands;
                act
            };

            // One press leaves cleanly at any time.
            if act.leave {
                self.wants_leave = true;
                return orders;
            }
            if self.end_ready() {
                if act.again {
                    self.wants_again = true;
                    return orders;
                }
                if act.pause {
                    self.wants_leave = true;
                    return orders;
                }
            }

            if act.pause {
                orders.push((seat, Order::Pause));
            }
            if act.view {
                self.change_view(seat);
            }
            if act.swap {
                self.swap_craft();
            }
            if act.drop {
                let dropped = if craft == CRAFT_HELO {
                    self.helo.bucket.release()
                } else {
                    self.scooper.scooper.release()
                };
                if dropped {
                    if craft == CRAFT_HELO {
                        self.helo.drops += 1;
                    } else {
                        self.scooper.drops += 1;
                    }
                    self.drop_known = true;
                    self.hint_timer = 0.0;
                }
            }
        }
        orders
    }

    /// One simulation tick (`DT`), pouring water into `blaze` before `blaze.step(land)` runs.
    pub fn step(&mut self, blaze: &mut Blaze, land: &dyn Land) {
        self.time += DT;
        self.burnt_tick = self.burnt_tick.wrapping_add(1);
        let below = AirBelow { land };
        let wind = |p: V3| blaze.fire.air.wind + blaze.fire.updraught(p);

        // --- 1. Helicopter + 30 m bucket ---
        let helo_is_bot = self.seats[CRAFT_HELO].is_none();
        let helo_easy = self.seats[CRAFT_HELO].is_none_or(|s| self.easy[s] || matches!(self.devices[s], Device::Remote | Device::Touch));
        if self.helo.helo.broken.is_some() {
            self.helo.broken_for += DT;
            self.helo.helo.step(&Default::default(), wind, &below, None);
            if self.helo.broken_for >= RESET_SECONDS {
                let view = self.helo.view;
                let drops = self.helo.drops;
                self.helo = spawn_helo(land);
                self.helo.view = view;
                self.helo.drops = drops;
                self.cut = true;
            }
        } else {
            let (mut ask, bot_drop) = if helo_is_bot {
                self.helo.bot.step(&self.helo.helo, &self.helo.bucket, blaze, land, self.time)
            } else {
                (self.helo.ask, false)
            };
            if bot_drop && self.helo.bucket.release() {
                self.helo.drops += 1;
            }
            // Under Easy, feed gentle swing-calming motion into the helicopter's easy stick while hovering/dipping.
            if helo_easy && self.helo.helo.vel.flat().length() < 10.0 {
                let calm = self.helo.bucket.calm_swing(&self.helo.helo);
                let hdg = self.helo.helo.att.heading_pitch_bank().0;
                let fwd = V3::from_heading(hdg, 0.0);
                let right = v3(fwd.z, 0.0, -fwd.x);
                ask.pitch = (ask.pitch - calm.dot(fwd) / 48.0).clamp(-1.0, 1.0);
                ask.roll = (ask.roll + calm.dot(right) / 14.0).clamp(-1.0, 1.0);
            }
            let sticks = self.helo.law.sticks(&ask, &self.helo.helo, &below);
            let pull = self.helo.bucket.pull(&self.helo.helo);
            self.helo.helo.step(&sticks, wind, &below, pull);
            if let Some(pour) = self.helo.bucket.step(&self.helo.helo, wind, &below, helo_easy) {
                blaze.spray.pour(
                    &Jet { at: pour.at, speed: pour.speed, litres: pour.litres_per_sec, stream: Stream::Bucket },
                    0,
                );
            }
        }
        let next_helo = helo_frame(&self.helo, land, self.time);
        self.helo.before = std::mem::replace(&mut self.helo.now, next_helo);

        // --- 2. Scooping aeroplane ---
        let scoop_is_bot = self.seats[CRAFT_SCOOPER].is_none();
        let scoop_easy = self.seats[CRAFT_SCOOPER].is_none_or(|s| self.easy[s] || matches!(self.devices[s], Device::Remote | Device::Touch));
        self.scooper.before_pos = self.scooper.scooper.pos;
        self.scooper.before_att = self.scooper.scooper.att;
        if self.scooper.scooper.broken.is_some() {
            self.scooper.broken_for += DT;
            self.scooper.scooper.step(&ScooperHands::default(), wind, &below, scoop_easy);
            if self.scooper.broken_for >= RESET_SECONDS {
                let view = self.scooper.view;
                let drops = self.scooper.drops;
                self.scooper = spawn_scooper(land);
                self.scooper.view = view;
                self.scooper.drops = drops;
                self.cut = true;
            }
        } else {
            let (hands, bot_drop) = if scoop_is_bot {
                self.scooper.bot.step(&self.scooper.scooper, blaze, land)
            } else {
                (self.scooper.hands, false)
            };
            if bot_drop && self.scooper.scooper.release() {
                self.scooper.drops += 1;
            }
            if let Some(drop) = self.scooper.scooper.step(&hands, wind, &below, scoop_easy) {
                blaze.spray.pour(
                    &Jet { at: drop.at, speed: drop.speed, litres: drop.litres_per_sec, stream: Stream::Tank },
                    1,
                );
            }
        }

        // --- 3. One-time drop hint trigger ---
        if !self.drop_known && self.hint_timer <= 0.0 {
            let fire_mid = blaze.middle();
            for craft in [CRAFT_HELO, CRAFT_SCOOPER] {
                if self.seats[craft].is_none() {
                    continue;
                }
                let ready = if craft == CRAFT_HELO {
                    self.helo.bucket.litres > 400.0 && (self.helo.helo.pos - fire_mid).flat().length() < 260.0
                } else {
                    self.scooper.scooper.water > 1_500.0 && (self.scooper.scooper.pos - fire_mid).flat().length() < 480.0
                };
                if ready {
                    self.hint_timer = 5.0;
                    self.hint_craft = Some(craft);
                    self.drop_known = true;
                    break;
                }
            }
        }
        if self.hint_timer > 0.0 {
            self.hint_timer = (self.hint_timer - DT).max(0.0);
        }

        // --- 4. Outcome timer (3 seconds over the steaming hill) ---
        if blaze.outcome().is_some() {
            self.end_age = Some(self.end_age.unwrap_or(0.0) + DT);
        }
    }

    /// Interpolate rendered poses and smooth chase cameras once per picture.
    pub fn follow(&mut self, blend: f64, dt: f64) {
        self.helo.shown = Frame::blend(&self.helo.before, &self.helo.now, blend);
        let h_hdg = self.helo.shown.player.att.heading_pitch_bank().0;
        if !self.helo.chase.begun {
            self.helo.chase = SmoothChase { heading: h_hdg, begun: true };
        }
        self.helo.chase.heading = wrap_pi(self.helo.chase.heading + wrap_pi(h_hdg - self.helo.chase.heading) * lag(dt, 0.50));

        self.scooper.shown_pos = self.scooper.before_pos.lerp(self.scooper.scooper.pos, blend);
        self.scooper.shown_att = self.scooper.before_att.nlerp(self.scooper.scooper.att, blend);
        let s_hdg = self.scooper.shown_att.heading_pitch_bank().0;
        if !self.scooper.chase.begun {
            self.scooper.chase = SmoothChase { heading: s_hdg, begun: true };
        }
        self.scooper.chase.heading = wrap_pi(self.scooper.chase.heading + wrap_pi(s_hdg - self.scooper.chase.heading) * lag(dt, 0.35));
    }

    /// Return updated burnt-tree mask for the renderer whenever >= 4 more hillside cells char.
    pub fn take_burnt_update(&mut self, blaze: &Blaze) -> Option<guns_render::land::Burnt> {
        if !self.burnt_tick.is_multiple_of(90) {
            return None;
        }
        let charred = blaze.fire.cells().iter().filter(|c| c.fuel.is_wild() && c.left < 0.72).count();
        if charred >= self.burnt_sent + 4 {
            self.burnt_sent = charred;
            return blaze.burnt_mask();
        }
        None
    }

    /// Aircraft frame for the given pane (`CRAFT_HELO` or `CRAFT_SCOOPER`).
    pub fn frame(&self, pane_craft: usize) -> Frame {
        let mut f = self.helo.shown.clone();
        if pane_craft == CRAFT_SCOOPER {
            // Put the helicopter in `others` so the scooper pilot sees it flying over the fire!
            let helo_jet = f.player;
            f.others.push(helo_jet);
            f.player = JetFrame {
                id: JetId(2),
                kind: JetKind::Car, // Scooper mesh is drawn via `Life` bodies so cockpit glass & hull work cleanly.
                pos: self.scooper.shown_pos,
                att: self.scooper.shown_att,
                vel: self.scooper.scooper.vel,
                agl: self.scooper.scooper.height,
                ..Default::default()
            };
        }
        f
    }

    /// Camera and seat for `pane_craft`.
    pub fn camera(&self, pane_craft: usize, land: &dyn Land) -> (Camera, Seat) {
        if pane_craft == CRAFT_HELO {
            let jet = &self.helo.shown.player;
            match self.helo.view {
                HeloView::Cockpit => helo_view::cockpit(jet, Default::default()),
                HeloView::Door => {
                    // Open right-hand cabin doorway looking straight down the 30 m line at the bucket!
                    let eye = self.helo.helo.place(v3(1.18, -0.05, 0.25));
                    let look_at = self.helo.bucket.pos - V3::UP * 1.5;
                    let dir = (look_at - eye).unit_or(-V3::UP);
                    let ref_up = self.helo.helo.att.forward();
                    (Camera { eye, att: Quat::look(dir, ref_up), fov_y: deg(58.0), near: 0.2 }, Seat::Outside)
                }
                HeloView::Chase => {
                    let hdg = self.helo.chase.heading;
                    let att = Quat::from_heading_pitch_bank(hdg, deg(-15.0), 0.0);
                    let mid = jet.pos - V3::UP * 9.5;
                    let mut eye = mid - att.forward() * 44.0 + V3::UP * 4.5;
                    eye.y = eye.y.max(land.height(eye.x, eye.z) + 2.5);
                    (Camera { eye, att: Quat::look(mid - eye, V3::UP), fov_y: deg(54.0), near: 0.3 }, Seat::Outside)
                }
            }
        } else {
            let pos = self.scooper.shown_pos;
            let att = self.scooper.shown_att;
            match self.scooper.view {
                ScooperView::Wing => {
                    // Beside the left wing tip and above it, looking in at the hull: level with the horizon.
                    let hdg = self.scooper.chase.heading;
                    let level = Quat::from_heading_pitch_bank(hdg, 0.0, 0.0);
                    let mid = pos + V3::UP * 0.8;
                    let mut eye = mid - level.right() * 26.0 + level.forward() * 6.0 + V3::UP * 7.0;
                    eye.y = eye.y.max(land.height(eye.x, eye.z) + 2.5);
                    let _ = att;
                    (Camera { eye, att: Quat::look(mid - eye, V3::UP), fov_y: deg(50.0), near: 0.3 }, Seat::Outside)
                }
                ScooperView::Chase => {
                    let hdg = self.scooper.chase.heading;
                    let behind = Quat::from_heading_pitch_bank(hdg, deg(-8.0), 0.0);
                    let mid = pos + V3::UP * 1.4;
                    let mut eye = mid - behind.forward() * 34.0 + V3::UP * 5.2;
                    eye.y = eye.y.max(land.height(eye.x, eye.z) + 2.5);
                    (Camera { eye, att: Quat::look(mid - eye, V3::UP), fov_y: deg(54.0), near: 0.3 }, Seat::Outside)
                }
            }
        }
    }

    /// Living bodies for `pane_craft`: bucket, 30 m long line, scooping aeroplane (+ solid cockpit),
    /// soft ground aim ring, and dark wet firebreak patches.
    pub fn bodies(&self, pane_craft: usize, blaze: &Blaze, land: &dyn Land) -> Vec<Body> {
        let mut out = Vec::with_capacity(96);

        // 1. Collapsible firefighting bucket + 30 m long-line cable segments.
        let hook = self.helo.helo.place(bucket::HOOK);
        let bpos = self.helo.bucket.pos;
        let line_vec = hook - bpos;
        let line_len = line_vec.length().max(0.5);
        let line_up = line_vec * (1.0 / line_len);
        let b_hdg = self.helo.helo.att.heading_pitch_bank().0;
        let tilt = Quat::from_heading_pitch_bank(b_hdg, self.helo.bucket.tip * deg(72.0), 0.0);
        out.push(Body {
            shape: Shape::FireBucket,
            at: bpos,
            turn: tilt,
            scale: 1.0,
            tint: [1.0; 3],
            pose: [0.0; 4],
            vel: self.helo.bucket.vel,
        });
        // Three 10 m cable segments spanning from bucket swivel (bpos + 2.25*up) to helicopter belly hook.
        let swivel = bpos + line_up * 2.25;
        let span = (hook - swivel).length().max(0.1);
        let seg_dir = (hook - swivel) * (1.0 / span);
        // FireLine lies along +Y (0..10 m); align +Y to `seg_dir`.
        let seg_turn = align_y_to(seg_dir);
        for k in 0..3 {
            let t = (k as f64 / 3.0) * (span - 10.0).max(0.0);
            let at = swivel + seg_dir * t;
            out.push(Body {
                shape: Shape::FireLine,
                at,
                turn: seg_turn,
                scale: 1.0,
                tint: [1.0; 3],
                pose: [0.0; 4],
                vel: self.helo.helo.vel,
            });
        }

        // 2. Scooping aeroplane (hull, high wing + spinning props + tip floats, glazing, solid cab + dials).
        let spos = self.scooper.shown_pos;
        let satt = self.scooper.shown_att;
        let svel = self.scooper.scooper.vel;
        let spose = [self.scooper.scooper.turned as f32, 0.0, 1.0, 0.0];
        // No cab inside: through the glass one sees the dark of the flight deck, not its stand-in boxes.
        for shape in [Shape::Scooper, Shape::ScooperWings, Shape::ScooperGlass] {
            out.push(Body { shape, at: spos, turn: satt, scale: 1.0, tint: [1.0; 3], pose: spose, vel: svel });
        }

        // 3. Soft ground drop aim mark for whichever aircraft this pane belongs to, when loaded over land near the fire.
        let fire_mid = blaze.middle();
        let b = &self.helo.bucket;
        let sc = &self.scooper.scooper;
        if pane_craft == CRAFT_HELO
            && b.litres > 120.0
            && !b.over_water
            && !b.in_water
            && !b.dumping
            && (self.helo.helo.pos - fire_mid).flat().length() < 650.0
        {
            let hit = b.impact(&self.helo.helo, blaze.fire.air.wind, |e, n| land.height(e, n));
            if !land.wet(hit.x, hit.z) {
                out.push(Body {
                    shape: Shape::DropMark,
                    at: hit,
                    turn: Quat::IDENTITY,
                    scale: 1.0,
                    tint: [1.0; 3],
                    pose: [0.0; 4],
                    vel: V3::ZERO,
                });
            }
        } else if pane_craft == CRAFT_SCOOPER
            && sc.water > 500.0
            && !sc.over_water
            && !sc.on_step
            && !sc.dumping
            && (spos - fire_mid).flat().length() < 900.0
        {
            let hit = sc.impact(blaze.fire.air.wind, |e, n| land.height(e, n));
            if !land.wet(hit.x, hit.z) {
                out.push(Body {
                    shape: Shape::DropMark,
                    at: hit,
                    turn: Quat::IDENTITY,
                    scale: 1.45,
                    tint: [1.0; 3],
                    pose: [0.0; 4],
                    vel: V3::ZERO,
                });
            }
        }

        // 4. Darkened wet strip patches so players see their wet firebreak stopping the flames.
        let mut wet_drawn = 0usize;
        for c in blaze.fire.cells() {
            if c.fuel.is_wild() && c.wet > 0.25 && wet_drawn < 120 {
                out.push(Body {
                    shape: Shape::WetPatch,
                    at: v3(c.at.x, land.height(c.at.x, c.at.z), c.at.z),
                    turn: Quat::from_heading_pitch_bank(hillside::HEADING, 0.0, 0.0),
                    scale: 1.0,
                    tint: [1.0; 3],
                    pose: [0.0; 4],
                    vel: V3::ZERO,
                });
                wet_drawn += 1;
            }
        }

        out
    }

    /// Spray, runoff and splash puffs for both aircraft.
    pub fn puffs(&self, eye: V3, land: &dyn Land) -> Vec<Puff> {
        let mut out = Vec::new();
        let t = self.time as f32;

        // Bucket runoff drips & dip splash rings.
        let b = &self.helo.bucket;
        if b.runoff > 0.0 {
            for k in 0..4 {
                let phase = (t * 2.2 + k as f32 * 0.25) % 1.0;
                let drop_y = 0.6 + phase * 6.5;
                out.push(Puff {
                    at: b.pos - V3::UP * f64::from(drop_y),
                    radius: 0.45 + 0.55 * phase,
                    thick: 0.32 * (1.0 - phase) * (b.runoff / 2.6).min(1.0) as f32,
                    color: [0.82, 0.88, 0.94],
                    above: 1.0,
                    seed: (k as f32 * 0.27) % 1.0,
                    age: phase,
                    lies: 0.0,
                });
            }
        }
        if b.in_water {
            let lake_y = land.height(b.pos.x, b.pos.z);
            for k in 0..5 {
                let a = f64::from(k) * core::f64::consts::TAU / 5.0 + self.time * 1.4;
                let r = 1.6 + 0.8 * sin(self.time * 3.0 + f64::from(k));
                out.push(Puff {
                    at: v3(b.pos.x + r * cos(a), lake_y + 0.35, b.pos.z + r * sin(a)),
                    radius: 1.25,
                    thick: 0.42,
                    color: [0.86, 0.91, 0.96],
                    above: 0.3,
                    seed: k as f32 * 0.19,
                    age: (t * 0.8) % 1.0,
                    lies: 0.8,
                });
            }
        }

        // Scooper massive white rooster-tail spray while planing & scooping on the lake!
        let sc = &self.scooper.scooper;
        if sc.spray > 0.04 {
            let strength = sc.spray as f32;
            let back = -self.scooper.shown_att.forward();
            let right = self.scooper.shown_att.right();
            let step_world = self.scooper.shown_pos + self.scooper.shown_att.rotate(HULL_STEP);
            let lake_y = land.height(step_world.x, step_world.z);
            for k in 0..14 {
                let frac = (k as f32 + (t * 9.0) % 1.0) / 14.0;
                let trail = 2.0 + f64::from(frac) * 58.0;
                let side_spread = (1.4 + f64::from(frac) * 5.2) * if k % 2 == 0 { 1.0 } else { -1.0 };
                let rise = 0.8 + f64::from(frac) * 4.2 * f64::from(strength);
                let p = step_world + back * trail + right * side_spread;
                out.push(Puff {
                    at: v3(p.x, lake_y + rise, p.z),
                    radius: (1.5 + 3.8 * frac) * (0.6 + 0.4 * strength),
                    thick: 0.58 * strength * (1.0 - 0.75 * frac),
                    color: [0.90, 0.94, 0.98],
                    above: rise as f32,
                    seed: (k as f32 * 0.17) % 1.0,
                    age: frac,
                    lies: 0.25,
                });
            }
        }

        out.sort_by(|a, b| (b.at - eye).length_sq().total_cmp(&(a.at - eye).length_sq()));
        out
    }

    /// Controller rumble for `seat` (`[heavy, light]`, 0..1): bucket water dump & scooper lake growl!
    pub fn rumble(&self, seat: usize) -> [f32; 2] {
        match self.craft_of(seat) {
            Some(CRAFT_HELO) => {
                let b = &self.helo.bucket;
                let heavy = if b.dumping { 0.45 } else if b.in_water { 0.28 } else { 0.0 };
                let light = (b.tension / 35_000.0).clamp(0.0, 0.25) as f32;
                [heavy, light]
            }
            Some(CRAFT_SCOOPER) => {
                let s = &self.scooper.scooper;
                let growl = (s.spray * 0.65) as f32;
                let drop = if s.dumping { 0.55 } else { 0.0 };
                [growl.max(drop), (s.spray * 0.35) as f32]
            }
            _ => [0.0, 0.0],
        }
    }
}

fn spawn_helo(land: &dyn Land) -> HeloUnit {
    // Begin just offshore over the SE bay of the lake, facing the water dip point (ready to dip in ~8 s).
    let dip = hillside::DIP_AT;
    let lake_y = land.height(dip[0], dip[1]);
    let pos = v3(dip[0] + 120.0, lake_y + 42.0, dip[1] - 40.0);
    let hdg = atan2(dip[0] - pos.x, dip[1] - pos.z);
    let start = HeloStart {
        pos,
        vel: V3::from_heading(hdg, 0.0) * 10.0,
        heading: hdg,
        cargo: 0.0,
        fuel: 650.0,
        parked: false,
    };
    let helo = Helo::new(start, hillside::wind(), Atmosphere::Temperate);
    let bucket = Bucket::new(&helo, 0.0);
    let mut unit = HeloUnit {
        helo,
        bucket,
        law: HeloLaw::default(),
        hands: HeloHands::eased(HeloHelp::Easy),
        ask: HeloAsk { help: HeloHelp::Easy, ..Default::default() },
        lever: 0.52,
        view: HeloView::Chase,
        chase: SmoothChase::default(),
        bot: HeloPilot::wingman(),
        broken_for: 0.0,
        drops: 0,
        before: Frame::default(),
        now: Frame::default(),
        shown: Frame::default(),
    };
    let f = helo_frame(&unit, land, 0.0);
    unit.before = f.clone();
    unit.now = f.clone();
    unit.shown = f;
    unit
}

fn spawn_scooper(land: &dyn Land) -> ScooperUnit {
    // Begin on straight-in final over the NW end of the 1,350 m lake, aligned with `LAKE_HEADING` (120 deg),
    // ready to touch the step within 6-8 seconds!
    let lake_y = land.height(hillside::LAKE_MID[0], hillside::LAKE_MID[1]);
    let dir = V3::from_heading(hillside::LAKE_HEADING, 0.0);
    let pos = v3(hillside::LAKE_MID[0], lake_y + 24.0, hillside::LAKE_MID[1]) - dir * 560.0;
    let scooper = Scooper::new(
        ScooperStart {
            pos,
            heading: hillside::LAKE_HEADING,
            speed: 82.0 * KT,
            climb: 0.0,
            flaps: 0.5,
            water: 0.0,
        },
        hillside::wind(),
        Atmosphere::Temperate,
    );
    let p = scooper.pos;
    let a = scooper.att;
    ScooperUnit {
        scooper,
        ap: Autopilot::default(),
        hands: ScooperHands { throttle: 0.72, flaps: 0.5, ..Default::default() },
        throttle: 0.72,
        view: ScooperView::Chase,
        chase: SmoothChase::default(),
        bot: ScooperPilot::wingman(),
        broken_for: 0.0,
        drops: 0,
        before_pos: p,
        before_att: a,
        shown_pos: p,
        shown_att: a,
    }
}

fn helo_frame(unit: &HeloUnit, land: &dyn Land, time: f64) -> Frame {
    let h = &unit.helo;
    let ground = land.height(h.pos.x, h.pos.z);
    let mut f = Frame { time, ..Default::default() };
    f.player = JetFrame {
        id: JetId(1),
        kind: JetKind::Heron,
        livery: Livery::Army,
        pos: h.pos,
        att: h.att,
        vel: h.vel,
        agl: (h.pos.y - ground).max(0.0),
        power: h.torque(),
        running: h.rotor_speed() as f32,
        on_ground: h.on_ground(),
        alive: h.broken.is_none(),
        surfaces: Surfaces {
            rotors: Rotors {
                turn: [h.rotor.turn as f32, (h.rotor.turn * 4.62) as f32],
                spin: [h.rotor.omega as f32, (h.rotor_speed() * guns_flight::helo::data::tail::OMEGA) as f32],
                cone: h.rotor.cone as f32,
                forward: h.rotor.forward as f32,
                left: h.rotor.left as f32,
                tailplane: h.tailplane as f32,
                // Keep right cabin door slid open so the down-the-line door view is unobstructed!
                doors: [0.0, 1.0],
                wash: (h.rotor.inflow * (1.0 - smoothstep(h.height, 8.0, 35.0))) as f32,
                ..Default::default()
            },
            ..Default::default()
        },
        ..Default::default()
    };
    f
}

/// Quaternion rotating `+Y` onto unit direction `dir` (for the long-line cable segments).
fn align_y_to(dir: V3) -> Quat {
    let u = dir.unit_or(V3::UP);
    let d = V3::UP.dot(u);
    if d > 0.9999 {
        return Quat::IDENTITY;
    }
    if d < -0.9999 {
        return Quat::new(0.0, 1.0, 0.0, 0.0);
    }
    let axis = V3::UP.cross(u);
    Quat::new(1.0 + d, axis.x, axis.y, axis.z).normalized()
}

#[cfg(test)]
mod tests;
