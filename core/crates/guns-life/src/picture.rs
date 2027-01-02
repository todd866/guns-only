//! What the renderer is given: bodies to place and puffs of dust, smoke and spray, for one moment.

use crate::country::Country;
use guns_core::{Quat, V3, math};

/// Radius in metres at a given azimuth and fraction of the descent
/// from summit to foot. Shared by the mesh, depth hold and pulse occlusion.
pub fn reef_radius(angle:f64, down:f64)->f64 {
    let flutes=15.*math::sin(angle*3.+down)+9.*math::sin(angle*7.-down*2.)+5.*math::sin(angle*11.+down*3.);
    (87.+flutes)*down*(0.80+0.20*down)+2.4*math::sin(down*18.)*down
}

/// The models. The renderer makes them; see guns-models/src/living.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u16)]
pub enum Shape {
    Car,
    Pickup,
    Lorry,
    Bus,
    Tractor,
    /// A farm trailer, towed.
    Trailer,
    FuelTruck,
    Tug,
    /// The railway's.
    Engine,
    Hopper,
    Tanker,
    Boxcar,
    Boat,
    FloatPlane,
    Goose,
    SnowGoose,
    Gull,
    Crow,
    Eagle,
    Crane,
    Cow,
    Horse,
    Sheep,
    Moose,
    Bear,
    Person,
    /// On a line between two posts.
    Washing,
    // What stands about on some days and not on others: see guns-models/src/living/props.rs.
    /// The lowest one has the height of the whole mast, metres, in the first place of its pose, for its shadow.
    MastPiece,
    MastLamp,
    Sandbags,
    NettedTank,
    Boards,
    BoxTrailer,
    Cone,
    RoadBoard,
    Heap,
    SnowFence,
    // What a player drives, and its parts: see guns-models/src/living/driven.rs.
    OwnTug,
    OwnTruck,
    TruckGlass,
    TruckCab,
    RallyCar,
    RallyGlass,
    RallyCab,
    Buggy,
    Fastback,
    Estate,
    /// Of a radius of one, with its outside to the right.
    RoadWheel,
    HandWheel,
    Driver,
    /// From the nose wheel of a jet to whatever pulls it, along z.
    TowBar,
    Chock,
    /// The arm of a gate, along z from its post, and what the post stands in.
    Barrier,
    Booth,
    /// A building that is flown into, its four outer sides and its roof, its floor, a chest for tools, a small drone and one of its propellers:
    /// see guns-models/src/living/hangar.rs.
    Hangar,
    HangarBack,
    HangarLeft,
    HangarRight,
    HangarFront,
    HangarRoof,
    HangarFloor,
    Toolbox,
    Drone,
    Blades,
    /// A metre of painted line.
    Line,
    /// The hand of a dial, pointing up.
    Needle,
    /// One contact chord. For positive pose width the dedicated ground
    /// pass reads tint as tread phase, signed blocks per metre and the
    /// signed fraction of loose material pushed to the shoulder.
    Skid,
    /// A small one of a radius of one, thrown up by a wheel.
    Stone,
    /// Over a road, wide enough for a car: where a run begins, or in another colour where it ends.
    StageArch,
    /// Four engines and an upper deck, two engines and two aisles, two engines and one, and two propellers.
    Jumbo,
    Widebody,
    Airliner,
    Commuter,
    /// A high wing on wheels, the same with fat tyres and a tail wheel, long wings and no engine, and a small helicopter.
    Lightplane,
    Cub,
    Glider,
    Rotorcraft,
    /// An inflatable 25 m race pylon on a floating pontoon that folds when burst, and a glowing top collar for lit gates.
    Pylon,
    PylonLight,
    TrailKiosk,
    FuelIsland,
    Explorer,
    Seiner, Launch, Freighter, HarbourTug, Barge, Hawser, Buoy, TrailWheel, ScoutSub, DeepSub, WyrmHead, WyrmBody, Reef, Stream, EchoRing, Kart, TruckFenders, Racer, TruckBed, TruckNose, RallySkins, RallyKit, GravelWheel, RallyCaliper,
    WorksBinnacle, WorksRim, WorksTrim, WorksPointer, WorksSegment, HarePanels, HareCooler, HareCorner, HareWheel,
    NorthSides, NorthGlass, NorthTrim, NorthNose, NorthTail, NorthCab, NorthWheel, KartTail,
    Saloon, SaloonTrim, SaloonGlass, SaloonWheel,
    TourSides, TourArches, TourGlass, TourTrim, TourNose, TourTail, TourCab, TourWheel, TruckInstruments,
    RaceSleeve, RaceCuff, LeftGlove, RightGlove, PickupDriver,
    /// The homestead: walk-in house, tackle shop, wooden dock, dog, interactive fixtures, and fishing gear.
    HouseOuter,
    HouseInside,
    HouseDoor,
    HouseDrawer,
    HouseLamp,
    HouseSink,
    HouseTv,
    HouseSofa,
    HousePlaque,
    Dog,
    DogTail,
    ShopOuter,
    ShopInside,
    FishingDock,
    FishingRod,
    FishingBobber,
    Fish,
    WaterJet,
    Chevron,
    Moraine, Turret, Barrel, ScoutDrone, Marine, Lander, Bogies, TrackLinks, StageFlag, ArcTrim, JadeNose, JadeTail, JadeTrim, Odyssey, OdysseyWheel, OdysseySkywheel, OdysseyStrip, OdysseyPyramid, TruckFittings, OdysseyPit, RescueChute, RescueSeat, Drake,
    DragTree, TreeBulb, StripWall, StripLine, StripSign, StripTurn,
    TalusA, TalusB, TalusC, TalusD,
    RoughSign, TrailRock, Ruts, Ford, TimberBridge, LookoutBench,
    /// Only in car parks: see guns-models/src/living/parked.rs.
    Plough, GritBin, PloughTrim, PloughGear, PloughGlass, Blade, Beacon, Chains, RoadSnow, SnowPost, ServiceStar, Yard, YardLit, Wagon, WagonSnow, CarSnow, PickupSnow, KartTyre, Kerb, KartSign, ParkedTandem,
    SledHull, SledTrack, SledSki, SledBars, SledCoat, SledHelmet, SledBoot, SledSleeve, SledSnow, SledDial, SledTrailer, SledBoard,
    SkiChair, SkiPair, Skier, Boarder, SkiWalk, PowderTurn,
    KartStand,
    JumpSnow, JumpEarth, JumpBoard, JumpSign,
    // Drone-race machines and parts: see guns-models/src/living/derby_machines.rs.
    DerbyPickupKit, DerbyMonsterWheel, DerbySledKit, DerbyQuad, DerbyQuadBars, DerbyQuadWheel,
    DerbyKartKit, DerbyBuggyKit, DerbyRcKit, DerbyTransmitter,
    // Drone-race drivers and crowd: see guns-models/src/living/derby_people.rs.
    DerbyDriverBeard, DerbyDriverWelder, DerbyDriverGoggles, DerbyDriverHiVis, DerbyDriverSnowsuit, DerbyDriverGown,
    DerbyCrowdCheer, DerbyCrowdWarm, DerbyCrowdPhone,
    // Drone-race drones, place props and loose crash parts: see guns-models/src/living/derby.rs.
    DerbyDroneChaser, DerbyDroneSplatter, DerbyDroneTow, DerbyDroneUmbrella,
    DerbyBarn, DerbyStartArch, DerbyTyreWall, DerbyBaleWall, DerbyFireDrum,
    DerbyLampString, DerbyCampChair, DerbySledge, DerbySoupTrailer,
    DerbyChevronBoard, DerbyTyreStack, DerbyBonfire, DerbyCrowdTrailer,
    DerbyLooseFurHat, DerbyLooseCap, DerbyLooseHubCap, DerbyLooseBumper,
    DerbyLooseDoor, DerbyLooseChair, DerbyLooseBale,
    // ---- Raiders (added together at the end of Shape; see guns-models/src/living/raiders.rs) ----
    /// 6 m industrial arctic walker (reverse knees, clawed ice feet, engine-house body, twin shoulder guns, turning red-lit head).
    /// `pose`: `[0]` walk/step phase (rad), `[1]` gait (`-1..0` firing crouch, `0..1` forward walk, `1..2` turn-on-spot step),
    /// `[2]` head aim yaw (rad, `-1.2..1.2`), `[3]` damage/stagger/fall (`0` intact, `±0.05` hit plate off, `±0.5` stagger, `±1..±2` fall right/left to ground).
    /// `tint`: unused (factory worn red baked in; pass `[1.0; 3]`).
    RaiderWalker,
    /// 12 m amphibious tracked landing hull (chined boat bow, animated tracks, folding bow ramp, open well deck for 2 walkers, top gun on ring).
    /// `pose`: `[0]` track travel (m, wraps continuously), `[1]` bow ramp (`0` raised, `1` folded flat to ground),
    /// `[2]` top gun ring yaw (rad), `[3]` damage (`0` intact, `>=0.5` starboard armour plate gone; sparks at `HULL_SPARK_AT`, water runoff at `HULL_RUNOFF`).
    RaiderHull,
    /// 3 m tri-rotor ducted gun drone (three shrouded rotor rings, slung wasp body, chin gun, turning red light, leans into flight).
    /// `pose`: `[0]` forward pitch lean (rad, positive leans nose down into flight), `[1]` bank/roll lean (rad),
    /// `[2]` eye & chin gun yaw (rad, `-1.2..1.2`), `[3]` damage (`0` intact, `>=0.5` starboard cowling gone; sparks at `DRONE_SPARK_AT`).
    RaiderDrone,
    /// 14 m telescoping four-legged defence tower (four screw-auger legs in mud, 3-part telescoping mast, turning head with twin long barrels & dish, power cable to generator box).
    /// `pose`: `[0]` mast extension (`0` stowed ~6 m, `1` full 14 m height), `[1]` head yaw (rad),
    /// `[2]` twin-barrel pitch elevation (rad, `-0.2..1.25`), `[3]` damage (`0` intact, `>=0.5` base shroud plate gone; sparks at `TOWER_SPARK_AT`).
    RaiderTower,
    /// 32 m ten-storey four-legged dockside walker crane (straddles road & railway, glowing hit-target knees, wheelhouse, front boom with grab & lights, swinging cables).
    /// `pose`: `[0]` 4-beat crawl walk phase (rad, lifts one leg at a time: FL->RR->FR->RL),
    /// `[1]` four knee states encoded base-3 (`fl + 3*fr + 9*rl + 27*rr`, each `0`=whole bright glow, `1`=hit dim flicker, `2`=broken dark; >=2 broken kneels, 4 broken collapses with boom across road),
    /// `[2]` upper deck & boom slew yaw (rad), `[3]` smooth collapse override (`0` follows knee count, `0..1` lowers boom across road).
    RaiderCrane,
    /// Collapsed scorched wrecks lying on the ground for each of the five red machines (`pose` unused).
    RaiderWalkerWreck,
    RaiderHullWreck,
    RaiderDroneWreck,
    RaiderTowerWreck,
    RaiderCraneWreck,
    /// Loose flying/fallen debris parts (`pose` unused; `RaiderPartHead` keeps its narrow pale red light on).
    RaiderPartFoot,
    RaiderPartPlate,
    RaiderPartBarrel,
    RaiderPartRing,
    RaiderPartHead,
    /// The silver of the pickup's rear mirror, for the cab that brings its own frame.
    TruckMirror,
    // ---- Firefighting drones (see guns-models/src/living/fire_drones.rs) ----
    /// 1.1 m industrial quadcopter airframe with four shrouded rotors, brushed motors, thermal/optical gimbal and skids.
    FireDrone,
    /// One twin-blade carbon rotor placed at each motor hub and spun each tick.
    FireDroneBlades,
    /// Glowing battery and overheat lamp collar (`Stuff::Tube`, tinted white -> amber -> blinking warning).
    FireDroneRing,
    /// Bulging 20-litre cloth water bag hung beneath a carrier drone.
    FireDroneBag,
    /// Collapsed flat cloth water bag after release.
    FireDroneBagEmpty,
    /// Smooth cylindrical segment of the 40 m light fire hose (`z = 0..1`).
    FireDroneHose,
    // ---- Aerial firefighting (see guns-models/src/living/fire_air.rs) ----
    FireBucket,
    FireLine,
    DropMark,
    WetPatch,
    Scooper,
    ScooperWings,
    ScooperGlass,
    ScooperCab,
    ScooperPanel,
    // ---- Fire engine and station (see guns-models/src/living/fire_engine.rs) ----
    FireEngine,
    FireEngineTrim,
    FireEngineGear,
    FireEngineGlass,
    FireBeaconRed,
    FireBeaconBlue,
    FireCannonBase,
    FireCannonBarrel,
    FireHose,
    FireStation,
    FireBell,
    /// The number on a racer's shed-made plate.
    DerbyPlate,
}

