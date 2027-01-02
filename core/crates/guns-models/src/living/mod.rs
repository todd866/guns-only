//! What everything looks like: near, and from afar. Each is right in outline first; from two hundred
//! feet up at four hundred knots that is what one sees.
//!
//! A vehicle's middle is on the ground under its back axle.

mod aircraft;
mod rescue;
mod driven;
mod alpine;
mod fire_air;
mod sled;
mod explorer;
pub mod fire_engine;
mod kodiak;
mod odyssey;
mod marine;
mod moraine;
mod parked;
mod lander;
mod leap;
pub mod derby;
pub mod derby_machines;
pub mod derby_people;
pub mod fire_drones;
mod saloon;
pub mod hangar;
pub mod homestead;
pub mod props;
mod pump;
pub mod raider_parts;
pub mod raiders;
pub mod shape;

use shape::{Ink, Joint, Solid, Stuff, ink, own};
use guns_life::Shape;

const GLASS: Ink = ink([0.018, 0.022, 0.026], Stuff::Glass);
const BLACK: Ink = ink([0.020, 0.020, 0.021], Stuff::Dull);
const IRON: Ink = ink([0.055, 0.053, 0.050], Stuff::Dull);
const BODY: Ink = own(1.0, Stuff::Paint);
const LAMP: Ink = ink([0.75, 0.75, 0.72], Stuff::Lamp);
const TAIL: Ink = ink([0.30, 0.012, 0.010], Stuff::TailLamp);
const STEEL: Ink = ink([0.34, 0.34, 0.33], Stuff::Paint);

/// The boxes that stand for something when it throws its shadow: half width, half height and half
/// length, then the middle's height and how far forward it is, and how solid it is.
pub type Block = [f32; 6];

pub struct Model {
    pub near: Solid,
    pub mid: Option<Solid>,
    pub far: Solid,
    /// Metres to the farthest corner.
    pub reach: f32,
    /// Two, the second empty where one will do.
    pub shade: [Block; 2],
}

const NOTHING: Block = [0.0; 6];

pub fn model(shape: Shape) -> Model {
    model_at(shape, 0)
}

/// Presentation only. The distant mesh and physical attachments stay identical.
pub fn model_at(shape: Shape, detail: u32) -> Model {
    if let Some(m) = raider(shape) { return m; }
    let (mut near, mut far, shade) = raw_model_at(shape, detail);
    shade_living(shape, detail, &mut near, &mut far);
    let reach = near.corners.iter().map(|c| (c.at[0] * c.at[0] + c.at[1] * c.at[1] + c.at[2] * c.at[2]).sqrt()).fold(0.0, f32::max);
    Model { near, mid: None, far, reach, shade }
}

