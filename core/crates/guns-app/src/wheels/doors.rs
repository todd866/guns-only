//! Places worth driving to. Pull in and stop, and the button that opens the car door takes everybody inside instead.
//! The car waits where it was left, and is there again on the way out.
//!
//! Hilltop is the small hill inside the city, about ten minutes from where the drive begins, and Alyeska the big one at
//! the end of the highway. Both stand on their own roads. Hilltop's slope is not surveyed yet, so its ski bus goes to
//! Alyeska too. (judgement)

use super::*;
use crate::menu::Go;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Door {
    pub name: &'static str,
    /// The middle of its car park, east and north.
    pub at: [f64; 2],
    /// How far from there a car may stop, metres.
    pub reach: f64,
    /// What a rider starts with: see `winter::Resort::new`.
    gear: usize,
    /// What stands there: metres east and north of the middle, and which way each faces, degrees.
    props: &'static [(Shape, [f64; 2], f64, [f32; 3])],
}

const CREAM: [f32; 3] = [0.64, 0.62, 0.56];
const BLUE: [f32; 3] = [0.05, 0.20, 0.46];
const RED: [f32; 3] = [0.44, 0.05, 0.04];
const GREY: [f32; 3] = [0.20, 0.22, 0.24];
const ORANGE: [f32; 3] = [0.60, 0.24, 0.03];

pub const DOORS: [Door; 2] = [
    // Off the end of Abbott Road. The bus waits inside the loop, by the lodge.
    Door {
        name: "HILLTOP SKI BUS", at: [-32_025.0, -18_635.0], reach: 45.0, gear: 3,
        props: &[
            (Shape::Bus, [-21.0, -8.0], 12.0, CREAM),
            (Shape::TrailKiosk, [-20.0, -32.0], 180.0, BLUE),
            (Shape::Person, [-17.6, -29.4], 20.0, RED),
            (Shape::Person, [-16.2, -30.2], 335.0, ORANGE),
            (Shape::Car, [13.0, -17.0], 90.0, GREY),
            (Shape::Pickup, [13.0, -13.8], 90.0, RED),
            (Shape::Car, [13.0, -10.6], 90.0, BLUE),
            (Shape::Car, [13.0, -7.4], 90.0, CREAM),
            (Shape::Pickup, [13.0, -4.2], 90.0, GREY),
        ],
    },
    // Where the road ends, at the top of the car park by the day lodge.
    Door {
        name: "ALYESKA RESORT", at: [2_062.0, -39_140.0], reach: 45.0, gear: 0,
        props: &[
            (Shape::Bus, [-34.0, -4.0], 12.0, CREAM),
            (Shape::TrailKiosk, [13.0, 4.0], 136.0, BLUE),
            (Shape::Person, [10.0, 5.0], 310.0, ORANGE),
            (Shape::Person, [12.4, 7.4], 250.0, BLUE),
            (Shape::Car, [-15.3, -17.9], 308.0, RED),
            (Shape::Pickup, [-17.1, -20.2], 308.0, GREY),
            (Shape::Car, [-20.7, -24.8], 308.0, CREAM),
            (Shape::Car, [-22.5, -27.1], 308.0, BLUE),
            (Shape::Pickup, [-26.1, -31.7], 308.0, ORANGE),
        ],
    },
];

/// Within this much of a door its name shows, metres.
const SEEN: f64 = 170.0;
/// A car slower than this has stopped, m/s: the same as for getting out.
const STOPPED: f64 = 0.6;

fn away(door: &Door, at: V3) -> f64 {
    (sq(door.at[0] - at.x) + sq(door.at[1] - at.z)).sqrt()
}

/// The nearest of them, and how far it is.
pub fn nearest(at: V3) -> (&'static Door, f64) {
    DOORS.iter().map(|d| (d, away(d, at))).min_by(|a, b| a.1.total_cmp(&b.1)).expect("there are two")
}

