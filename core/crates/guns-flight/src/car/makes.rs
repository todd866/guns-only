//! One set of numbers for each vehicle. Sizes are near those of real ones; how they feel is ours.

/// Metres, kilograms, newtons, watts, seconds and radians.
#[derive(Debug, PartialEq)]
pub struct Make {
    pub name: &'static str,
    pub weight: f64,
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
    pub brakes_front: f64,
    /// The brakes, in g, and the engine with no foot on it, m/s2.
    pub brakes: f64,
    pub engine_brakes: f64,
    pub grip: f64,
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
pub static TUG: Make = Make {
    name: "THE TUG",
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
    tail_grip: 1.0,
    spins: 0.94,
    keen: 9.0,
    most_turn: 0.56,
    turns: 2.2,
    calm: 13.0,
    crabs: 0.75,
    catches: 0.2,
    slides_to: 0.5,
    blunt: 2.4,
};

/// Long, and light at the back, where most of the engine's work goes.
pub static PICKUP: Make = Make {
    name: "THE TRUCK",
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
    tail_grip: 0.94,
    spins: 0.88,
    keen: 11.0,
    most_turn: 0.62,
    turns: 2.8,
    calm: 14.0,
    crabs: 0.0,
    catches: 0.9,
    slides_to: 0.42,
    blunt: 1.1,
};
