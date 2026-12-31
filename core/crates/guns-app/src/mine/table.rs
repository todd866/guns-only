//! Every number of the mine game, in one table. After each comes where it is from: "design" for a figure the game was
//! drawn round, and "(invented)" for one made for play and measured on nothing. Nothing outside this file holds a number
//! of the game: a rule that wants one names it here.

const DEG: f64 = core::f64::consts::PI / 180.0;

pub mod ship {
    use super::DEG;
    /// Metres from the middle of a pod to its skin. A ball 1.5 m across (design).
    pub const ROUND: f64 = 0.75;
    /// Kilograms of a pod with somebody in it and nothing else aboard (invented).
    pub const MASS: f64 = 240.0;
    /// How much one load of ore adds, kilograms (invented).
    pub const LOAD: f64 = 240.0;
    /// Top speed ahead and back, m/s, and what the front and back thrusters give a bare pod, m/s2 (design).
    pub const AHEAD: f64 = 22.0;
    pub const AHEAD_PUSH: f64 = 40.0;
    /// The same for left, right, up and down (design).
    pub const SIDE: f64 = 16.5;
    pub const SIDE_PUSH: f64 = 30.0;
    /// How fast the nose comes up, goes right, and the right side goes down, radians a second (design: 150, 150, 180).
    pub const PITCH: f64 = 150.0 * DEG;
    pub const YAW: f64 = 150.0 * DEG;
    pub const ROLL: f64 = 180.0 * DEG;
    /// Seconds in which a turn has settled (design), and how many time constants that is: 98 in 100 of the way (invented).
    pub const SETTLE: f64 = 0.10;
    pub const SETTLED: f64 = 4.0;
    /// How much of a bump a wall gives back. It costs speed and never health (design).
    pub const BOUNCE: f64 = 0.30;
    /// How fast it backs up once a brake has been held past a standstill, m/s, and how hard it gets there, m/s2 (invented).
    pub const BACK: f64 = 5.0;
    pub const BACK_PUSH: f64 = 6.0;
    /// A full trigger held this long while the computer is holding the pod back is taken to mean that the speed is wanted
    /// (invented).
    pub const HOLD: f64 = 1.2;
    /// A trigger this far out counts as held all the way (invented).
    pub const HELD: f64 = 0.95;
}

pub mod level {
    use super::DEG;
    /// How thick the rock round a cell is taken to be. Its middle is the face, so half of it is in the cell (invented).
    pub const WALL: f64 = 1.0;
    /// How much rock is left round the edge of a doorway, metres (invented).
    pub const LIP: f64 = 1.0;
    /// The least opening a doorway may leave each way, metres (invented).
    pub const OPEN: f64 = 3.0;
    /// The most cells that should ever be in one view (design).
    pub const MOST_SEEN: usize = 7;
    /// How near the picture looks: half of the widest angle across it, degrees (invented).
    pub const HALF_VIEW: f64 = 55.0 * DEG;
}

pub mod rules {
    pub const HEALTH: f64 = 100.0;
    /// The most armour, and what a pack of it gives (invented).
    pub const ARMOUR: f64 = 100.0;
    pub const ARMOUR_PACK: f64 = 50.0;
    /// Seconds before a taken pickup is back (invented).
    pub const AGAIN: f64 = 15.0;
    /// The rivet gun: shots a second, what each takes off, how fast it goes and how long it lives (invented, but 50 m/s is design).
    pub const RIVETS: f64 = 10.0;
    pub const RIVET_HURT: f64 = 6.0;
    pub const RIVET_SPEED: f64 = 50.0;
    pub const RIVET_LIFE: f64 = 2.0;
    /// The blasting charge: one this many seconds apart, what it takes off, how fast, how long it lives, and how hard it
    /// throws the pod that threw it backwards, m/s (invented).
    pub const CHARGE_EVERY: f64 = 1.2;
    pub const CHARGE_HURT: f64 = 40.0;
    pub const CHARGE_SPEED: f64 = 18.0;
    pub const CHARGE_LIFE: f64 = 4.0;
    pub const CHARGE_KICK: f64 = 2.5;
    /// Charges aboard at the start, in a pack, and the most that fit (invented).
    pub const CHARGES: f64 = 3.0;
    pub const CHARGE_PACK: f64 = 4.0;
    pub const CHARGES_MOST: f64 = 8.0;
    /// Seconds that one who has just come back cannot be hurt, and seconds that one who was destroyed waits first
    /// (design: 1.5; the wait is invented).
    pub const SAFE: f64 = 1.5;
    pub const AWAY: f64 = 2.0;
    /// The score that wins, and seconds of play otherwise (design).
    pub const TARGET: u32 = 10;
    pub const LIMIT: f64 = 300.0;
    /// A shot starts this far in front of the pod's middle, metres (invented).
    pub const MUZZLE: f64 = 0.9;
    /// Metres a shot is noticed by: how close it has to pass to count as a hit, over and above the pod (invented).
    pub const NEAR: f64 = 0.0;
}