/// Whether this hand presses what gets out of a car, or on foot what gets in. A finger has a box of its own.
fn knock(input: &DeviceInput, on_foot: bool) -> bool {
    if on_foot { return action(input); }
    match Device::from_u32(input.device) {
        Device::Pad => input.pressed & button::A != 0,
        Device::Remote => input.pressed & button::UP != 0,
        Device::Touch => false,
        _ => input.keys_pressed & key::ENTER != 0,
    }
}

pub(super) fn ski_invite(paired: bool, menu: bool, free: bool, at_stop: bool) -> bool {
    paired && !menu && free && at_stop
}

impl Wheels {
    pub fn in_resort(&self) -> bool { self.winter.is_some() }

    /// The door this seat is near, and whether it opens now: from a car that has stopped, or on foot away from any car.
    /// A race goes by without stopping.
    pub fn door(&self, seat: usize) -> Option<(&'static Door, bool)> {
        if self.world.is_none() || self.winter.is_some() || self.marines.is_some() || self.craft().is_some() || self.jet_for(seat).is_some()
            || self.explore.kart.is_some() || self.explore.sprint.is_some() || self.explore.rival.is_some() {
            return None;
        }
        let (at, speed, person) = if seat == 0 {
            (self.car.pos, self.car.vel.length(), self.person().copied())
        } else {
            let c = self.companion()?;
            (c.car.pos, c.car.vel.length(), c.person().copied())
        };
        let (door, far) = nearest(person.map_or(at, |p| p.pos));
        let open = far <= door.reach && if person.is_some() { self.nearby_car(seat).is_none() } else { speed < STOPPED };
        (far <= SEEN).then_some((door, open))
    }

    /// Alone there is nobody to ask.
    pub(super) fn go_in(&mut self, land: &dyn Land) -> bool {
        let Some((door, true)) = self.door(0) else { return false };
        if self.panes() > 1 { return false; }
        self.begin_snow(land, door.gear);
        true
    }

    /// Consult the current frame's pads on input and the settled pair when drawing.
    /// A list on either side leaves the free driver's usual get-out button alone.
    fn can_ask_to_ski(&self, seat: usize, paired: bool) -> bool {
        let Some(world) = &self.world else { return false };
        let free = self.wingman().is_none() && (self.is_walking() || self.explore.map_view != explore::MapView::Full);
        ski_invite(paired, world.games.open(), free, self.door(seat).is_some_and(|(_,open)| open))
    }

    pub(super) fn knocks(&self, seat: usize, input: &DeviceInput, paired: bool) -> Option<Go> {
        (knock(input, self.walker_at(seat)) && self.can_ask_to_ski(seat, paired)).then_some(Go::Alyeska)
    }

    /// The stop whose door this seat's button opens: alone by going in, paired by asking.
    pub(super) fn ski_action(&self, seat: usize) -> Option<&'static str> {
        let (door, open) = self.door(seat)?;
        if self.panes() == 1 { return open.then_some(door.name); }
        let paired = self.world.as_ref()?.games.connected == [true;2];
        (open && self.can_ask_to_ski(seat, paired)).then_some(door.name)
    }

    pub(super) fn walking_action(&self, seat: usize) -> Option<&'static str> {
        self.nearby_car(seat).map(|(_, label)| label).or_else(|| self.ski_action(seat))
    }

    pub(super) fn way_out(&self, seat: usize) -> &'static str {
        if self.at_tandem(seat) { return crate::words::TANDEM }
        if self.beside_fire_engine(seat).is_some() { return Which::FireEngine.drive_prompt() }
        self.ski_action(seat).unwrap_or("GET OUT")
    }

    /// The inviting player's stop supplies the gear. A simultaneous start uses P1.
    pub(crate) fn door_gear(&self, host: usize) -> usize {
        self.door(host).map_or(0, |(door, _)| door.gear)
    }
}