impl Shape {
    pub const ALL: [Shape; 329] = [
        Shape::Car, Shape::Pickup, Shape::Lorry, Shape::Bus, Shape::Tractor, Shape::Trailer,
        Shape::FuelTruck, Shape::Tug, Shape::Engine, Shape::Hopper, Shape::Tanker, Shape::Boxcar,
        Shape::Boat, Shape::FloatPlane, Shape::Goose, Shape::SnowGoose, Shape::Gull, Shape::Crow, Shape::Eagle,
        Shape::Crane, Shape::Cow, Shape::Horse, Shape::Sheep, Shape::Moose, Shape::Bear,
        Shape::Person, Shape::Washing,
        Shape::MastPiece, Shape::MastLamp, Shape::Sandbags, Shape::NettedTank, Shape::Boards, Shape::BoxTrailer, Shape::Cone, Shape::RoadBoard, Shape::Heap, Shape::SnowFence,
        Shape::OwnTug, Shape::OwnTruck, Shape::TruckGlass, Shape::TruckCab, Shape::RallyCar, Shape::RallyGlass, Shape::RallyCab, Shape::Buggy, Shape::Fastback, Shape::Estate, Shape::RoadWheel,
        Shape::HandWheel, Shape::Driver, Shape::TowBar, Shape::Chock, Shape::Barrier, Shape::Booth,
        Shape::Hangar, Shape::HangarBack, Shape::HangarLeft, Shape::HangarRight, Shape::HangarFront, Shape::HangarRoof, Shape::HangarFloor, Shape::Toolbox, Shape::Drone, Shape::Blades, Shape::Line, Shape::Needle, Shape::Skid, Shape::Stone, Shape::StageArch,
        Shape::Jumbo, Shape::Widebody, Shape::Airliner, Shape::Commuter,
        Shape::Lightplane, Shape::Cub, Shape::Glider, Shape::Rotorcraft,
        Shape::Pylon, Shape::PylonLight, Shape::TrailKiosk, Shape::FuelIsland, Shape::Explorer,
        Shape::Seiner, Shape::Launch, Shape::Freighter, Shape::HarbourTug, Shape::Barge, Shape::Hawser, Shape::Buoy, Shape::TrailWheel, Shape::ScoutSub, Shape::DeepSub, Shape::WyrmHead, Shape::WyrmBody, Shape::Reef, Shape::Stream, Shape::EchoRing, Shape::Kart, Shape::TruckFenders, Shape::Racer, Shape::TruckBed, Shape::TruckNose, Shape::RallySkins, Shape::RallyKit, Shape::GravelWheel, Shape::RallyCaliper,
        Shape::WorksBinnacle, Shape::WorksRim, Shape::WorksTrim, Shape::WorksPointer, Shape::WorksSegment, Shape::HarePanels, Shape::HareCooler, Shape::HareCorner, Shape::HareWheel,
        Shape::NorthSides, Shape::NorthGlass, Shape::NorthTrim, Shape::NorthNose, Shape::NorthTail, Shape::NorthCab, Shape::NorthWheel, Shape::KartTail,
        Shape::Saloon, Shape::SaloonTrim, Shape::SaloonGlass, Shape::SaloonWheel,
        Shape::TourSides, Shape::TourArches, Shape::TourGlass, Shape::TourTrim, Shape::TourNose, Shape::TourTail, Shape::TourCab, Shape::TourWheel, Shape::TruckInstruments,
        Shape::RaceSleeve, Shape::RaceCuff, Shape::LeftGlove, Shape::RightGlove, Shape::PickupDriver,
        Shape::HouseOuter, Shape::HouseInside, Shape::HouseDoor, Shape::HouseDrawer, Shape::HouseLamp,
        Shape::HouseSink, Shape::HouseTv, Shape::HouseSofa, Shape::HousePlaque, Shape::Dog, Shape::DogTail,
        Shape::ShopOuter, Shape::ShopInside, Shape::FishingDock, Shape::FishingRod, Shape::FishingBobber,
        Shape::Fish, Shape::WaterJet, Shape::Chevron,
        Shape::Moraine, Shape::Turret, Shape::Barrel, Shape::ScoutDrone, Shape::Marine, Shape::Lander, Shape::Bogies, Shape::TrackLinks, Shape::StageFlag, Shape::ArcTrim, Shape::JadeNose, Shape::JadeTail, Shape::JadeTrim, Shape::Odyssey, Shape::OdysseyWheel, Shape::OdysseySkywheel, Shape::OdysseyStrip, Shape::OdysseyPyramid, Shape::TruckFittings, Shape::OdysseyPit, Shape::RescueChute, Shape::RescueSeat, Shape::Drake,
        Shape::DragTree, Shape::TreeBulb, Shape::StripWall, Shape::StripLine, Shape::StripSign, Shape::StripTurn,
        Shape::TalusA, Shape::TalusB, Shape::TalusC, Shape::TalusD,
        Shape::RoughSign, Shape::TrailRock, Shape::Ruts, Shape::Ford, Shape::TimberBridge, Shape::LookoutBench,
        Shape::Plough, Shape::GritBin, Shape::PloughTrim, Shape::PloughGear, Shape::PloughGlass, Shape::Blade, Shape::Beacon, Shape::Chains, Shape::RoadSnow, Shape::SnowPost, Shape::ServiceStar, Shape::Yard, Shape::YardLit, Shape::Wagon, Shape::WagonSnow, Shape::CarSnow, Shape::PickupSnow, Shape::KartTyre, Shape::Kerb, Shape::KartSign, Shape::ParkedTandem,
        Shape::SledHull, Shape::SledTrack, Shape::SledSki, Shape::SledBars, Shape::SledCoat, Shape::SledHelmet, Shape::SledBoot, Shape::SledSleeve, Shape::SledSnow, Shape::SledDial, Shape::SledTrailer, Shape::SledBoard,
        Shape::SkiChair, Shape::SkiPair, Shape::Skier, Shape::Boarder, Shape::SkiWalk, Shape::PowderTurn,
        Shape::KartStand,
        Shape::JumpSnow, Shape::JumpEarth, Shape::JumpBoard, Shape::JumpSign,
        Shape::DerbyPickupKit, Shape::DerbyMonsterWheel, Shape::DerbySledKit, Shape::DerbyQuad, Shape::DerbyQuadBars, Shape::DerbyQuadWheel,
        Shape::DerbyKartKit, Shape::DerbyBuggyKit, Shape::DerbyRcKit, Shape::DerbyTransmitter,
        Shape::DerbyDriverBeard, Shape::DerbyDriverWelder, Shape::DerbyDriverGoggles, Shape::DerbyDriverHiVis, Shape::DerbyDriverSnowsuit, Shape::DerbyDriverGown,
        Shape::DerbyCrowdCheer, Shape::DerbyCrowdWarm, Shape::DerbyCrowdPhone,
        Shape::DerbyDroneChaser, Shape::DerbyDroneSplatter, Shape::DerbyDroneTow, Shape::DerbyDroneUmbrella,
        Shape::DerbyBarn, Shape::DerbyStartArch, Shape::DerbyTyreWall, Shape::DerbyBaleWall, Shape::DerbyFireDrum,
        Shape::DerbyLampString, Shape::DerbyCampChair, Shape::DerbySledge, Shape::DerbySoupTrailer,
        Shape::DerbyChevronBoard, Shape::DerbyTyreStack, Shape::DerbyBonfire, Shape::DerbyCrowdTrailer,
        Shape::DerbyLooseFurHat, Shape::DerbyLooseCap, Shape::DerbyLooseHubCap, Shape::DerbyLooseBumper,
        Shape::DerbyLooseDoor, Shape::DerbyLooseChair, Shape::DerbyLooseBale,
        Shape::RaiderWalker,
        Shape::RaiderHull,
        Shape::RaiderDrone,
        Shape::RaiderTower,
        Shape::RaiderCrane,
        Shape::RaiderWalkerWreck,
        Shape::RaiderHullWreck,
        Shape::RaiderDroneWreck,
        Shape::RaiderTowerWreck,
        Shape::RaiderCraneWreck,
        Shape::RaiderPartFoot,
        Shape::RaiderPartPlate,
        Shape::RaiderPartBarrel,
        Shape::RaiderPartRing,
        Shape::RaiderPartHead,
        Shape::TruckMirror,
        Shape::FireDrone,
        Shape::FireDroneBlades,
        Shape::FireDroneRing,
        Shape::FireDroneBag,
        Shape::FireDroneBagEmpty,
        Shape::FireDroneHose,
        Shape::FireBucket,
        Shape::FireLine,
        Shape::DropMark,
        Shape::WetPatch,
        Shape::Scooper,
        Shape::ScooperWings,
        Shape::ScooperGlass,
        Shape::ScooperCab,
        Shape::ScooperPanel,
        Shape::FireEngine,
        Shape::FireEngineTrim,
        Shape::FireEngineGear,
        Shape::FireEngineGlass,
        Shape::FireBeaconRed,
        Shape::FireBeaconBlue,
        Shape::FireCannonBase,
        Shape::FireCannonBarrel,
        Shape::FireHose,
        Shape::FireStation,
        Shape::FireBell,
        Shape::DerbyPlate,
    ];

