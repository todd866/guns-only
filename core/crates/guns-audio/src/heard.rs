//! What the game tells the synthesiser.

use crate::ear::Wearing;
use crate::place::Place;
use std::sync::atomic::{AtomicU32, Ordering};

/// Something heard once.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cue {
    // The menu.
    Move,
    Choose,
    Back,
    // The jet.
    GearUnlocked,
    GearLocked,
    /// As hard as [`Heard::firmness`] says.
    Touchdown,
    Crash,
    // Tones in the headset.
    /// Ground avoidance has taken the jet.
    FlyUp,
    GatePassed,
    GateMissed,
    Medal,
    NewBest,
    /// The jet asks for a look at something: one soft bing.
    Bing,
    // The story. A step falls on whatever floor the place has.
    Step,
    /// On metal, wherever: a ladder, or the stairs up to the old jet.
    StairStep,
    /// The bar of an outside door pushed, and the same door falling shut.
    DoorOpens,
    DoorShuts,
    Cup,
    Chair,
    BagDown,
    Buckle,
    HelmetOn,
    Visor,
    /// Latches home, the seal fills, and the world goes away.
    CanopySealed,
    /// The F-22 taxiing with a touch of power. Also heard by itself when it does that.
    Moan,
    /// Ground power comes on in the old jet.
    PowerOn,
    Toaster,
    /// A telephone on a table.
    Phone,
    /// Whoever is in the bank as the voice, over the radio.
    Voice,
    /// Somebody on the open radio draws breath, once, and says nothing yet.
    Breath,
    /// Birds put up close by: as near as [`Heard::near`] says.
    Geese,
    Cranes,
    // The game on foot in the hangar.
    /// A shot near at hand.
    Shot,
    /// A shot from across the hangar.
    ShotFar,
    /// A tick in the ear: a shot of theirs found somebody.
    GotThem,
    /// A thump: somebody's shot found them.
    GotMe,
    /// Somebody goes down.
    Fell,
    /// A gun is filled again.
    Filled,
    /// Back on their feet, with a moment in which nothing can hurt them.
    Ready,
    /// The game is decided.
    Won,
    /// The pod's hull touching rock or steel, heard only through its own skin.
    HullKnock,
    /// Mechanical clack of the rivet tool travelling through the pod's frame in vacuum.
    RivetShot,
    /// Deep low bulkhead thump from releasing a blasting charge in vacuum.
    ChargeKick,
    /// Drop in cutter load when a seam parts.
    SeamBreak,
    /// A fragment locks into this pod's hold.
    OreLatch,
    /// The local cargo gates cycle as a load leaves.
    BayRelease,
    /// A shared receipt over the crew link.
    FreightReceipt,
    /// A round passing close by the pilot without striking.
    JetPass,
    /// Attack helicopter autocannon: deep slow knock felt through the airframe.
    Cannon,
    /// Stub-wing rocket launch: tearing hiss.
    Rocket,
    /// Round or rocket striking an unmanned machine: medium steel ring.
    MetalHit,
    /// Round striking thin light drone skin: bright crisp ping.
    MetalHitLight,
    /// Round or rocket striking heavy hull, tower, or crane plate: deep iron clang.
    MetalHitHeavy,
    /// Unmanned machine destroyed: deep boom with rising combo knock (1..=4 within 4 s).
    Kill1,
    Kill2,
    Kill3,
    Kill4,
}

impl Cue {
    pub const ALL: [Cue; 57] = [
        Cue::Move,
        Cue::Choose,
        Cue::Back,
        Cue::GearUnlocked,
        Cue::GearLocked,
        Cue::Touchdown,
        Cue::Crash,
        Cue::FlyUp,
        Cue::GatePassed,
        Cue::GateMissed,
        Cue::Medal,
        Cue::NewBest,
        Cue::Bing,
        Cue::Step,
        Cue::StairStep,
        Cue::DoorOpens,
        Cue::DoorShuts,
        Cue::Cup,
        Cue::Chair,
        Cue::BagDown,
        Cue::Buckle,
        Cue::HelmetOn,
        Cue::Visor,
        Cue::CanopySealed,
        Cue::Moan,
        Cue::PowerOn,
        Cue::Toaster,
        Cue::Phone,
        Cue::Voice,
        Cue::Breath,
        Cue::Geese,
        Cue::Cranes,
        Cue::Shot,
        Cue::ShotFar,
        Cue::GotThem,
        Cue::GotMe,
        Cue::Fell,
        Cue::Filled,
        Cue::Ready,
        Cue::Won,
        Cue::HullKnock,
        Cue::RivetShot,
        Cue::ChargeKick,
        Cue::SeamBreak,
        Cue::OreLatch,
        Cue::BayRelease,
        Cue::FreightReceipt,
        Cue::JetPass,
        Cue::Cannon,
        Cue::Rocket,
        Cue::MetalHit,
        Cue::MetalHitLight,
        Cue::MetalHitHeavy,
        Cue::Kill1,
        Cue::Kill2,
        Cue::Kill3,
        Cue::Kill4,
    ];
}