/// Where a thing with its middle, or its back axle, at `x`, `z` stands, and how: a vehicle on its four wheels, whichever way
/// the ground slopes, and all else upright.
pub(super) fn stood(shape: Shape, x: f64, z: f64, heading: f64, land: &dyn Land) -> (V3, Quat) {
    // From axle to axle, and from the middle to a wheel. See guns-models.
    let (base, half) = match shape {
        Shape::Car => (2.54, 0.75),
        Shape::Pickup => (3.2, 0.80),
        Shape::Bus => (6.0, 1.0),
        Shape::FuelTruck => (5.0, 1.0),
        _ => return (v3(x, land.height(x, z), z), Quat::from_heading_pitch_bank(heading, 0.0, 0.0)),
    };
    let (s, c) = sin_cos(heading);
    let under = |ahead: f64, right: f64| land.height(x + s * ahead + c * right, z + c * ahead - s * right);
    let [back_left, back_right, left, right] = [under(0.0, -half), under(0.0, half), under(base, -half), under(base, half)];
    let (back, front) = ((back_left + back_right) * 0.5, (left + right) * 0.5);
    let bank = guns_core::math::atan2((back_left + left - back_right - right) * 0.5, 2.0 * half);
    (v3(x, back, z), Quat::from_heading_pitch_bank(heading, guns_core::math::atan2(front - back, base), bank))
}

