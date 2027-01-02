//! What the simulation shows the outside world after each tick.
//!
//! Camera, HUD, renderer, sound and controller rumble read this and nothing else, so none of them
//! can invent or change a fact about the fight. Numbers that matter to flying are `f64`; numbers
//! that only move a picture or a sound are `f32`.

use crate::math::{Quat, V3, lerp};

/// Names one aircraft for the length of a sortie. Never reused.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct JetId(pub u32);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Side {
    #[default]
    Player,
    Friend,
    Bandit,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum JetKind {
    #[default]
    F15EX,
    Su27,
    Su35,
    /// The medium twin helicopter.
    Heron,
    /// The small ship it flies from. It is drawn like an aircraft, but it is a thing to land on.
    Ship,
    /// Big ones that fly in company: something that carries, something that gives fuel, and the old white
    /// jet with the dish.
    Airlifter,
    /// The first of them on its wheels with its ramp down.
    OpenAirlifter,
    Tanker,
    Radar,
    /// The small two-seat jet that people learn in.
    Swift,
    /// Two seats, a high wing, a propeller and a tail wheel. Its propeller, tyres and door are in [`Rotors`].
    Cub,
    /// Somebody in its front seat who talks with his hands. His middle is his eye.
    Signer,
    /// Something on four wheels. It is drawn with the people and the traffic, not here.
    Car,
    Gunship,
}

impl JetKind {
    /// Flown by people who sit still for ten hours.
    pub fn is_heavy(self) -> bool {
        matches!(self, JetKind::Airlifter | JetKind::OpenAirlifter | JetKind::Tanker | JetKind::Radar)
    }
}

/// Paint. On a bandit it tells the player who is flying it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Livery {
    #[default]
    Raptor,
    Regular,
    Veteran,
    Duellist,
    Ace,
    Army,
    Navy,
    School,
}

/// Moving parts, for drawing. -1..1 of full travel, or 0..1 where the part moves one way only.
/// Pairs are left then right. Positive is trailing edge down, trailing edge left for rudders, and
/// nozzle up.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Surfaces {
    /// The dedicated Viper flight retains its own instrument stack.
    pub viper_panel: bool,
    pub leading_flap: f32,
    pub flaperon: [f32; 2],
    pub aileron: [f32; 2],
    pub tail: [f32; 2],
    pub rudder: [f32; 2],
    pub nozzle: [f32; 2],
    pub brake: f32,
    pub gear: f32,
    /// Command and lock switches, when available independently of leg travel.
    pub gear_indication: Option<GearIndication>,
    /// Left and right engines failed or shut down (twin-engine aircraft).
    pub engines_out: [bool; 2],
    pub gun_door: f32,
    /// Where the pilot is looking: right and up, as shares of [`HEAD`].
    pub head: [f32; 2],
    pub rotors: Rotors,
    pub signs: Signs,
}

/// A selection changes before the doors open. During a reversal the
/// position of the wheels alone cannot tell us where the handle is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GearIndication { Up, Lowering, Down, Raising }

impl GearIndication {
    pub fn selected_down(self) -> bool {
        matches!(self, Self::Lowering | Self::Down)
    }

    pub fn in_transit(self) -> bool {
        matches!(self, Self::Lowering | Self::Raising)
    }
}

impl Surfaces {
    pub fn gear_status(&self) -> GearIndication {
        use GearIndication::*;
        self.gear_indication.unwrap_or(if self.gear <= 0.0 { Up }
            else if self.gear >= 1.0 { Down } else { Lowering })
    }
}

/// How somebody who talks with his hands holds himself, in his own axes: right, up and ahead from his eye.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Signs {
    /// On the jet he sits in: its own pilot and his seat are left out, because he brings both.
    pub apart: bool,
    /// Which hand is up, 0 left or 1 right, or neither.
    pub hand: Option<u8>,
    /// Where the wrist is, metres; which way the fingers go from it, and which way the palm faces.
    pub wrist: [f32; 3],
    pub fingers: [f32; 3],
    pub palm: [f32; 3],
    /// How far each finger is shut, the thumb first: 0 straight .. 1 in the fist.
    pub curl: [f32; 5],
    /// The thumb, radians: out to the side, and round in front of the palm.
    pub thumb: [f32; 2],
    /// How far apart the fingers are, radians between neighbours.
    pub fan: f32,
    /// Which way he looks, right and up, radians.
    pub look: [f32; 2],
}

