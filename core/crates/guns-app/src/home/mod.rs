//! One Alaskan house he can walk into and call his, one tackle shop, and one lake fishing dock,
//! with a real road drive between them.
//!
//! - Exact deterministic simulation at 1/120 s (`guns_core::DT`), no system clock, maths through `guns_core::math`.
//! - One stick and one button work everywhere: walking, house interactions, petting the dog,
//!   shopping, driving, and fishing.
//! - Pure pretend money with no real purchases, no links, no mystery boxes, no timers, no weapons,
//!   and automatic self-saving with nothing to lose.

pub mod dog;
pub mod fish;
pub mod fishing;
pub mod guest;
pub mod house;
#[allow(clippy::disallowed_methods)] // it only draws
pub mod page;
pub mod save;
pub mod shop;
pub mod sites;

use crate::foot::hands::Hands as FootHands;
use crate::foot::person::{self, Person};
use crate::land::Land;
use crate::wheels::under::{Near, Solid};
use crate::wheels::{Wheels, Which};
use dog::Dog;
use fish::{FishBook, Season};
use fishing::{Fishing, Phase as FishPhase};
use guns_core::math::{atan2, lag, sin_cos, wrap_pi};
use guns_core::units::deg;
use guns_core::{DT, Device, DeviceInput, Frame, JetFrame, JetId, JetKind, Quat, Side, V3, button, key, v3};
use guns_render::Camera;
use guns_render::guns_life::{Body, Country, Puff, Wake};
use guns_render::models::living::homestead::{DOCK_DECK_Y, HOUSE_FLOOR, HOUSE_FRONT_Z};
use house::{Fixture, House};
use save::SavedHome;
use shop::{ShopAction, ShopSpot, TackleBox, nearest_shop_spot, shop_bodies};
use sites::{DOCK_SITE, HOUSE_SITE, Placement, SHOP_SITE, dock_guard_solids, flat_dist, house_static_solids, shop_static_solids};

/// What pressing the one action button will do right now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Nearby {
    Fixture(Fixture),
    PetDog,
    EnterTruck,
    ExitTruck,
    Shop(ShopSpot),
    StartFishing,
    CycleSeason,
    ToggleBook,
}

/// Short visual toast feedback (icon-driven, never intrusive, expires gently).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Notice {
    PettedDog,
    BoughtRod(shop::Rod),
    BoughtLure(shop::Lure),
    EquippedGear,
    NeedCoins(u32),
    SoldFish { count: usize, coins: u32 },
    MountedFish(fish::Species),
    NeedBucketFish,
    SeasonChanged(Season),
    FishCaught { species: fish::Species, length_cm: u16, new_species: bool },
}

/// Complete deterministic world state for the House, Tackle Shop, Lake Dock, and the drive between them.
pub struct Home {
    pub house_place: Placement,
    pub shop_place: Placement,
    pub dock_place: Placement,
    pub house: House,
    pub dog: Dog,
    pub tackle: TackleBox,
    pub book: FishBook,
    pub fishing: Fishing,
    pub person: Person,
    before_person: Person,
    shown_person: Person,
    pub truck: Wheels,
    pub driving: bool,
    pub book_open: bool,
    pub device: Device,
    foot_hands: FootHands,
    near: Near,
    house_solids: Vec<Solid>,
    shop_solids: Vec<Solid>,
    dock_solids: Vec<Solid>,
    /// Camera state (smoothly follows on foot, pulls in cleanly indoors, frames the lake while fishing).
    cam_yaw: f64,
    cam_pitch: f64,
    cam_at: V3,
    cam_dist: f64,
    pub time: f64,
    /// Visual feedback banner & countdown seconds.
    pub notice: Option<(Notice, f64)>,
    /// Set whenever persistent state changes so the shell can autosave immediately.
    pub dirty: bool,
    /// Latched one-button state for smooth fishing charge/reel across frames.
    action_down: bool,
    prev_action_down: bool,
}