/// What stands in the car parks near an eye.
pub(super) fn bodies(eye: V3, land: &dyn Land) -> impl Iterator<Item = Body> {
    DOORS.iter().filter(move |door| away(door, eye) < 450.0).flat_map(move |door| door.props.iter().map(|&(shape, [right, ahead], heading, tint)| {
        let (x, z) = (door.at[0] + right, door.at[1] + ahead);
        let (at, turn) = stood(shape, x, z, deg(heading), land);
        Body {
            shape, at, turn, scale: 1.0, tint, pose: [0.0; 4], vel: V3::ZERO,
        }
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A hillside that falls to the west and rises to the north.
    struct Hill;
    impl Land for Hill {
        fn height(&self, x: f64, z: f64) -> f64 { 0.09 * x + 0.05 * z }
        fn ceiling(&self, _: f64, _: f64, _: f64) -> f64 { 1e4 }
    }

    #[test]
    fn a_vehicle_stands_on_all_its_wheels_on_a_slope() {
        for (shape, base) in [(Shape::Car, 2.54), (Shape::Pickup, 3.2), (Shape::Bus, 6.0)] {
            for heading in [0.0, 1.0, 2.5, 4.4] {
                let (at, turn) = stood(shape, 40.0, -30.0, heading, &Hill);
                for wheel in [v3(-0.8, 0.0, 0.0), v3(0.8, 0.0, 0.0), v3(-0.8, 0.0, base), v3(0.8, 0.0, base)] {
                    let foot = at + turn.rotate(wheel);
                    assert!((foot.y - Hill.height(foot.x, foot.z)).abs() < 0.02, "{shape:?} at {heading}: {foot:?}");
                }
            }
        }
        assert_eq!(stood(Shape::Person, 0.0, 0.0, 1.0, &Hill).1.up(), Quat::from_heading_pitch_bank(1.0, 0.0, 0.0).up());
    }

    #[test]
    fn a_door_opens_for_a_car_that_has_stopped_and_shuts_in_a_race() {
        let mut w = Wheels::free_drive(&crate::Plain, None);
        assert!(w.door(0).is_none());
        for door in &DOORS {
            w.stand(door.at, 0.0, &crate::Plain);
            assert_eq!(w.door(0), Some((door, true)));
            w.car.vel = v3(0.0, 0.0, 5.0);
            assert_eq!(w.door(0), Some((door, false)));
            w.stand([door.at[0], door.at[1] + door.reach + 5.0], 0.0, &crate::Plain);
            assert_eq!(w.door(0), Some((door, false)));
            w.stand([door.at[0], door.at[1] + SEEN + 5.0], 0.0, &crate::Plain);
            assert_eq!(w.door(0), None);
        }
    }

    #[test]
    fn one_press_goes_in_and_the_car_is_there_on_the_way_out() {
        for (device, open, leave) in [(Device::Pad, button::A, button::B), (Device::Remote, button::UP, button::PLAY_PAUSE)] {
            let mut w = Wheels::free_drive(&crate::Plain, None);
            w.stand(DOORS[0].at, 1.0, &crate::Plain);
            let at = w.car.pos;
            let press = |pressed| DeviceInput { device: device as u32, pads: 1, pressed, ..Default::default() };
            w.read(&press(open), &crate::Plain);
            assert!(w.winter.is_some() && !w.is_walking(), "{device:?}");
            w.read(&press(leave), &crate::Plain);
            assert!(w.winter.is_none() && !w.is_walking() && w.car.pos == at, "{device:?}");
            // Anywhere else the same press still opens the car.
            w.stand([0.0; 2], 1.0, &crate::Plain);
            w.read(&press(open), &crate::Plain);
            assert!(w.is_walking(), "{device:?}");
        }
    }

    #[test]
    fn either_player_can_ask_the_other_in_from_the_car() {
        for host in 0..2 {
            for join in [false, true] {
                let mut w = Wheels::free_drive(&crate::Plain, None);
                w.stand(DOORS[1].at, 0.0, &crate::Plain);
                w.add_second_player(&crate::Plain);
                let pad = |pressed| Some(DeviceInput { device: Device::Pad as u32, pads: 1, pressed, ..Default::default() });
                let both = |w: &mut Wheels, seat: usize, pressed| {
                    let mut all = [None; PLACES];
                    (all[seat], all[1 - seat]) = (pad(pressed), pad(0));
                    let go = w.games(&mut all);
                    // The press that asks must not open the car door as well.
                    (go, all[seat].unwrap().pressed)
                };
                assert_eq!(both(&mut w, host, 0).0, None);
                assert!(w.door(1 - host).is_some_and(|(_, open)| open), "seat {}", 1 - host);
                assert_eq!(both(&mut w, host, button::A), (None, 0));
                assert_eq!(w.invitation(), Some((host, Go::Alyeska)));
                let (go, _) = both(&mut w, 1 - host, if join { button::DOWN } else { button::B });
                assert_eq!(go, join.then_some(Go::Alyeska));
                assert_eq!(w.invitation(), None);
                assert_eq!(w.door_gear(host), DOORS[1].gear);
            }
        }
    }

    #[test]
    fn walkers_at_different_stops_use_the_inviting_players_gear() {
        for host in 0..2 {
            let mut w = Wheels::explore(&crate::Plain);
            w.add_second_player(&crate::Plain);
            let world = w.world.as_mut().unwrap();
            world.games.connected = [true;2];
            for (i,walk) in [&mut world.walk,&mut world.companion.as_mut().unwrap().walk].into_iter().enumerate() {
                let [x,z] = DOORS[i].at;
                walk.person.as_mut().unwrap().pos = v3(x,0.,z);
            }
            let pad = |pressed| Some(DeviceInput { device: Device::Pad as u32, pressed, ..Default::default() });
            assert_eq!(w.walking_action(host),Some(DOORS[host].name));
            let mut hands = [pad(0),pad(0),None,None];
            hands[host] = pad(button::A);
            assert!(w.games(&mut hands).is_none());
            let (sender,game) = w.invitation().unwrap();
            assert_eq!((sender,game),(host,Go::Alyeska));
            hands[host] = pad(0);
            hands[1-host] = pad(button::A);
            assert_eq!(w.games(&mut hands),Some(Go::Alyeska));
            assert_eq!(w.door_gear(sender),DOORS[host].gear);
        }
    }

    #[test]
    fn each_car_park_is_on_a_road_from_where_the_drive_begins() {
        use guns_render::guns_world::roads::Roads;
        let roads = Roads::read(&std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/world/alaska.gwr")).unwrap()).unwrap();
        for (door, km) in DOORS.iter().zip([12.0..14.0, 48.0..52.0]) {
            let nav = navigation::Navigation::plan(&roads, highway::DEPARTURE, door.at).expect(door.name);
            assert!(km.contains(&(nav.remaining / 1_000.0)), "{} is {:.1} km away", door.name, nav.remaining / 1_000.0);
            let last = *nav.path.last().unwrap();
            assert!((sq(last[0] - door.at[0]) + sq(last[1] - door.at[1])).sqrt() < door.reach, "{}", door.name);
        }
    }
}