/// The moving parts of a helicopter, for drawing. Angles in radians. All zero on anything else.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rotors {
    /// Nose optics azimuth and elevation, radians.
    pub look: [f32; 2],
    /// How far the main and tail rotors have turned, and how fast they turn, rad/s. The main rotor starts
    /// with a blade over the tail and goes anticlockwise seen from above.
    pub turn: [f32; 2],
    pub spin: [f32; 2],
    /// Upward angle common to all blades, and how far the disc leans forward and left against the mast.
    pub cone: f32,
    pub forward: f32,
    pub left: f32,
    /// Tailplane, leading edge up.
    pub tailplane: f32,
    /// How far the left, right and tail wheels are pushed up, metres, and how far they have rolled.
    pub squash: [f32; 3],
    pub rolled: f32,
    /// Left and right cabin doors, 0 shut .. 1 slid back.
    pub doors: [f32; 2],
    /// The winch's hook when it is out, body axes.
    pub hook: Option<[f32; 3]>,
    /// Someone to be winched up: where the strop round them is, body axes, on the hook or not yet.
    pub rider: Option<[f32; 3]>,
    /// Speed of the air under the rotor, m/s, for what it does to grass and water.
    pub wash: f32,
    /// Loose snow it has blown up, 0..1; where the middle of that is from the aircraft, east and north, metres; and how
    /// far the pilot is inside it, 0..1.
    pub snow: f32,
    pub snow_at: [f32; 2],
    pub snow_in: f32,
    /// It is deep and light, and hides everything: 0..1.
    pub snow_deep: f32,
    /// Stability augmentation engaged.
    pub sas: bool,
    /// Rescue hoist fitted and armed.
    pub hoist_armed: bool,
    /// Muzzle flash strength of the chin gun, 0..1.
    pub flash: f32,
}

/// What the round dials of a cockpit show that nothing else in a [`JetFrame`] says.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Dials {
    /// Angle of attack as its gauge has it: 0.6 on the approach, 1.0 at the stall.
    pub gauge: f32,
    /// Engine speeds, left and right, 1 for all of it.
    pub rpm: [f32; 2],
    /// Pounds.
    pub fuel: f32,
    /// 0 up .. 1 all the way down.
    pub flaps: f32,
    /// Both throttle levers, as [`crate::input::Controls::throttle`].
    pub levers: [f32; 2],
    /// Where the stick is, right and back, -1..1.
    pub stick: [f32; 2],
    /// How hard the wing shakes, 0..1.
    pub shake: f32,
}

/// Furthest the pilot's head turns, right and up, radians.
pub const HEAD: [f64; 2] = [1.75, 1.0];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct JetFrame {
    pub id: JetId,
    pub side: Side,
    pub kind: JetKind,
    pub livery: Livery,
    /// Metres: X east, Y up from sea level, Z north.
    pub pos: V3,
    pub vel: V3,
    pub att: Quat,
    /// Roll, pitch, yaw rates in body axes, rad/s.
    pub rates: V3,
    pub alpha: f64,
    pub beta: f64,
    /// Load felt by the pilot, head to foot.
    pub g: f64,
    pub tas: f64,
    /// Calibrated airspeed, m/s.
    pub cas: f64,
    pub mach: f64,
    /// Height above the ground or water below.
    pub agl: f64,
    /// Lever position, as [`crate::input::Controls::throttle`].
    pub throttle: f64,
    /// What the engine is giving, same scale, after its lag.
    pub power: f64,
    /// Whether the engines are running at all: 0 cold, 1 yes, and between them while they start.
    pub running: f32,
    /// Afterburner flame, 0..1.
    pub burner: f32,
    /// Cloud torn out of the air over the wing by a hard pull, 0..1.
    pub vapour: f32,
    /// Leading-edge vortex cores, 0..1.
    pub vortex: f32,
    /// Condensation trail at height, 0..1.
    pub contrail: f32,
    pub surfaces: Surfaces,
    pub dials: Dials,
    /// 1 untouched .. 0 lost.
    pub health: f64,
    /// Smoke 0..1 and fire 0..1 from battle damage.
    pub smoke: f32,
    pub fire: f32,
    pub alive: bool,
    pub ejected: bool,
    pub on_ground: bool,
    /// Share of the light outside that a roof over it keeps out, 0..1.
    pub indoors: f32,
    pub firing: bool,
    pub ammo: u32,
}