impl Home {
    /// Start at the house front yard/porch with the pickup truck parked right in the driveway,
    /// loading any previously autosaved progress cleanly.
    pub fn new(land: &dyn Land, saved: &[u8]) -> Home {
        let house_y = land.height(HOUSE_SITE.at[0], HOUSE_SITE.at[1]);
        let shop_y = land.height(SHOP_SITE.at[0], SHOP_SITE.at[1]);
        let dock_y = land.height(DOCK_SITE.at[0], DOCK_SITE.at[1]);
        let house_place = Placement::new(HOUSE_SITE.at, house_y, HOUSE_SITE.heading_deg);
        let shop_place = Placement::new(SHOP_SITE.at, shop_y, SHOP_SITE.heading_deg);
        let dock_place = Placement::new(DOCK_SITE.at, dock_y, DOCK_SITE.heading_deg);

        let restored = SavedHome::read(saved);
        let house = House {
            lights_on: restored.lights_on,
            light_level: restored.lights_on.map(|b| if b { 1.0 } else { 0.0 }),
            taps_on: restored.taps_on,
            tap_flow: restored.taps_on.map(|b| if b { 1.0 } else { 0.0 }),
            doors_open: restored.doors_open,
            door_angle: restored.doors_open.map(|b| if b { 0.48 * guns_core::math::PI } else { 0.0 }),
            drawers_open: restored.drawers_open,
            drawer_pull: restored.drawers_open.map(|b| if b { 0.36 } else { 0.0 }),
            tv_channel: restored.tv_channel,
            tv_glow: if restored.tv_channel > 0 { 1.0 } else { 0.0 },
            mounts: restored.mounts,
            ..Default::default()
        };

        let dog = Dog { pets_total: restored.dog_pets, ..Default::default() };

        let mut fishing = Fishing::new(2026_0904);
        fishing.season = restored.season;

        // Player begins on the cozy front porch facing the front door of their house!
        let start_world = house_place.world(v3(0.0, f64::from(HOUSE_FLOOR), f64::from(HOUSE_FRONT_Z) + 1.15));
        let face_door = wrap_pi(house_place.heading + guns_core::math::PI);
        let mut person = Person::at([start_world.x, start_world.z], face_door, land);
        person.pos.y = start_world.y;

        let truck = Wheels::at(Which::Truck, HOUSE_SITE.park, deg(HOUSE_SITE.park_heading_deg), land);
        let mut near = Near::default();
        near.look(person.pos, land);

        let house_solids = house_static_solids(&house_place);
        let shop_solids = shop_static_solids(&shop_place);
        let dock_solids = dock_guard_solids(&dock_place);

        Home {
            house_place,
            shop_place,
            dock_place,
            house,
            dog,
            tackle: restored.tackle,
            book: restored.book,
            fishing,
            person,
            before_person: person,
            shown_person: person,
            truck,
            driving: false,
            book_open: false,
            device: Device::Pad,
            foot_hands: FootHands::default(),
            near,
            house_solids,
            shop_solids,
            dock_solids,
            cam_yaw: face_door,
            cam_pitch: deg(-8.0),
            cam_at: person.pos,
            cam_dist: 3.4,
            time: 0.0,
            notice: None,
            dirty: false,
            action_down: false,
            prev_action_down: false,
        }
    }

    /// Serialize everything for automatic saving.
    pub fn write_save(&self) -> String {
        SavedHome::from_live(&self.tackle, &self.book, self.fishing.season, &self.house, self.dog.pets_total).write()
    }

    /// Take the autosave dirty flag (returns true once after any change).
    pub fn take_dirty(&mut self) -> bool {
        std::mem::take(&mut self.dirty)
    }

    /// Where the player is right now (on foot or in the pickup truck).
    pub fn here(&self) -> V3 {
        if self.driving { self.truck.car.pos } else { self.person.pos }
    }

