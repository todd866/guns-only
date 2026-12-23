//! Puts the moving parts of a jet where the simulation says they are.

use crate::affine::Affine;
use crate::jets::rotors::Turning;
use crate::jets::signs::Limb;
use crate::models::{Model, Part, at_rest, compose};
use guns_core::V3;
use guns_core::frame::{HEAD, Surfaces};

/// Which pieces around the pilot to draw.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Show {
    pub canopy: bool,
    pub crew: bool,
    /// The inside of the cockpit as seen from outside.
    pub tub: bool,
    /// Everything else.
    pub body: bool,
}

impl Show {
    pub const ALL: Show = Show { canopy: true, crew: true, tub: true, body: true };
    /// What the pilot sees of his own jet. The cockpit model supplies the rest.
    pub const FROM_INSIDE: Show = Show { canopy: false, crew: false, tub: false, body: true };
    pub const EJECTED: Show = Show { canopy: false, crew: false, tub: true, body: true };
    /// A helicopter's cockpit model has all of it that its pilot can see.
    pub const NOTHING: Show = Show { canopy: false, crew: false, tub: false, body: false };
}

/// What moves a part, or decides whether it is there.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Role {
    Fixed,
    Canopy,
    Crew,
    Head,
    Tub,
    LeadingFlap,
    Flaperon(usize),
    Aileron(usize),
    Tail(usize),
    Rudder(usize),
    Nozzle(usize),
    Brake,
    GunDoor,
    /// A leg modelled down, and one modelled folded away. Wheels go with their legs.
    Gear,
    FoldedGear,
    /// Closed as modelled.
    GearDoor,
    /// A helicopter's own parts: see rotors.rs.
    Rotor(Turning),
    /// Somebody who talks with his hands: see signs.rs.
    Signs(Limb),
}

impl Role {
    fn of(name: &str) -> Role {
        let (stem, side) = match (name.strip_suffix("_l"), name.strip_suffix("_r")) {
            (Some(stem), _) => (stem, 0),
            (_, Some(stem)) => (stem, 1),
            _ => (name, 0),
        };
        match stem {
            "canopy" => Role::Canopy,
            "pilot" | "seat" => Role::Crew,
            "head" => Role::Head,
            "cockpit_tub" => Role::Tub,
            "flap_le" => Role::LeadingFlap,
            "flaperon" => Role::Flaperon(side),
            "aileron" => Role::Aileron(side),
            "stab" => Role::Tail(side),
            "rudder" => Role::Rudder(side),
            "nozzle" | "nozzle_up" | "nozzle_lo" => Role::Nozzle(side),
            "airbrake" => Role::Brake,
            "gun_door" => Role::GunDoor,
            _ if Turning::of(name).is_some() => Role::Rotor(Turning::of(name).unwrap()),
            _ if Limb::of(name).is_some() => Role::Signs(Limb::of(name).unwrap()),
            _ if name.starts_with("door_") || name.starts_with("gear_door") => Role::GearDoor,
            _ if name.starts_with("gear_") => Role::Gear,
            _ => Role::Fixed,
        }
    }

    fn shown(self, show: &Show, s: &Surfaces) -> bool {
        match self {
            Role::Canopy => show.canopy,
            Role::Crew | Role::Head => show.crew,
            Role::Tub => show.tub,
            Role::Gear | Role::FoldedGear => s.gear > 0.0,
            Role::Rotor(part) => (show.body || part.hangs()) && part.shown(&s.rotors),
            _ => show.body,
        }
    }

    /// Share of full travel, -1..1.
    fn travel(self, s: &Surfaces) -> f64 {
        let v = match self {
            Role::Fixed | Role::Canopy | Role::Crew | Role::Head | Role::Rotor(_) | Role::Signs(_) | Role::Tub => 0.0,
            Role::LeadingFlap => s.leading_flap,
            Role::Flaperon(k) => s.flaperon[k],
            Role::Aileron(k) => s.aileron[k],
            Role::Tail(k) => s.tail[k],
            Role::Rudder(k) => s.rudder[k],
            Role::Nozzle(k) => s.nozzle[k],
            Role::Brake => s.brake,
            Role::GunDoor => s.gun_door,
            // The doors are open before a leg moves far.
            Role::GearDoor => s.gear * 4.0,
            Role::FoldedGear => s.gear,
            Role::Gear => 1.0 - s.gear,
        };
        v.clamp(-1.0, 1.0) as f64
    }

    /// Which way the middle of the part goes for a positive value, or `None` when it has only one
    /// way to go.
    fn sense(self) -> Option<V3> {
        match self {
            // The middle of a leading-edge flap is ahead of its hinge and that of the others is
            // behind, but for all of them positive takes the middle down.
            Role::LeadingFlap | Role::Flaperon(_) | Role::Aileron(_) | Role::Tail(_) => Some(-V3::UP),
            Role::Rudder(_) => Some(-V3::RIGHT),
            Role::Nozzle(_) => Some(V3::UP),
            _ => None,
        }
    }
}

/// One part's role, and the angles it reaches at full positive and full negative travel, radians.
#[derive(Clone, Copy, Debug)]
struct Drive {
    role: Role,
    positive: f64,
    negative: f64,
}