impl Default for JetFrame {
    fn default() -> Self {
        JetFrame {
            id: JetId(0),
            side: Side::Player,
            kind: JetKind::F15EX,
            livery: Livery::Raptor,
            pos: V3::ZERO,
            vel: V3::ZERO,
            att: Quat::IDENTITY,
            rates: V3::ZERO,
            alpha: 0.0,
            beta: 0.0,
            g: 1.0,
            tas: 0.0,
            cas: 0.0,
            mach: 0.0,
            agl: 0.0,
            throttle: 0.0,
            power: 0.0,
            running: 1.0,
            burner: 0.0,
            vapour: 0.0,
            vortex: 0.0,
            contrail: 0.0,
            surfaces: Surfaces::default(),
            dials: Dials::default(),
            health: 1.0,
            smoke: 0.0,
            fire: 0.0,
            alive: true,
            ejected: false,
            on_ground: false,
            indoors: 0.0,
            firing: false,
            ammo: 0,
        }
    }
}

/// A cannon round in the air.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RoundFrame {
    /// Unique for the sortie, so its streak can be followed between frames.
    pub id: u32,
    pub owner: JetId,
    pub pos: V3,
    pub vel: V3,
    pub age: f32,
    /// Only some rounds burn brightly enough to see.
    pub tracer: bool,
}

/// The gunsight's answer. Directions are unit vectors in world axes from the pilot's eye.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sight {
    /// There is a target and the numbers below describe it.
    pub ranging: bool,
    pub range: f64,
    /// Positive when getting closer, m/s.
    pub closure: f64,
    /// Where rounds fired now will be when they reach the target's range. Put the target here.
    pub pipper: V3,
    /// Where the nose would have to point for a hit: the same error seen from the other side.
    pub lead: V3,
    /// Miss distance if fired now, as an angle at the eye.
    pub error: f64,
    /// A burst now should hit.
    pub shoot: bool,
    /// 0..1, how good the solution is, for sound and rumble that rise as the player gets it right.
    pub quality: f32,
    /// Edges of the funnel, near to far: the space a fighter-sized wingspan fills along the path of
    /// the rounds.
    pub funnel: Vec<[V3; 2]>,
}

/// The most dangerous bandit, from the player's seat.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Threat {
    pub jet: Option<JetId>,
    /// 0 nothing to worry about .. 1 he is shooting and will hit.
    pub level: f32,
    /// Unit vector to him.
    pub dir: V3,
}

/// The state of the person in the seat.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PilotFrame {
    /// Colour draining from sight, 0..1.
    pub grey: f32,
    /// Vision closing in from the edges, 0..1.
    pub tunnel: f32,
    /// Negative g, 0..1.
    pub red: f32,
    /// 1 awake .. 0 unconscious.
    pub awake: f32,
    /// Seconds until stick and trigger respond again. Vision can take longer.
    pub blackout_left: f32,
    /// Effort of straining against g, 0..1: drives the breathing.
    pub strain: f32,
}

impl Default for PilotFrame {
    fn default() -> Self {
        PilotFrame { grey: 0.0, tunnel: 0.0, red: 0.0, awake: 1.0, blackout_left: 0.0, strain: 0.0 }
    }
}