fn raw_model_at(shape: Shape, detail: u32) -> (Solid, Solid, [Block; 2]) {
    match shape {
        Shape::Saloon => (saloon::shell(), Solid::default(), [NOTHING; 2]),
        Shape::SaloonTrim => (saloon::trim(), Solid::default(), [NOTHING; 2]),
        Shape::SaloonGlass => (saloon::glass(), Solid::default(), [NOTHING; 2]),
        Shape::SaloonWheel => (saloon::wheel(), Solid::default(), [NOTHING; 2]),
        Shape::Car => (car(true), car(false), [[0.88, 0.34, 2.2, 0.64, 1.30, 1.0], [0.70, 0.25, 1.1, 1.20, 0.95, 1.0]]),
        Shape::Wagon => (parked::wagon(true), parked::wagon(false), [[0.91, 0.36, 2.2, 0.70, 1.30, 1.0], [0.76, 0.31, 1.52, 1.36, 0.80, 1.0]]),
        Shape::WagonSnow => (parked::wagon_snow(true), parked::wagon_snow(false), [NOTHING; 2]),
        Shape::CarSnow => (parked::car_snow(true), parked::car_snow(false), [NOTHING; 2]),
        Shape::PickupSnow => (parked::pickup_snow(true), parked::pickup_snow(false), [NOTHING; 2]),
        Shape::Pickup => (pickup(true), pickup(false), [[0.98, 0.40, 2.85, 0.78, 1.65, 1.0], [0.82, 0.38, 1.0, 1.55, 2.0, 1.0]]),
        Shape::Lorry => (lorry(true), lorry(false), [[1.2, 1.30, 2.9, 2.15, 1.2, 1.0], [1.15, 1.05, 0.95, 1.75, 5.15, 1.0]]),
        Shape::Bus => (bus(true), bus(false), [[1.2, 1.15, 4.6, 1.85, 2.2, 1.0], [1.0, 0.5, 0.75, 1.1, 7.5, 1.0]]),
        Shape::Tractor => (tractor(true), tractor(false), [[0.85, 0.75, 1.3, 0.95, 0.9, 0.9], [0.62, 0.60, 0.62, 2.1, 0.25, 0.9]]),
        Shape::Trailer => (trailer(true), trailer(false), [[1.15, 0.55, 2.6, 1.35, 0.9, 1.0], NOTHING]),
        Shape::Goose => (goose(true), goose(false), [[0.10, 0.09, 0.42, 0.0, 0.05, 1.0], [0.55, 0.02, 0.11, 0.0, 0.0, 0.7]]),
        Shape::SnowGoose => (snow_goose(true), snow_goose(false), [[0.10, 0.09, 0.42, 0.0, 0.05, 1.0], [0.55, 0.02, 0.11, 0.0, 0.0, 0.7]]),
        Shape::FuelTruck => (fuel_truck(true), fuel_truck(false), [[1.15, 0.95, 3.2, 1.85, 1.4, 1.0], [1.1, 0.95, 0.9, 1.65, 5.2, 1.0]]),
        Shape::Tug => (tug(true), tug(false), [[0.95, 0.45, 1.7, 0.75, 1.0, 1.0], NOTHING]),
        Shape::Engine => (engine(), engine(), [[1.45, 1.55, 8.2, 2.55, 6.7, 1.0], [1.5, 0.4, 8.5, 0.9, 6.7, 1.0]]),
        Shape::Hopper => (hopper(), hopper(), [[1.45, 1.05, 6.9, 2.5, 6.7, 1.0], [1.2, 0.5, 7.0, 0.9, 6.7, 0.7]]),
        Shape::Tanker => (tanker(true), tanker(false), [[1.3, 1.3, 7.0, 2.35, 6.7, 0.9], [1.2, 0.4, 7.0, 0.8, 6.7, 0.7]]),
        Shape::Boxcar => (boxcar(), boxcar(), [[1.45, 1.5, 7.3, 2.75, 6.7, 1.0], [1.2, 0.5, 7.0, 0.9, 6.7, 0.7]]),
        Shape::Seiner => (marine::seiner(), marine::seiner(), [NOTHING; 2]),
        Shape::Launch => (marine::launch(), marine::launch(), [NOTHING; 2]),
        Shape::Freighter => (marine::freighter(), marine::freighter(), [NOTHING; 2]),
        Shape::HarbourTug => (marine::tug(), marine::tug(), [NOTHING; 2]),
        Shape::Barge => (marine::barge(), marine::barge(), [NOTHING; 2]),
        Shape::ScoutSub => (marine::scout(), marine::scout(), [NOTHING; 2]),
        Shape::DeepSub => (marine::nuclear(), marine::nuclear(), [NOTHING; 2]),
        Shape::WyrmHead => (marine::head(), marine::head(), [NOTHING; 2]),
        Shape::WyrmBody => (marine::coil(), marine::coil(), [NOTHING; 2]),
        Shape::Reef => (marine::reef(), marine::reef(), [NOTHING; 2]),
        Shape::Stream => (marine::stream(), marine::stream(), [NOTHING; 2]),
        Shape::EchoRing => (marine::pulse(), marine::pulse(), [NOTHING; 2]),
        Shape::Buoy => (marine::buoy(), marine::buoy(), [NOTHING; 2]),
        Shape::Hawser => (marine::hawser(), marine::hawser(), [NOTHING; 2]),
        Shape::Boat => (boat(), boat(), [[0.95, 0.4, 2.9, 0.35, 0.6, 1.0], [0.6, 0.5, 0.6, 1.2, 0.8, 1.0]]),
        Shape::FloatPlane => (float_plane(), float_plane(), [[0.55, 0.65, 3.4, 1.9, -0.2, 1.0], [5.4, 0.08, 0.75, 2.85, 0.9, 1.0]]),
        Shape::Cow => (beast(&COW, true), beast(&COW, false), quadruped(0.33, 0.40, 0.80, 1.02)),
        Shape::Horse => (beast(&HORSE, true), beast(&HORSE, false), quadruped(0.28, 0.33, 0.85, 1.22)),
        Shape::Sheep => (beast(&SHEEP, true), beast(&SHEEP, false), quadruped(0.25, 0.26, 0.48, 0.62)),
        Shape::Moose => (beast(&MOOSE, true), beast(&MOOSE, false), quadruped(0.34, 0.42, 0.95, 1.50)),
        Shape::Bear => (beast(&BEAR, true), beast(&BEAR, false), quadruped(0.38, 0.38, 0.85, 0.75)),
        Shape::Explorer => (explorer::rig(explorer::make(detail)), explorer::rig(explorer::distant()), [[0.30, 0.36, 0.24, 1.16, 0.0, 1.0], [0.19, 0.88, 0.16, 0.88, 0.0, 0.9]]),
        Shape::Person => (person(true), person(false), [[0.23, 0.33, 0.14, 1.15, 0.0, 1.0], [0.16, 0.86, 0.12, 0.86, 0.0, 0.9]]),
        Shape::Jumbo => aircraft::jumbo(),
        Shape::Widebody => aircraft::widebody(),
        Shape::Airliner => aircraft::airliner(),
        Shape::Commuter => aircraft::commuter(),
        Shape::Lightplane => aircraft::lightplane(),
        Shape::Cub => aircraft::cub(),
        Shape::Glider => aircraft::glider(),
        Shape::RescueChute => rescue::canopy(),
        Shape::RescueSeat => rescue::seat(),
        Shape::Rotorcraft => aircraft::rotorcraft(),
        Shape::ParkedTandem => aircraft::tandem(),
        Shape::Washing => (washing(), washing(), [[2.2, 0.55, 0.06, 1.25, 0.0, 0.8], NOTHING]),
        Shape::Gull => (gull(true), gull(false), [[0.07, 0.06, 0.24, 0.0, 0.0, 1.0], [0.45, 0.02, 0.08, 0.0, 0.0, 0.7]]),
        Shape::Crow => (crow(true), crow(false), [[0.07, 0.06, 0.24, 0.0, 0.0, 1.0], [0.40, 0.02, 0.10, 0.0, 0.0, 0.7]]),
        Shape::Crane => (crane(true), crane(false), [[0.10, 0.09, 0.5, 0.0, 0.1, 1.0], [0.85, 0.02, 0.18, 0.0, 0.0, 0.7]]),
        Shape::Drake => (drake(true), drake(false), [[0.12, 0.10, 0.45, 0.0, 0.0, 1.0], [1.05, 0.02, 0.20, 0.0, 0.0, 0.8]]),
        Shape::Eagle => (eagle(true), eagle(false), [[0.10, 0.09, 0.40, 0.0, 0.0, 1.0], [0.95, 0.02, 0.22, 0.0, 0.0, 0.8]]),
        Shape::MastPiece => (props::mast(true), props::mast(false), [NOTHING; 2]),
        Shape::MastLamp => (props::lamp(), props::lamp(), [NOTHING; 2]),
        Shape::Sandbags => (props::sandbags(true), props::sandbags(false), [[0.34, 0.52, 1.0, 0.52, 0.0, 1.0], NOTHING]),
        Shape::NettedTank => (props::netted_tank(true), props::netted_tank(false), [[5.6, 3.6, 5.6, 3.6, 0.0, 1.0], [8.4, 1.4, 8.4, 3.4, 0.0, 0.8]]),
        Shape::Boards => (props::boards(), props::boards(), [NOTHING; 2]),
        Shape::BoxTrailer => (props::box_trailer(true), props::box_trailer(false), [[1.25, 1.35, 4.4, 2.5, 0.0, 1.0], NOTHING]),
        // The shade frame faces across the flag, from the pole towards the hem.
        Shape::StageFlag => (props::stage_flag(true), props::stage_flag(false),
            [[0.46,0.10,0.46,0.10,0.,0.92], [0.055,1.72,0.51,2.71,0.52,0.70]]),
        Shape::Cone => (props::cone(), props::cone(), [[0.08, 0.35, 0.08, 0.35, 0.0, 0.8], NOTHING]),
        Shape::Moraine => (moraine::hull(true), moraine::hull(false), [[1.6,0.6,3.,0.7,0.,1.], NOTHING]),
        Shape::Bogies => (moraine::bogies(true),moraine::bogies(false),[NOTHING;2]),
        Shape::TrackLinks => (moraine::links(),moraine::links(),[NOTHING;2]),
        Shape::Turret => (moraine::turret(true), moraine::turret(false), [NOTHING;2]),
        Shape::Barrel => (moraine::barrel(true), moraine::barrel(false), [NOTHING;2]),
        Shape::ScoutDrone => (moraine::drone(true), moraine::drone(false), [NOTHING;2]),
        Shape::Marine => (moraine::marine(true), moraine::marine(false), [[0.45,0.1,0.45,0.8,0.,1.],NOTHING]),
        Shape::Lander => (lander::craft(),lander::craft(),[NOTHING;2]),
        Shape::Chevron => (props::chevron(), props::chevron(), [[0.45, 0.05, 0.0, 1.24, 0.0, 0.6], NOTHING]),
        Shape::RoadBoard => (props::road_board(), props::road_board(), [[1.2, 0.15, 0.03, 0.87, 0.0, 1.0], NOTHING]),
        Shape::Heap => (props::heap(), props::heap(), [[0.8, 0.35, 1.1, 0.35, 0.0, 1.0], NOTHING]),
        Shape::SnowFence => (props::snow_fence(true), props::snow_fence(false), [[0.03, 0.58, 1.5, 0.70, 0.0, 0.5], NOTHING]),
        Shape::OwnTug => (driven::tug(), driven::tug(), [[0.98, 0.32, 1.9, 0.70, 0.0, 1.0], [0.84, 0.05, 0.68, 2.05, -0.14, 1.0]]),
        Shape::OwnTruck => (driven::truck(true), driven::truck(false), [[0.98, 0.40, 2.90, 0.74, -0.26, 1.0], [0.74, 0.32, 0.62, 1.50, -0.05, 1.0]]),
        Shape::TruckFenders => (driven::fenders(), driven::fenders(), [NOTHING; 2]),
        Shape::TruckBed => (driven::bed(true), driven::bed(false), [NOTHING; 2]),
        Shape::TruckNose => (driven::nose(), driven::nose(), [NOTHING; 2]),
        Shape::TruckGlass => (driven::truck_glass(), driven::truck_glass(), [NOTHING; 2]),
        Shape::TruckFittings => (driven::fittings(true), driven::fittings(false), [NOTHING; 2]),
        Shape::TruckCab => (driven::cab(detail > 0), driven::cab(false), [NOTHING; 2]),
        Shape::TruckMirror => (driven::mirror_glass(), driven::mirror_glass(), [NOTHING; 2]),
        Shape::RallyCar => (driven::seven::shell(), driven::seven::shell(), [[0.88, 0.28, 1.96, 0.56, 0.0, 1.0], [0.62, 0.26, 0.86, 1.08, -0.30, 1.0]]),
        Shape::RallySkins => (driven::seven::sides(), driven::seven::sides(), [NOTHING; 2]),
        Shape::GravelWheel => (driven::seven::wheel(), driven::seven::wheel(), [NOTHING; 2]),
        Shape::RallyCaliper => (driven::seven::caliper(), driven::seven::caliper(), [NOTHING; 2]),
        Shape::RallyKit => (driven::seven::kit(), driven::seven::kit(), [NOTHING; 2]),
        Shape::RallyGlass => (driven::seven::glass(), driven::seven::glass(), [NOTHING; 2]),
        Shape::RallyCab => (driven::rally_cab(detail > 0), driven::rally_cab(false), [NOTHING; 2]),
        Shape::KartTail => (driven::kart_tail(), driven::kart_tail(), [NOTHING; 2]),
        Shape::Kart => (driven::kart(), driven::kart(), [[0.49, 0.12, 0.77, 0.21, 0.12, 0.95], [0.25, 0.22, 0.28, 0.46, -0.23, 0.8]]),
        Shape::HarePanels => (driven::hare::panels(), driven::hare::panels(), [NOTHING; 2]),
        Shape::HareCooler => (driven::hare::cooler(), driven::hare::cooler(), [NOTHING; 2]),
        Shape::HareCorner => (driven::hare::corner(), driven::hare::corner(), [NOTHING; 2]),
        Shape::HareWheel => (driven::hare::wheel(), driven::hare::wheel(), [NOTHING; 2]),
        Shape::OdysseyPit => (odyssey::pit(true), odyssey::pit(false), [[1.96,1.2,1.96,1.2,0.,1.],NOTHING]),
        Shape::OdysseySkywheel => (odyssey::skywheel(), odyssey::skywheel(), [[2.55,0.14,0.98,0.14,0.,1.],NOTHING]),
        Shape::OdysseyPyramid => (odyssey::pyramid(true), odyssey::pyramid(false), [[3.,2.6,3.,2.6,0.,1.],NOTHING]),
        Shape::OdysseyStrip => (odyssey::strip(true), odyssey::strip(false), [[1.,1.9,4.8,1.9,-1.8,1.],NOTHING]),
        Shape::PloughGlass => (driven::plough_glass(), driven::plough_glass(), [NOTHING;2]),
        Shape::FireEngineGlass => (fire_engine::glass(), fire_engine::glass(), [NOTHING; 2]),
        Shape::FireEngine | Shape::FireEngineTrim | Shape::FireEngineGear => {
            let part = |near| {
                let [body, trim, gear] = fire_engine::engine(near);
                match shape {
                    Shape::FireEngineTrim => trim,
                    Shape::FireEngineGear => gear,
                    _ => body,
                }
            };
            let shade = if shape == Shape::FireEngine { [1.26, 1.05, 4.10, 1.50, -0.55, 1.0] } else { NOTHING };
            (part(true), part(false), [shade, NOTHING])
        }
        Shape::FireBeaconRed => (fire_engine::beacon(true), fire_engine::beacon(true), [NOTHING; 2]),
        Shape::FireBeaconBlue => (fire_engine::beacon(false), fire_engine::beacon(false), [NOTHING; 2]),
        Shape::FireCannonBase => (fire_engine::cannon_base(), fire_engine::cannon_base(), [NOTHING; 2]),
        Shape::FireCannonBarrel => (fire_engine::cannon_barrel(), fire_engine::cannon_barrel(), [NOTHING; 2]),
        Shape::FireHose => (fire_engine::hose(), fire_engine::hose(), [NOTHING; 2]),
        Shape::FireStation => (fire_engine::station(true), fire_engine::station(false), [[7.8, 3.0, 7.0, 3.0, 0.0, 1.0], [2.0, 6.6, 2.0, 6.6, -4.8, 1.0]]),
        Shape::FireBell => (fire_engine::bell(), fire_engine::bell(), [NOTHING; 2]),
        Shape::Plough | Shape::GritBin | Shape::PloughTrim | Shape::PloughGear => {
            let part=|near| {
                let [cab,hopper,trim,gear]=driven::plough(near);
                match shape { Shape::GritBin=>hopper, Shape::PloughTrim=>trim, Shape::PloughGear=>gear, _=>cab }
            };
            let shade=if shape==Shape::Plough { [1.14,0.64,2.95,1.2,0.,1.] } else { NOTHING };
            (part(true),part(false),[shade,NOTHING])
        }
        Shape::Blade => (driven::blade(), driven::blade(), [NOTHING;2]),
        Shape::SledTrailer => (sled::trailer(),Solid::default(),[[1.18,0.25,2.2,0.4,0.,1.],NOTHING]),
        Shape::SledBoard => (sled::board(),Solid::default(),[NOTHING;2]),
        Shape::SledHull => (sled::hull(),Solid::default(),[[0.27,0.29,1.27,0.35,-0.03,0.95],[0.22,0.41,0.27,1.02,-0.33,0.85]]),
        Shape::SledTrack => (sled::track(),Solid::default(),[NOTHING;2]),
        Shape::SledSki => (sled::ski(),Solid::default(),[NOTHING;2]),
        Shape::SledBars => (sled::bars(),Solid::default(),[NOTHING;2]),
        Shape::SledCoat => (sled::coat(),Solid::default(),[NOTHING;2]),
        Shape::SledHelmet => (sled::helmet(),Solid::default(),[NOTHING;2]),
        Shape::SledBoot => (sled::boot(),Solid::default(),[NOTHING;2]),
        Shape::FireBucket => fire_air::bucket(),
        Shape::FireLine => fire_air::line(),
        Shape::DropMark => fire_air::drop_mark(),
        Shape::WetPatch => fire_air::wet_patch(),
        Shape::Scooper => fire_air::scooper(),
        Shape::ScooperWings => fire_air::scooper_wings(),
        Shape::ScooperGlass => fire_air::scooper_glass(),
        Shape::ScooperCab => fire_air::scooper_cab(),
        Shape::ScooperPanel => fire_air::scooper_panel(),
        Shape::SledSleeve => (sled::sleeve(),Solid::default(),[NOTHING;2]),
        Shape::SledSnow => (sled::snow(),Solid::default(),[NOTHING;2]),
        Shape::SledDial => (sled::dial(),Solid::default(),[NOTHING;2]),
        Shape::ServiceStar => (driven::service_star(),driven::service_star(),[NOTHING;2]),
        Shape::Yard => (driven::yard(false),driven::yard(false),[NOTHING;2]),
        Shape::YardLit => (driven::yard(true),driven::yard(true),[NOTHING;2]),
        Shape::SnowPost => {
            let post=|| {
                let mut s=Solid::default();
                s.block([-0.045,-0.5,-0.04],[0.045,1.28,0.04],&ink([0.84,0.21,0.013],Stuff::Dull));
                s.block([-0.05,1.03,-0.045],[0.05,1.19,0.045],&ink([0.94,0.93,0.82],Stuff::Lamp));
                s
            };
            (post(),post(),[NOTHING;2])
        }
        Shape::RoadSnow => {
            let snow=|| {
                let mut s=Solid::default();
                s.moves(shape::Joint::SnowSection);
                s.block([-0.5,-0.6,-0.5],[0.5,1.,0.5],&shape::own(1.,shape::Stuff::Shingle));
                s
            };
            (snow(),snow(),[NOTHING;2])
        }
        Shape::Chains => (driven::chains(), Solid::default(), [NOTHING;2]),
        Shape::Beacon => (driven::beacon(), driven::beacon(), [NOTHING;2]),
        Shape::Odyssey => {
            let low = || odyssey::buggy(include_bytes!("odyssey-low.mesh"), false);
            let near = if detail > 0 { odyssey::buggy(include_bytes!("odyssey.mesh"), true) } else { low() };
            (near, low(), [[0.18,0.085,0.40,0.20,0.,1.],[0.12,0.07,0.19,0.33,0.,0.8]])
        }
        Shape::OdysseyWheel => {
            let low = || kodiak::packed(include_bytes!("odyssey-wheel-low.mesh"));
            let near = if detail > 0 { kodiak::packed(include_bytes!("odyssey-wheel.mesh")) } else { low() };
            (near, low(), [NOTHING; 2])
        }
        Shape::Buggy => (driven::buggy(), driven::buggy(), [[0.70,0.30,1.59,0.59,0.,1.],[0.55,0.26,0.63,1.16,-0.31,0.46]]),
        Shape::NorthSides => (driven::north::sides(), driven::north::sides(), [NOTHING; 2]),
        Shape::NorthGlass => (driven::north::glass(), driven::north::glass(), [NOTHING; 2]),
        Shape::ArcTrim => (driven::north::trim(true), driven::north::trim(true), [NOTHING; 2]),
        Shape::NorthTrim => (driven::north::trim(false), driven::north::trim(false), [NOTHING; 2]),
        Shape::NorthNose => (driven::north::nose(), driven::north::nose(), [NOTHING; 2]),
        Shape::NorthTail => (driven::north::tail(), driven::north::tail(), [NOTHING; 2]),
        Shape::NorthCab => (driven::north::cab(), driven::north::cab(), [NOTHING; 2]),
        Shape::NorthWheel => (driven::north::wheel(), driven::north::wheel(), [NOTHING; 2]),
        Shape::Fastback => (driven::north::shell(), driven::north::shell(), [[0.91, 0.24, 2.25, 0.56, 0.0, 1.0], [0.64, 0.26, 1.02, 1.08, -0.34, 1.0]]),
        Shape::TourSides => (driven::tour::sides(), driven::tour::sides(), [NOTHING; 2]),
        Shape::TourArches => (driven::tour::arches(), driven::tour::arches(), [NOTHING; 2]),
        Shape::TourGlass => (driven::tour::glass(), driven::tour::glass(), [NOTHING; 2]),
        Shape::TourTrim => (driven::tour::trim(false), driven::tour::trim(false), [NOTHING; 2]),
        Shape::JadeNose => (driven::tour::jade_nose(), driven::tour::jade_nose(), [NOTHING; 2]),
        Shape::JadeTail => (driven::tour::jade_tail(), driven::tour::jade_tail(), [NOTHING; 2]),
        Shape::JadeTrim => (driven::tour::trim(true), driven::tour::trim(true), [NOTHING; 2]),
        Shape::TourNose => (driven::tour::nose(), driven::tour::nose(), [NOTHING; 2]),
        Shape::TourTail => (driven::tour::tail(), driven::tour::tail(), [NOTHING; 2]),
        Shape::TourCab => (driven::tour::cab(), driven::tour::cab(), [NOTHING; 2]),
        Shape::TourWheel => (driven::tour::wheel(), driven::tour::wheel(), [NOTHING; 2]),
        Shape::Estate => (driven::tour::shell(), driven::tour::shell(), [[0.92, 0.26, 2.18, 0.56, 0.0, 1.0], [0.72, 0.30, 1.25, 1.18, -0.6, 1.0]]),
        Shape::TruckInstruments => (driven::works::pickup(detail > 0), driven::works::pickup(false), [NOTHING; 2]),
        Shape::WorksBinnacle => (driven::works::binnacle(), driven::works::binnacle(), [NOTHING; 2]),
        Shape::WorksRim => (driven::works::rim(), driven::works::rim(), [NOTHING; 2]),
        Shape::WorksTrim => (driven::works::trim(), driven::works::trim(), [NOTHING; 2]),
        Shape::WorksPointer => (driven::works::pointer(), driven::works::pointer(), [NOTHING; 2]),
        Shape::WorksSegment => (driven::works::segment(), driven::works::segment(), [NOTHING; 2]),
        Shape::TrailWheel => (driven::trail_wheel(), driven::trail_wheel(), [NOTHING; 2]),
        Shape::RoadWheel => (driven::road_wheel(), driven::road_wheel(), [NOTHING; 2]),
        Shape::HandWheel => (driven::hand_wheel(detail > 0), driven::hand_wheel(false), [NOTHING; 2]),
        Shape::TowBar => (driven::tow_bar(), driven::tow_bar(), [[0.10, 0.05, 2.2, 0.0, 2.2, 0.8], NOTHING]),
        Shape::Chock => (driven::chock(), driven::chock(), [NOTHING; 2]),
        Shape::Barrier => (driven::barrier(), driven::barrier(), [[0.05, 0.05, 2.7, 0.0, 2.7, 0.9], NOTHING]),
        Shape::Booth => (driven::booth(), driven::booth(), [[0.22, 0.55, 0.22, 0.55, 0.0, 1.0], NOTHING]),
        // The box that throws its shadow is all of it, so that it is dark inside too.
        Shape::Hangar => (hangar::hangar(), hangar::hangar(), [NOTHING; 2]),
        Shape::HangarBack | Shape::HangarLeft | Shape::HangarRight | Shape::HangarFront | Shape::HangarRoof => {
            let side = shape as usize - Shape::HangarBack as usize;
            (hangar::shell(side), hangar::shell(side), [NOTHING; 2])
        }
        Shape::HangarFloor => (hangar::floor(), hangar::floor(), [[hangar::HALF + 0.25, 4.1, 15.1, 4.1, -1.0, 1.0], NOTHING]),
        Shape::Toolbox => (hangar::toolbox(), hangar::toolbox(), [[0.62, 0.44, 0.34, 0.56, 0.0, 1.0], NOTHING]),
        Shape::Drone => (hangar::drone(), hangar::drone(), [[0.10, 0.02, 0.10, 0.0, 0.0, 0.9], NOTHING]),
        Shape::Blades => (hangar::blades(), hangar::blades(), [NOTHING; 2]),
        Shape::FireDrone => (fire_drones::airframe(true), fire_drones::airframe(false), [[0.48, 0.12, 0.48, 0.0, 0.0, 0.85], NOTHING]),
        Shape::FireDroneBlades => (fire_drones::blades(), fire_drones::blades(), [NOTHING; 2]),
        Shape::FireDroneRing => (fire_drones::lamp_ring(), fire_drones::lamp_ring(), [NOTHING; 2]),
        Shape::FireDroneBag => (fire_drones::bag_full(true), fire_drones::bag_full(false), [NOTHING; 2]),
        Shape::FireDroneBagEmpty => (fire_drones::bag_empty(true), fire_drones::bag_empty(false), [NOTHING; 2]),
        Shape::FireDroneHose => (fire_drones::hose(true), fire_drones::hose(false), [NOTHING; 2]),
        Shape::Line => (driven::line(), driven::line(), [NOTHING; 2]),
        Shape::Needle => (driven::needle(), driven::needle(), [NOTHING; 2]),
        Shape::Skid => (driven::skid(), driven::skid(), [NOTHING; 2]),
        Shape::Stone => (driven::stone(), driven::stone(), [NOTHING; 2]),
        Shape::DragTree => (driven::drag_tree(), driven::drag_tree(), [NOTHING; 2]),
        Shape::TreeBulb => (driven::tree_bulb(), driven::tree_bulb(), [NOTHING; 2]),
        Shape::StripWall => (driven::strip_wall(), driven::strip_wall(), [NOTHING; 2]),
        Shape::KartTyre => (driven::kart_tyre(true), driven::kart_tyre(false), [NOTHING; 2]),
        Shape::Kerb => (driven::kerb(), driven::kerb(), [NOTHING; 2]),
        Shape::KartSign => (driven::kart_sign(), driven::kart_sign(), [NOTHING; 2]),
        Shape::SkiChair | Shape::SkiPair | Shape::Skier | Shape::Boarder | Shape::SkiWalk | Shape::PowderTurn =>
            (alpine::model(shape,true),alpine::model(shape,false),[NOTHING;2]),
        Shape::KartStand => (driven::kart_stand(true), driven::kart_stand(false), [NOTHING; 2]),
        Shape::StripLine => (driven::strip_line(), driven::strip_line(), [NOTHING; 2]),
        Shape::StripTurn => (driven::strip_sign(true), driven::strip_sign(true), [NOTHING; 2]),
        Shape::RoughSign => (driven::rough_sign(), driven::rough_sign(), [NOTHING; 2]),
        Shape::LookoutBench => (driven::bench(),driven::bench(),[NOTHING;2]),
        Shape::TalusA | Shape::TalusB | Shape::TalusC | Shape::TalusD |
        Shape::TrailRock | Shape::Ruts | Shape::Ford | Shape::TimberBridge =>
            (driven::rough(shape), driven::rough(shape), [NOTHING; 2]),
        Shape::JumpSnow => (leap::snow(derby_machines::Lod::from_detail(detail)), leap::snow(derby_machines::Lod::Far), [NOTHING; 2]),
        Shape::JumpEarth => (leap::earth(derby_machines::Lod::from_detail(detail)), leap::earth(derby_machines::Lod::Far), [NOTHING; 2]),
        Shape::JumpBoard => (leap::board(), leap::board(), [[0.58, 0.45, 0.08, 0.45, 0.0, 0.9], NOTHING]),
        Shape::JumpSign => (leap::sign(), leap::sign(), [NOTHING; 2]),
        Shape::DerbyPickupKit => (derby_machines::pickup_kit(derby_machines::Lod::from_detail(detail)), derby_machines::pickup_kit(derby_machines::Lod::Far), [NOTHING; 2]),
        Shape::DerbyMonsterWheel => (derby_machines::monster_wheel(derby_machines::Lod::from_detail(detail)), derby_machines::monster_wheel(derby_machines::Lod::Far), [NOTHING; 2]),
        Shape::DerbySledKit => (derby_machines::sled_kit(derby_machines::Lod::from_detail(detail)), derby_machines::sled_kit(derby_machines::Lod::Far), [NOTHING; 2]),
        Shape::DerbyQuad => (derby_machines::quad(derby_machines::Lod::from_detail(detail)), derby_machines::quad(derby_machines::Lod::Far), [[0.58, 0.34, 0.98, 0.56, 0.0, 1.0], NOTHING]),
        Shape::DerbyQuadBars => (derby_machines::quad_bars(derby_machines::Lod::from_detail(detail)), derby_machines::quad_bars(derby_machines::Lod::Far), [NOTHING; 2]),
        Shape::DerbyQuadWheel => (derby_machines::quad_wheel(derby_machines::Lod::from_detail(detail)), derby_machines::quad_wheel(derby_machines::Lod::Far), [NOTHING; 2]),
        Shape::DerbyKartKit => (derby_machines::kart_kit(derby_machines::Lod::from_detail(detail)), derby_machines::kart_kit(derby_machines::Lod::Far), [NOTHING; 2]),
        Shape::DerbyBuggyKit => (derby_machines::buggy_kit(derby_machines::Lod::from_detail(detail)), derby_machines::buggy_kit(derby_machines::Lod::Far), [NOTHING; 2]),
        Shape::DerbyRcKit => (derby_machines::rc_kit(derby_machines::Lod::from_detail(detail)), derby_machines::rc_kit(derby_machines::Lod::Far), [NOTHING; 2]),
        Shape::DerbyTransmitter => (derby_machines::transmitter(derby_machines::Lod::from_detail(detail)), derby_machines::transmitter(derby_machines::Lod::Far), [NOTHING; 2]),
        Shape::DerbyDriverBeard => (derby_people::driver_beard(derby_machines::Lod::from_detail(detail)), derby_people::driver_beard(derby_machines::Lod::Far), [[0.28, 0.36, 0.22, 1.15, 0.0, 1.0], [0.18, 0.88, 0.16, 0.88, 0.0, 0.9]]),
        Shape::DerbyDriverWelder => (derby_people::driver_welder(derby_machines::Lod::from_detail(detail)), derby_people::driver_welder(derby_machines::Lod::Far), [[0.24, 0.34, 0.18, 1.10, 0.0, 1.0], [0.16, 0.86, 0.14, 0.86, 0.0, 0.9]]),
        Shape::DerbyDriverGoggles => (derby_people::driver_goggles(derby_machines::Lod::from_detail(detail)), derby_people::driver_goggles(derby_machines::Lod::Far), [[0.20, 0.40, 0.14, 1.24, 0.0, 1.0], [0.14, 0.96, 0.12, 0.96, 0.0, 0.9]]),
        Shape::DerbyDriverHiVis => (derby_people::driver_hivis(derby_machines::Lod::from_detail(detail)), derby_people::driver_hivis(derby_machines::Lod::Far), [[0.34, 0.36, 0.28, 1.12, 0.0, 1.0], [0.22, 0.86, 0.18, 0.86, 0.0, 0.9]]),
        Shape::DerbyDriverSnowsuit => (derby_people::driver_snowsuit(derby_machines::Lod::from_detail(detail)), derby_people::driver_snowsuit(derby_machines::Lod::Far), [[0.24, 0.34, 0.18, 1.08, 0.0, 1.0], [0.16, 0.84, 0.14, 0.84, 0.0, 0.9]]),
        Shape::DerbyDriverGown => (derby_people::driver_gown(derby_machines::Lod::from_detail(detail)), derby_people::driver_gown(derby_machines::Lod::Far), [[0.25, 0.36, 0.20, 1.08, 0.0, 1.0], [0.17, 0.84, 0.15, 0.84, 0.0, 0.9]]),
        Shape::DerbyCrowdCheer => (derby_people::crowd(derby_people::CrowdPose::Cheer, derby_machines::Lod::from_detail(detail)), derby_people::crowd(derby_people::CrowdPose::Cheer, derby_machines::Lod::Far), [[0.24, 0.36, 0.16, 1.15, 0.0, 1.0], [0.16, 0.86, 0.14, 0.86, 0.0, 0.9]]),
        Shape::DerbyCrowdWarm => (derby_people::crowd(derby_people::CrowdPose::Warm, derby_machines::Lod::from_detail(detail)), derby_people::crowd(derby_people::CrowdPose::Warm, derby_machines::Lod::Far), [[0.24, 0.36, 0.18, 1.12, 0.0, 1.0], [0.16, 0.86, 0.14, 0.86, 0.0, 0.9]]),
        Shape::DerbyCrowdPhone => (derby_people::crowd(derby_people::CrowdPose::Phone, derby_machines::Lod::from_detail(detail)), derby_people::crowd(derby_people::CrowdPose::Phone, derby_machines::Lod::Far), [[0.24, 0.36, 0.18, 1.15, 0.0, 1.0], [0.16, 0.86, 0.14, 0.86, 0.0, 0.9]]),
        Shape::DerbyDroneChaser => (derby::drone_chaser(derby_machines::Lod::from_detail(detail)), derby::drone_chaser(derby_machines::Lod::Far), [[0.48, 0.14, 0.56, 0.05, 0.12, 0.8], NOTHING]),
        Shape::DerbyDroneSplatter => (derby::drone_splatter(derby_machines::Lod::from_detail(detail)), derby::drone_splatter(derby_machines::Lod::Far), [[0.48, 0.25, 0.48, -0.15, 0.0, 0.8], NOTHING]),
        Shape::DerbyDroneTow => (derby::drone_tow(derby_machines::Lod::from_detail(detail)), derby::drone_tow(derby_machines::Lod::Far), [[0.48, 0.38, 0.48, -0.25, 0.0, 0.8], NOTHING]),
        Shape::DerbyDroneUmbrella => (derby::drone_umbrella(derby_machines::Lod::from_detail(detail)), derby::drone_umbrella(derby_machines::Lod::Far), [[0.64, 0.20, 0.64, 0.32, 0.0, 0.9], NOTHING]),
        Shape::DerbyBarn => (derby::barn(derby_machines::Lod::from_detail(detail)), derby::barn(derby_machines::Lod::Far), [[3.2, 2.9, 5.4, 2.9, 0.0, 1.0], NOTHING]),
        Shape::DerbyStartArch => (derby::start_arch(derby_machines::Lod::from_detail(detail)), derby::start_arch(derby_machines::Lod::Far), [[6.7, 2.7, 0.35, 2.7, 0.0, 0.5], NOTHING]),
        Shape::DerbyTyreWall => (derby::tyre_wall(derby_machines::Lod::from_detail(detail)), derby::tyre_wall(derby_machines::Lod::Far), [[1.56, 0.40, 0.45, 0.40, 0.0, 1.0], NOTHING]),
        Shape::DerbyBaleWall => (derby::bale_wall(derby_machines::Lod::from_detail(detail)), derby::bale_wall(derby_machines::Lod::Far), [[1.56, 0.56, 0.38, 0.56, 0.0, 1.0], NOTHING]),
        Shape::DerbyFireDrum => (derby::fire_drum(derby_machines::Lod::from_detail(detail)), derby::fire_drum(derby_machines::Lod::Far), [[0.38, 0.34, 0.38, 0.34, 0.0, 1.0], NOTHING]),
        Shape::DerbyLampString => (derby::lamp_string(derby_machines::Lod::from_detail(detail)), derby::lamp_string(derby_machines::Lod::Far), [NOTHING; 2]),
        Shape::DerbyCampChair => (derby::camp_chair(derby_machines::Lod::from_detail(detail)), derby::camp_chair(derby_machines::Lod::Far), [[0.30, 0.44, 0.30, 0.44, 0.0, 0.7], NOTHING]),
        Shape::DerbySledge => (derby::sledge(derby_machines::Lod::from_detail(detail)), derby::sledge(derby_machines::Lod::Far), [[0.26, 0.12, 0.58, 0.12, 0.0, 0.8], NOTHING]),
        Shape::DerbySoupTrailer => (derby::soup_trailer(derby_machines::Lod::from_detail(detail)), derby::soup_trailer(derby_machines::Lod::Far), [[1.04, 1.18, 1.60, 1.24, 0.0, 1.0], NOTHING]),
        Shape::DerbyChevronBoard => (derby::chevron_board(derby_machines::Lod::from_detail(detail)), derby::chevron_board(derby_machines::Lod::Far), [[0.95, 1.20, 0.18, 1.20, 0.0, 0.7], NOTHING]),
        Shape::DerbyTyreStack => (derby::tyre_stack(derby_machines::Lod::from_detail(detail)), derby::tyre_stack(derby_machines::Lod::Far), [[0.44, 0.74, 0.44, 0.74, 0.0, 1.0], NOTHING]),
        Shape::DerbyBonfire => (derby::bonfire(derby_machines::Lod::from_detail(detail)), derby::bonfire(derby_machines::Lod::Far), [[1.15, 0.55, 1.15, 0.55, 0.0, 1.0], NOTHING]),
        Shape::DerbyCrowdTrailer => (derby::crowd_trailer(derby_machines::Lod::from_detail(detail)), derby::crowd_trailer(derby_machines::Lod::Far), [[1.18, 0.45, 2.55, 0.55, 0.0, 1.0], NOTHING]),
        Shape::DerbyLooseFurHat => (derby::loose_fur_hat(derby_machines::Lod::from_detail(detail)), derby::loose_fur_hat(derby_machines::Lod::Far), [NOTHING; 2]),
        Shape::DerbyLooseCap => (derby::loose_cap(derby_machines::Lod::from_detail(detail)), derby::loose_cap(derby_machines::Lod::Far), [NOTHING; 2]),
        Shape::DerbyLooseHubCap => (derby::loose_hub_cap(derby_machines::Lod::from_detail(detail)), derby::loose_hub_cap(derby_machines::Lod::Far), [NOTHING; 2]),
        Shape::DerbyLooseBumper => (derby::loose_bumper(derby_machines::Lod::from_detail(detail)), derby::loose_bumper(derby_machines::Lod::Far), [NOTHING; 2]),
        Shape::DerbyLooseDoor => (derby::loose_door(derby_machines::Lod::from_detail(detail)), derby::loose_door(derby_machines::Lod::Far), [NOTHING; 2]),
        Shape::DerbyLooseChair => (derby::loose_chair(derby_machines::Lod::from_detail(detail)), derby::loose_chair(derby_machines::Lod::Far), [NOTHING; 2]),
        Shape::DerbyLooseBale => (derby::loose_bale(derby_machines::Lod::from_detail(detail)), derby::loose_bale(derby_machines::Lod::Far), [[0.50, 0.28, 0.34, 0.28, 0.0, 0.9], NOTHING]),
        Shape::DerbyPlate => (derby_machines::number_plate(derby_machines::Lod::from_detail(detail)), derby_machines::number_plate(derby_machines::Lod::Far), [NOTHING; 2]),
        Shape::StripSign => (driven::strip_sign(false), driven::strip_sign(false), [NOTHING; 2]),
        Shape::StageArch => (driven::stage_arch(), driven::stage_arch(), [[5.6, 2.4, 0.45, 2.4, 0.0, 0.6], NOTHING]),
        Shape::RaceSleeve => (driven::gloves::sleeve(false), driven::gloves::sleeve(false), [NOTHING; 2]),
        Shape::RaceCuff => (driven::gloves::sleeve(true), driven::gloves::sleeve(true), [NOTHING; 2]),
        Shape::LeftGlove => (driven::gloves::glove(-1.), driven::gloves::glove(-1.), [NOTHING; 2]),
        Shape::RightGlove => (driven::gloves::glove(1.), driven::gloves::glove(1.), [NOTHING; 2]),
        Shape::Racer => (driven::racer(), driven::racer(), [NOTHING; 2]),
        Shape::Driver => (driven::driver(true), driven::driver(true), [NOTHING; 2]),
        Shape::PickupDriver => (driven::driver(false), driven::driver(false), [NOTHING; 2]),
        Shape::Pylon => (props::pylon(true), props::pylon(false), [[1.8, 12.5, 1.8, 12.5, 0.0, 0.9], NOTHING]),
        Shape::TrailKiosk => (props::kiosk(true), props::kiosk(false), [[1.65, 0.88, 0.7, 1.5, 0.0, 1.0], NOTHING]),
        Shape::FuelIsland => (props::island(true), props::island(false), [[3.1, 0.21, 4.5, 4.1, 0.0, 1.0], NOTHING]),
        Shape::PylonLight => (props::pylon_light(), props::pylon_light(), [NOTHING; 2]),
        Shape::HouseOuter => (homestead::house_outer(true), homestead::house_outer(false), [[5.0, 2.4, 4.1, 2.4, 0.0, 1.0], NOTHING]),
        Shape::HouseInside => (homestead::house_inside(true), homestead::house_inside(false), [NOTHING; 2]),
        Shape::HouseDoor => (homestead::door(), homestead::door(), [NOTHING; 2]),
        Shape::HouseDrawer => (homestead::drawer(), homestead::drawer(), [NOTHING; 2]),
        Shape::HouseLamp => (homestead::lamp(), homestead::lamp(), [NOTHING; 2]),
        Shape::HouseSink => (homestead::sink(), homestead::sink(), [NOTHING; 2]),
        Shape::HouseTv => (homestead::tv(), homestead::tv(), [NOTHING; 2]),
        Shape::HouseSofa => (homestead::sofa(), homestead::sofa(), [NOTHING; 2]),
        Shape::HousePlaque => (homestead::plaque(), homestead::plaque(), [NOTHING; 2]),
        Shape::Dog => (homestead::dog(true), homestead::dog(false), [[0.18, 0.25, 0.42, 0.25, 0.0, 0.9], NOTHING]),
        Shape::DogTail => (homestead::dog_tail(), homestead::dog_tail(), [NOTHING; 2]),
        Shape::ShopOuter => (homestead::shop_outer(true), homestead::shop_outer(false), [[4.3, 2.3, 3.5, 2.3, 0.0, 1.0], NOTHING]),
        Shape::ShopInside => (homestead::shop_inside(true), homestead::shop_inside(false), [NOTHING; 2]),
        Shape::FishingDock => (homestead::fishing_dock(true), homestead::fishing_dock(false), [[1.8, 0.3, 7.5, 0.3, 6.5, 0.8], NOTHING]),
        Shape::FishingRod => (homestead::fishing_rod(), homestead::fishing_rod(), [NOTHING; 2]),
        Shape::FishingBobber => (homestead::fishing_bobber(), homestead::fishing_bobber(), [NOTHING; 2]),
        Shape::Fish => (homestead::fish(true), homestead::fish(false), [NOTHING; 2]),
        Shape::WaterJet => (homestead::water_jet(), homestead::water_jet(), [NOTHING; 2]),
        Shape::RaiderWalker | Shape::RaiderHull | Shape::RaiderDrone | Shape::RaiderTower | Shape::RaiderCrane
        | Shape::RaiderWalkerWreck | Shape::RaiderHullWreck | Shape::RaiderDroneWreck | Shape::RaiderTowerWreck | Shape::RaiderCraneWreck
        | Shape::RaiderPartFoot | Shape::RaiderPartPlate | Shape::RaiderPartBarrel | Shape::RaiderPartRing | Shape::RaiderPartHead => {
            let m = raider(shape).expect("one of them");
            (m.near, m.far, m.shade)
        }
    }
}

