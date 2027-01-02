//! One set of numbers for each vehicle. Sizes are near those of real ones; how they feel is ours.

/// Metres, kilograms, newtons, watts, seconds and radians.
#[derive(Debug, PartialEq)]
pub struct Make {
    pub name: &'static str,
    pub weight: f64,
    /// Two belts driven independently instead of steering knuckles.
    pub tracked: bool,
    /// Height of the centre of weight over the road, more or less.
    pub high: f64,
    /// From there to the axles.
    pub front: f64,
    pub back: f64,
    pub track: f64,
    pub radius: f64,
    /// Outside: across, and from the middle to the bumpers.
    pub wide: f64,
    pub nose: f64,
    pub tail: f64,
    /// The springs: how long they are, how strong, and what slows them.
    pub reach: f64,
    pub spring: f64,
    pub damper: f64,
    /// Fraction of high-speed damping bypassed by the compression and rebound valves.
    pub relief: [f64; 2],
    /// Share of the lean that a bar between the wheels takes away.
    pub stiff: f64,
    /// How hard it is to turn about each of its axes, as square metres: nodding, turning, leaning.
    pub lazy: [f64; 3],
    pub pull: f64,
    pub power: f64,
    pub top_speed: f64,
    pub back_speed: f64,
    /// Share of the engine at the front wheels, and of the brakes.
    pub drives_front: f64,
    /// Fraction of each half-shaft's drive available to the other on gravel.
    pub locking: [f64; 2],
    pub brakes_front: f64,
    /// The brakes, in g, and the engine with no foot on it, m/s2.
    pub brakes: f64,
    pub engine_brakes: f64,
    pub grip: f64,
    /// How much more of it there is on what is loose, where a tyre with teeth digs in.
    pub digs: f64,
    /// Of the back wheels against the front ones, and the most of it that a spinning wheel can push forward with.
    pub tail_grip: f64,
    pub spins: f64,
    /// How soon a tyre bites: a big number is a few degrees.
    pub keen: f64,
    pub most_turn: f64,
    /// How fast the wheels go over.
    pub turns: f64,
    /// Speed at which half as much of the lock is used, m/s.
    pub calm: f64,
    /// How much the back wheels turn the other way.
    pub crabs: f64,
    /// How much of a slide the front wheels follow by themselves.
    pub catches: f64,
    /// The same while the handbrake is on, which is there to begin a slide.
    pub held: f64,
    /// The furthest that a slide goes before it is held, radians.
    pub slides_to: f64,
    /// Square metres of flat plate that the air sees.
    pub blunt: f64,
}

impl Make {
    /// Height of the top of the springs over the road when it stands still.
    pub fn hangs(&self) -> f64 {
        self.radius + self.reach - self.weight * guns_core::math::G0 / 4.0 / self.spring
    }
}

/// Low, wide and very heavy, with all four wheels turning.
/// Every make, for whoever wants their names.
pub static ALL: [&Make; 13] = [&TUG, &PICKUP, &RALLY, &TOURER, &BUGGY, &COUPE, &ARC, &FLUX, &JADE, &KART, &CAIRN, &ODYSSEY, &MORAINE];

pub static TUG: Make = Make {
    locking: [0.;2],
    relief: [0.; 2],
    name: "THE TUG",
    tracked: false,
    weight: 6_800.0,
    high: 0.62,
    front: 1.05,
    back: 1.05,
    track: 1.62,
    radius: 0.42,
    wide: 2.05,
    nose: 1.95,
    tail: 1.95,
    reach: 0.26,
    spring: 190_000.0,
    damper: 15_000.0,
    stiff: 0.25,
    lazy: [1.1, 1.5, 0.75],
    pull: 34_000.0,
    power: 95_000.0,
    top_speed: 11.5,
    back_speed: 6.0,
    drives_front: 0.42,
    brakes_front: 0.55,
    brakes: 0.75,
    engine_brakes: 0.9,
    grip: 0.88,
    digs: 1.0,
    tail_grip: 1.0,
    spins: 0.94,
    keen: 9.0,
    most_turn: 0.56,
    turns: 2.2,
    calm: 13.0,
    crabs: 0.75,
    catches: 0.2,
    held: 0.2,
    slides_to: 0.5,
    blunt: 2.4,
};