    /// These shell batches reserve pose[1] for road film. Only the clear
    /// coat takes it, never the lenses, badges or windows in the same mesh.
    pub fn carries_road_film(self) -> bool {
        use Shape::*;
        matches!(self,
            OwnTruck | TruckFenders | TruckBed | TruckNose |
            FireEngine |
            RallyCar | RallyKit | RallySkins | RallyCab |
            Buggy | HarePanels | HareCooler |
            Fastback | NorthSides | NorthNose | NorthTail | NorthTrim | ArcTrim |
            Estate | TourSides | TourArches | TourNose | TourTail | TourTrim |
            JadeNose | JadeTail | JadeTrim)
    }

    pub fn is_bird(self) -> bool {
        matches!(self, Shape::Goose | Shape::SnowGoose | Shape::Gull | Shape::Crow | Shape::Eagle | Shape::Crane | Shape::Drake)
    }

    /// What a player drives and what belongs to it, which is only ever near.
    pub fn is_driven(self) -> bool {
        matches!(self, Shape::SledHull | Shape::SledTrack | Shape::SledSki | Shape::SledBars | Shape::SledCoat
            | Shape::SledHelmet | Shape::SledBoot | Shape::SledSleeve | Shape::SledSnow | Shape::SledDial | Shape::SledTrailer | Shape::SledBoard
            | Shape::Plough | Shape::GritBin | Shape::PloughTrim | Shape::PloughGear | Shape::PloughGlass
            | Shape::FireEngine | Shape::FireEngineTrim | Shape::FireEngineGear | Shape::FireEngineGlass
            | Shape::FireBeaconRed | Shape::FireBeaconBlue | Shape::FireCannonBase | Shape::FireCannonBarrel | Shape::FireHose
            | Shape::Blade | Shape::Chains | Shape::Beacon | Shape::ServiceStar
            | Shape::DerbyPickupKit | Shape::DerbyMonsterWheel | Shape::DerbySledKit | Shape::DerbyQuad | Shape::DerbyQuadBars | Shape::DerbyQuadWheel
            | Shape::DerbyKartKit | Shape::DerbyBuggyKit | Shape::DerbyRcKit | Shape::DerbyTransmitter
            | Shape::TruckMirror | Shape::DerbyPlate
            | Shape::FireBucket | Shape::FireLine | Shape::DropMark | Shape::WetPatch
            | Shape::Scooper | Shape::ScooperWings | Shape::ScooperGlass | Shape::ScooperCab | Shape::ScooperPanel)
            || (Shape::OwnTug as u16..=Shape::StageArch as u16).contains(&(self as u16))
            || (Shape::Seiner as u16..=Shape::TruckFittings as u16).contains(&(self as u16))
    }