/// The red machines come in three sizes of detail, and everything else in two.
fn raider(shape: Shape) -> Option<Model> {
    Some(match shape {
        Shape::RaiderWalker => {
            use raider_parts::Lod;
            let near = raiders::walker(Lod::Near);
            let mid = raiders::walker(Lod::Mid);
            let far = raiders::walker(Lod::Far);
            let reach = near.corners.iter().map(|c| (c.at[0] * c.at[0] + c.at[1] * c.at[1] + c.at[2] * c.at[2]).sqrt()).fold(0.0, f32::max);
            Model {
                near,
                mid: Some(mid),
                far,
                reach,
                shade: [[1.65, 1.35, 1.75, 4.45, -0.15, 1.0], [1.65, 1.75, 1.05, 1.75, -0.15, 0.85]],
            }
        }
        Shape::RaiderHull => {
            use raider_parts::Lod;
            let near = raiders::hull(Lod::Near);
            let mid = raiders::hull(Lod::Mid);
            let far = raiders::hull(Lod::Far);
            let reach = near.corners.iter().map(|c| (c.at[0] * c.at[0] + c.at[1] * c.at[1] + c.at[2] * c.at[2]).sqrt()).fold(0.0, f32::max);
            Model {
                near,
                mid: Some(mid),
                far,
                reach,
                shade: [[3.05, 1.25, 5.90, 1.25, 0.15, 1.0], [2.70, 0.90, 2.00, 3.05, -3.75, 0.95]],
            }
        }
        Shape::RaiderDrone => {
            use raider_parts::Lod;
            let near = raiders::drone(Lod::Near);
            let mid = raiders::drone(Lod::Mid);
            let far = raiders::drone(Lod::Far);
            let reach = near.corners.iter().map(|c| (c.at[0] * c.at[0] + c.at[1] * c.at[1] + c.at[2] * c.at[2]).sqrt()).fold(0.0, f32::max);
            Model {
                near,
                mid: Some(mid),
                far,
                reach,
                shade: [[1.48, 0.25, 1.48, 1.08, -0.10, 0.75], [0.45, 0.35, 0.95, 0.55, -0.10, 0.9]],
            }
        }
        Shape::RaiderTower => {
            use raider_parts::Lod;
            let near = raiders::tower(Lod::Near);
            let mid = raiders::tower(Lod::Mid);
            let far = raiders::tower(Lod::Far);
            Model {
                near,
                mid: Some(mid),
                far,
                reach: 15.5,
                shade: [[2.45, 2.60, 2.45, 2.60, 0.0, 0.9], [0.85, 4.50, 0.85, 9.50, 0.0, 0.85]],
            }
        }
        Shape::RaiderCrane => {
            use raider_parts::Lod;
            let near = raiders::crane(Lod::Near);
            let mid = raiders::crane(Lod::Mid);
            let far = raiders::crane(Lod::Far);
            Model {
                near,
                mid: Some(mid),
                far,
                reach: 34.0,
                shade: [[5.2, 3.6, 8.2, 20.5, -1.5, 0.95], [1.8, 3.5, 11.5, 24.0, 14.5, 0.8]],
            }
        }
        Shape::RaiderWalkerWreck | Shape::RaiderHullWreck | Shape::RaiderDroneWreck
        | Shape::RaiderTowerWreck | Shape::RaiderCraneWreck
        | Shape::RaiderPartFoot | Shape::RaiderPartPlate | Shape::RaiderPartBarrel
        | Shape::RaiderPartRing | Shape::RaiderPartHead => {
            use raider_parts::Lod;
            let build = |lod: Lod| match shape {
                Shape::RaiderWalkerWreck => raiders::walker_wreck(lod),
                Shape::RaiderHullWreck => raiders::hull_wreck(lod),
                Shape::RaiderDroneWreck => raiders::drone_wreck(lod),
                Shape::RaiderTowerWreck => raiders::tower_wreck(lod),
                Shape::RaiderCraneWreck => raiders::crane_wreck(lod),
                Shape::RaiderPartFoot => raider_parts::part_foot(lod),
                Shape::RaiderPartPlate => raider_parts::part_plate(lod),
                Shape::RaiderPartBarrel => raider_parts::part_barrel(lod),
                Shape::RaiderPartRing => raider_parts::part_ring(lod),
                _ => raider_parts::part_head(lod),
            };
            let (near, mid, far) = (build(Lod::Near), build(Lod::Mid), build(Lod::Far));
            let reach = near.corners.iter().map(|c| (c.at[0] * c.at[0] + c.at[1] * c.at[1] + c.at[2] * c.at[2]).sqrt()).fold(0.0, f32::max);
            let shade = match shape {
                Shape::RaiderWalkerWreck => [[2.2, 1.0, 1.8, 1.0, 0.0, 0.9], NOTHING],
                Shape::RaiderHullWreck => [[3.1, 1.4, 5.8, 1.4, 0.0, 0.95], NOTHING],
                Shape::RaiderDroneWreck => [[1.4, 0.4, 1.2, 0.4, 0.0, 0.85], NOTHING],
                Shape::RaiderTowerWreck => [[2.2, 1.4, 2.2, 1.4, 0.0, 0.9], [0.8, 0.6, 5.5, 0.6, 6.2, 0.8]],
                Shape::RaiderCraneWreck => [[6.0, 2.6, 8.0, 2.6, -1.5, 0.95], [2.2, 1.4, 10.5, 1.4, 15.0, 0.85]],
                _ => [NOTHING; 2],
            };
            Model { near, mid: Some(mid), far, reach, shade }
        }
        _ => return None,
    })
}