/// Automatic ground-collision avoidance.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GcasFrame {
    /// Seconds until it takes over, when that is close.
    pub time_to_go: Option<f64>,
    /// It is flying the jet.
    pub flying: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Phase {
    /// Before the first input: the jet flies itself while the title shows.
    #[default]
    Title,
    /// Bandits are up.
    Fight,
    /// The sky is empty and the next group is on its way: fight on, or take the score home.
    Between,
    /// Flying home.
    Return,
    /// On the final approach.
    Landing,
    /// Wheels on the runway.
    Rollout,
    Ended,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Outcome {
    #[default]
    None,
    /// Stopped on the runway with the score banked.
    Landed,
    /// Went home or ended the sortie without landing.
    Home,
    ShotDown,
    HitGround,
    Collided,
    Ejected,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SortieFrame {
    pub phase: Phase,
    pub outcome: Outcome,
    pub wave: u32,
    pub bandits_left: u32,
    pub kills: u32,
    /// Points at risk, and points already safe.
    pub score: u32,
    pub banked: u32,
    /// In tenths: 15 means one and a half times.
    pub multiplier: u32,
    pub best: u32,
    /// Seconds since the wheels left the title screen, stopped while paused.
    pub elapsed: f64,
    /// Seconds until the next group arrives, and the direction it comes from.
    pub next_wave_in: Option<f64>,
    pub next_wave_dir: V3,
    pub rounds_fired: u32,
    pub hits: u32,
    pub fuel: f64,
}

/// Swift training card, in the units printed in the cockpit. The lesson grades against the same figures.
/// Closed pattern references are listed with the lesson in mission/closed.
pub mod swift_card {
    pub const PULL_UP_KT: f64 = 240.0;
    pub const DOWNWIND_NM: [f64; 2] = [1.1, 1.3];
    pub const MAX_BANK_DEG: f64 = 45.0;
}

/// The part of leaving a runway or coming back to it that the jet is on, in the order they are flown.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Leg {
    #[default]
    None,
    /// Standing on the runway with the power off.
    LineUp,
    Roll,
    /// Fast enough to raise the nose.
    Rotate,
    /// Off the ground, and not yet clean and clear.
    Away,
    /// On the way back to the start of the circuit.
    Home,
    /// Along the runway's line, high above it.
    Initial,
    /// The hard level turn over the runway that ends going the other way.
    Break,
    Downwind,
    /// The turn down onto the runway's line.
    Base,
    Final,
    /// On its wheels after a landing.
    RollOut,
}

/// Help for leaving a runway, the flight home and the landing.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ApproachFrame {
    pub leg: Leg,
    /// Whoever is ahead is too near to turn in behind him yet.
    pub wait: bool,
    /// On final with the wheels down.
    pub active: bool,
    pub threshold: V3,
    /// Landing direction, compass heading.
    pub heading: f64,
    /// Where the flight path should point, or zero.
    pub steer: V3,
    /// Calibrated airspeed for this leg, m/s.
    pub speed: f64,
    pub distance: f64,
    /// Right of the centreline and above the glide path, metres.
    pub lateral: f64,
    pub vertical: f64,
    /// Speed above the right approach speed, m/s.
    pub fast: f64,
    pub flare: bool,
    /// 0..100, once stopped.
    pub grade: Option<u32>,
}

impl ApproachFrame {
    /// Distance, cross-track and glide path limits in metres in the landing exercise.
    pub const FINAL_CHECK: [f64; 3] = [1_600.0, 60.0, 40.0];

    /// Fly toward the two pointers. Right and down are positive on the screen.
    /// The close-in go-around limits widen with distance beyond the check.
    pub fn pointers(&self) -> Option<[f32; 2]> {
        if !self.active || self.flare || self.distance <= 0.0 { return None; }
        let [check, across, above] = Self::FINAL_CHECK;
        let spread = (self.distance / check).max(1.0);
        Some([-self.lateral/(across*spread), self.vertical/(above*spread)].map(|v| v.clamp(-1.0,1.0) as f32))
    }
}

/// On a taxiway, following its line.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TaxiFrame {
    pub on: bool,
    /// Metres to the end of the line, and right of it.
    pub left: f64,
    pub off_line: f64,
    /// Metres to whoever is ahead, middle to middle.
    pub gap: Option<f64>,
    /// Everybody has been told to stand still.
    pub held: bool,
    /// How far the nose is down on its leg, radians, and the furthest it has been.
    pub nose_down: f64,
    pub hardest: f64,
    pub on_grass: bool,
    /// Times somebody has had to come with a tractor.
    pub pulled_out: u32,
    /// Places on the line ahead, on the ground, some metres apart. At its end they are all the same.
    pub line: [V3; 9],
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum StartStep {
    /// Nothing to do with starting: the engines have been running all along.
    #[default]
    None,
    Cold,
    /// The pilot has made the sign, and waits for it to come back.
    Signed,
    /// It has. Now he may press.
    Clear,
    Turning,
    /// It died, and every screen with it.
    Dark,
    /// Switched off, for a count of ten.
    Counting,
    Running,
}