/// Long, and light at the back, where most of the engine's work goes.
pub static PICKUP: Make = Make {
    locking: [0.;2],
    relief: [0.; 2],
    name: "THE TRUCK",
    tracked: false,
    weight: 2_250.0,
    high: 0.74,
    front: 1.62,
    back: 1.98,
    track: 1.70,
    radius: 0.40,
    wide: 2.0,
    nose: 2.66,
    tail: 3.10,
    reach: 0.36,
    spring: 36_000.0,
    damper: 2_700.0,
    stiff: 0.12,
    lazy: [2.1, 2.5, 0.60],
    pull: 11_500.0,
    power: 190_000.0,
    top_speed: 44.0,
    back_speed: 9.0,
    drives_front: 0.0,
    brakes_front: 0.62,
    brakes: 0.95,
    engine_brakes: 1.1,
    grip: 0.95,
    digs: 1.0,
    tail_grip: 0.94,
    spins: 0.88,
    keen: 11.0,
    most_turn: 0.62,
    turns: 2.8,
    calm: 14.0,
    crabs: 0.0,
    catches: 0.9,
    held: 0.9,
    slides_to: 0.42,
    blunt: 1.1,
};

/// Small, light and strong, with all four wheels driven, long springs, and tyres for loose roads. Nobody makes it.
pub static RALLY: Make = Make {
    locking: [0.20,0.32],
    relief: [0.67, 0.80],
    name: "THE RALLY CAR",
    tracked: false,
    weight: 1_330.0,
    high: 0.50,
    front: 1.20,
    back: 1.34,
    track: 1.58,
    radius: 0.33,
    wide: 1.80,
    nose: 2.02,
    tail: 1.98,
    reach: 0.34,
    spring: 34_000.0,
    damper: 3_300.0,
    stiff: 0.10,
    lazy: [1.4, 1.5, 0.45],
    pull: 10_800.0,
    power: 205_000.0,
    top_speed: 52.0,
    back_speed: 9.0,
    drives_front: 0.44,
    brakes_front: 0.58,
    brakes: 1.05,
    engine_brakes: 1.5,
    grip: 1.0,
    digs: 1.24,
    tail_grip: 0.96,
    spins: 0.88,
    keen: 7.5,
    most_turn: 0.60,
    turns: 4.2,
    calm: 21.0,
    crabs: 0.0,
    catches: 0.75,
    held: 0.15,
    slides_to: 0.70,
    blunt: 0.95,
};

/// Planted all-wheel-drive Alaskan highway tourer: compliant long-travel springs, calm steering at cruise,
/// and composed grip on both wet coast asphalt and gravel turnouts. Ours; no real make. (invented)
pub static TOURER: Make = Make {
    locking: [0.;2],
    relief: [0.; 2],
    name: "TURNAGAIN TOURER",
    tracked: false,
    weight: 1_680.0,
    high: 0.56,
    front: 1.36,
    back: 1.44,
    track: 1.62,
    radius: 0.35,
    wide: 1.86,
    nose: 2.20,
    tail: 2.22,
    reach: 0.32,
    spring: 30_000.0,
    damper: 3_150.0,
    stiff: 0.18,
    lazy: [1.75, 1.95, 0.52],
    pull: 9_600.0,
    power: 195_000.0,
    top_speed: 50.0,
    back_speed: 9.0,
    drives_front: 0.45,
    brakes_front: 0.62,
    brakes: 1.02,
    engine_brakes: 1.25,
    grip: 1.02,
    digs: 1.14,
    tail_grip: 0.99,
    spins: 0.90,
    keen: 9.2,
    most_turn: 0.58,
    turns: 3.4,
    calm: 19.0,
    crabs: 0.0,
    catches: 0.85,
    held: 0.45,
    slides_to: 0.48,
    blunt: 0.86,
};

/// Short, wide and light. Long wheel travel and low gearing for rough ground.
pub static BUGGY: Make = Make {
    locking: [0.24,0.36],
    relief: [0.50, 0.80],
    name: "FJORD JACKRABBIT",
    weight: 940.0, high: 0.56, front: 1.18, back: 1.26, track: 1.74, radius: 0.40,
    nose: 1.80, tail: 1.76, reach: 0.42, spring: 24_000.0, damper: 2_500.0,
    pull: 7_800.0, power: 132_000.0, top_speed: 41.0, drives_front: 0.41,
    grip: 0.92, digs: 1.58, most_turn: 0.66, calm: 17.0, tail_grip: 1.0,
    ..RALLY
};