static LIVING_SHADE: &[u8] = include_bytes!("living_shade.bin");

struct LivingShadeSpec {
    occluders: Vec<(Solid, [f32; 3])>,
    near_opts: crate::shade::SolidShadeOpts,
    far_opts: crate::shade::SolidShadeOpts,
    /// True when Mac (`detail > 0`) uses different shade/subdivision options than TV.
    detail_differs: bool,
}

fn shade_spec(shape: Shape, detail: u32, near: &Solid, far: &Solid, full_rays: bool) -> Option<LivingShadeSpec> {
    use crate::shade::SolidShadeOpts;

    let (rays, bounce_rays) = if full_rays { (256, 64) } else { (64, 16) };
    let (fast_rays, fast_bounce) = if full_rays { (256, 64) } else { (48, 12) };
    let (traffic_rays, traffic_bounce) = if full_rays { (128, 32) } else { (32, 8) };
    let room = |s: &Solid, cap: usize| Some(cap.saturating_sub(s.indices.len() / 3));
    let cabin_near = |s: &Solid, mac_extra: usize| SolidShadeOpts {
        rays,
        bounce_rays,
        reach: 2.5,
        subdivide: true,
        max_tri_growth: 0.15,
        max_added_tris: if detail > 0 { Some(mac_extra) } else { room(s, 700) },
        include_limbs: false,
    };
    let fast_no_sub = SolidShadeOpts {
        rays: fast_rays,
        bounce_rays: fast_bounce,
        reach: 2.5,
        subdivide: false,
        max_tri_growth: 0.0,
        max_added_tris: Some(0),
        include_limbs: false,
    };

    let spec = match shape {
        Shape::TruckCab => {
            let near_opts = cabin_near(near, 160);
            let far_opts = SolidShadeOpts { max_added_tris: room(far, 700), ..near_opts };
            LivingShadeSpec {
                occluders: vec![
                    (driven::truck(false), [0.0; 3]),
                    (driven::works::pickup(false), [-0.04, 0.30, 0.09]),
                    (driven::truck_glass(), [0.0; 3]),
                ],
                near_opts,
                far_opts,
                detail_differs: true,
            }
        }
        Shape::TruckInstruments => LivingShadeSpec {
            occluders: vec![(driven::cab(false), [0.04, -0.30, -0.09])],
            near_opts: fast_no_sub,
            far_opts: fast_no_sub,
            detail_differs: true,
        },
        Shape::RallyCab => {
            let near_opts = SolidShadeOpts { max_added_tris: Some(if detail > 0 { 100 } else { 0 }), ..cabin_near(near, 100) };
            LivingShadeSpec {
                occluders: vec![
                    (driven::seven::shell(), [0.0; 3]),
                    (driven::works::binnacle(), [0.0; 3]),
                    (driven::works::trim(), [0.0; 3]),
                    (driven::seven::glass(), [0.0; 3]),
                ],
                near_opts,
                far_opts: fast_no_sub,
                detail_differs: true,
            }
        }
        Shape::WorksBinnacle => LivingShadeSpec {
            occluders: vec![(driven::rally_cab(false), [0.0; 3])],
            near_opts: fast_no_sub,
            far_opts: fast_no_sub,
            detail_differs: false,
        },
        Shape::WorksTrim => LivingShadeSpec {
            occluders: vec![(driven::rally_cab(false), [0.0; 3]), (driven::works::binnacle(), [0.0; 3])],
            near_opts: fast_no_sub,
            far_opts: fast_no_sub,
            detail_differs: false,
        },
        Shape::HandWheel | Shape::WorksRim => {
            let opts = SolidShadeOpts { reach: 0.25, ..fast_no_sub };
            LivingShadeSpec { occluders: Vec::new(), near_opts: opts, far_opts: opts, detail_differs: shape == Shape::HandWheel }
        }
        Shape::TourCab => LivingShadeSpec {
            occluders: vec![
                (driven::tour::shell(), [0.0; 3]),
                (driven::tour::sides(), [0.0; 3]),
                (driven::tour::glass(), [0.0; 3]),
                (driven::works::binnacle(), [0.0, 0.055, 0.0]),
            ],
            near_opts: cabin_near(near, 100),
            far_opts: fast_no_sub,
            detail_differs: true,
        },
        Shape::NorthCab => LivingShadeSpec {
            occluders: vec![
                (driven::north::shell(), [0.0; 3]),
                (driven::north::sides(), [0.0; 3]),
                (driven::north::glass(), [0.0; 3]),
                (driven::works::binnacle(), [0.0; 3]),
            ],
            near_opts: cabin_near(near, 100),
            far_opts: fast_no_sub,
            detail_differs: true,
        },
        Shape::Plough => {
            let [_, _, trim, _] = driven::plough(false);
            let near_opts = SolidShadeOpts { max_added_tris: room(near, 700), ..cabin_near(near, 90) };
            LivingShadeSpec {
                occluders: vec![
                    (driven::works::pickup(false), [-0.16, 1.17, 1.57]),
                    (driven::plough_glass(), [0.0; 3]),
                    (trim, [0.0; 3]),
                ],
                near_opts,
                far_opts: fast_no_sub,
                detail_differs: false,
            }
        }
        Shape::OwnTug | Shape::Boat | Shape::Seiner | Shape::Launch | Shape::HarbourTug => {
            let near_opts = SolidShadeOpts { max_added_tris: room(near, 700), ..cabin_near(near, 90) };
            LivingShadeSpec { occluders: Vec::new(), near_opts, far_opts: fast_no_sub, detail_differs: false }
        }
        Shape::Kart => {
            let near_opts = SolidShadeOpts { max_added_tris: room(near, 700), ..cabin_near(near, 90) };
            LivingShadeSpec { occluders: vec![(driven::kart_tail(), [0.0; 3])], near_opts, far_opts: fast_no_sub, detail_differs: false }
        }
        Shape::KartTail => LivingShadeSpec {
            occluders: vec![(driven::kart(), [0.0; 3])],
            near_opts: fast_no_sub,
            far_opts: fast_no_sub,
            detail_differs: false,
        },
        Shape::SledHull => {
            let near_opts = SolidShadeOpts { max_added_tris: room(near, 700), ..cabin_near(near, 90) };
            LivingShadeSpec { occluders: vec![(sled::track(), [0.0; 3])], near_opts, far_opts: fast_no_sub, detail_differs: false }
        }
        Shape::SledBars | Shape::SledDial | Shape::SledCoat | Shape::SledSleeve | Shape::SledHelmet | Shape::SledBoot => {
            let opts = SolidShadeOpts { reach: 0.9, ..fast_no_sub };
            LivingShadeSpec { occluders: Vec::new(), near_opts: opts, far_opts: opts, detail_differs: false }
        }
        Shape::OwnTruck | Shape::Buggy | Shape::Freighter | Shape::Barge | Shape::Saloon | Shape::SaloonTrim => {
            LivingShadeSpec { occluders: Vec::new(), near_opts: fast_no_sub, far_opts: fast_no_sub, detail_differs: false }
        }
        Shape::Car | Shape::Wagon | Shape::Pickup | Shape::Lorry | Shape::Bus | Shape::Tractor | Shape::FuelTruck | Shape::Tug => {
            let traffic = SolidShadeOpts { rays: traffic_rays, bounce_rays: traffic_bounce, ..fast_no_sub };
            LivingShadeSpec { occluders: Vec::new(), near_opts: traffic, far_opts: traffic, detail_differs: false }
        }
        Shape::Explorer | Shape::Person | Shape::Driver | Shape::PickupDriver | Shape::Racer => {
            let person_opts = SolidShadeOpts {
                rays: fast_rays,
                bounce_rays: fast_bounce,
                reach: 0.9,
                subdivide: false,
                max_tri_growth: 0.0,
                max_added_tris: Some(0),
                include_limbs: true,
            };
            let far_opts = SolidShadeOpts { rays: traffic_rays, bounce_rays: traffic_bounce, ..person_opts };
            LivingShadeSpec { occluders: Vec::new(), near_opts: person_opts, far_opts, detail_differs: shape == Shape::Explorer }
        }
        Shape::LeftGlove | Shape::RightGlove | Shape::RaceCuff | Shape::RaceSleeve => {
            let opts = SolidShadeOpts { rays: traffic_rays, bounce_rays: traffic_bounce, reach: 0.45, ..fast_no_sub };
            LivingShadeSpec { occluders: Vec::new(), near_opts: opts, far_opts: opts, detail_differs: false }
        }
        _ => return None,
    };
    Some(spec)
}

fn is_shaded_shape(shape: Shape) -> bool {
    matches!(
        shape,
        Shape::TruckCab | Shape::TruckInstruments | Shape::RallyCab | Shape::WorksBinnacle | Shape::WorksTrim
        | Shape::HandWheel | Shape::WorksRim | Shape::TourCab | Shape::NorthCab | Shape::Plough
        | Shape::OwnTug | Shape::Boat | Shape::Seiner | Shape::Launch | Shape::HarbourTug
        | Shape::Kart | Shape::KartTail | Shape::SledHull | Shape::SledBars | Shape::SledDial | Shape::SledCoat
        | Shape::SledSleeve | Shape::SledHelmet | Shape::SledBoot
        | Shape::OwnTruck | Shape::Buggy | Shape::Freighter | Shape::Barge | Shape::Saloon | Shape::SaloonTrim
        | Shape::Car | Shape::Wagon | Shape::Pickup | Shape::Lorry | Shape::Bus | Shape::Tractor | Shape::FuelTruck | Shape::Tug
        | Shape::Explorer | Shape::Person | Shape::Driver | Shape::PickupDriver | Shape::Racer
        | Shape::LeftGlove | Shape::RightGlove | Shape::RaceCuff | Shape::RaceSleeve
    )
}

fn shade_living(shape: Shape, detail: u32, near: &mut Solid, far: &mut Solid) {
    if !is_shaded_shape(shape) {
        return;
    }
    let det = u8::from(detail > 0);
    let near_ok = crate::shade::apply_living_table(LIVING_SHADE, shape as u16, det, false, near);
    let far_ok = crate::shade::apply_living_table(LIVING_SHADE, shape as u16, 0, true, far);
    if near_ok && far_ok {
        return;
    }
    let Some(spec) = shade_spec(shape, detail, near, far, false) else { return };
    let occ: Vec<(&Solid, [f32; 3])> = spec.occluders.iter().map(|(s, p)| (s, *p)).collect();
    if !near_ok {
        crate::shade::shade_solid(near, &occ, spec.near_opts);
    }
    if !far_ok {
        crate::shade::shade_solid(far, &occ, spec.far_opts);
    }
}

/// Summary of one pre-baked procedural shape entry.
pub struct LivingBakeStat {
    pub shape: Shape,
    pub detail: u8,
    pub is_far: bool,
    pub tris_before: usize,
    pub tris_after: usize,
    pub verts_after: usize,
    pub min_open: u8,
}

/// Bake full-quality (256-ray) shade for every procedural vehicle, boat and person into the
/// compact binary table embedded as `living_shade.bin`.
pub fn bake_all_living_shade() -> (Vec<u8>, Vec<LivingBakeStat>) {
    let mut entries = Vec::new();
    let mut stats = Vec::new();
    for shape in Shape::ALL {
        if !is_shaded_shape(shape) {
            continue;
        }
        let (mut tv_near, mut tv_far, _) = raw_model_at(shape, 0);
        let Some(spec0) = shade_spec(shape, 0, &tv_near, &tv_far, true) else { continue };
        let occ0: Vec<(&Solid, [f32; 3])> = spec0.occluders.iter().map(|(s, p)| (s, *p)).collect();
        let tv_near_fp = crate::shade::solid_fingerprint(&tv_near);
        let tris0 = tv_near.indices.len() / 3;
        let baked_near = crate::shade::bake_solid(&mut tv_near, &occ0, spec0.near_opts);
        let min_open = baked_near.open.iter().copied().min().unwrap_or(255);
        stats.push(LivingBakeStat {
            shape,
            detail: 0,
            is_far: false,
            tris_before: tris0,
            tris_after: tv_near.indices.len() / 3,
            verts_after: baked_near.open.len(),
            min_open,
        });
        entries.push((shape as u16, 0_u8, 0_u8, baked_near));

        if !tv_far.corners.is_empty() && !tv_far.indices.is_empty() {
            let far_tris0 = tv_far.indices.len() / 3;
            let baked_far = crate::shade::bake_solid(&mut tv_far, &occ0, spec0.far_opts);
            let min_far = baked_far.open.iter().copied().min().unwrap_or(255);
            stats.push(LivingBakeStat {
                shape,
                detail: 0,
                is_far: true,
                tris_before: far_tris0,
                tris_after: tv_far.indices.len() / 3,
                verts_after: baked_far.open.len(),
                min_open: min_far,
            });
            entries.push((shape as u16, 0_u8, 1_u8, baked_far));
        }

        if spec0.detail_differs {
            let (mut mac_near, mac_far, _) = raw_model_at(shape, 1);
            let mac_fp = crate::shade::solid_fingerprint(&mac_near);
            let Some(spec1) = shade_spec(shape, 1, &mac_near, &mac_far, true) else { continue };
            if mac_fp != tv_near_fp || spec1.near_opts.max_added_tris != spec0.near_opts.max_added_tris {
                let occ1: Vec<(&Solid, [f32; 3])> = spec1.occluders.iter().map(|(s, p)| (s, *p)).collect();
                let mac_tris0 = mac_near.indices.len() / 3;
                let baked_mac = crate::shade::bake_solid(&mut mac_near, &occ1, spec1.near_opts);
                let min_mac = baked_mac.open.iter().copied().min().unwrap_or(255);
                stats.push(LivingBakeStat {
                    shape,
                    detail: 1,
                    is_far: false,
                    tris_before: mac_tris0,
                    tris_after: mac_near.indices.len() / 3,
                    verts_after: baked_mac.open.len(),
                    min_open: min_mac,
                });
                entries.push((shape as u16, 1_u8, 0_u8, baked_mac));
            }
        }
    }
    let bytes = crate::shade::encode_living_table(&entries);
    (bytes, stats)
}

fn car(near: bool) -> Solid {
    let mut s = Solid::at([0.0, 0.0, 1.30]);
    let w = 0.89;
    s.slab(&[[-2.10, 0.28, w * 0.95], [-2.20, 0.58, w], [-2.12, 0.94, w * 0.95], [-1.62, 1.00, w * 0.94], [0.80, 0.98, w * 0.94], [1.85, 0.80, w * 0.90], [2.14, 0.60, w * 0.86], [2.12, 0.26, w * 0.90]], &BODY, &BODY.open(0.8));
    s.slab(&[[-1.80, 0.98, 0.78], [-1.15, 1.42, 0.61], [-0.10, 1.45, 0.60], [0.86, 0.98, 0.77]], &GLASS, &GLASS);
    s.face(&[[-0.60, 1.462, -1.16], [0.60, 1.462, -1.16], [0.58, 1.482, -0.12], [-0.58, 1.482, -0.12]], [0.0; 3], &BODY);
    if near {
        s.wheels(&[-1.30, 1.40], 0.33, 0.90, 0.22, 10);
        // Rear glass surround, short aerial and lower diffuser.
        s.block([-0.78,0.32,-2.17],[0.78,0.43,-2.11],&BLACK);
        s.block([-0.16,1.00,-1.79],[0.16,1.045,-1.72],&TAIL);
        s.limb([0.,1.46,-0.91],[0.,1.55,-1.02],[0.042,0.009],&BLACK);
        for hand in [-1.,1.] {
            s.limb([0.78*hand,0.97,-1.79],[0.60*hand,1.45,-1.15],[0.045;2],&BODY);
            let x = 0.89*hand;
            s.block([x-0.13,0.995,0.49],[x+0.13,1.102,0.63],&BODY);
            s.block([x-0.108,1.005,0.48],[x+0.108,1.092,0.49],&GLASS);
        }
        for hand in [-1.0, 1.0] {
            s.block([0.62 * hand - 0.17, 0.60, 2.02], [0.62 * hand + 0.17, 0.74, 2.10], &LAMP);
            s.block([0.64 * hand - 0.16, 0.66, -2.21], [0.64 * hand + 0.16, 0.82, -2.16], &TAIL);
            // The posts between the windows.
            s.face(&[[0.785 * hand, 0.98, -0.42], [0.785 * hand, 0.98, -0.30], [0.612 * hand, 1.46, -0.30], [0.612 * hand, 1.46, -0.42]], [0.0, 1.2, -0.4], &BODY);
        }
        s.face(&[[-0.8, 0.5, 2.15], [0.8, 0.5, 2.15], [0.8, 0.28, 2.15], [-0.8, 0.28, 2.15]], [0.0; 3], &BLACK);
    } else {
        s.block([-0.80, 0.02, -1.65], [0.80, 0.30, 1.72], &BLACK.open(0.4));
    }
    s
}