    /// All active building, furniture, door, and dock collision solids.
    pub fn all_solids(&self) -> Vec<Solid> {
        let mut out = Vec::with_capacity(self.house_solids.len() + self.shop_solids.len() + self.dock_solids.len() + 4);
        out.extend_from_slice(&self.house_solids);
        out.extend(self.house.door_solids(&self.house_place));
        out.extend_from_slice(&self.shop_solids);
        out.extend_from_slice(&self.dock_solids);
        out
    }

    /// Place the player at a specific local spot inside the house, shop, or dock (useful for tests & stills).
    pub fn place_person(&mut self, world: V3, heading: f64) {
        self.driving = false;
        self.fishing.stop();
        self.person.pos = world;
        self.person.vel = V3::ZERO;
        self.person.heading = heading;
        self.before_person = self.person;
        self.shown_person = self.person;
        self.cam_yaw = heading;
        self.cam_at = world;
    }

    /// Position of the dock season calendar sign (world space).
    pub fn season_sign_world(&self) -> V3 {
        self.dock_place.world(v3(1.5, f64::from(DOCK_DECK_Y), 3.05))
    }

    /// Position of the fishing rail at the end of the dock (world space).
    pub fn fishing_rail_world(&self) -> V3 {
        self.dock_place.world(Fishing::angler_local())
    }

    /// Position of the indoor Fish Book table (beside the living room sofa) for 1-button TV remote users!
    pub fn home_book_world(&self) -> V3 {
        self.house_place.world(v3(0.45, f64::from(HOUSE_FLOOR), 1.65))
    }

    /// What the ONE button does right now.
    pub fn nearby(&self) -> Option<Nearby> {
        if self.fishing.is_active() {
            return None;
        }
        if self.driving {
            return (self.truck.car.vel.length() < 1.2).then_some(Nearby::ExitTruck);
        }
        let p = self.person.pos;
        // Priority 1: Dog right beside you (always joyful to pet!)
        if self.dog.in_pet_reach(&self.house_place, p) && self.house_place.on_house_pad(p) {
            // If standing closer to a fixture (like a door or switch), prefer the closer one.
            let dog_d = flat_dist(self.dog.world_pos(&self.house_place), p);
            let fix = self.house.nearest_fixture(&self.house_place, p);
            if fix.is_none_or(|(_, _, d)| dog_d <= d) {
                return Some(Nearby::PetDog);
            }
        }
        // Priority 2: House fixtures (lights, taps, doors, drawers, TV, trophy wall plaques)
        if let Some((f, _, _)) = self.house.nearest_fixture(&self.house_place, p) {
            return Some(Nearby::Fixture(f));
        }
        // Priority 3: Living-room Fish Book spot (so a literal 1-button remote can open the book too)
        if flat_dist(self.home_book_world(), p) < 1.25 {
            return Some(Nearby::ToggleBook);
        }
        // Priority 4: Tackle Shop interactions
        if let Some((spot, _)) = nearest_shop_spot(&self.shop_place, p) {
            return Some(Nearby::Shop(spot));
        }
        // Priority 5: Lake Dock fishing rail & season calendar
        if flat_dist(self.fishing_rail_world(), p) < 2.25 {
            return Some(Nearby::StartFishing);
        }
        if flat_dist(self.season_sign_world(), p) < 1.65 {
            return Some(Nearby::CycleSeason);
        }
        // Priority 6: Pickup truck
        if flat_dist(self.truck.car.pos, p) < 3.4 {
            return Some(Nearby::EnterTruck);
        }
        None
    }

    fn post(&mut self, notice: Notice) {
        self.notice = Some((notice, 2.8));
    }