/// Long wheelbase, road rubber and all the torque through the rear axle.
pub static COUPE: Make = Make {
    name: "NORTHLINE V8",
    weight: 1_640.0, high: 0.46, front: 1.39, back: 1.35, track: 1.56, radius: 0.34,
    wide: 1.85, nose: 2.32, tail: 2.27, reach: 0.23, spring: 46_000.0, damper: 4_300.0,
    pull: 10_600.0, power: 286_000.0, top_speed: 66.0, drives_front: 0.0,
    grip: 1.12, digs: 0.86, most_turn: 0.56, calm: 18.5, tail_grip: 0.97,
    ..TOURER
};

/// Twin motor fastback. Mass sits low between the axles.
pub static ARC: Make = Make {
    name: "NORTHLINE ARC EV", weight: 1_930., high: 0.395,
    spring: 54_000., damper: 4_950., drives_front: 0.37, locking: [0.25,0.42],
    pull: 18_900., power: 418_000., top_speed: 71., engine_brakes: 2.05,
    tail_grip: 1., ..COUPE
};

/// Sealed reduction drives and long travel, optimised for climbs.
pub static FLUX: Make = Make {
    name: "FJORD FLUX EV", weight: 1_122., high: 0.48,
    spring: 28_500., damper: 2_920., drives_front: 0.46, locking: [0.36,0.48],
    pull: 11_800., power: 192_000., top_speed: 45., engine_brakes: 2.55,
    ..BUGGY
};

/// Performance plug-in estate. The combustion unit supplies 265 kW
/// of the combined rating once its clutch is fully engaged.
pub static JADE: Make = Make {
    name: "LINHAI JADE PHEV", weight: 2_218., high: 0.475,
    spring: 43_000., damper: 4_230., drives_front: 0.44, locking: [0.21,0.38],
    pull: 22_400., power: 545_000., top_speed: 69., engine_brakes: 1.85,
    grip: 1.10, blunt: 0.78, ..TOURER
};

/// Short, rear-driven, single speed. A little travel helps over the seams of the coast road.
pub static KART: Make = Make {
    locking: [0.;2],
    relief: [0.; 2],
    name: "TIDELINE 125",
    weight: 174.0, blunt: 0.53, high: 0.235, front: 0.61, back: 0.46, track: 1.03, radius: 0.15,
    wide: 1.18, nose: 0.98, tail: 0.74, reach: 0.105, spring: 13_500.0, damper: 945.0,
    pull: 1_450.0, power: 16_800.0, top_speed: 27.5, back_speed: 3.5, drives_front: 0.0,
    grip: 1.16, digs: 0.72, most_turn: 0.49, turns: 5.4, calm: 10.0, tail_grip: 1.0,
    ..RALLY
};

/// Fictional four-wheel troop carrier, low geared with a long suspension stroke.
pub static CAIRN: Make = Make {
    locking: [0.;2],
    relief: [0.; 2],
    name: "CAIRN APC",
    tracked: false,
    weight: 8_400., high: 0.94, front: 1.46, back: 1.54, track: 2.04, radius: 0.51,
    wide: 2.48, nose: 2.46, tail: 2.66, reach: 0.44,
    spring: 144_000., damper: 17_200., stiff: 0.28, lazy: [1.78, 2.18, 0.91],
    pull: 35_800., power: 252_000., top_speed: 28., back_speed: 7.,
    drives_front: 0.46, brakes_front: 0.59, brakes: 0.80, engine_brakes: 1.05,
    grip: 0.9, digs: 1.30, tail_grip: 1., spins: 0.92, keen: 7.6,
    most_turn: 0.55, turns: 1.65, calm: 15., crabs: 0., catches: 0.52, held: 0.22,
    slides_to: 0.52, blunt: 3.6,
};