fn pickup(near: bool) -> Solid {
    let mut s = Solid::at([0.0, 0.0, 1.65]);
    let w = 0.98;
    // Bonnet and doors, then the sides of the bed.
    s.slab(&[[-0.62, 0.42, w], [-0.62, 1.16, w], [1.45, 1.18, w], [2.72, 1.08, w * 0.95], [2.86, 0.70, w * 0.95], [2.84, 0.40, w * 0.95]], &BODY, &BODY.open(0.85));
    s.slab(&[[-0.72, 1.16, 0.90], [-0.58, 1.86, 0.74], [0.78, 1.88, 0.73], [1.55, 1.16, 0.88]], &GLASS, &GLASS);
    s.face(&[[-0.74, 1.89, -0.60], [0.74, 1.89, -0.60], [0.71, 1.91, 0.76], [-0.71, 1.91, 0.76]], [0.0; 3], &BODY);
    for hand in [-1.0, 1.0] {
        let (a, b) = (w * hand, (w - 0.10) * hand);
        s.block([a.min(b), 0.46, -2.80], [a.max(b), 1.18, -0.62], &BODY.open(0.85));
        if near {
            s.face(&[[0.895 * hand, 1.16, 0.12], [0.895 * hand, 1.16, 0.28], [0.735 * hand, 1.89, 0.24], [0.735 * hand, 1.89, 0.10]], [0.0, 1.5, 0.2], &BODY);
        }
    }
    s.block([-w, 0.46, -2.86], [w, 1.16, -2.76], &BODY.open(0.85));
    s.face(&[[-0.88, 0.66, -2.76], [0.88, 0.66, -2.76], [0.88, 0.66, -0.62], [-0.88, 0.66, -0.62]], [0.0; 3], &IRON.open(0.45));
    if near {
        s.wheels(&[-1.65, 1.95], 0.40, 0.99, 0.26, 10);
        // Bed caps, tailgate pressings and the sliding pane in the cab.
        s.block([-0.98,1.15,-2.87],[0.98,1.19,-2.76],&BLACK);
        s.block([-0.81,0.64,-2.874],[0.81,1.10,-2.86],&BODY.open(0.71));
        s.block([-0.18,0.96,-2.904],[0.18,1.05,-2.87],&BLACK);
        s.block([-0.21,0.43,-2.99],[0.21,0.60,-2.97],&BLACK);
        s.block([-0.17,0.45,-3.00],[0.17,0.58,-2.99],&ink([0.75,0.59,0.24],Stuff::Enamel));
        s.block([-0.23,1.79,-0.64],[0.23,1.86,-0.59],&TAIL);
        for hand in [-1.,1.] {
            let x = 0.93*hand;
            s.block([x-0.05,1.15,-2.76],[x+0.05,1.19,-0.69],&BLACK);
            s.block([x-0.17,1.31,0.78],[x+0.17,1.46,0.93],&BLACK);
            let bar = 0.32*hand;
            s.limb([bar,1.16,-0.74],[bar,1.86,-0.59],[0.022;2],&BLACK);
            let light = 0.90*hand;
            s.block([light-0.07,0.81,-2.90],[light+0.07,0.89,-2.89],&STEEL);
        }
        for hand in [-1.0, 1.0] {
            s.block([0.76 * hand - 0.16, 0.80, 2.78], [0.76 * hand + 0.16, 1.02, 2.87], &LAMP);
            s.block([0.90 * hand - 0.07, 0.72, -2.89], [0.90 * hand + 0.07, 1.08, -2.85], &TAIL);
        }
        s.face(&[[-0.6, 1.0, 2.88], [0.6, 1.0, 2.88], [0.6, 0.66, 2.88], [-0.6, 0.66, 2.88]], [0.0; 3], &BLACK);
        s.block([-0.95, 0.42, 2.80], [0.95, 0.60, 2.98], &STEEL);
        s.block([-0.95, 0.42, -2.98], [0.95, 0.58, -2.84], &STEEL);
    } else {
        s.block([-0.90, 0.02, -2.05], [0.90, 0.46, 2.35], &BLACK.open(0.4));
    }
    s
}

// The box truck can fill the view in slow traffic. Keep the door seals,
// locking bars and reflective sill legible even across the model change.
fn cargo_doors(s: &mut Solid, near: bool) {
    let zinc = ink([0.21,0.24,0.26],Stuff::Brushed);
    let panel = ink([0.44,0.47,0.46],Stuff::Paint);
    let red = ink([0.57,0.028,0.012],Stuff::Enamel);
    let white = ink([0.84,0.84,0.76],Stuff::Enamel);
    let mut strip = |x: f32, y: f32, w: f32, h: f32, z: f32, paint: &Ink| {
        let (a,b,c,d) = (x-w*0.5,x+w*0.5,y-h*0.5,y+h*0.5);
        s.face(&[[a,c,z],[b,c,z],[b,d,z],[a,d,z]],[0.,2.,0.],paint);
    };
    strip(0.,2.18,2.41,2.44,-1.71,&IRON);
    strip(0.,1.02,2.36,0.09,-1.72,&white);
    for hand in [-1.,1.] {
        strip(hand*0.59,2.21,1.12,2.19,-1.72,&panel);
        strip(hand*0.24,2.21,0.065,2.28,-1.74,&IRON);
        strip(hand*0.89,1.02,0.54,0.09,-1.73,&red);
        strip(hand*0.29,1.02,0.28,0.09,-1.73,&red);
        if near {
            strip(hand*0.23,2.21,0.035,2.27,-1.755,&STEEL);
            for y in [1.32,2.21,3.10] {
                strip(hand*1.065,y,0.28,0.085,-1.74,&zinc);
                strip(hand*1.155,y,0.07,0.135,-1.755,&IRON);
                strip(hand*0.24,y,0.14,0.07,-1.77,&zinc);
            }
            strip(hand*0.46,1.63,0.25,0.16,-1.74,&zinc);
            strip(hand*0.38,1.63,0.34,0.06,-1.77,&BLACK);
            strip(hand*1.05,3.35,0.16,0.055,-1.74,&TAIL);
        }
    }
    if near {
        s.block([-1.16,0.59,-1.81],[1.16,0.95,-1.67],&IRON);
        s.block([-1.16,0.45,-1.88],[1.16,0.56,-1.66],&STEEL);
        s.block([-0.22,0.65,-1.83],[0.22,0.86,-1.81],&ink([0.82,0.55,0.13],Stuff::Enamel));
    }
}

fn lorry(near: bool) -> Solid {
    let mut s = Solid::default();
    s.block([-0.45, 0.55, -1.9], [0.45, 0.95, 6.0], &IRON.open(0.4));
    cargo_doors(&mut s,near);
    // The box, ribbed, and the cab.
    s.block([-1.22, 0.95, -1.7], [1.22, 3.42, 4.05], &ink([0.60, 0.60, 0.57], Stuff::Paint));
    s.slab(&[[4.2, 0.70, 1.13], [4.2, 2.70, 1.08], [5.55, 2.72, 1.06], [6.05, 1.85, 1.10], [6.15, 0.62, 1.12]], &BODY, &BODY.open(0.85));
    s.face(&[[-0.98, 2.60, 5.66], [0.98, 2.60, 5.66], [1.02, 1.88, 6.07], [-1.02, 1.88, 6.07]], [0.0, 1.5, 4.5], &GLASS);
    for hand in [-1.0, 1.0] {
        s.face(&[[1.115 * hand, 1.85, 4.75], [1.115 * hand, 1.85, 5.85], [1.09 * hand, 2.5, 5.55], [1.09 * hand, 2.5, 4.75]], [0.0, 2.0, 5.2], &GLASS);
    }
    if near {
        s.wheels(&[0.0, 1.35, 4.9], 0.50, 1.18, 0.34, 10);
        for hand in [-1.0, 1.0] {
            s.block([0.85 * hand - 0.18, 0.80, 6.12], [0.85 * hand + 0.18, 1.02, 6.19], &LAMP);
            s.block([0.95 * hand - 0.16, 0.72, -1.84], [0.95 * hand + 0.16, 0.89, -1.80], &TAIL);
            for k in 0..6 {
                let z = -1.3 + k as f32 * 0.98;
                let (a, b) = (1.22 * hand, 1.26 * hand);
                s.block([a.min(b), 1.0, z], [a.max(b), 3.4, z + 0.09], &STEEL);
            }
        }
        s.block([-0.08, 0.6, 4.08], [0.10, 3.25, 4.2], &IRON);
    } else {
        s.block([-1.0, 0.02, -0.5], [1.0, 0.95, 5.4], &BLACK.open(0.4));
    }
    s
}

fn bus(near: bool) -> Solid {
    let mut s = Solid::default();
    let w = 1.2;
    s.slab(&[[-2.55, 0.62, w], [-2.55, 2.75, w * 0.97], [-2.35, 3.02, w * 0.80], [6.35, 3.02, w * 0.80], [6.62, 2.70, w * 0.97], [6.70, 0.62, w]], &BODY, &BODY.open(0.9));
    s.slab(&[[6.62, 0.60, 1.05], [6.66, 1.72, 0.98], [8.05, 1.52, 0.92], [8.22, 0.60, 1.0]], &BODY, &BODY.open(0.85));
    // Black hood, window bands and rub rails.
    for hand in [-1.0, 1.0] {
        let x = w * 0.985 * hand;
        s.face(&[[x + 0.012 * hand, 1.95, -2.2], [x + 0.012 * hand, 1.95, 6.2], [x + 0.004 * hand, 2.62, 6.2], [x + 0.004 * hand, 2.62, -2.2]], [0.0, 2.0, 2.0], &GLASS);
        for y in [1.22, 1.72] {
            let x = w * hand;
            s.face(&[[x + 0.02 * hand, y, -2.5], [x + 0.02 * hand, y, 6.6], [x + 0.02 * hand, y + 0.09, 6.6], [x + 0.02 * hand, y + 0.09, -2.5]], [0.0, y, 2.0], &BLACK);
        }
    }
    s.face(&[[-1.0, 1.85, 6.71], [1.0, 1.85, 6.71], [0.98, 2.62, 6.67], [-0.98, 2.62, 6.67]], [0.0; 3], &GLASS);
    s.face(&[[-0.8, 1.35, -2.57], [0.8, 1.35, -2.57], [0.8, 2.5, -2.57], [-0.8, 2.5, -2.57]], [0.0, 1.5, 2.0], &GLASS);
    if near {
        s.wheels(&[0.0, 6.0], 0.50, 1.17, 0.32, 10);
        for hand in [-1.0, 1.0] {
            s.block([0.78 * hand - 0.15, 0.90, 8.18], [0.78 * hand + 0.15, 1.16, 8.24], &LAMP);
            s.block([0.95 * hand - 0.12, 0.95, -2.60], [0.95 * hand + 0.12, 1.20, -2.55], &TAIL);
            // Posts between the windows.
            for k in 0..8 {
                let z = -1.35 + k as f32 * 1.05;
                let x = w * 0.985 * hand + 0.02 * hand;
                s.face(&[[x, 1.95, z], [x, 1.95, z + 0.12], [x, 2.62, z + 0.12], [x, 2.62, z]], [0.0, 2.2, z], &BODY);
            }
        }
    } else {
        s.block([-1.0, 0.02, -0.6], [1.0, 0.62, 6.6], &BLACK.open(0.4));
    }
    s
}

fn tractor(near: bool) -> Solid {
    let mut s = Solid::default();
    // Bonnet, nose and the box under the cab.
    s.slab(&[[0.55, 0.62, 0.36], [0.55, 1.52, 0.36], [2.55, 1.36, 0.33], [2.90, 1.10, 0.31], [2.88, 0.62, 0.32]], &BODY, &BODY.open(0.85));
    s.block([-0.45, 0.6, -0.55], [0.45, 1.2, 0.6], &IRON.open(0.5));
    s.slab(&[[-0.55, 1.15, 0.70], [-0.42, 2.48, 0.62], [0.62, 2.48, 0.60], [0.92, 1.20, 0.66]], &GLASS, &GLASS);
    s.block([-0.72, 2.48, -0.60], [0.72, 2.66, 0.78], &BODY);
    for hand in [-1.0, 1.0] {
        // Mudguards over the great back wheels.
        let (a, b) = (0.62 * hand, 1.08 * hand);
        s.face(&[[a, 1.72, -0.55], [b, 1.68, -0.55], [b, 1.72, 0.5], [a, 1.76, 0.5]], [0.0, 0.5, 0.0], &BODY);
        s.face(&[[a, 1.72, -0.55], [b, 1.68, -0.55], [b, 1.05, -0.98], [a, 1.05, -0.98]], [0.0, 0.5, 0.0], &BODY);
        if near {
            for (z, half) in [(-0.50, 0.65), (0.75, 0.64)] {
                let x = half * hand;
                s.block([x - 0.035, 1.18, z - 0.04], [x + 0.035, 2.5, z + 0.04], &BLACK);
            }
            s.block([0.25 * hand - 0.07, 1.02, 2.88], [0.25 * hand + 0.07, 1.16, 2.93], &LAMP);
        }
    }
    s.wheels(&[0.0], 0.88, 1.06, 0.46, if near { 14 } else { 6 });
    s.wheels(&[2.35], 0.55, 0.92, 0.32, if near { 12 } else { 6 });
    if near {
        s.block([0.20, 1.45, 1.5], [0.29, 2.35, 1.6], &IRON);
    }
    s
}

fn trailer(near: bool) -> Solid {
    let mut s = Solid::default();
    s.block([-1.18, 0.95, -1.75], [1.18, 1.75, 3.45], &BODY);
    // Grain, a little heaped.
    let grain = ink([0.46, 0.33, 0.12], Stuff::Dull);
    s.face(&[[-1.1, 1.76, -1.65], [1.1, 1.76, -1.65], [0.0, 2.05, 0.2]], [0.0; 3], &grain);
    s.face(&[[1.1, 1.76, -1.65], [1.1, 1.76, 3.35], [0.0, 2.05, 1.4], [0.0, 2.05, 0.2]], [0.0; 3], &grain);
    s.face(&[[-1.1, 1.76, -1.65], [-1.1, 1.76, 3.35], [0.0, 2.05, 1.4], [0.0, 2.05, 0.2]], [0.0; 3], &grain);
    s.face(&[[-1.1, 1.76, 3.35], [1.1, 1.76, 3.35], [0.0, 2.05, 1.4]], [0.0; 3], &grain);
    s.block([-0.08, 0.72, 3.4], [0.08, 0.88, 4.6], &IRON);
    s.block([-0.9, 0.7, -1.5], [0.9, 0.95, 3.3], &IRON.open(0.4));
    s.wheels(&[-0.5, 0.65], 0.48, 1.12, 0.32, if near { 10 } else { 6 });
    s
}

const DARK: Ink = ink([0.016, 0.015, 0.015], Stuff::Dull);

/// The shadow of something on four legs: its body, and thinner under it.
fn quadruped(half: f32, tall: f32, long: f32, up: f32) -> [Block; 2] {
    [[half, tall, long, up, 0.0, 1.0], [half * 0.8, up * 0.5, long * 0.85, up * 0.5, 0.0, 0.5]]
}

struct Beast {
    /// Height of the back, half length from chest to rump, half width, and depth of the body.
    back: f32,
    long: f32,
    wide: f32,
    deep: f32,
    leg: f32,
    /// Where the head is from the withers when it looks up: ahead and up. Then length and half width of the head.
    head: [f32; 4],
    neck: f32,
    hump: f32,
    /// How light the legs, and the head, are against the coat.
    legs: f32,
    face: f32,
    kind: Extra,
}

#[derive(PartialEq)]
enum Extra {
    Horns,
    Mane,
    Wool,
    Antlers,
    Ears,
}

const COW: Beast = Beast { back: 1.42, long: 0.95, wide: 0.34, deep: 0.74, leg: 0.075, head: [0.55, 0.10, 0.52, 0.13], neck: 0.17, hump: 0.03, legs: 0.85, face: 0.9, kind: Extra::Horns };
const HORSE: Beast = Beast { back: 1.52, long: 0.92, wide: 0.27, deep: 0.62, leg: 0.065, head: [0.62, 0.55, 0.58, 0.095], neck: 0.15, hump: 0.02, legs: 0.7, face: 1.0, kind: Extra::Mane };
const SHEEP: Beast = Beast { back: 0.86, long: 0.52, wide: 0.24, deep: 0.46, leg: 0.036, head: [0.27, 0.12, 0.27, 0.075], neck: 0.09, hump: 0.0, legs: 0.18, face: 0.2, kind: Extra::Wool };
const MOOSE: Beast = Beast { back: 1.92, long: 1.05, wide: 0.33, deep: 0.80, leg: 0.075, head: [0.68, 0.18, 0.72, 0.125], neck: 0.19, hump: 0.20, legs: 1.9, face: 0.9, kind: Extra::Antlers };
const BEAR: Beast = Beast { back: 1.12, long: 0.95, wide: 0.40, deep: 0.74, leg: 0.095, head: [0.50, -0.04, 0.46, 0.15], neck: 0.18, hump: 0.12, legs: 0.6, face: 1.25, kind: Extra::Ears };