    fn trigger_nearby(&mut self, land: &dyn Land) {
        let Some(action) = self.nearby() else { return };
        match action {
            Nearby::Fixture(f) => {
                match f {
                    Fixture::Light(i) => self.house.toggle_light(i),
                    Fixture::Tap(i) => self.house.toggle_tap(i),
                    Fixture::Door(i) => self.house.toggle_door(i),
                    Fixture::Drawer(i) => self.house.toggle_drawer(i),
                    Fixture::Tv => self.house.cycle_tv(),
                    Fixture::Plaque(i) => {
                        if let Some(fish) = self.tackle.pop_fish() {
                            let sp = fish.species;
                            if let Some(old) = self.house.mount_fish(i, fish) {
                                self.tackle.keep_fish(old);
                            }
                            self.post(Notice::MountedFish(sp));
                        } else {
                            self.post(Notice::NeedBucketFish);
                            return;
                        }
                    }
                }
                self.dirty = true;
            }
            Nearby::PetDog => {
                self.dog.pet();
                self.post(Notice::PettedDog);
                self.dirty = true;
            }
            Nearby::EnterTruck => {
                self.driving = true;
                self.book_open = false;
                self.foot_hands.rest();
                self.truck.hands.rest();
            }
            Nearby::ExitTruck => {
                let heading = self.truck.car.att.forward().heading();
                let side = self.truck.car.place(-(0.5 * self.truck.car.make.wide + 0.75), 0.0, 0.1);
                let mut person = Person::at([side.x, side.z], heading, land);
                person.pos.y = self.truck.car.floor().y;
                self.person = person;
                self.before_person = person;
                self.shown_person = person;
                self.cam_yaw = heading;
                self.cam_at = person.pos;
                self.driving = false;
                self.truck.hands.rest();
            }
            Nearby::Shop(spot) => {
                match spot {
                    ShopSpot::RodRack => match self.tackle.interact_rod_rack() {
                        ShopAction::BoughtRod(r) => {
                            self.post(Notice::BoughtRod(r));
                            self.dirty = true;
                        }
                        ShopAction::EquippedRod(_) => {
                            self.post(Notice::EquippedGear);
                            self.dirty = true;
                        }
                        ShopAction::NeedMoreCoins(need) => self.post(Notice::NeedCoins(need)),
                        _ => {}
                    },
                    ShopSpot::LureBoard => match self.tackle.interact_lure_board() {
                        ShopAction::BoughtLure(l) => {
                            self.post(Notice::BoughtLure(l));
                            self.dirty = true;
                        }
                        ShopAction::EquippedLure(_) => {
                            self.post(Notice::EquippedGear);
                            self.dirty = true;
                        }
                        ShopAction::NeedMoreCoins(need) => self.post(Notice::NeedCoins(need)),
                        _ => {}
                    },
                    ShopSpot::SellCounter => {
                        let (count, coins) = self.tackle.sell_bucket();
                        if count > 0 {
                            self.post(Notice::SoldFish { count, coins });
                            self.dirty = true;
                        } else {
                            self.post(Notice::NeedBucketFish);
                        }
                    }
                }
            }
            Nearby::StartFishing => {
                let rail = self.fishing_rail_world();
                self.person.pos = rail;
                self.person.vel = V3::ZERO;
                self.person.heading = self.dock_place.heading;
                self.before_person = self.person;
                self.shown_person = self.person;
                self.fishing.begin();
            }
            Nearby::CycleSeason => {
                self.fishing.season = self.fishing.season.next();
                self.post(Notice::SeasonChanged(self.fishing.season));
                self.dirty = true;
            }
            Nearby::ToggleBook => {
                self.book_open = !self.book_open;
            }
        }
    }