impl StartStep {
    /// The simulated display bus comes up with the starter. A failed
    /// start drops it at once, even while the fans are coasting.
    pub fn displays_powered(self) -> bool {
        matches!(self, Self::None | Self::Turning | Self::Running)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct StartFrame {
    pub step: StartStep,
    /// 0 cold .. 1 idling.
    pub turning: f32,
    /// Share of the warning lights still lit.
    pub warnings: f32,
    pub count: u32,
    /// Times it was pressed before it was safe.
    pub refused: u32,
}

/// How it goes with the aircraft the player is to fly beside.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WingPhase {
    /// Nobody to fly with, or too far off to matter yet.
    #[default]
    Apart,
    /// Near him and not in place.
    Closing,
    /// In place and holding still.
    Settled,
    /// Gone past him.
    Overshot,
    /// He has been out of sight too long for anybody to say where he is.
    Lost,
}

/// Flying with somebody: where he is, and where the player's place beside him is.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WingFrame {
    pub lead: Option<JetId>,
    /// The place to be.
    pub place: V3,
    /// How far the player is from it: right, up and ahead, metres.
    pub off: V3,
    /// To the leader himself.
    pub distance: f64,
    /// How fast that is shrinking, m/s.
    pub closing: f64,
    pub phase: WingPhase,
    /// Seconds in place without a break.
    pub settled: f64,
    /// Seconds of being nearly so.
    pub arriving: f64,
    /// Seconds since he began his take-off or his break: the next one leaves room.
    pub since: Option<f64>,
    /// Where to point the flight path to get there and stay there.
    pub cue: V3,
    /// The cue leads round by another way, and not to the place yet.
    pub detour: bool,
    /// How fast to be closing from here, m/s, and how much more lever that needs than there is now, 0..1 of it.
    pub overtake: f64,
    pub power: f64,
    /// The player's own jet is getting out of the way by itself.
    pub avoiding: bool,
    /// Seconds since the leader broke away because the player came at him.
    pub broke: Option<f64>,
    /// Seconds since he was lost sight of, while he is.
    pub blind: Option<f64>,
    /// Going under him to his other side: 1 down and back, 2 across, 3 up. 0 is not.
    pub crossing: u8,
    /// How far help with the stick has faded: 1 all of it, 0 none.
    pub help: f32,
}

/// Something that happened, for effects, sound, rumble and the score display.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Event {
    pub tick: u64,
    pub kind: EventKind,
    /// Who it happened to, or who did it.
    pub jet: JetId,
    pub pos: V3,
    pub vel: V3,
    /// Size of the thing: 1 is ordinary.
    pub strength: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum EventKind {
    /// A round struck a jet.
    Hit,
    /// A bandit's round passed close to the player.
    NearMiss,
    /// A round struck the ground or water.
    RoundLanded,
    /// Something came off.
    PartLost,
    Exploded,
    CrashedGround,
    CrashedWater,
    Killed,
    Ejected,
    CanopyOff,
    WaveIncoming,
    WaveStarted,
    WaveCleared,
    Banked,
    NewBest,
    /// The bandit lost sight of the player, or found him again.
    LostSight,
    FoundSight,
    GcasOn,
    GcasOff,
    SonicBoom,
    GearMoved,
    Touchdown,
    Stopped,
    /// In place beside the leader, gone past him, out of place again, and nowhere to be seen.
    Joined,
    Overshot,
    Drifted,
    LostLeader,
    /// The jet got out of somebody's way by itself, and gave itself back.
    AvoidOn,
    AvoidOff,
    /// It touched another aircraft.
    Collided,
    /// The leader broke away from the player.
    BrokeAway,
    OutOfAmmo,
    LowFuel,
}

/// Everything visible after one tick.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Frame {
    /// World east and north of each broken fence, then sine and cosine of its tilt.
    pub fallen_fences: Vec<[f32;4]>,
    pub tick: u64,
    pub time: f64,
    /// Slower than 1 while the game draws a moment out. The simulation still takes whole ticks.
    pub time_scale: f64,
    pub player: JetFrame,
    /// Everyone else, wrecks included.
    pub others: Vec<JetFrame>,
    pub rounds: Vec<RoundFrame>,
    /// Nearest runway threshold and opposing aircraft for the fighter display.
    pub fighter_map: Option<[V3; 2]>,
    /// Padlocked target.
    pub target: Option<JetId>,
    pub sight: Sight,
    pub threat: Threat,
    pub pilot: PilotFrame,
    pub gcas: GcasFrame,
    pub sortie: SortieFrame,
    pub approach: ApproachFrame,
    pub wing: WingFrame,
    pub taxi: TaxiFrame,
    pub start: StartFrame,
    /// Events since the previous tick.
    pub events: Vec<Event>,
}