fn beast(b: &Beast, near: bool) -> Solid {
    let mut s = Solid::default();
    let sides = if near { 8 } else { 5 };
    let shaggy = b.kind == Extra::Wool;
    let middle = b.back - b.deep * 0.5;
    let coat = |_: f32, up: f32| own(if up < -0.4 { 0.75 } else { 1.0 }, Stuff::Dull).open(0.75 + 0.25 * up.max(0.0));
    let fat = if shaggy { 1.12 } else { 1.0 };
    s.tube(
        &[
            [-b.long, middle + b.deep * 0.12, b.wide * 0.45, b.deep * 0.26],
            [-b.long * 0.82, middle + b.deep * 0.03, b.wide * 0.92 * fat, b.deep * 0.46],
            [-b.long * 0.1, middle - b.deep * 0.03, b.wide * fat, b.deep * 0.50],
            [b.long * 0.55, middle + b.hump * 0.5, b.wide * 0.88 * fat, b.deep * 0.50 + b.hump * 0.5],
            [b.long * 0.88, middle + b.deep * 0.06, b.wide * 0.6, b.deep * 0.36],
            [b.long, middle + b.deep * 0.10, b.wide * 0.3, b.deep * 0.2],
        ],
        sides,
        coat,
    );
    // Diagonal pairs go together, the fore leg a little before the hind.
    let hip = b.back - b.deep * 0.72;
    for (x, z, late) in [(-1.0, 1.0, 0.0), (1.0, 1.0, 0.5), (1.0, -1.0, 0.06), (-1.0, -1.0, 0.56)] {
        let top = [x * b.wide * 0.62, hip, z * b.long * 0.72];
        s.moves(Joint::Leg { hip: top, late });
        let ink = own((b.legs * 0.55).min(1.0), Stuff::Dull);
        if near {
            let knee = [top[0], hip * 0.48, top[2] - 0.03 * z];
            s.limb([top[0], hip + b.deep * 0.18, top[2]], knee, [b.leg * 1.7, b.leg], &ink);
            s.limb(knee, [top[0], 0.0, top[2]], [b.leg * 0.9, b.leg * 0.85], &ink);
        } else {
            s.limb([top[0], hip + b.deep * 0.1, top[2]], [top[0], 0.0, top[2]], [b.leg * 1.4, b.leg], &ink);
        }
    }
    let [ahead, up, long, wide] = b.head;
    let withers = [0.0, b.back - b.deep * 0.26, b.long * 0.86];
    let poll = [0.0, withers[1] + b.deep * 0.10 + up, withers[2] + ahead * 0.72];
    s.moves(Joint::Head { from: withers });
    let hide = own(b.face, Stuff::Dull);
    s.limb([0.0, withers[1], withers[2] - 0.12], poll, [b.neck * 1.45, b.neck * 0.82], &own(1.0, Stuff::Dull));
    let nose = [0.0, poll[1] - long * 0.55, poll[2] + long * 0.80];
    s.limb([0.0, poll[1] + 0.03, poll[2] - 0.06], nose, [wide * 1.1, wide * 0.72], &hide);
    if near {
        for hand in [-1.0f32, 1.0] {
            let ear = [hand * wide * 0.9, poll[1] + wide * 0.7, poll[2] - 0.04];
            let size = if b.kind == Extra::Ears { 0.10 } else { 0.13 };
            s.face(&[ear, [ear[0] + hand * size, ear[1] + size * 0.7, ear[2]], [ear[0] + hand * 0.02, ear[1] + size * 0.4, ear[2] + 0.06]], poll, &hide);
        }
    }
    let bone = ink([0.40, 0.33, 0.22], Stuff::Dull);
    match b.kind {
        Extra::Horns if near => [-1.0, 1.0].iter().for_each(|h| s.limb([h * 0.10, poll[1] + 0.10, poll[2]], [h * 0.27, poll[1] + 0.24, poll[2] + 0.06], [0.03, 0.012], &bone)),
        Extra::Mane => s.face(&[[0.0, withers[1] + 0.25, withers[2] - 0.2], [0.0, poll[1] + 0.20, poll[2] - 0.08], [0.0, poll[1] - 0.05, poll[2] - 0.22], [0.0, withers[1], withers[2] - 0.25]], [1.0, poll[1], 0.0], &own(0.35, Stuff::Feather)),
        Extra::Antlers => {
            for h in [-1.0f32, 1.0] {
                // Broad palms with points along the edge.
                let root = [h * 0.10, poll[1] + 0.14, poll[2] - 0.02];
                s.limb(root, [h * 0.40, poll[1] + 0.22, poll[2] - 0.04], [0.035, 0.035], &bone);
                s.sheet(&[[h * 0.38, poll[1] + 0.18, poll[2] + 0.12], [h * 0.78, poll[1] + 0.42, poll[2] + 0.22], [h * 0.92, poll[1] + 0.62, poll[2] - 0.10], [h * 0.70, poll[1] + 0.52, poll[2] - 0.38], [h * 0.40, poll[1] + 0.26, poll[2] - 0.22]], &bone);
            }
            // The bell under its chin.
            s.face(&[[0.0, poll[1] - 0.18, poll[2] + 0.12], [0.0, poll[1] - 0.52, poll[2] + 0.02], [0.0, poll[1] - 0.16, poll[2] - 0.12]], [1.0, poll[1], poll[2]], &own(0.8, Stuff::Dull));
        }
        _ => {}
    }
    s.moves(Joint::Fixed);
    match b.kind {
        Extra::Mane | Extra::Horns => s.limb([0.0, b.back - 0.10, -b.long * 0.97], [0.0, b.back * 0.45, -b.long * 1.10], [0.045, if b.kind == Extra::Mane { 0.06 } else { 0.03 }], &own(0.5, Stuff::Dull)),
        _ => {}
    }
    s
}

// Circular sections from hem to crown, [height, centre x, centre z, radius].
// Rotate a smooth tube upright while leaving its joint pivot in body space.
fn knit(s: &mut Solid, rows: &[[f32;4]], sides: u32, color: Ink) {
    let first = s.corners.len();
    let rings: Vec<_> = rows.iter().map(|&[y,_,z,r]| [y,-z,r,r]).collect();
    s.tube(&rings,sides,|_,_| color);
    for (i,c) in s.corners[first..].iter_mut().enumerate() {
        let [x,y,z] = c.at;
        c.at = [x+rows[i/sides as usize][1],z,-y];
        let [a,b,d,m] = c.normal;
        c.normal = [a,d,-b,m];
    }
}

fn person(near: bool) -> Solid {
    let mut s = Solid::default();
    let (coat, jeans) = (own(1.0, Stuff::Dull), ink([0.045, 0.060, 0.105], Stuff::Dull));
    let skin = ink([0.46, 0.27, 0.18], Stuff::Dull);
    for h in [-1.0f32, 1.0] {
        // Two-segment leg meeting at the knee (y = 0.46) so knee flexion in pose.wgsl bends cleanly.
        s.moves(Joint::Leg { hip: [h * 0.095, 0.86, 0.0], late: if h > 0.0 { 0.5 } else { 0.0 } });
        s.limb([h * 0.095, 0.85, 0.0], [h * 0.10, 0.46, 0.01], [0.080, 0.066], &jeans);
        s.limb([h * 0.10, 0.46, 0.01], [h * 0.10, 0.04, 0.0], [0.064, 0.055], &jeans);
        if near {
            s.block([h * 0.10 - 0.05, 0.0, -0.08], [h * 0.10 + 0.05, 0.09, 0.17], &BLACK);
        }
        // Two-segment arm meeting at the elbow (y = 1.16) so running arms bend cleanly.
        let shoulder = [h * 0.21, 1.40, 0.0];
        s.moves(Joint::Arm { from: shoulder, right: h > 0.0 });
        if near {
            knit(&mut s,&[
                [0.91,h*0.25,0.015,0.047], [1.12,h*0.24,0.,0.057], [1.16,h*0.24,-0.005,0.064],
                [1.37,h*0.21,0.,0.077], [1.42,h*0.21,0.,0.067], [1.46,h*0.21,0.,0.031],
            ],6,coat);
        } else {
            s.limb([shoulder[0], 1.42, 0.0], [h * 0.24, 1.16, -0.005], [0.056, 0.046], &coat);
            s.limb([h * 0.24, 1.16, -0.005], [h * 0.25, 0.91, 0.015], [0.045, 0.039], &coat);
        }
        s.limb([h * 0.25, 0.91, 0.015], [h * 0.25, 0.81, 0.02], [0.037, 0.039], &skin);
    }
    s.moves(Joint::Fixed);
    // Tapered jacket torso and neck so the upper body reads naturally from behind.
    s.slab(&[[-0.11, 0.83, 0.155], [-0.115, 1.24, 0.175], [-0.095, 1.44, 0.185], [-0.045, 1.52, 0.085], [0.055, 1.52, 0.085], [0.105, 1.43, 0.185], [0.12, 1.24, 0.175], [0.115, 0.83, 0.155]], &coat, &coat);
    s.limb([0.0, 1.49, 0.0], [0.0, 1.58, 0.01], [0.048, 0.045], &skin);
    let hair = ink([0.050, 0.030, 0.016], Stuff::Dull);
    s.tube(&[[-0.115, 1.66, 0.03, 0.05], [-0.06, 1.665, 0.09, 0.115], [0.04, 1.655, 0.09, 0.12], [0.105, 1.64, 0.055, 0.08]], if near { 7 } else { 4 }, |along, up| if up > 0.35 || along < 0.4 { hair } else { skin });
    // Keep the original people in the same batch. Joint 23 carries the optional clothing
    // and things in hand, selected by the street pose in pose.wgsl.
    for c in &mut s.corners {
        if c.joint[0] == 0 { c.joint[0] = 23; }
    }
    let mut extra = |part, draw: &dyn Fn(&mut Solid)| {
        let start = s.corners.len();
        draw(&mut s);
        for c in &mut s.corners[start..] {
            c.joint[0] = 23;
            c.joint[2] = part;
        }
    };
    extra(1, &|s| {
        if near {
            knit(s,&[[1.68,0.,0.,0.115],[1.75,0.,0.,0.11],[1.79,0.,0.,0.083],[1.812,0.,0.,0.03]],
                8,own(0.74,Stuff::Dull));
            knit(s,&[[1.676,0.,0.,0.119],[1.685,0.,0.,0.127],[1.722,0.,0.,0.124]],8,own(0.38,Stuff::Dull));
            let wool = own(1.0,Stuff::Dull);
            knit(s,&[[1.46,0.,0.,0.136],[1.51,0.,0.,0.148],[1.555,0.,0.,0.116]],6,wool);
            s.block([0.032,1.21,0.111],[0.107,1.51,0.135],&wool);
            // The stitching and facial marks only show their front.
            let mark = |s: &mut Solid,x:f32,y:f32,z:f32,w:f32,h:f32| {
                s.face(&[[x-w,y,z],[x+w,y,z],[x+w,y+h,z],[x-w,y+h,z]],[x,y,0.],&BLACK);
            };
            for h in [-1.,1.] {
                mark(s,h*0.034,1.665,0.108,0.017,0.008);
                mark(s,h*0.034,1.644,0.109,0.011,0.015);
            }
            s.block([-0.014,1.607,0.099], [0.014,1.636,0.125], &skin);
            mark(s,0.,1.589,0.107,0.022,0.007);
            mark(s,0.,0.86,0.123,0.008,0.59);
        } else {
            s.limb([0.,1.68,0.], [0.,1.795,0.], [0.105,0.081], &own(0.58, Stuff::Dull));
        }
    });
    // Keep the bag silhouette when the fine handles are too small to see.
    extra(4, &|s| {
        let canvas = ink([0.49,0.31,0.14], Stuff::Dull);
        s.block([-0.397,0.36,-0.155], [-0.207,0.72,0.185], &canvas);
        if near {
            for z in [-0.1,0.13] {
                s.limb([-0.29,0.718,z], [-0.25,0.85,0.015], [0.012,0.012], &BLACK);
            }
        } else {
            s.limb([-0.29,0.718,0.015], [-0.25,0.85,0.015], [0.025,0.017], &BLACK);
        }
    });
    if near {
        extra(6, &|s| knit(s,&[[1.796,0.,0.,0.025],[1.837,0.,0.,0.048],[1.877,0.,0.,0.019]],5,BLACK));
        extra(2, &|s| {
            s.block([-0.128,1.47,-0.151], [0.128,1.79,-0.06], &coat);
            for h in [-1.,1.] {
                s.limb([h*0.114,1.49,0.], [h*0.099,1.8,0.], [0.054,0.038], &coat);
            }
            s.block([-0.12,1.75,-0.11], [0.12,1.815,0.118], &coat);
        });
        extra(3, &|s| {
            for h in [-1.,1.] {
                knit(s,&[[0.776,h*0.25,0.02,0.022],[0.813,h*0.25,0.02,0.059],
                    [0.88,h*0.25,0.015,0.064],[0.947,h*0.25,0.015,0.055]],5,BLACK);
                s.limb([h*0.25,0.89,0.05], [h*0.25,0.83,0.088], [0.025,0.021], &BLACK);
            }
        });
        extra(5, &|s| {
            s.limb([-0.26,1.28,0.46], [0.15,0.108,0.77], [0.021,0.021], &IRON);
            s.block([-0.10,0.012,0.69], [0.40,0.052,1.07], &IRON);
            s.block([-0.10,0.034,0.69], [0.40,0.20,0.74], &own(0.68, Stuff::Dull));
        });
    }
    s
}

fn washing() -> Solid {
    let mut s = Solid::default();
    let wood = ink([0.20, 0.15, 0.10], Stuff::Dull);
    for x in [-2.9f32, 2.9] {
        s.limb([x, 0.0, 0.0], [x, 2.0, 0.0], [0.05, 0.05], &wood);
        s.limb([x, 1.92, -0.35], [x, 1.92, 0.35], [0.035, 0.035], &wood);
    }
    s.limb([-2.9, 1.92, 0.0], [2.9, 1.92, 0.0], [0.012, 0.012], &wood);
    s.moves(Joint::Cloth { line: 1.92 });
    let cloths: [(f32, f32, f32, [f32; 3]); 5] = [(-2.6, 1.35, 1.35, [0.80, 0.80, 0.78]), (-1.1, 0.60, 0.75, [0.50, 0.05, 0.04]), (-0.35, 0.60, 0.80, [0.08, 0.16, 0.42]), (0.4, 1.35, 1.35, [0.74, 0.76, 0.80]), (1.95, 0.60, 0.95, [0.72, 0.55, 0.12])];
    for (x, wide, tall, color) in cloths {
        // In strips, so that it can bend.
        for k in 0..3 {
            let (a, b) = (1.92 - tall * k as f32 / 3.0, 1.92 - tall * (k + 1) as f32 / 3.0);
            s.face(&[[x, a, 0.0], [x + wide, a, 0.0], [x + wide, b, 0.0], [x, b, 0.0]], [x, a, -1.0], &ink(color, Stuff::Feather));
        }
    }
    s
}