    /// Read the single primary stick and single primary action button from any supported device
    /// (Pad, Keyboard, Apple TV Remote, or Touch).
    fn read_controls(&mut self, input: &DeviceInput) -> ([f64; 2], bool, bool, bool, bool) {
        let device = Device::from_u32(input.device);
        if input.device != 0 {
            self.device = device;
        }
        let pair = |more: u32, less: u32| {
            f64::from(u8::from(input.keys & more != 0)) - f64::from(u8::from(input.keys & less != 0))
        };
        let dead = |x: f32| f64::from(x.signum() * (x.abs() - 0.12).max(0.0) / 0.88);
        let stick = match device {
            Device::Pad => input.left.map(dead),
            Device::Touch => input.left.map(|v| dead((v * 1.25).clamp(-1.0, 1.0))),
            Device::Remote => input.left.map(f64::from),
            _ => [pair(key::RIGHT | key::D, key::LEFT | key::A), pair(key::UP | key::W, key::DOWN | key::S)],
        };
        let down = match device {
            Device::Pad => input.buttons & button::A != 0,
            Device::Remote => input.buttons & button::CLICK != 0,
            Device::Touch => input.buttons & button::A != 0,
            _ => input.keys & (key::SPACE | key::ENTER) != 0,
        };
        let pressed = match device {
            Device::Pad => input.pressed & button::A != 0,
            Device::Remote => input.pressed & button::CLICK != 0,
            Device::Touch => input.pressed & button::A != 0,
            _ => input.keys_pressed & (key::SPACE | key::ENTER) != 0,
        } || (down && !self.prev_action_down);
        let released = !down && self.prev_action_down;

        // Optional shortcut to flip open the Fish Book anytime (Y/X on pad, Tab on keyboard).
        let book_toggle = match device {
            Device::Pad => input.pressed & (button::Y | button::X) != 0,
            Device::Keyboard => input.keys_pressed & key::TAB != 0,
            _ => false,
        };
        self.prev_action_down = down;
        self.action_down = down;
        (stick, down, pressed, released, book_toggle)
    }

    /// Advance the exact 1/120 s simulation by one tick (`DT`).
    pub fn step(&mut self, input: &DeviceInput, land: &dyn Land, country: Option<&dyn Country>) {
        self.time += DT;
        if let Some((_, left)) = &mut self.notice {
            *left -= DT;
            if *left <= 0.0 {
                self.notice = None;
            }
        }

        let (stick, down, pressed, released, book_toggle) = self.read_controls(input);
        if book_toggle && !self.fishing.is_active() {
            self.book_open = !self.book_open;
        }
        if self.book_open {
            if pressed {
                self.book_open = false;
            }
            self.house.step();
            let h_solids = self.house_solids_with_doors();
            self.dog.step(&self.house_place, self.here(), self.house.doors_open[0], &h_solids);
            return;
        }

        // Update house fixtures & dog every tick regardless of where the player is.
        self.house.step();
        let h_solids = self.house_solids_with_doors();
        self.dog.step(&self.house_place, self.here(), self.house.doors_open[0], &h_solids);

        // Active fishing on the lake dock
        if self.fishing.is_active() {
            let landed = self.fishing.step(stick, down, pressed, released, &mut self.tackle, &mut self.book);
            if landed && let Some(f) = self.fishing.active_fish {
                self.post(Notice::FishCaught {
                    species: f.species,
                    length_cm: f.length_cm,
                    new_species: self.fishing.last_new_species,
                });
                self.dirty = true;
            }
            self.before_person = self.person;
            self.shown_person = self.person;
            self.update_camera(DT);
            return;
        }

        // Driving the pickup truck along the real Alaska roads
        if self.driving {
            if pressed && self.truck.car.vel.length() < 1.2 {
                self.trigger_nearby(land);
                self.update_camera(DT);
                return;
            }
            let _ = self.truck.read(input, land);
            let solids = self.all_solids();
            self.truck.stand_among(solids);
            self.truck.tick(land, country, &[]);
            self.truck.follow(1.0, DT);
            self.person.pos = self.truck.car.pos;
            self.before_person = self.person;
            self.shown_person = self.person;
            return;
        }

        // Walking on foot (house, porch, street, tackle shop, wooden dock)
        let _ = self.foot_hands.read(input, true, DT);
        if pressed {
            self.trigger_nearby(land);
        }
        self.near.look(self.person.pos, land);
        let solids = self.all_solids();
        let wants = if self.foot_hands.turns {
            self.cam_yaw = wrap_pi(self.cam_yaw + stick[0] * 2.15 * DT);
            let (s, c) = sin_cos(self.cam_yaw);
            [stick[1] * s, stick[1] * c]
        } else {
            person::turned(stick, self.cam_yaw)
        };
        self.before_person = self.person;
        // On the wooden dock, ignore terrain water cover so the player walks smoothly right out over the lake!
        let on_dock = self.dock_place.on_dock(self.person.pos);
        let eff_country = if on_dock { None } else { country };
        self.person.tick(wants, &self.near, &solids, land, eff_country);
        // Smoothly stand on elevated house floor, shop floor, or wooden dock deck!
        if let Some(y) = self.house_place.house_floor_y(self.person.pos)
            .or_else(|| self.shop_place.shop_floor_y(self.person.pos))
            .or_else(|| self.dock_place.dock_floor_y(self.person.pos))
        {
            self.person.pos.y += (y - self.person.pos.y) * lag(DT, 0.06);
        }
        self.shown_person = self.person;
        self.update_camera(DT);
    }