impl Frame {
    pub fn jet(&self, id: JetId) -> Option<&JetFrame> {
        if self.player.id == id { Some(&self.player) } else { self.others.iter().find(|j| j.id == id) }
    }
    pub fn target_jet(&self) -> Option<&JetFrame> {
        self.target.and_then(|id| self.jet(id))
    }

    /// The picture `t` of the way from `a` to `b`, for displays that do not refresh in step with
    /// the simulation. Facts and events come from `b`; only motion is blended.
    pub fn blend(a: &Frame, b: &Frame, t: f64) -> Frame {
        let mut out = b.clone();
        out.time = lerp(a.time, b.time, t);
        out.player = blend_jet(&a.player, &b.player, t);
        for (i, j) in out.others.iter_mut().enumerate() {
            // Almost always in the same order. Looking for each of ninety among ninety is worth avoiding.
            let before = a.others.get(i).filter(|p| p.id == j.id);
            if let Some(before) = before.or_else(|| a.others.iter().find(|p| p.id == j.id)) {
                *j = blend_jet(before, j, t);
            }
        }
        for r in &mut out.rounds {
            // Rounds fly straight enough within a tick to run them backwards from where they are.
            r.pos -= r.vel * ((1.0 - t) * crate::DT);
        }
        for (k, edge) in out.sight.funnel.iter_mut().enumerate() {
            if let Some(before) = a.sight.funnel.get(k) {
                *edge = [before[0].lerp(edge[0], t).unit(), before[1].lerp(edge[1], t).unit()];
            }
        }
        if a.sight.ranging && b.sight.ranging {
            out.sight.pipper = a.sight.pipper.lerp(b.sight.pipper, t).unit();
            out.sight.lead = a.sight.lead.lerp(b.sight.lead, t).unit();
        }
        out
    }
}

fn blend_jet(a: &JetFrame, b: &JetFrame, t: f64) -> JetFrame {
    if a.id != b.id {
        return *b;
    }
    let mut out = JetFrame { pos: a.pos.lerp(b.pos, t), vel: a.vel.lerp(b.vel, t), att: a.att.nlerp(b.att, t), ..*b };
    let rotors = &mut out.surfaces.rotors;
    for (turn, spin) in rotors.turn.iter_mut().zip(rotors.spin) {
        *turn -= spin * ((1.0 - t) * crate::DT) as f32;
    }
    if let (Some(hook), Some(was)) = (&mut rotors.hook, a.surfaces.rotors.hook) {
        for (h, w) in hook.iter_mut().zip(was) {
            *h = w + (*h - w) * t as f32;
        }
    }
    if let (Some(rider), Some(was)) = (&mut rotors.rider, a.surfaces.rotors.rider) {
        for (r, w) in rider.iter_mut().zip(was) {
            *r = w + (*r - w) * t as f32;
        }
    }
    out
}

impl JetKind {
    /// Compatibility spelling for the fighter simulation and existing missions.
    pub const F22: Self = Self::F15EX;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::v3;

    #[test]
    fn blend_moves_only_the_picture() {
        let mut a = Frame { tick: 10, ..Default::default() };
        let mut b = Frame { tick: 11, ..Default::default() };
        a.player.pos = v3(0.0, 100.0, 0.0);
        b.player.pos = v3(0.0, 100.0, 2.0);
        b.player.ammo = 479;
        b.others.push(JetFrame { id: JetId(3), pos: v3(9.0, 0.0, 0.0), ..Default::default() });
        let m = Frame::blend(&a, &b, 0.25);
        assert_eq!(m.player.pos, v3(0.0, 100.0, 0.5));
        assert_eq!((m.tick, m.player.ammo), (11, 479));
        // A jet that has only just appeared is drawn where it is, not dragged from nowhere.
        assert_eq!(m.others[0].pos, v3(9.0, 0.0, 0.0));
    }
}