pub mod hands {
    use super::DEG;
    /// How fast the remote always flies ahead, m/s, and the most a shot from it is bent toward what it points at, degrees
    /// (design: both).
    pub const REMOTE_SPEED: f64 = 14.0;
    pub const BEND: f64 = 4.0 * DEG;
    /// How hard a stick has to be pushed before it counts, as a share of its travel (invented).
    pub const DEAD: f64 = 0.12;
    /// The remote turns its nose this fast, radians a second: the ring's edge is the whole of it (invented).
    pub const RING_TURN: f64 = 120.0 * DEG;
    /// Seconds the ring may be let go this soon and still be a tap, which shows the map; longer is a brake (invented).
    pub const TAP: f64 = 0.35;
    /// The help of the remote begins this many metres from a wall and is all it can do by this many (invented).
    pub const NEAR_WALL: f64 = 3.5;
    pub const OFF_WALL: f64 = 1.5;
    /// How fast the remote rolls its underside to a wall, radians a second, and how nearly underneath a wall must be to be
    /// the one it rolls to, of all that are (invented).
    pub const SETTLE_ROLL: f64 = 25.0 * DEG;
    pub const ANY_WALL: f64 = 0.25;
    /// Blend toward a cubic response curve on look sticks for finer center aim (0 = linear, 1 = pure cubic) (invented).
    pub const LOOK_EXPO: f64 = 0.45;
    /// Gentle aim-assist cone, range, slowdown factor at center, and capped pull nudge (pad/remote/touch only) (invented).
    pub const AIM_CONE: f64 = 6.0 * DEG;
    pub const AIM_RANGE: f64 = 250.0;
    pub const AIM_SLOW: f64 = 0.55;
    pub const AIM_PULL: f64 = 0.22;
}

pub mod pilot {
    use super::{DEG, Grade};
    /// Of three grades, the last is best. How far off a shot is aimed, degrees, one standard deviation; how long the pilot
    /// takes to notice somebody, seconds; how much of its top speed it uses; and how well it leads a moving pod, 0..1 (all invented).
    pub const GRADES: [Grade; 3] = [
        Grade { wide: 6.0, notices: 0.45, pace: 0.6, leads: 0.5 },
        Grade { wide: 3.0, notices: 0.25, pace: 0.8, leads: 0.8 },
        Grade { wide: 1.5, notices: 0.12, pace: 1.0, leads: 1.0 },
    ];
    /// How wide a pilot sees, degrees either side of its nose (invented).
    pub const HALF_VIEW: f64 = 60.0 * DEG;
    /// A pilot gives up on where somebody was last seen after this long, seconds (invented).
    pub const REMEMBERS: f64 = 6.0;
    /// It will not fire unless its nose is this near to the shot it wants, degrees (invented).
    pub const WILL_FIRE: f64 = 8.0 * DEG;
}

pub struct Grade {
    pub wide: f64,
    pub notices: f64,
    pub pace: f64,
    pub leads: f64,
}