    fn house_solids_with_doors(&self) -> Vec<Solid> {
        let mut s = self.house_solids.clone();
        s.extend(self.house.door_solids(&self.house_place));
        s
    }

    fn update_camera(&mut self, dt: f64) {
        if self.fishing.is_active() {
            let target_yaw = self.dock_place.heading + self.fishing.aim_yaw * 0.45;
            let dy = wrap_pi(target_yaw - self.cam_yaw);
            self.cam_yaw = wrap_pi(self.cam_yaw + dy * lag(dt, 0.20));
            let target_pitch = if self.fishing.phase == FishPhase::Landed { deg(-10.0) } else { deg(-16.0) };
            self.cam_pitch += (target_pitch - self.cam_pitch) * lag(dt, 0.18);
            self.cam_at = self.cam_at + (self.person.pos - self.cam_at) * lag(dt, 0.10);
            self.cam_dist += (3.1 - self.cam_dist) * lag(dt, 0.18);
            return;
        }
        let indoors = self.house_place.inside_house(self.person.pos) || self.shop_place.inside_shop(self.person.pos);
        let look = self.foot_hands.look;
        self.cam_yaw = wrap_pi(self.cam_yaw + look[0] * 2.1 * dt);
        self.cam_pitch = (self.cam_pitch + look[1] * 1.4 * dt).clamp(deg(-30.0), deg(20.0));
        if !self.foot_hands.turns && self.person.vel.flat().length() > 0.45 && look[0].abs() < 0.05 {
            let off = wrap_pi(self.person.heading - self.cam_yaw);
            self.cam_yaw = wrap_pi(self.cam_yaw + off * lag(dt, 0.9));
        }
        let target_dist = if indoors { 2.05 } else { 4.10 };
        self.cam_dist += (target_dist - self.cam_dist) * lag(dt, 0.16);
        self.cam_at = self.cam_at + (self.shown_person.pos - self.cam_at) * lag(dt, 0.08);
    }