    /// The red arctic machines, their wrecks and loose flying parts.
    pub fn is_raider(self) -> bool {
        (Shape::RaiderWalker as u16..=Shape::RaiderPartHead as u16).contains(&(self as u16))
    }

    /// Lies on the ground and is no thicker than paint.
    pub fn is_flat(self) -> bool {
        matches!(self, Shape::Line | Shape::Skid | Shape::HangarFloor | Shape::DropMark | Shape::WetPatch)
    }

    /// Whether it has headlamps, for which the fourth number of a pose is kept.
    pub fn has_lamps(self) -> bool {
        (self as u16) <= Shape::Engine as u16 || self.is_aircraft()
    }

    pub fn is_aircraft(self) -> bool {
        (Shape::Jumbo as u16..=Shape::Rotorcraft as u16).contains(&(self as u16))
            || matches!(self, Shape::FloatPlane | Shape::Scooper | Shape::ScooperWings | Shape::ScooperGlass | Shape::ScooperCab | Shape::ScooperPanel)
    }

    /// Metres from its middle to its farthest part, near enough to tell whether it can be seen.
    pub fn reach(self) -> f64 {
        match self {
            Shape::RaiderWalker | Shape::RaiderWalkerWreck => 6.0,
            Shape::RaiderHull | Shape::RaiderHullWreck => 9.5,
            Shape::RaiderDrone | Shape::RaiderDroneWreck => 3.5,
            Shape::RaiderTower | Shape::RaiderTowerWreck => 15.5,
            Shape::RaiderCrane | Shape::RaiderCraneWreck => 34.0,
            Shape::RaiderPartFoot | Shape::RaiderPartPlate | Shape::RaiderPartBarrel
            | Shape::RaiderPartRing | Shape::RaiderPartHead => 2.5,
            Shape::JumpSnow | Shape::JumpEarth => 25.,
            Shape::Ford => 16., Shape::TimberBridge => 10.,
            Shape::DeepSub => 52.0, Shape::Reef => 148.0,
            Shape::Freighter => 42.0,
            Shape::Barge => 24.0,
            Shape::HarbourTug => 12.0,
            Shape::Jumbo => 37.0,
            Shape::Widebody => 32.0,
            Shape::Pylon | Shape::PylonLight => 26.0,
            Shape::Airliner => 20.0,
            Shape::FishingDock | Shape::Lander => 16.0,
            Shape::Scooper | Shape::ScooperWings | Shape::ScooperGlass | Shape::ScooperCab | Shape::ScooperPanel => 16.5,
            Shape::FireLine => 10.5,
            Shape::DropMark => 8.0,
            Shape::WetPatch => 5.5,
            Shape::FireBucket => 3.0,
            Shape::Commuter => 14.0,
            Shape::HouseOuter | Shape::HouseInside | Shape::ShopOuter | Shape::ShopInside | Shape::DerbyBarn => 10.0,
            Shape::Glider | Shape::FuelIsland | Shape::DerbyStartArch | Shape::DerbyLampString | Shape::DerbyCrowdTrailer => 7.5,
            _ => 5.5,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Body {
    pub shape: Shape,
    /// Where its feet or wheels stand, or the middle of a bird.
    pub at: V3,
    pub turn: Quat,
    pub scale: f32,
    /// Paint, feathers or coat, in linear light.
    pub tint: [f32; 3],
    /// What its moving parts do, in radians. Birds: where the wingbeat is, how wide it is, how the wings are
    /// held between beats, and 0. Animals: where the stride is, how wide it is, and how far the head is down.
    /// People: the stride, or a waving hand when they stand, how wide it is, then how far the right and left
    /// arms are raised. HareCorner uses xyz for hub displacement in the suspension frame.
    /// Road traffic: wheel angle, driver present, negative brake pressure and lamp brightness.
    /// Other vehicles use zeroes and lamp brightness,
    /// aircraft the same, with how far the wheels are up in the second place, and 1 in the third while they fly. Washing: the flapping, and how much.
    pub pose: [f32; 4],
    /// Metres a second, so that a picture can be followed from the one before.
    pub vel: V3,
}

impl Body {
    /// Off the ground, however far: it throws no shadow at its own feet. Somebody under a canopy has a stride less than none.
    pub fn is_aloft(&self) -> bool {
        match self.shape {
            Shape::RescueChute | Shape::RescueSeat
            | Shape::DerbyDroneChaser | Shape::DerbyDroneSplatter | Shape::DerbyDroneTow | Shape::DerbyDroneUmbrella
            | Shape::FireDrone | Shape::FireDroneBlades | Shape::FireDroneRing
            | Shape::FireDroneBag | Shape::FireDroneBagEmpty | Shape::FireDroneHose
            | Shape::FireBucket | Shape::FireLine | Shape::Scooper | Shape::ScooperWings | Shape::ScooperGlass | Shape::ScooperCab | Shape::ScooperPanel => true,
            Shape::RaiderDrone => self.pose[0].abs() > 0.01 || self.pose[1].abs() > 0.01,
            Shape::Explorer => self.pose[1] < 0.0,
            shape => shape.is_bird() || shape.is_aircraft() && self.pose[2] > 0.5,
        }
    }
}

/// A soft ball of dust, smoke or spray.
#[derive(Clone, Copy, Debug)]
pub struct Puff {
    pub at: V3,
    pub radius: f32,
    /// Share of light it stops at its middle.
    pub thick: f32,
    pub color: [f32; 3],
    /// Its middle's height above the ground, below which nothing is drawn.
    pub above: f32,
    /// Decides its shape, 0..1.
    pub seed: f32,
    /// Seconds since it was raised. It boils slowly.
    pub age: f32,
    /// The compass heading it is drawn out along.
    pub lies: f32,
}

/// White water behind something that goes along the surface.
#[derive(Clone, Copy, Debug)]
pub struct Wake {
    pub at: V3,
    pub heading: f32,
    /// Metres.
    pub long: f32,
    pub strength: f32,
}

/// Live vehicle motion attached to a traffic entry in [`Picture::bodies`].
#[derive(Clone, Copy, Debug)]
pub struct TrafficMotion {
    /// Index into [`Picture::bodies`].
    pub body_index: usize,
    /// Stable vehicle seed (selects colour and body variant consistently across frames).
    pub seed: u32,
    /// Distance travelled along the route, metres (exact wheel roll = `along / tyre_radius`).
    pub along: f64,
    /// Front wheel steering angle in radians (`+` right, `-` left).
    pub steer: f32,
    /// Braking nose-dip pitch in radians (`+` nose down).
    pub pitch_dip: f32,
    /// Turn indicator (`-1` left, `0` off, `+1` right) lit ahead of bends and junctions.
    pub indicator: f32,
    /// True while actively braking (yielding, stopped in a queue, or slowing for a turn).
    pub braking: bool,
}

#[derive(Default)]
pub struct Picture {
    pub bodies: Vec<Body>,
    /// Extra motion & identity for road traffic entries in [`Picture::bodies`].
    pub traffic_motion: Vec<TrafficMotion>,
    /// Nearby traffic outside this camera, kept out of the visible instance budget.
    pub reflected: Vec<Body>,
    /// The farthest first.
    pub puffs: Vec<Puff>,
    pub wakes: Vec<Wake>,
    /// The wash of a low jet, as points along the line under it from the newest back: where on the ground,
    /// seconds since it came, and how strong it was, 0..1.
    pub wash: Vec<(V3, f32, f32)>,
}

/// The most of each in one picture.
pub const BODIES: usize = 2_048;
pub const PUFFS: usize = 3_072;
pub const WAKES: usize = 64;
pub const WASH: usize = 8;

impl Picture {
    pub fn roomy() -> Picture {
        Picture { bodies: Vec::with_capacity(BODIES), traffic_motion: Vec::with_capacity(128), reflected: Vec::new(), puffs: Vec::with_capacity(PUFFS), wakes: Vec::with_capacity(WAKES), wash: Vec::with_capacity(WASH) }
    }

    pub fn add(&mut self, body: Body) {
        if self.bodies.len() < BODIES {
            self.bodies.push(body);
        }
    }
}

/// The part of the world a camera sees.
#[derive(Clone, Copy, Debug)]
pub struct Sight {
    pub eye: V3,
    /// Inward normals of its four sides.
    sides: [V3; 4],
}

impl Sight {
    /// `tall` is the whole angle from bottom to top, and `aspect` width over height.
    pub fn new(eye: V3, att: Quat, tall: f64, aspect: f64) -> Sight {
        let ty = math::tan(tall * 0.5);
        let tx = ty * aspect;
        let (r, u, f) = (att.right(), att.up(), att.forward());
        Sight { eye, sides: [(f * tx - r).unit(), (f * tx + r).unit(), (f * ty - u).unit(), (f * ty + u).unit()] }
    }

    /// Everything there is, from one place.
    pub fn all_round(eye: V3) -> Sight {
        Sight { eye, sides: [V3::ZERO; 4] }
    }

    pub fn holds(&self, centre: V3, radius: f64) -> bool {
        self.sides.iter().all(|n| n.dot(centre - self.eye) > -radius)
    }

    /// Whether something of this size is in view and large enough to be made out.
    pub fn shows(&self, at: V3, radius: f64) -> bool {
        (at - self.eye).length_sq() < (radius * 1_500.0) * (radius * 1_500.0) && self.holds(at, radius)
    }
}

/// What a picture is taken of, and when.
#[derive(Clone, Copy)]
pub struct Moment<'a> {
    pub time: f64,
    pub sight: &'a Sight,
    pub land: &'a dyn Country,
    /// Share of drivers with their lamps on.
    pub lamps: f32,
}

#[test]
fn render_batches_follow_shape_discriminants() {
    // The renderer addresses near and far batches by twice the shape index.
    for (index, shape) in Shape::ALL.into_iter().enumerate() {
        assert_eq!(shape as usize, index, "wrong batch for {shape:?}");
    }
    assert_eq!(Shape::ALL.len(), Shape::DerbyPlate as usize + 1);
}