/// The rock in open space, and how fast a pod may go in each kind of place within it.
pub mod space {
    /// Banked ore that commissions the orbital freight lane (design).
    pub const FREIGHT_AT: u32 = 30;
    /// Forward and upward station offsets from the mouth in metres (design).
    pub const FREIGHT_SITE: (f64,f64) = (224.,124.);
    /// Inner and outer radii and half-depth including pod clearance in metres (design).
    pub const FREIGHT_HULL: (f64,f64,f64) = (21.,34.,9.);
    /// Half-depth of the active tractor field in metres (design).
    pub const FREIGHT_CAPTURE: f64 = 7.;
    /// Axial standoff from which a loaded pod can turn into the ring (design).
    pub const FREIGHT_ALIGN: f64 = 54.;
    /// Only divert pilots to loose ore within this distance in metres (design).
    pub const SCOOP_MARKER_RANGE: f64 = 125.;
    use super::DEG;
    use super::ship::{BOUNCE, ROUND};
    /// How fast a pod may go ahead in each kind of place, m/s: a narrow passage, a haulage tunnel, a cavern and the open
    /// (design: 22, about 60, 200, 400).
    pub const PASSAGE: f64 = 22.0;
    pub const HAULAGE: f64 = 60.0;
    pub const CAVERN: f64 = 200.0;
    pub const OPEN: f64 = 400.0;
    /// How clear each of those places is, metres from the pod's middle to the nearest wall: an 8 m passage, a 50 m tunnel and a
    /// 600 m cavern, each less half the pod, then open sky.
    pub const PASSAGE_CLEAR: f64 = 4.0 - ROUND;
    pub const HAULAGE_CLEAR: f64 = 50.0 - ROUND;
    pub const CAVERN_CLEAR: f64 = 300.0 - ROUND;
    pub const OPEN_CLEAR: f64 = 1_500.0;
    /// Half of how wide the rock is each way, metres: its long axis first (design: about 3 km across, longer than wide).
    pub const AXES: [f64; 3] = [1_550.0, 1_000.0, 1_180.0];
    /// How much it weighs a cubic metre, kg (a guess for the game: the inside of such a rock is not known).
    pub const DENSE: f64 = 3_790.0;
    /// The radius of a ball with the rock's volume, metres: the cube root of its three half-axes, worked out by hand (1222.9).
    pub const BALL: f64 = 1_222.9;
    /// The pull at the surface of that ball, m/s2: Newton's constant, four thirds of pi, the density and its radius (1.30e-3: a seven-thousandth of Earth's).
    pub const PULL: f64 = 6.6743e-11 * 4.18879 * DENSE * BALL;
    /// The mouth of the tunnel and the tunnel itself, metres across (design: 50; haulage tunnels 40 to 60).
    pub const TUNNEL: f64 = 50.0;
    /// The cavern at the end of it, metres across (design: 600).
    pub const CAVERN_ACROSS: f64 = 600.0;
    /// How far a pod that touches the rock is let sink before it is pushed out again, metres (invented). It is what lets one
    /// slide along a curving wall.
    pub const SKIN: f64 = 0.03;
    /// A touch slower than this, in m/s, is a landing and not a bounce: it loses the way it had into the rock and slides
    /// (invented).
    pub const GENTLE: f64 = 6.0;

    pub const BOUNCE_SHARE: f64 = BOUNCE;
    /// Work lamps along the tunnel this many metres apart (invented).
    pub const LAMPS_EVERY: f64 = 70.0;
    /// How wide the picture looks from the pod, top to bottom, degrees (invented).
    pub const VIEW: f64 = 75.0 * DEG;
    /// How high above the ground he begins, metres, how far back from the mouth of the tunnel along the ground, how far
    /// down he looks, degrees, and how far he is from the great ship (design: 150 m; the rest invented). From up there the
    /// rock is a small world: its limb crosses the middle of the view.
    pub const BEGIN_HIGH: f64 = 420.0;
    pub const BEGIN_BACK: f64 = 260.0;
    pub const BEGIN_DOWN: f64 = 52.0 * DEG;
    pub const SHIP_OFF: f64 = 150.0;
    /// Where the great ship lies from him: so far below his level, so that it stands against the stars over the rock's limb,
    /// and which way its nose points in his own right, up and ahead. Nearly across the sun's light, so that one side of it
    /// is lit and the other is dark, and nearly across his line of sight, so that its length shows (invented).
    pub const SHIP_DOWN: f64 = 36.0 * DEG;
    pub const SHIP_NOSE: [f64; 3] = [0.86, 0.30, 0.41];
    /// Which way is over its nose, in the same three.
    pub const SHIP_OVER: [f64; 3] = [0.226, 0.455, -0.807];
    /// Where the sun is from him: so many degrees round to his right from the way he looks, level, and so many above his
    /// level (invented). Over his right shoulder: the ground is lit across the view and the ship's near side is lit.
    pub const SUN_ROUND: f64 = 102.0 * DEG;
    pub const SUN_HIGH: f64 = 19.0 * DEG;
    /// The path that flies by itself: how far off it goes to see the whole rock, and how long it stands at each place it is
    /// named for, and at the beginning (invented).
    pub const FAR_OFF: f64 = 6_600.0;
    /// How low it comes back over the ground, and how far back from the mouth of the tunnel that is, along the ground.
    pub const LOW_OVER: f64 = 70.0;
    pub const LOW_BACK: f64 = 760.0;
    /// How far out from the mouth it stops, and how far into the tunnel.
    pub const MOUTH_OFF: f64 = 110.0;
    pub const TUNNEL_AT: f64 = 400.0;
    pub const LOOK_ROUND: f64 = 4.0;
    pub const LOOK_FIRST: f64 = 2.5;
    /// How hard a hand that flies by itself pushes the sticks, and how much of the trigger it ever holds (invented).
    pub const STEADY: f64 = 2.5;
    /// The straight way is blocked once the rock is nearer than this along it, however far the next place is (invented).
    pub const BLOCKED: f64 = 120.0;
    pub const SELF_THRUST: f64 = 0.9;
    /// It counts itself arrived within this many metres, for the speed it still asks for (invented).
    pub const ARRIVE: f64 = 8.0;
}