impl Drive {
    fn new(part: &Part, place: &Affine) -> Drive {
        let mut role = Role::of(&part.name);
        // A leg that hangs from its hinge was modelled down.
        let hang = place.direction(part.middle);
        if role == Role::Gear && -hang.y < 0.6 * hang.length() {
            role = Role::FoldedGear;
        }
        let Some(hinge) = part.hinge else { return Drive { role, positive: 0.0, negative: 0.0 } };
        let (positive, negative) = match role.sense() {
            // The model says how far a part turns about its axis, but not which way that takes it.
            // So look at where a small turn would send the middle of the part.
            Some(wanted) if place.direction(hinge.axis.cross(part.middle)).dot(wanted) >= 0.0 => (hinge.max, hinge.min),
            Some(_) => (hinge.min, hinge.max),
            None => (if hinge.max.abs() > hinge.min.abs() { hinge.max } else { hinge.min }, 0.0),
        };
        Drive { role, positive, negative }
    }

    fn angle(&self, s: &Surfaces) -> f64 {
        let v = self.role.travel(s);
        if v >= 0.0 { v * self.positive } else { -v * self.negative }
    }
}

/// The working parts of one model, worked out once when it is loaded.
pub struct Rig {
    drives: Vec<Drive>,
}

impl Rig {
    pub fn new(model: &Model) -> Rig {
        Rig { drives: model.parts.iter().zip(at_rest(&model.parts)).map(|(part, place)| Drive::new(part, &place)).collect() }
    }

    /// Every part in body axes.
    pub fn pose(&self, model: &Model, surfaces: &Surfaces, show: &Show) -> Vec<Affine> {
        compose(&model.parts, |i| match (&self.drives[i], model.parts[i].hinge) {
            (d, _) if !d.role.shown(show, surfaces) => Affine::HIDDEN,
            (Drive { role: Role::Rotor(part), .. }, _) => part.place(&model.parts[i], &surfaces.rotors),
            (Drive { role: Role::Signs(limb), .. }, _) => limb.place(&surfaces.signs),
            (Drive { role: Role::Head, .. }, _) => {
                let [right, up] = [0, 1].map(|k| surfaces.head[k].clamp(-1.0, 1.0) as f64 * HEAD[k]);
                // Positive about X is nose down in these axes.
                Affine::about(V3::UP, right).of(&Affine::about(V3::RIGHT, -up))
            }
            (d, Some(hinge)) => Affine::about(hinge.axis, d.angle(surfaces)),
            _ => Affine::IDENTITY,
        })
    }

    /// How far each nozzle tips the exhaust up now, radians.
    pub fn exhaust_angles(&self, surfaces: &Surfaces) -> [f64; 2] {
        [0, 1].map(|side| {
            let nozzle = self.drives.iter().find(|d| d.role == Role::Nozzle(side));
            let up = surfaces.nozzle[side] as f64;
            nozzle.map_or(0.0, |d| d.angle(surfaces).abs() * up.signum())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::Hinge;
    use guns_core::v3;

    fn part(name: &str, axis: V3, middle: V3, min: f64, max: f64) -> Part {
        Part { name: name.into(), parent: None, rest: Affine { origin: v3(3.0, 0.0, -4.0), ..Affine::IDENTITY }, hinge: Some(Hinge { axis, min, max }), second_hinge: None, middle }
    }

    fn moved(p: &Part, s: &Surfaces) -> V3 {
        let d = Drive::new(p, &p.rest);
        p.rest.of(&Affine::about(p.hinge.unwrap().axis, d.angle(s))).point(p.middle) - p.rest.point(p.middle)
    }

    #[test]
    fn positive_goes_the_same_way_whichever_way_the_axis_points() {
        let s = Surfaces { flaperon: [1.0, 1.0], rudder: [1.0, 1.0], nozzle: [1.0, 1.0], leading_flap: 1.0, ..Default::default() };
        for flip in [1.0, -1.0] {
            let along = v3(flip, 0.0, 0.0);
            let behind = v3(0.0, 0.0, -0.5);
            assert!(moved(&part("flaperon_l", along, behind, -0.3, 0.6), &s).y < -0.1);
            assert!(moved(&part("nozzle_up_r", along, behind, -0.3, 0.3), &s).y > 0.1);
            assert!(moved(&part("flap_le_l", along, -behind, -0.4, 0.5), &s).y < -0.1);
            assert!(moved(&part("rudder_r", v3(0.0, flip, 0.0), behind, -0.5, 0.5), &s).x < -0.1);
        }
    }

    #[test]
    fn unequal_limits_are_respected_in_both_directions() {
        let p = part("stab_l", V3::RIGHT, v3(0.0, 0.0, -1.0), -0.5, 0.2);
        let d = Drive::new(&p, &p.rest);
        let at = |v: f32| d.angle(&Surfaces { tail: [v, v], ..Default::default() });
        let (down, up) = (at(1.0), at(-1.0));
        // One end of the travel is 0.5 and the other 0.2, whatever they are called.
        assert!((down - up).abs() > 0.69 && (down.abs() + up.abs() - 0.7).abs() < 1e-9);
        assert!((at(-0.5) - up * 0.5).abs() < 1e-9 && at(0.0) == 0.0);
    }

    #[test]
    fn the_gear_is_up_when_the_simulation_says_so() {
        let p = part("gear_main_l", V3::RIGHT, v3(0.0, -1.0, 0.0), 0.0, 1.5);
        let d = Drive::new(&p, &p.rest);
        assert_eq!(d.angle(&Surfaces { gear: 1.0, ..Default::default() }), 0.0);
        assert_eq!(d.angle(&Surfaces { gear: 0.0, ..Default::default() }), 1.5);
        // The same for a leg that was modelled folded sideways.
        let p = part("gear_main_l", V3::FORWARD, v3(-1.0, 0.0, 0.0), 0.0, 1.5);
        let d = Drive::new(&p, &p.rest);
        assert_eq!(d.angle(&Surfaces { gear: 1.0, ..Default::default() }), 1.5);
        assert_eq!(d.angle(&Surfaces { gear: 0.0, ..Default::default() }), 0.0);
    }
}