fn fuel_truck(near: bool) -> Solid {
    let mut s = Solid::default();
    s.block([-0.55, 0.48, -1.95], [0.55, 0.94, 5.85], &IRON.open(0.4));
    s.tube(
        &[[-2.0, 1.86, 0.84, 0.64], [-1.8, 1.86, 1.15, 0.92], [3.85, 1.86, 1.15, 0.92], [4.05, 1.86, 0.84, 0.64]],
        if near { 10 } else { 6 },
        |_, _| ink([0.52, 0.54, 0.50], Stuff::Paint),
    );
    s.slab(
        &[[4.32, 0.62, 1.08], [4.32, 2.38, 1.02], [5.32, 2.40, 1.00], [5.72, 1.56, 1.05], [6.05, 1.38, 1.02], [6.12, 0.60, 1.05]],
        &BODY,
        &BODY.open(0.85),
    );
    s.face(&[[-0.92, 2.28, 5.42], [0.92, 2.28, 5.42], [0.96, 1.58, 5.77], [-0.96, 1.58, 5.77]], [0.0, 1.4, 4.4], &GLASS);
    s.wheels(&[0.0, 1.3, 5.0], 0.48, 1.12, 0.32, if near { 10 } else { 6 });
    if near {
        let beacon = ink([0.85, 0.38, 0.02], Stuff::Lamp);
        let tape_w = ink([0.78, 0.80, 0.80], Stuff::Enamel);
        // Heavy front steel bumper, radiator grille, and roof beacon.
        s.block([-1.14, 0.46, 6.08], [1.14, 0.78, 6.26], &STEEL);
        s.face(&[[-0.64, 1.30, 6.13], [0.64, 1.30, 6.13], [0.64, 0.82, 6.13], [-0.64, 0.82, 6.13]], [0.0, 1.0, 5.0], &BLACK);
        s.block([-0.10, 2.40, 4.78], [0.10, 2.62, 4.98], &beacon);
        // Tank top non-slip walkway, twin guardrails, and two fill manhole domes.
        s.block([-0.48, 2.74, -1.65], [0.48, 2.82, 3.65], &BLACK);
        for mz in [-0.45_f32, 2.35] {
            s.block([-0.22, 2.82, mz - 0.22], [0.22, 2.94, mz + 0.22], &STEEL);
        }
        // Rear bumper + conspicuity tape bar.
        s.block([-1.12, 0.50, -2.06], [1.12, 0.74, -1.88], &STEEL);
        s.block([-0.92, 0.58, -2.09], [0.92, 0.66, -2.05], &TAIL);
        for hand in [-1.0_f32, 1.0] {
            let x = 1.06 * hand;
            // Side cab windows, West Coast mirrors, boarding steps, headlamps, and tail lamps.
            s.face(
                &[[1.035 * hand, 1.62, 4.50], [1.035 * hand, 1.62, 5.42], [1.035 * hand, 2.28, 5.26], [1.035 * hand, 2.28, 4.50]],
                [0.0, 1.9, 4.9],
                &GLASS,
            );
            s.block([x.min(x + 0.22 * hand), 1.72, 5.18], [x.max(x + 0.22 * hand), 2.18, 5.26], &BLACK);
            s.block([x.min(x + 0.14 * hand), 0.44, 4.56], [x.max(x + 0.14 * hand), 0.52, 5.24], &STEEL);
            s.block([0.82 * hand - 0.14, 0.92, 6.08], [0.82 * hand + 0.14, 1.14, 6.17], &LAMP);
            s.block([0.86 * hand - 0.12, 0.78, -2.04], [0.86 * hand + 0.12, 0.92, -1.94], &TAIL);
            // Tank walkway guardrail, side hose cabinet, and reflective conspicuity tape.
            s.block([0.50 * hand - 0.025, 2.94, -1.60], [0.50 * hand + 0.025, 2.98, 3.60], &STEEL);
            s.block([(0.68 * hand).min(1.12 * hand), 0.56, 2.10], [(0.68 * hand).max(1.12 * hand), 1.24, 3.45], &IRON.open(0.75));
            s.block([(1.11 * hand).min(1.16 * hand), 1.24, -1.65], [(1.11 * hand).max(1.16 * hand), 1.32, 3.65], &tape_w);
            s.block([(1.12 * hand).min(1.17 * hand), 1.24, -0.60], [(1.12 * hand).max(1.17 * hand), 1.32, 0.80], &TAIL);
        }
    }
    s
}

fn tug(near: bool) -> Solid {
    let mut s = Solid::default();
    s.block([-0.95, 0.35, -0.75], [0.95, 0.95, 2.75], &BODY);
    s.block([-0.5, 0.95, 0.0], [0.5, 1.18, 0.6], &BLACK);
    s.limb([-0.75, 0.95, 0.75], [-0.75, 2.0, 0.6], [0.04, 0.04], &BLACK);
    s.limb([0.75, 0.95, 0.75], [0.75, 2.0, 0.6], [0.04, 0.04], &BLACK);
    s.block([-0.85, 2.0, -0.45], [0.85, 2.08, 0.85], &BODY);
    s.wheels(&[0.0, 2.0], 0.36, 0.98, 0.26, if near { 9 } else { 5 });
    s
}

/// The frame and two bogies that every wagon stands on. The middle of its back bogie is the origin.
fn bogies(s: &mut Solid) {
    s.block([-1.25, 0.85, -1.9], [1.25, 1.15, 15.3], &IRON.open(0.6));
    for z in [0.0, 13.4] {
        s.block([-1.1, 0.25, z - 1.15], [1.1, 0.85, z + 1.15], &BLACK.open(0.4));
        s.wheels(&[z - 0.85, z + 0.85], 0.42, 0.95, 0.16, 7);
    }
}

fn engine() -> Solid {
    let mut s = Solid::default();
    bogies(&mut s);
    let gold = ink([0.72, 0.43, 0.015], Stuff::Paint);
    s.block([-1.5, 1.15, -1.9], [1.5, 1.45, 15.4], &gold);
    s.block([-1.05, 1.45, -1.6], [1.05, 3.65, 11.2], &BODY);
    s.block([-1.07, 2.35, -1.5], [1.07, 2.75, 11.0], &gold);
    s.block([-1.45, 1.45, 11.2], [1.45, 4.05, 13.4], &BODY);
    s.slab(&[[13.4, 1.45, 1.4], [13.4, 2.75, 1.35], [14.9, 2.55, 1.1], [15.35, 1.45, 1.1]], &gold, &gold);
    s.face(&[[-1.25, 3.0, 13.42], [1.25, 3.0, 13.42], [1.25, 3.8, 13.42], [-1.25, 3.8, 13.42]], [0.0, 3.0, 12.0], &GLASS);
    for h in [-1.0f32, 1.0] {
        s.face(&[[h * 1.46, 3.0, 11.5], [h * 1.46, 3.0, 13.0], [h * 1.46, 3.75, 13.0], [h * 1.46, 3.75, 11.5]], [0.0, 3.0, 12.0], &GLASS);
        s.block([h * 0.25 - 0.14, 4.05, 13.2], [h * 0.25 + 0.14, 4.3, 13.45], &LAMP);
    }
    s.block([-0.8, 3.65, 1.0], [0.8, 3.9, 3.4], &IRON);
    s.block([-0.7, 3.65, 6.0], [0.7, 3.95, 8.0], &IRON);
    s
}

fn hopper() -> Solid {
    let mut s = Solid::default();
    bogies(&mut s);
    // Sloping ends, and gravel heaped along the top.
    s.slab(&[[1.6, 1.15, 1.4], [-1.6, 2.6, 1.45], [-1.6, 3.4, 1.45], [15.0, 3.4, 1.45], [15.0, 2.6, 1.45], [11.8, 1.15, 1.4]], &BODY, &BODY);
    let gravel = ink([0.33, 0.31, 0.28], Stuff::Dull);
    for (a, b) in [(-1.4, 4.2), (4.2, 9.4), (9.4, 14.8)] {
        let top = [0.0, 3.95, (a + b) * 0.5];
        let c = [[-1.4, 3.42, a], [1.4, 3.42, a], [1.4, 3.42, b], [-1.4, 3.42, b]];
        (0..4).for_each(|k| s.face(&[c[k], c[(k + 1) % 4], top], [0.0, 2.0, top[2]], &gravel));
    }
    for k in 0..9 {
        let z = -1.3 + k as f32 * 2.0;
        for h in [-1.0f32, 1.0] {
            let (a, b) = (h * 1.45, h * 1.55);
            s.block([a.min(b), 2.0, z], [a.max(b), 3.4, z + 0.12], &own(0.8, Stuff::Dull));
        }
    }
    s
}

fn tanker(near: bool) -> Solid {
    let mut s = Solid::default();
    bogies(&mut s);
    s.tube(&[[-1.7, 2.45, 0.7, 0.7], [-1.35, 2.45, 1.38, 1.38], [14.75, 2.45, 1.38, 1.38], [15.1, 2.45, 0.7, 0.7]], if near { 12 } else { 7 }, |_, _| BODY);
    s.block([-0.5, 3.8, 6.0], [0.5, 4.15, 7.4], &BODY);
    s
}

fn boxcar() -> Solid {
    let mut s = Solid::default();
    bogies(&mut s);
    s.block([-1.45, 1.15, -1.8], [1.45, 4.2, 15.2], &BODY);
    s.slab(&[[-1.85, 4.2, 1.5], [-1.85, 4.3, 1.45], [15.25, 4.3, 1.45], [15.25, 4.2, 1.5]], &STEEL, &STEEL);
    for h in [-1.0f32, 1.0] {
        let (a, b) = (h * 1.45, h * 1.52);
        s.block([a.min(b), 1.25, 5.2], [a.max(b), 4.05, 8.2], &own(0.8, Stuff::Paint));
    }
    s
}

fn boat() -> Solid {
    let mut s = Solid::default();
    // An open aluminium skiff with a little wheelhouse and an outboard.
    let w = 0.95;
    s.slab(&[[-2.4, -0.15, w * 0.8], [-2.5, 0.62, w], [2.2, 0.72, w], [3.7, 0.95, 0.12], [3.3, 0.1, 0.10]], &IRON, &BODY);
    s.face(&[[-0.82, 0.64, -2.35], [0.82, 0.64, -2.35], [0.82, 0.74, 2.0], [-0.82, 0.74, 2.0]], [0.0; 3], &ink([0.30, 0.31, 0.31], Stuff::Dull));
    s.block([-0.6, 0.7, 0.2], [0.6, 1.25, 1.4], &BODY);
    s.slab(&[[0.2, 1.25, 0.6], [0.3, 1.85, 0.52], [1.2, 1.85, 0.5], [1.5, 1.25, 0.58]], &GLASS, &GLASS);
    s.block([-0.62, 1.85, 0.1], [0.62, 1.93, 1.35], &BODY);
    s.block([-0.2, 0.4, -2.85], [0.2, 1.05, -2.45], &BLACK);
    // Somebody at the wheel.
    s.block([-0.22, 0.75, -0.55], [0.22, 1.45, -0.25], &ink([0.62, 0.20, 0.02], Stuff::Dull));
    s.block([-0.1, 1.45, -0.5], [0.1, 1.72, -0.3], &ink([0.46, 0.27, 0.18], Stuff::Dull));
    s
}

/// A high-winged bush plane on two floats. It stands on the water under its middle.
fn float_plane() -> Solid {
    let mut s = Solid::default();
    let (w, h) = (0.56, 0.62);
    s.tube(&[[-4.6, 2.35, 0.08, 0.16], [-2.4, 2.15, 0.34, 0.42], [-0.6, 2.0, w, h], [1.3, 2.0, w, h], [1.9, 1.85, w * 0.92, 0.50], [2.9, 1.82, 0.45, 0.42], [3.1, 1.82, 0.3, 0.3]], 8, |_, _| BODY);
    for hand in [-1.0f32, 1.0] {
        s.face(&[[hand * 0.575, 2.05, -0.5], [hand * 0.575, 2.05, 1.25], [hand * 0.46, 2.48, 1.0], [hand * 0.46, 2.48, -0.5]], [0.0, 2.0, 0.0], &GLASS);
        // Wing, strut, tailplane and float.
        let x = |v: f32| v * hand;
        s.face(&[[x(0.0), 2.74, 1.35], [x(5.4), 2.84, 1.20], [x(5.5), 2.84, 0.0], [x(0.0), 2.72, -0.15]], [0.0, 1.0, 0.5], &BODY);
        s.face(&[[x(0.0), 2.58, 1.30], [x(5.4), 2.76, 1.15], [x(5.5), 2.80, 0.0], [x(0.0), 2.68, -0.15]], [0.0, 4.0, 0.5], &BODY.open(0.7));
        s.limb([x(0.55), 1.62, 0.9], [x(2.9), 2.72, 0.7], [0.045, 0.045], &BODY);
        s.face(&[[x(0.0), 2.42, -3.8], [x(1.65), 2.44, -4.0], [x(1.65), 2.44, -4.7], [x(0.0), 2.42, -4.75]], [0.0, 0.0, -4.0], &BODY);
        s.shift = [x(1.05), 0.0, 0.0];
        s.tube(&[[-2.7, 0.42, 0.10, 0.12], [-0.4, 0.22, 0.33, 0.30], [1.8, 0.24, 0.34, 0.32], [2.9, 0.42, 0.12, 0.12]], 6, |_, _| ink([0.42, 0.43, 0.43], Stuff::Paint));
        s.shift = [0.0; 3];
        for z in [-0.7, 1.4] {
            s.limb([x(1.05), 0.45, z], [x(0.42), 1.52, z], [0.045, 0.045], &STEEL);
        }
    }
    s.face(&[[0.0, 2.5, -3.6], [0.0, 3.65, -4.4], [0.0, 3.65, -4.9], [0.0, 2.3, -4.9]], [1.0, 2.5, -4.0], &BODY);
    s.face(&[[-0.42, 2.02, 1.92], [0.42, 2.02, 1.92], [0.42, 2.60, 1.25], [-0.42, 2.60, 1.25]], [0.0, 1.5, 0.5], &GLASS);
    s.moves(Joint::Propeller { hub: [0.0, 1.82, 3.15] });
    s.sheet(&[[-1.15, 1.75, 3.15], [1.15, 1.80, 3.15], [1.15, 1.90, 3.18], [-1.15, 1.85, 3.18]], &BLACK);
    s
}

fn snow_goose(near: bool) -> Solid {
    let mut s = Solid::default();
    let sides = if near { 6 } else { 4 };
    s.tube(&[[-0.42, 0.03, 0.02, 0.015], [-0.26, 0.01, 0.085, 0.07], [-0.02, 0.0, 0.125, 0.115], [0.20, 0.005, 0.09, 0.085], [0.34, 0.02, 0.04, 0.045], [0.62, 0.045, 0.032, 0.038], [0.74, 0.04, 0.008, 0.01]], sides, |along, _| if along > 0.95 { ink([0.45, 0.16, 0.10], Stuff::Dull) } else { own(1.0, Stuff::Dull) });
    // White wings with black hands, which flicker from far off.
    let wing = |share: f32, _: bool| if share > 0.72 { ink([0.016, 0.016, 0.017], Stuff::Feather) } else { own(1.0, Stuff::Feather) };
    if near {
        s.wings(0.06, &[[0.06, 0.17, -0.15], [0.24, 0.21, -0.15], [0.42, 0.20, -0.13], [0.60, 0.13, -0.13], [0.78, -0.02, -0.14], [0.86, -0.12, -0.17]], 2, wing);
    } else {
        s.wings(0.06, &[[0.05, 0.17, -0.15], [0.42, 0.20, -0.13], [0.60, 0.12, -0.13], [0.84, -0.06, -0.16]], 1, wing);
    }
    s
}

fn goose(near: bool) -> Solid {
    let mut s = Solid::default();
    let sides = if near { 6 } else { 4 };
    let coat = |along: f32, up: f32| if along < 0.16 { ink([0.62, 0.60, 0.56], Stuff::Dull) } else if up < -0.3 { own(1.0, Stuff::Dull) } else { own(0.52, Stuff::Dull) };
    s.tube(&[[-0.40, 0.03, 0.02, 0.015], [-0.26, 0.01, 0.085, 0.07], [-0.02, 0.0, 0.125, 0.115], [0.20, 0.005, 0.09, 0.085], [0.32, 0.02, 0.04, 0.045]], sides, coat);
    // The long black neck stretched out in front, a white chin, and the bill.
    let neck = |along: f32, _: f32| if (0.55..0.85).contains(&along) && near { ink([0.66, 0.64, 0.60], Stuff::Dull) } else { DARK };
    s.tube(&[[0.28, 0.02, 0.045, 0.05], [0.50, 0.045, 0.028, 0.030], [0.62, 0.055, 0.036, 0.042], [0.70, 0.050, 0.030, 0.034], [0.80, 0.042, 0.008, 0.008]], sides, neck);
    s.sheet(&[[-0.04, 0.03, -0.36], [0.04, 0.03, -0.36], [0.085, 0.025, -0.54], [-0.085, 0.025, -0.54]], &DARK);
    let wing = |share: f32, front: bool| if share > 0.6 || !front { own(0.20, Stuff::Feather) } else { own(0.50, Stuff::Feather) };
    if near {
        s.wings(0.06, &[[0.06, 0.17, -0.15], [0.24, 0.21, -0.15], [0.42, 0.20, -0.13], [0.62, 0.12, -0.13], [0.78, -0.02, -0.14], [0.86, -0.12, -0.17]], 2, wing);
    } else {
        s.wings(0.06, &[[0.05, 0.17, -0.15], [0.42, 0.20, -0.13], [0.84, -0.06, -0.16]], 1, wing);
    }
    s
}

/// A sandhill crane: neck out in front, legs trailing far behind, broad fingered wings.
fn crane(near: bool) -> Solid {
    let mut s = Solid::default();
    let sides = if near { 6 } else { 4 };
    s.tube(&[[-0.36, 0.02, 0.03, 0.02], [-0.18, 0.0, 0.10, 0.085], [0.06, 0.0, 0.12, 0.11], [0.26, 0.01, 0.06, 0.06]], sides, |_, _| own(1.0, Stuff::Dull));
    let neck = |along: f32, up: f32| if along > 0.70 && up > 0.0 { ink([0.30, 0.03, 0.02], Stuff::Dull) } else if along > 0.9 { DARK } else { own(1.0, Stuff::Dull) };
    s.tube(&[[0.24, 0.01, 0.045, 0.045], [0.52, 0.02, 0.024, 0.026], [0.68, 0.025, 0.032, 0.034], [0.76, 0.02, 0.015, 0.018], [0.90, 0.01, 0.005, 0.006]], sides, neck);
    for hand in [-1.0, 1.0] {
        s.sheet(&[[0.03 * hand, 0.0, -0.30], [0.055 * hand, 0.0, -0.30], [0.045 * hand, 0.01, -0.86], [0.02 * hand, 0.01, -0.86]], &DARK);
    }
    let wing = |share: f32, front: bool| if share > 0.75 || !front { own(0.32, Stuff::Feather) } else { own(0.9, Stuff::Feather) };
    s.wings(0.06, &[[0.07, 0.16, -0.17], [0.38, 0.20, -0.18], [0.68, 0.17, -0.17], [0.90, 0.06, -0.16], [0.99, -0.03, -0.15]], 2, wing);
    s
}