    /// Camera for rendering the current scene (cozy interior framing, smooth outdoor chase, driving chase, or lake fishing view).
    pub fn camera(&self, land: &dyn Land) -> Camera {
        if self.driving {
            return self.truck.camera(land);
        }
        let att = Quat::from_heading_pitch_bank(self.cam_yaw, self.cam_pitch, 0.0);
        if self.fishing.is_active() {
            let rail = self.fishing_rail_world();
            let eye = rail + V3::UP * 2.15 - att.forward() * 2.75 + att.right() * 0.65;
            return Camera { eye, att, fov_y: deg(56.0), near: 0.12 };
        }
        let indoors = self.house_place.inside_house(self.shown_person.pos) || self.shop_place.inside_shop(self.shown_person.pos);
        let pivot = self.cam_at + V3::UP * if indoors { 1.48 } else { 1.56 };
        let mut eye = pivot - att.forward() * self.cam_dist + V3::UP * if indoors { 0.25 } else { 0.45 };
        // Keep the camera cleanly inside room ceilings & walls when indoors!
        if self.house_place.inside_house(self.shown_person.pos) {
            let loc = self.house_place.local(eye);
            let clamped = v3(loc.x.clamp(-4.45, 4.45), loc.y.clamp(0.55, 2.75), loc.z.clamp(-3.45, 3.45));
            eye = self.house_place.world(clamped);
        } else if self.shop_place.inside_shop(self.shown_person.pos) {
            let loc = self.shop_place.local(eye);
            let clamped = v3(loc.x.clamp(-3.65, 3.65), loc.y.clamp(0.55, 2.75), loc.z.clamp(-2.85, 2.85));
            eye = self.shop_place.world(clamped);
        } else {
            eye.y = eye.y.max(land.height(eye.x, eye.z) + 0.40);
        }
        Camera { eye, att, fov_y: deg(if indoors { 64.0 } else { 56.0 }), near: 0.12 }
    }

    /// Frame metadata for lighting and renderer camera reference.
    pub fn frame(&self) -> Frame {
        if self.driving {
            return self.truck.frame();
        }
        let p = &self.shown_person;
        let player = JetFrame {
            id: JetId(0),
            side: Side::Player,
            kind: JetKind::Car,
            pos: p.pos,
            vel: p.vel,
            att: Quat::from_heading_pitch_bank(p.heading, 0.0, 0.0),
            agl: 0.0,
            tas: p.vel.length(),
            power: 0.0,
            on_ground: true,
            ..Default::default()
        };
        Frame { time: self.time, player, ..Default::default() }
    }

    /// All 3D bodies in the homestead world (house, fixtures, dog, tackle shop, dock, fishing gear, truck, player).
    pub fn bodies(&self) -> Vec<Body> {
        let mut all = self.house.bodies(&self.house_place);
        all.extend(self.dog.bodies(&self.house_place));
        all.extend(shop_bodies(&self.shop_place, &self.tackle));
        all.extend(self.fishing.bodies(&self.dock_place, self.tackle.equipped_rod, self.tackle.equipped_lure));
        all.extend(self.truck.bodies());
        if !self.driving {
            all.push(self.shown_person.body());
        }
        all
    }

    /// Water splashes, tap mist, and truck dust puffs.
    pub fn puffs(&self, eye: V3, land: &dyn Land) -> Vec<Puff> {
        let mut out = self.house.puffs(&self.house_place);
        out.extend(self.fishing.puffs(&self.dock_place));
        out.extend(self.truck.puffs(eye, land));
        out
    }

    /// Water wakes around the bobber / fighting fish.
    pub fn wakes(&self) -> Vec<Wake> {
        self.fishing.wakes(&self.dock_place)
    }

    /// Draw the icon-first HUD, fishing meters, or Alaskan Fish Book overlay.
    pub fn overlay(&self, size: (u32, u32)) -> guns_render::Overlay {
        let mut o = guns_render::Overlay::new(size);
        page::draw(&mut o, self);
        o
    }

    /// Bearing (radians, relative to current camera yaw) from the player to each landmark for the compass pips.
    pub fn landmark_bearings(&self) -> [(f64, f64); 3] {
        let here = self.here();
        let yaw = if self.driving { self.truck.car.att.forward().heading() } else { self.cam_yaw };
        let to = |at: [f64; 2]| {
            let dx = at[0] - here.x;
            let dz = at[1] - here.z;
            let dist = (dx * dx + dz * dz).sqrt();
            let bear = wrap_pi(atan2(dx, dz) - yaw);
            (bear, dist)
        };
        [to(HOUSE_SITE.at), to(SHOP_SITE.at), to(DOCK_SITE.at)]
    }
}
