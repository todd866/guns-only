//! Puts the moving parts of a jet where the simulation says they are.

use crate::affine::Affine;
use crate::jets::rotors::Turning;
use crate::jets::signs::Limb;
use crate::models::{Model, Part, at_rest, compose};
use guns_core::{Quat,V3};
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
    InstructorHead,
    InstructorHose,
    Crew,
    Petal,
    Parked,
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
            "parked" => Role::Parked,
            "canopy" | "instructor" => Role::Canopy,
            "instructor_head" => Role::InstructorHead,
            "instructor_hose" => Role::InstructorHose,
            "front_crew" | "rear_crew" | "pilot" => Role::Crew,
            "seat" | "rear_seat" => Role::Tub,
            _ if name.starts_with("petal_") => Role::Petal,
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
            Role::Canopy | Role::InstructorHead | Role::InstructorHose => show.canopy,
            Role::Crew | Role::Head => show.crew,
            Role::Tub => show.tub,
            Role::Parked => show.body && s.gear == 1.0 && s.gun_door > 0.0,
            Role::Gear | Role::FoldedGear => show.body && s.gear > 0.0,
            Role::Rotor(Turning::Hatch(_)) => show.canopy,
            Role::Rotor(part) => (show.body || part.hangs()) && part.shown(&s.rotors),
            _ => show.body,
        }
    }

    /// Share of full travel, -1..1.
    fn travel(self, s: &Surfaces) -> f64 {
        let v = match self {
            Role::Canopy => s.gun_door,
            Role::Fixed | Role::InstructorHead | Role::InstructorHose | Role::Crew | Role::Head | Role::Rotor(_) | Role::Signs(_) | Role::Tub => 0.0,
            Role::LeadingFlap => s.leading_flap,
            Role::Flaperon(k) => s.flaperon[k],
            Role::Aileron(k) => s.aileron[k],
            Role::Tail(k) => s.tail[k],
            Role::Rudder(k) => s.rudder[k],
            Role::Nozzle(k) => s.nozzle[k],
            Role::Brake => s.brake,
            Role::Petal => s.nozzle[0],
            Role::Parked => 0.0,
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

// Lead into the turn with the eyes and keep the visor a little closer to the horizon.
// The vertical component of the right wing axis is continuous at the vertical and inverted.
fn instructor(att: Quat) -> (Affine,Affine) {
    use guns_core::v3;
    let turn = -att.right().y;
    let pivot = v3(0.,1.023,1.89);
    let mut head = Affine::about(V3::UP,turn*0.64).of(&Affine::about(V3::FORWARD,turn*0.24));
    head.origin = pivot-head.direction(pivot);
    // Each hose section travels a share of the displacement at the mask.
    // Its fixed end on the chest stays put, including when viewed from behind.
    let valve = v3(0.,0.955,2.065);
    let shift = (head.point(valve)-valve)/(valve.y-0.600);
    let hose = Affine { y:V3::UP+shift,origin:shift*(-0.600),..Affine::IDENTITY };
    (head,hose)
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
    pub fn pose(&self, model: &Model, surfaces: &Surfaces, show: &Show, att: Quat) -> Vec<Affine> {
        compose(&model.parts, |i| match (&self.drives[i], model.parts[i].hinge) {
            (d, _) if !d.role.shown(show, surfaces) => Affine::HIDDEN,
            (Drive { role: Role::InstructorHead, .. }, _) => instructor(att).0,
            (Drive { role: Role::InstructorHose, .. }, _) => instructor(att).1,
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

    #[test]
    fn instructor_turns_with_the_jet_and_both_hose_ends_stay_attached() {
        let file = concat!(env!("CARGO_MANIFEST_DIR"),"/../../assets/models/swift_lod0.glb");
        let model = Model::read(&std::fs::read(file).unwrap()).unwrap();
        let rig = Rig::new(&model);
        let part = |name| model.parts.iter().position(|p| p.name==name).unwrap();
        let (hat,tube) = (part("instructor_head"),part("instructor_hose"));
        let joint = v3(0.,0.955,2.065);
        let fixed = v3(-0.131,0.600,2.065);
        for bank in [-1.3,-0.7,0.,0.7,1.3] {
            let att = Quat::from_heading_pitch_bank(0.,0.,bank);
            let p = rig.pose(&model,&Surfaces::default(),&Show::ALL,att);
            assert!((p[hat].point(joint)-p[tube].point(joint)).length()<1e-9);
            assert!((fixed-p[tube].point(fixed)).length()<1e-9);
            assert!((p[hat].z.x-bank*0.45).abs()<0.12);
            let hidden = rig.pose(&model,&Surfaces::default(),&Show::FROM_INSIDE,att);
            assert_eq!(hidden[hat],Affine::HIDDEN);
            assert_eq!(hidden[tube],Affine::HIDDEN);
        }
    }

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

#[test]
fn eagle_assets_keep_their_anchors_and_triangle_budgets() {
    use guns_core::v3;
    let levels: [&[u8]; 3] = [
        include_bytes!("../../../../assets/models/f15_lod0.glb"),
        include_bytes!("../../../../assets/models/f15_lod1.glb"),
        include_bytes!("../../../../assets/models/f15_lod2.glb"),
    ];
    for (bytes, limit) in levels.into_iter().zip([60569, 10415, 1784]) {
        let model = Model::read(bytes).unwrap();
        assert!(model.indices.len() <= limit * 3);
        if limit == 60569 {
            let body = model.parts.iter().position(|p| p.name == "body").unwrap();
            for triangle in model.indices.as_chunks::<3>().0 {
                if model.places[triangle[0] as usize].owner[0] as usize != body { continue; }
                let normal = |i: usize| {
                    let [x,y,z,_] = model.looks[triangle[i] as usize].normal.map(f64::from);
                    v3(x,y,z).unit()
                };
                for i in 0..3 {
                    assert!(normal(i).dot(normal((i+1)%3)) >= guns_core::math::cos(guns_core::units::deg(12.0)), "{triangle:?} {:?} {:?}", normal(i), normal((i+1)%3));
                }
            }
        }
        for (name, point) in [
            ("loc_eye", v3(0., 1.16, 3.05)),
            ("loc_gun", v3(1.58, 0.65, 2.82)),
            ("loc_wheel_nose", v3(0., -1.98, 5.25)),
            ("loc_ab_l", v3(-1.01, 0., -8.53)),
            ("loc_ab_r", v3(1.01, 0., -8.53)),
        ] {
            assert!((model.locator(name).unwrap() - point).length() < 0.001, "{name}");
        }
        let rig = Rig::new(&model);
        let hidden = rig.pose(&model, &Surfaces::default(), &Show::NOTHING, Quat::IDENTITY);
        for (part, position) in model.parts.iter().zip(hidden) {
            assert!(position.x == V3::ZERO && position.y == V3::ZERO && position.z == V3::ZERO, "{}", part.name);
        }
        let down = Surfaces { gear: 1.0, ..Default::default() };
        let pose = rig.pose(&model, &down, &Show::ALL, Quat::IDENTITY);
        for name in ["gear_main_l", "gear_main_r", "gear_nose"] {
            let leg = model.parts.iter().position(|p| p.name == name).unwrap();
            let floor = model.places.iter().filter(|p| p.owner[0] as usize == leg).map(|p| {
                let [x,y,z] = p.pos.map(f64::from);
                pose[leg].point(v3(x,y,z)).y
            }).fold(f64::INFINITY, f64::min);
            assert!((floor + 1.98).abs() < 0.015, "{name} {floor}");
        }
    }
}