const CUES: usize = Cue::ALL.len();

macro_rules! heard {
    ($($(#[$doc:meta])* $name:ident: $low:literal .. $high:literal,)*) => {
        /// Everything that can be heard at one moment. Plain numbers, so that it goes through a C interface
        /// or a browser's message port as it is.
        #[derive(Clone, Copy, Debug, PartialEq)]
        pub struct Heard {
            $($(#[$doc])* pub $name: f32,)*
            /// How often each [`Cue`] has happened. A count that goes up is a cue to play, so one missed
            /// picture loses nothing.
            pub counts: [f32; CUES],
        }

        const PLAIN: usize = [$(stringify!($name)),*].len();

        impl Default for Heard {
            // Written out, because an array of more than thirty-two has no default of its own.
            fn default() -> Heard {
                Heard { $($name: 0.0,)* counts: [0.0; CUES] }
            }
        }

        impl Heard {
            pub const SIZE: usize = PLAIN + CUES;

            pub fn to_array(&self) -> [f32; Self::SIZE] {
                let mut out = [0.0; Self::SIZE];
                out[..PLAIN].copy_from_slice(&[$(self.$name),*]);
                out[PLAIN..].copy_from_slice(&self.counts);
                out
            }

            pub fn from_array(from: &[f32; Self::SIZE]) -> Heard {
                let mut counts = [0.0; CUES];
                counts.copy_from_slice(&from[PLAIN..]);
                let [$($name),*] = *from.first_chunk().expect("the plain numbers come first");
                Heard { $($name,)* counts }
            }

            /// The same with everything inside its range, and nothing that is not a number.
            pub(crate) fn sane(&self) -> Heard {
                Heard {
                    $($name: if self.$name.is_nan() { 0.0 } else { self.$name.clamp($low, $high) },)*
                    counts: self.counts.map(|n| if n.is_finite() { n } else { 0.0 }),
                }
            }
        }
    };
}

heard! {
    /// When this was written, in seconds from any start. After a gap, old cues are dropped, not played late.
    clock: 0.0 .. 1e9,
    /// 1 while the flight goes on, 0 while it is paused.
    playing: 0.0 .. 1.0,
    /// 0..1, as a gain.
    volume: 0.0 .. 1.0,
    /// 0 in the cockpit, 1 outside.
    outside: 0.0 .. 1.0,
    /// Seen from the jet, where the listener outside is: 1 ahead, -1 behind.
    ahead: -1.0 .. 1.0,
    /// 0 idle .. 1 full power without the afterburner.
    power: 0.0 .. 1.0,
    /// Afterburner, 0..1.
    burner: 0.0 .. 1.0,
    /// Pressure of the oncoming air, pascals.
    q: 0.0 .. 150_000.0,
    mach: 0.0 .. 4.0,
    /// Angle of attack, degrees.
    alpha: -90.0 .. 90.0,
    /// How hard the jet shakes near its limit, 0..1.
    buffet: 0.0 .. 1.0,
    /// The pilot straining against load, 0..1.
    strain: 0.0 .. 1.0,
    /// The pilot's senses going, 0..1.
    faint: 0.0 .. 1.0,
    /// Wheels, 0 up .. 1 down, and 1 while they move.
    gear: 0.0 .. 1.0,
    gear_moving: 0.0 .. 1.0,
    brake: 0.0 .. 1.0,
    /// Speed of the wheels over the runway, m/s. 0 in the air.
    rolling: 0.0 .. 200.0,
    /// 0 once the jet is wrecked.
    alive: 0.0 .. 1.0,
    /// How hard it last touched down: 1 is firm.
    firmness: 0.0 .. 3.0,

    /// Metres from the jet to a listener outside. 0 is a camera flying along with it.
    far: 0.0 .. 20_000.0,
    /// How high the jet is above the ground a listener stands on, metres. 0 if he does not stand on any.
    up: 0.0 .. 10_000.0,
    /// The engines: 0 turning .. 1 stopped.
    stopped: 0.0 .. 1.0,
    /// The small turbine that starts them, 0..1.
    apu: 0.0 .. 1.0,
    /// The canopy: 0 down and sealed .. 1 up.
    open: 0.0 .. 1.0,
    /// Which [`Place`] this is, and what the listener has on his head: a [`Wearing`].
    place: 0.0 .. 12.0,
    wearing: 0.0 .. 4.0,
    /// How lively the people in the room are, 0..1. A far room on a slow link follows later.
    stir: 0.0 .. 1.0,
    /// Power in the old jet, 0..1.
    mains: 0.0 .. 1.0,
    /// What is flown: 0 the jet, 1 the helicopter, 2 the small aeroplane: see [`crate::prop`].
    craft: 0.0 .. 2.0,
    /// The rotor's speed against its proper one, and what it carries against the helicopter's weight.
    rotor: 0.0 .. 1.3,
    lift: 0.0 .. 3.0,
    /// How hard the blades run into their own wake, 0..1: the slap.
    slap: 0.0 .. 1.0,
    /// How much of the rotor is stalled or choking, 0..1: the shake.
    stall: 0.0 .. 1.0,
    torque: 0.0 .. 1.5,
    /// How far the rotor has left its engines and is turned by the air alone, 0..1: then its gears sing.
    free: 0.0 .. 1.0,
    /// The winch running, and water round the hull, 0..1.
    winch: 0.0 .. 1.0,
    afloat: 0.0 .. 1.0,
    /// How near the birds of the last cue were, and how near a ship is, 0 out of earshot .. 1 beside it.
    near: 0.0 .. 1.0,
    ship: 0.0 .. 1.0,
    /// A great many jets going over, from 0, not yet, to 1, all at once.
    many: 0.0 .. 1.0,
    /// The anthem, in seconds of its recording: see [`crate::anthem`]. How much there is of the crowd it is sung to,
    /// 0 for none; where it is heard, 0 over an open radio .. 1 standing in front of her; and how near two jets are
    /// on top of whoever stands there, 0..1.
    song: 0.0 .. 106.0,
    crowd: 0.0 .. 1.0,
    stand: 0.0 .. 1.0,
    over: 0.0 .. 1.0,
    /// Somebody is sending on the radio, and how well he comes in; and one's own switch.
    radio: 0.0 .. 1.0,
    key: 0.0 .. 1.0,
    /// Something on four wheels: its engine's turns a second, 0 for none, how hard it works, and how much of a diesel it is;
    /// how much the listener is shut in with it; how much the tyres slide, and how loose the ground under them is; and a horn.
    revs: 0.0 .. 120.0,
    work: 0.0 .. 1.0,
    diesel: 0.0 .. 1.0,
    shut: 0.0 .. 1.0,
    skid: 0.0 .. 1.0,
    loose: 0.0 .. 1.0,
    horn: 0.0 .. 1.0,
    /// A radio in there: 0 for none, 1 for a station with nobody talking, 2 for between two of them.
    dial: 0.0 .. 2.0,
    /// Four small propellers: how fast they turn, against their fastest, and how far they are from turning alike; how fast
    /// it goes through the air, and how much of a roof there is over it to send it all back.
    whirr: 0.0 .. 1.0,
    uneven: 0.0 .. 1.0,
    rush: 0.0 .. 1.0,
    roof: 0.0 .. 1.0,
    /// Metres above the ground under a passing jet. Zero when there is no reflection.
    clearance: 0.0 .. 10000.0,
    /// How sharply the ground falls away on both sides along the flight path.
    ridge: 0.0 .. 1.0,
    /// Rising ground and trees across the flight path.
    bank_left: 0.0 .. 1.0,
    bank_right: 0.0 .. 1.0,
    // Independent resort voices, including simultaneous riders.
    snow_wind: 0.0 .. 1.0,
    snow_skis: 0.0 .. 1.0,
    snow_board: 0.0 .. 1.0,
    snow_powder: 0.0 .. 1.0,
    snow_wing: 0.0 .. 1.0,
    snow_landing: 0.0 .. 1.0,
    snow_sled: 0.0 .. 1.0,
    snow_tracks: 0.0 .. 1.0,
    snow_tiller: 0.0 .. 1.0,
    snow_rotor: 0.0 .. 1.0,
    snow_cable: 0.0 .. 1.0,
    // Ramp to the tower centre, then hold through the trailing rollers.
    snow_sheaves: 0.0 .. 1.0,
    /// Electrical load at the cutter and tension in the magnetic scoop.
    cutter: 0.0 .. 1.0,
    tractor: 0.0 .. 1.0,
    /// Physical piston-engine state from the vehicle's real physics (appended last so earlier indices stay fixed):
    /// signed load (-1 full overrun .. 0 idle .. 1 full pull), active gear (0 neutral, 1..6 forward), and engine kind
    /// (0 default, 1 pickup V8, 2/3 electric, 4..5 plug-in with clutch engagement).
    motor_load: -1.0 .. 1.0,
    motor_gear: 0.0 .. 8.0,
    motor_kind: 0.0 .. 8.0,
    // Local riders, panned before the game hands the mix to the audio thread.
    nearby_ski_l: 0.0 .. 1.0,
    nearby_ski_r: 0.0 .. 1.0,
    nearby_board_l: 0.0 .. 1.0,
    nearby_board_r: 0.0 .. 1.0,
    nearby_wing_l: 0.0 .. 1.0,
    nearby_wing_r: 0.0 .. 1.0,
    nearby_hit_l: 0.0 .. 1.0,
    nearby_hit_r: 0.0 .. 1.0,
    ski_skid: 0.0 .. 1.0,
    board_skid: 0.0 .. 1.0,
    snow_grind: 0.0 .. 1.0,
    snow_crowd: 0.0 .. 1.0,
    // Flow at the canopy, then brake travel and local losses of tension.
    wing_flow: 0.0 .. 1.0,
    wing_brake_l: 0.0 .. 1.0,
    wing_brake_r: 0.0 .. 1.0,
    wing_luff_l: 0.0 .. 1.0,
    wing_luff_r: 0.0 .. 1.0,
    pass_side: -1.0 .. 1.0,
    pass_gain: 0.0 .. 1.0,
    /// Fire engine siren, station alarm bell, pressurized water jet, and nearby fire roar/crackle.
    fire_siren: 0.0 .. 1.0,
    fire_bell: 0.0 .. 1.0,
    fire_water: 0.0 .. 1.0,
    fire_roar: 0.0 .. 1.0,
}

impl Heard {
    pub fn set_place(&mut self, place: Place) {
        self.place = place as u32 as f32;
    }
    pub fn place(&self) -> Place {
        Place::ALL.get(self.place as usize).copied().unwrap_or_default()
    }
    pub fn wear(&mut self, wearing: Wearing) {
        self.wearing = wearing as u32 as f32;
    }
    pub fn wearing(&self) -> Wearing {
        Wearing::ALL.get(self.wearing as usize).copied().unwrap_or_default()
    }
}

impl Heard {
    pub fn cue(&mut self, cue: Cue) {
        // Far below where an f32 stops counting in ones.
        let n = &mut self.counts[cue as usize];
        *n = (*n + 1.0) % 65_536.0;
    }
}

/// The latest [`Heard`], written by the game and read by the audio thread, with neither ever waiting. A
/// reader may catch half of an update: every number stands by itself, and each is smoothed.
#[derive(Debug)]
pub struct Board([AtomicU32; Heard::SIZE]);

impl Default for Board {
    fn default() -> Board {
        Board(std::array::from_fn(|_| AtomicU32::new(0)))
    }
}

impl Board {
    pub fn write(&self, heard: &Heard) {
        // The counts come last, so whoever sees a new one also sees what goes with it.
        for (to, from) in self.0.iter().zip(heard.to_array()) {
            to.store(from.to_bits(), Ordering::Release);
        }
    }

    pub fn read(&self) -> Heard {
        let mut out = [0.0; Heard::SIZE];
        for (to, from) in out.iter_mut().zip(&self.0).rev() {
            *to = f32::from_bits(from.load(Ordering::Acquire));
        }
        Heard::from_array(&out)
    }
}

impl Heard {
    pub const ARC: f32 = 2.;
    pub const FLUX: f32 = 3.;
    /// Add the combustion shaft's continuous engagement in [0,1].
    pub const JADE: f32 = 4.;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_written_is_read() {
        let mut heard = Heard { clock: 3.0, firmness: 0.5, gear: 1.0, ..Default::default() };
        heard.cue(Cue::NewBest);
        heard.cue(Cue::Move);
        heard.cue(Cue::Move);
        let board = Board::default();
        assert_eq!(board.read(), Heard::default());
        board.write(&heard);
        assert_eq!(board.read(), heard);
        assert_eq!(heard.counts[Cue::Move as usize], 2.0);
        assert!(Place::ALL.iter().enumerate().all(|(i, p)| *p as usize == i));
        assert!(Wearing::ALL.iter().enumerate().all(|(i, w)| *w as usize == i));
        assert!(Cue::ALL.iter().enumerate().all(|(i, c)| *c as usize == i));
    }
}