/// RC Odyssey, twice the browser dimensions for readable mixed-scale play.
/// Keep the original acceleration, steering lock, top speed and spring frequency.
pub static ODYSSEY: Make = Make {
    name: "RC ODYSSEY", weight: 14.4, high: 0.148, blunt: 0.038,
    front: 0.28, back: 0.28, track: 0.46, radius: 0.116,
    wide: 0.58, nose: 0.46, tail: 0.43, reach: 0.10, spring: 3600., damper: 96.,
    lazy: [0.075,0.091,0.046], pull: 208., power: 2912., top_speed: 14., back_speed: 5.,
    drives_front: 0.5, brakes: 1.70, engine_brakes: 1.2, grip: 1.60, tail_grip: 0.95,
    most_turn: 0.5, turns: 5., calm: 8., digs: 1.14,
    ..BUGGY
};

/// A fictional training tank. Four support patches represent the front
/// and rear bogie groups on each track. Steering demand is a yaw rate.
pub static MORAINE: Make = Make {
    locking: [0.;2],
    relief: [0.; 2],
    name: "MORAINE TANK", tracked: true,
    weight: 34_000., high: 1.02, front: 1.78, back: 1.78, track: 2.66, radius: 0.37,
    wide: 3.32, nose: 3.32, tail: 3.22, reach: 0.43,
    spring: 546_000., damper: 77_000., stiff: 0.34, lazy: [3.18, 3.98, 1.44],
    pull: 154_000., power: 660_000., top_speed: 18., back_speed: 6.5,
    drives_front: 0.5, brakes_front: 0.5, brakes: 0.78, engine_brakes: 1.45,
    grip: 0.89, digs: 1.36, tail_grip: 1., spins: 0.92, keen: 7.,
    most_turn: 0.88, turns: 1.7, calm: 11., crabs: 0., catches: 0., held: 0.,
    slides_to: 1., blunt: 5.2,
};

/// Four driven wheels, low gearing and room for the mouldboard ahead of the cab.
pub static PLOUGH: Make = Make {
    name: "SNOW PLOUGH", weight: 11_000., power: 200_000., pull: 46_000., top_speed: 80./3.6,
    front: 1.65, back: 1.95, high: 1.16, track: 1.96, radius: 0.53, wide: 2.5, nose: 4.18, tail: 3.2,
    lazy: [3.2,3.8,1.12], spring: 185_000., damper: 21_000., turns: 1.24, drives_front: 0.5,
    ..CAIRN
};

/// Three-axle Alaskan fire engine: 12 tonnes empty, 21 tonnes full (via extra_mass), tall, heavy to stop.
pub static FIRE_ENGINE: Make = Make {
    name: "FIRE ENGINE", weight: 12_000., power: 330_000., pull: 68_000., top_speed: 28.0, back_speed: 7.0,
    front: 2.45, back: 2.025, high: 1.28, track: 2.06, radius: 0.54, wide: 2.55, nose: 3.65, tail: 4.95,
    reach: 0.44, spring: 220_000., damper: 26_000., stiff: 0.24, lazy: [6.8, 7.6, 1.85],
    drives_front: 0.30, brakes_front: 0.48, brakes: 0.55, engine_brakes: 0.95,
    grip: 0.88, digs: 1.25, tail_grip: 1.0, spins: 0.90, keen: 7.2,
    most_turn: 0.54, turns: 1.35, calm: 14.0, crabs: 0.0, catches: 0.55, held: 0.22,
    slides_to: 0.48, blunt: 5.8,
    ..CAIRN
};

/// Rear contact pair samples the two edges of one belt. The front pair are skis.
pub static SNOWMOBILE: Make = Make {
    name:"Snowmobile", weight:310., tracked:false, high:0.49, front:0.94, back:0.68,
    track:0.92, radius:0.16, wide:1.13, nose:1.64, tail:1.55,
    reach:0.33, spring:8900., damper:1130., relief:[0.36,0.22], stiff:0.69, lazy:[0.65,0.73,0.31],
    pull:3300., power:89000., top_speed:36., back_speed:6., drives_front:0., locking:[0.,0.8],
    brakes_front:0.25, brakes:0.86, engine_brakes:1.2, grip:1., digs:1., tail_grip:1.12, spins:0.87,
    keen:10., most_turn:0.57, turns:2.7, calm:6.8, crabs:0., catches:0.83, held:0.4,
    slides_to:0.34, blunt:0.83,
};