fn gull(near: bool) -> Solid {
    let mut s = Solid::default();
    let white = |_: f32, up: f32| if up > 0.4 { own(0.75, Stuff::Dull) } else { own(1.0, Stuff::Dull) };
    s.tube(&[[-0.24, 0.02, 0.02, 0.01], [-0.10, 0.0, 0.055, 0.05], [0.06, 0.0, 0.07, 0.065], [0.18, 0.015, 0.045, 0.045], [0.28, 0.01, 0.008, 0.008]], if near { 6 } else { 4 }, white);
    s.sheet(&[[-0.03, 0.02, -0.20], [0.03, 0.02, -0.20], [0.08, 0.02, -0.34], [-0.08, 0.02, -0.34]], &own(1.0, Stuff::Feather));
    let wing = |share: f32, front: bool| if share > 0.93 { ink([0.02, 0.02, 0.02], Stuff::Feather) } else if front { own(0.55, Stuff::Feather) } else { own(0.95, Stuff::Feather) };
    s.wings(0.03, &[[0.04, 0.10, -0.07], [0.26, 0.15, -0.03], [0.48, 0.07, -0.05], [0.66, -0.08, -0.12]], 1, wing);
    s
}

fn crow(near: bool) -> Solid {
    let mut s = Solid::default();
    s.tube(&[[-0.18, 0.01, 0.02, 0.012], [-0.06, 0.0, 0.06, 0.05], [0.08, 0.0, 0.065, 0.06], [0.18, 0.02, 0.045, 0.045], [0.29, 0.01, 0.008, 0.01]], if near { 6 } else { 4 }, |_, _| own(1.0, Stuff::Paint));
    s.sheet(&[[-0.03, 0.01, -0.15], [0.03, 0.01, -0.15], [0.09, 0.01, -0.35], [-0.09, 0.01, -0.35]], &own(1.0, Stuff::Feather));
    s.wings(0.03, &[[0.04, 0.10, -0.11], [0.22, 0.13, -0.11], [0.38, 0.08, -0.13], [0.48, -0.04, -0.13]], 1, |_, _| own(1.0, Stuff::Feather));
    s
}

// A long tail, swept pinions and paired horns. Same articulated shoulders as local raptors.
fn drake(near: bool) -> Solid {
    let mut s = Solid::default();
    let bone = ink([0.27, 0.23, 0.17], Stuff::Dull);
    s.tube(&[[-0.93, 0.10, 0.008, 0.012], [-0.55, -0.06, 0.04, 0.04],
        [-0.18, 0.0, 0.09, 0.08], [0.14, 0.0, 0.13, 0.12], [0.33, 0.08, 0.061, 0.063],
        [0.46, 0.10, 0.082, 0.066], [0.59, 0.058, 0.036, 0.025]], if near { 9 } else { 5 },
        |_, up| own(if up > 0.5 { 1.0 } else { 0.66 }, Stuff::Dull));
    for d in [-1.0, 1.0] {
        s.sheet(&[[d*0.04,0.14,0.48],[d*0.13,0.24,0.24],[d*0.075,0.10,0.40]], &bone);
        s.sheet(&[[d*0.035,0.13,0.55],[d*0.075,0.12,0.49],[d*0.05,0.10,0.54]], &LAMP);
        s.sheet(&[[0.0,0.09,-0.90],[d*0.12,0.11,-1.0],[0.0,0.0,-0.68]], &bone);
    }
    s.wings(0.055, &[[0.07,0.18,-0.37],[0.32,0.24,-0.24],[0.51,0.32,-0.32],
        [0.68,0.19,-0.19],[0.84,0.09,-0.28],[1.03,-0.13,-0.21],[1.22,-0.36,-0.37]], 2,
        |share, edge| if edge { own(0.35, Stuff::Feather) } else { own(1.0 + share, Stuff::Feather) });
    s
}

fn eagle(near: bool) -> Solid {
    let mut s = Solid::default();
    let white = ink([0.72, 0.70, 0.64], Stuff::Dull);
    s.tube(&[[-0.30, 0.02, 0.03, 0.02], [-0.08, 0.0, 0.10, 0.09], [0.16, 0.0, 0.11, 0.10], [0.30, 0.02, 0.07, 0.07], [0.42, 0.025, 0.05, 0.05], [0.52, 0.0, 0.01, 0.015]], if near { 6 } else { 4 }, |along, _| if along > 0.62 { white } else { own(1.0, Stuff::Dull) });
    s.sheet(&[[-0.05, 0.02, -0.24], [0.05, 0.02, -0.24], [0.17, 0.02, -0.52], [-0.17, 0.02, -0.52]], &ink([0.72, 0.70, 0.64], Stuff::Feather));
    // Broad, straight wings like planks, with fingers at the ends.
    s.wings(0.05, &[[0.08, 0.20, -0.22], [0.45, 0.24, -0.24], [0.80, 0.22, -0.22], [1.02, 0.12, -0.18], [1.10, 0.02, -0.12]], 2, |share, _| own(if share > 0.7 { 0.6 } else { 1.0 }, Stuff::Feather));
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn close_trim_has_a_separate_budget_and_never_changes_the_distant_model() {
        for shape in [Shape::TruckCab, Shape::TruckInstruments, Shape::RallyCab, Shape::HandWheel, Shape::Explorer] {
            let (tv, mac) = (model(shape), model_at(shape, 1));
            assert_eq!(tv.far.corners, mac.far.corners);
            assert_eq!(tv.far.indices, mac.far.indices);
            assert_eq!(tv.shade, mac.shade);
            let extra = (mac.near.indices.len() - tv.near.indices.len()) / 3;
            assert!((1..=1200).contains(&extra), "{shape:?} adds {extra} triangles");
            assert!(mac.near.indices.iter().all(|i| (*i as usize) < mac.near.corners.len()));
        }
    }

    #[test]
    fn pickup_shadow_reaches_the_step_at_both_distances() {
        let [_, half_height, half_length, up, ahead, _] = model(Shape::OwnTruck).shade[0];
        let bed = model(Shape::TruckBed);
        for mesh in [&bed.near, &bed.far] {
            // Exclude the central tow socket and the mud flaps.
            let step = mesh.corners.iter().map(|v| v.at)
                .filter(|[x,y,z]| x.abs() > 0.2 && *y < 0.60 && *z < -3.0);
            let back = step.clone().map(|v| v[2]).fold(f32::INFINITY, f32::min);
            let bottom = step.map(|v| v[1]).fold(f32::INFINITY, f32::min);
            assert!((ahead - half_length - back).abs() < 0.04);
            assert!((up - half_height - bottom).abs() < 0.06);
        }
    }

    #[test]
    fn pickup_lights_face_backwards_at_both_distances() {
        let bed = model(Shape::TruckBed);
        for (mesh, reverse) in [(&bed.near, Stuff::ReverseLens), (&bed.far, Stuff::BackupLamp)] {
            for hand in [-1.,1.] {
                for material in [reverse, Stuff::TailLamp] {
                    assert!(mesh.corners.iter().any(|v| v.normal[3] == material as i8 &&
                        v.normal[2] < -100 && v.at[0]*hand > 0.82 && v.at[2] < -3.07));
                }
            }
        }
        let cab = model(Shape::OwnTruck);
        for mesh in [&cab.near, &cab.far] {
            assert!(mesh.corners.iter().any(|v| v.normal[3] == Stuff::StopStrip as i8 && v.at[1] > 1.69));
        }
    }

    #[test]
    fn pickup_panels_have_unit_normals_and_stay_inside_the_body_envelope() {
        let mut total = 0;
        for shape in [Shape::TruckNose, Shape::TruckBed, Shape::TruckFenders, Shape::TruckGlass, Shape::TruckFittings, Shape::OwnTruck] {
            let asset = model(shape);
            if shape == Shape::OwnTruck {
                assert!(asset.near.indices.len() > asset.far.indices.len());
            }
            total += asset.far.indices.len() / 3;
            for (i, corner) in asset.far.corners.iter().chain(&asset.near.corners).enumerate() {
                let [x,y,z] = corner.at;
                assert!(x.abs() < 1.3 && (0.16..1.92).contains(&y) && (-3.22..2.75).contains(&z), "{shape:?} {corner:?}");
                let length = corner.normal[..3].iter().map(|&n| i32::from(n) * i32::from(n)).sum::<i32>();
                // Only the Blender tail uses round-to-nearest on all three
                // axes. Its normal length can exceed 127 by up to sqrt(3)/2.
                let max = if shape == Shape::TruckBed && i >= asset.far.corners.len() { 128*128 } else { 127*127 };
                assert!((15625..=max).contains(&length), "{shape:?} {corner:?}");
            }
        }
        assert!(total < 2800, "pickup shell has {total} triangles");
    }

    #[test]
    fn stage_seven_fits_the_rally_chassis_and_keeps_the_windows_separate() {
        let mut total=0;
        for shape in [Shape::RallyCar, Shape::RallySkins, Shape::RallyGlass, Shape::RallyKit, Shape::RallyCab] {
            let m=model(shape).near;
            total+=m.indices.len()/3;
            for c in m.corners {
                let [x,y,z]=c.at;
                assert!(x.abs() <= 1.01 && (0.08..1.55).contains(&y) && (-2.06..2.06).contains(&z), "{shape:?} {c:?}");
                let norm=c.normal[..3].iter().map(|&v| i32::from(v)*i32::from(v)).sum::<i32>();
                assert!((15625..=16129).contains(&norm), "{shape:?} {c:?}");
                if shape==Shape::RallyGlass { assert_eq!(c.normal[3],shape::Stuff::Glass as i8); }
            }
        }
        println!("Stage Seven body including cabin: {total} triangles");
        assert!(total<=2900,"{total} triangles before wheels and occupants");
    }

    #[test]
    fn jackrabbit_keeps_the_arm_roots_fixed_and_travel_out_of_the_rim() {
        let corner = model(Shape::HareCorner).near;
        assert!(corner.corners.iter().all(|v| v.joint[0]==17));
        let weights:Vec<_> = corner.corners.iter().map(|v|v.joint[2]).collect();
        assert!(weights.contains(&0) && weights.contains(&255));
        assert!(weights.iter().filter(|&&v| (32..192).contains(&v)).count()>250);
        let wheel=model(Shape::HareWheel).near;
        for c in wheel.corners {
            assert_eq!(c.joint[0]==16,c.normal[3]==shape::Stuff::Tread as i8);
        }
        for part in [Shape::Buggy,Shape::HarePanels,Shape::HareCooler] {
            for c in model(part).near.corners {
                let [x,y,z]=c.at;
                assert!(x.abs()<0.9 && (0.24..2.01).contains(&y) && (-1.78..1.81).contains(&z),"{part:?} {c:?}");
            }
        }
    }

    #[test]
    fn tourer_and_northline_panels_fit_the_wheelbase_and_only_rubber_deforms() {
        for part in [Shape::Fastback,Shape::NorthSides,Shape::NorthTrim,Shape::NorthCab,Shape::NorthNose,
                     Shape::NorthTail,Shape::NorthGlass,Shape::NorthWheel,
                     Shape::Estate,Shape::TourSides,Shape::TourArches,Shape::TourTrim,Shape::TourCab,Shape::TourNose,
                     Shape::TourTail,Shape::TourGlass,Shape::TourWheel,Shape::JadeNose,Shape::JadeTail,Shape::JadeTrim] {
            let solid=model(part).near;
            for c in solid.corners {
                let [x,y,z]=c.at;
                let norm=c.normal[..3].iter().map(|&v| i32::from(v)*i32::from(v)).sum::<i32>();
                assert!((15625..=16129).contains(&norm),"{part:?} {c:?}");
                if matches!(part,Shape::NorthWheel|Shape::TourWheel) {
                    assert_eq!(c.joint[0]==16,c.normal[3]==shape::Stuff::Tread as i8);
                    assert!(x.abs()<0.37 && y*y+z*z<1.001);
                } else if part==Shape::Estate || part as usize>=Shape::TourSides as usize {
                    assert!(x.abs()<1.10 && (0.17..1.62).contains(&y) && (-2.23..2.22).contains(&z),"{part:?} {c:?}");
                } else {
                    assert!(x.abs()<1.07 && (0.13..1.39).contains(&y) && (-2.31..2.33).contains(&z),"{part:?} {c:?}");
                }
                if matches!(part,Shape::NorthGlass|Shape::TourGlass) { assert_eq!(c.normal[3],shape::Stuff::Glass as i8); }
            }
        }
    }

    #[test]
    fn flag_shadow_covers_the_foot_and_stays_on_the_fabric_side() {
        let [foot, cloth] = model(Shape::StageFlag).shade;
        assert!(foot[0] > 0.32 && foot[2] > 0.32 && foot[5] > 0.8);
        assert_eq!(foot[3] - foot[1], 0.);
        assert!(cloth[4] >= cloth[2] && cloth[4]+cloth[2] <= 1.05);
        assert!(cloth[3]-cloth[1] >= 0.65 && cloth[3]+cloth[1] <= 4.8);
        assert!(cloth[5] > 0. && cloth[5] < foot[5]);
    }

    #[test]
    fn street_clothes_fit_the_person_budget() {
        let m = model(Shape::Person);
        println!("Person {} near, {} far",m.near.indices.len()/3,m.far.indices.len()/3);
        assert!(m.near.indices.len() < 900 * 3 && m.far.indices.len() < 200 * 3);
    }

    #[test]
    fn models_stand_on_the_ground_and_are_light() {
        let mut over = Vec::new();
        for shape in Shape::ALL {
            let m = model(shape);
            let (near, far) = (m.near.indices.len() / 3, m.far.indices.len() / 3);
            println!("{shape:?}: {near} triangles near, {far} far, reach {:.2} m", m.reach);
            // What the player drives is always near, so it has no lighter copy.
            let driven = shape.is_driven();
            // There is one of each of these, and it is all round whoever looks at it.
            let around = (Shape::Hangar as u16..=Shape::HangarFloor as u16).contains(&(shape as u16));
            let fits = if shape.is_raider() {
                let mid = m.mid.as_ref().map_or(0, |s| s.indices.len() / 3);
                near <= 16_000 && mid <= 1_500 && far <= 300
            } else if shape == Shape::TruckBed {
                // Only the close shell carries the authored tail. Keep the original limit beyond it.
                near <= 4_000 && far <= 700
            } else if shape == Shape::Explorer { near <= 4_000 && far <= 440 } else if around { near <= 6_000 }
            // The scooping aeroplane and the fire engine are counted as a whole below; the station is one building.
            else if matches!(
                shape,
                Shape::Scooper | Shape::ScooperWings | Shape::ScooperGlass
                    | Shape::FireEngine | Shape::FireEngineTrim | Shape::FireEngineGear | Shape::FireEngineGlass
            ) { far <= near }
            else if shape == Shape::FireStation { near <= 6_000 && far <= near }
            else if driven { near <= 700 } else { near <= 700 && far <= near && far <= 440 };
            if !fits { over.push((shape, near, far)); }
            assert!(m.near.indices.iter().all(|i| (*i as usize) < m.near.corners.len()));
            // What is driven has its wheels apart, a pylon light sits near the top of its pylon, and snow lies on a car.
            // The fire station's apron stands on a bank that reaches down to wherever the ground is.
            if m.reach > 1.6 && !driven && !matches!(shape, Shape::Boat | Shape::Boards | Shape::PylonLight | Shape::CarSnow | Shape::WagonSnow | Shape::PickupSnow | Shape::FireStation) {
                let low = m.near.corners.iter().map(|c| c.at[1]).fold(f32::MAX, f32::min);
                assert!(low.abs() < 0.3, "{shape:?} stands at {low}");
            }
        }
        assert!(over.is_empty(), "Over triangle budget (shape, near, far): {over:?}");
        // Whole machines: the scooping aeroplane at most 9,000 near and 1,500 in its lighter copy, the engine 9,000 near.
        let sum = |parts: &[Shape]| parts.iter().map(|&p| { let m = model(p); (m.near.indices.len() / 3, m.far.indices.len() / 3) })
            .fold((0, 0), |a, b| (a.0 + b.0, a.1 + b.1));
        let scooper = sum(&[Shape::Scooper, Shape::ScooperWings, Shape::ScooperGlass]);
        let engine = sum(&[Shape::FireEngine, Shape::FireEngineTrim, Shape::FireEngineGear, Shape::FireEngineGlass]);
        println!("scooper {scooper:?}, engine {engine:?}");
        assert!(scooper.0 <= 9_000 && scooper.1 <= 1_500, "scooper {scooper:?}");
        assert!(engine.0 <= 9_000, "engine {engine:?}");
    }

    #[test]
    fn each_shaded_living_model_matches_baked_table() {
        for shape in Shape::ALL {
            if !is_shaded_shape(shape) {
                continue;
            }
            for detail in [0_u32, 1] {
                let (near, far, _) = raw_model_at(shape, detail);
                let det = u8::from(detail > 0);
                assert!(
                    crate::shade::verify_living_entry(LIVING_SHADE, shape as u16, det, false, &near),
                    "{shape:?} detail={detail} near is missing or stale in living_shade.bin; run `guns shade living`",
                );
                if !far.corners.is_empty() && !far.indices.is_empty() {
                    assert!(
                        crate::shade::verify_living_entry(LIVING_SHADE, shape as u16, 0, true, &far),
                        "{shape:?} far is missing or stale in living_shade.bin; run `guns shade living`",
                    );
                }
            }
        }
    }
}
