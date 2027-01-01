//! The dogfight itself: one aircraft against another with the gun, one after another. The parts are beside it, each of use on
//! its own: [`super::gun`], [`super::hurt`], [`super::foe`] and [`super::smoke`]. This puts them together as the game's standard
//! mode.
//!
//! A fight begins head on, already close, and is on at the pass. He goes down, and after a moment to see it the next one comes, a
//! little better. The player goes down, and the run is over: AGAIN is lit. Whoever has had enough flies away, and nothing ends:
//! the other one breaks off with a word on the radio and comes back when he is turned towards. The most anybody has brought
//! down in a run is kept.
//!
//! With nobody to fight the gun is still in the jet: [`Fight::step`] moves every round there is, whoever fired it.

use crate::career::Career;
use crate::dogfight::foe::{ACE, Foe, Sort, Step, Terms};
use crate::dogfight::gun::{self, Aim, Guns, Help, M61, Shooter, Struck, Trigger};
use crate::dogfight::hurt::{self, Blow, Hurt, Part};
use crate::dogfight::smoke::Smoke;
use crate::duel::Sight;
use crate::flight::Flight;
use crate::land::Land;
use crate::mission::rejoin::LEADER;
use crate::mission::words::Line;
use crate::wing::{Body, Friend, Person, Wing};
use guns_core::math::cos;
use guns_core::units::{FT, deg};
use guns_core::{DT, Frame, JetFrame, JetKind, Livery, Quat, V3};

/// What is kept is the most brought down in a run, under this name.
pub const KEPT: &str = "dogfight";

/// How he gets better: each fight that is won brings the next. Three sorts of flying, each a little better the next time round.
pub const LADDER: [Step; 9] = [
    Step { sort: Sort::Turn, skill: 0 },
    Step { sort: Sort::Run, skill: 0 },
    Step { sort: Sort::Roll, skill: 0 },
    Step { sort: Sort::Turn, skill: 1 },
    Step { sort: Sort::Run, skill: 1 },
    Step { sort: Sort::Roll, skill: 1 },
    Step { sort: Sort::Turn, skill: 2 },
    Step { sort: Sort::Run, skill: 2 },
    Step { sort: Sort::Roll, skill: 2 },
];
const LIVERIES: [Livery; 4] = [Livery::Regular, Livery::Veteran, Livery::Duellist, Livery::Ace];

/// Who comes after so many brought down.
pub fn next_one(won: usize) -> Step {
    LADDER.get(won).copied().unwrap_or(Step { sort: Sort::ALL[won % Sort::ALL.len()], skill: ACE })
}

/// How far ahead he begins, head on, and how far to the left, so that they pass left to left: metres.
const AHEAD: f64 = 1_800.0;
const ASIDE: f64 = 400.0;

/// He keeps this much over the ground: the floor of a training fight. The player may go where he likes.
pub const FLOOR: f64 = 5_000.0 * FT;
/// Further apart than this is out of the fight, for this long. Metres and seconds.
pub const AWAY: (f64, f64) = (6_000.0, 10.0);
/// A moment to see what became of him, and of the player, seconds.
const SEEN: (f64, f64) = (2.2, 2.8);
/// The pass has happened by this many seconds into a fight, whatever anybody does.
const MERGE: f64 = 14.0;
/// He is found again by a nose this near him and closing, for this long, or by coming this near: degrees, seconds and metres.
const FOUND: (f64, f64, f64) = (30.0, 1.5, 2_500.0);

/// A hint stays at least this long, seconds.
const STAYS: f64 = 1.2;

/// How a run is going.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Phase {
    /// Nobody to fight. The gun is in the jet all the same.
    #[default]
    Free,
    /// Head on and closing. Nobody fires before the pass.
    Merge,
    /// The fight is on.
    Fight,
    /// He is down, and the next one is on his way.
    Won,
    /// The player is down, and the run is over.
    Lost,
    /// The player has had enough, and flies on. He is about, and comes back when he is turned towards.
    Left,
}

impl Phase {
    /// The fight can still be won or lost.
    pub fn is_on(self) -> bool {
        matches!(self, Phase::Merge | Phase::Fight)
    }

    /// The pilot still has the aircraft during the short wait for the next opponent.
    pub fn combat_controls(self) -> bool {
        self.is_on() || self == Phase::Won
    }

    /// Keep the pilot's view through the result and the next merge.
    pub fn combat_view(self) -> bool {
        self.combat_controls() || self == Phase::Lost
    }

    /// Somebody is flown against, whoever is winning.
    pub fn has_him(self) -> bool {
        !matches!(self, Phase::Free)
    }
}

/// Why the run ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    /// Rounds brought the player's jet down.
    Shot,
    /// It met the ground.
    Ground,
    /// The two of them met in the air.
    Collided,
}

/// One thing worth saying: four words at most, and only about what is happening.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Hint {
    #[default]
    None,
    Merge,
    Hit,
    Firing,
    Behind,
    Running,
    Rolling,
    Burning,
    Wounded,
    Far,
    Fast,
    Slow,
    Empty,
    /// The sight is closing in from the edges: ease the pull.
    Faint,
}

impl Hint {
    /// What is said, and whether it is bad news.
    pub fn words(self) -> Option<(&'static str, bool)> {
        Some(match self {
            Hint::None => return None,
            Hint::Merge => ("HEAD ON. PASS LEFT.", false),
            Hint::Hit => ("YOU'RE HIT", true),
            Hint::Firing => ("HE'S FIRING", true),
            Hint::Behind => ("HE'S BEHIND YOU", true),
            Hint::Running => ("HE'S RUNNING", false),
            Hint::Rolling => ("HE'S ROLLING OUT", false),
            Hint::Burning => ("HE'S BURNING", false),
            Hint::Wounded => ("ENGINE HIT", true),
            Hint::Far => ("HE'S FAR OFF", false),
            Hint::Fast => ("TOO FAST", false),
            Hint::Slow => ("TOO SLOW", false),
            Hint::Empty => ("GUN EMPTY", true),
            Hint::Faint => ("GREYING OUT", true),
        })
    }
}

/// An aircraft went down.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Down {
    Him,
    /// He got out.
    Out,
    Me(End),
}

/// What one tick did, for the sound and the shake.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Noise {
    /// Rounds that left a gun on this tick: the player's, and his.
    pub left: [u32; 2],
    /// Rounds that came into an aircraft: the player's into him, and his into the player.
    pub struck: [u32; 2],
    /// Of his that went close by the player without striking.
    pub past: u32,
    /// Nearest pass in this picture, relative to the player.
    pub nearest_pass: Option<V3>,
    pub down: Option<Down>,
    /// A word on the radio, and who said it.
    pub said: Option<Line>,
}

impl Noise {
    /// Two ticks of one picture, as one.
    pub fn and(self, after: Self) -> Noise {
        let nearest_pass = self.nearest_pass.into_iter().chain(after.nearest_pass)
            .min_by(|a, b| a.length_sq().total_cmp(&b.length_sq()));
        Noise {
            left: [self.left[0] + after.left[0], self.left[1] + after.left[1]],
            struck: [self.struck[0] + after.struck[0], self.struck[1] + after.struck[1]],
            past: self.past + after.past, nearest_pass, down: self.down.or(after.down), said: self.said.or(after.said),
        }
    }
}

/// A first-order filter on calibrated airspeed change at the fixed flight tick.
/// Never difference two rendered frames. A pause or slow display is not acceleration.
#[derive(Default)]
struct Airspeed {
    last: Option<f64>,
    rate: f64,
}

impl Airspeed {
    fn measure(&mut self, cas: f64) {
        if let Some(was) = self.last.replace(cas) {
            let rate = (cas-was) / DT;
            self.rate += guns_core::math::lag(DT, 0.3) * (rate-self.rate);
        }
    }
}

pub struct Fight {
    /// What makes this another fight of the same kind.
    seed: u64,
    /// How many he has brought down, one after another, and the most he ever has.
    pub won: usize,
    pub best: usize,
    /// Seconds into this fight.
    pub time: f64,
    airspeed: Airspeed,
    pub phase: Phase,
    /// Why the run ended.
    pub end: Option<End>,
    /// He got out. Otherwise he is down and burning.
    pub got_out: bool,
    pub foe: Option<Foe>,
    /// The player's gun, and every round in the air.
    pub guns: Guns,
    /// The smoke, the flash and the fire of it.
    pub smoke: Smoke,
    pub out: Option<super::out::Out>,
    /// Where each was at the start of the tick that has gone.
    was: Option<Shooter>,
    his_was: Option<Shooter>,
    /// Measured at flight rate, even when several pictures show the same step.
    his_accel: V3,
    pub hint: Hint,
    /// It is still seen from outside, as the game opens: nothing is written but how to begin.
    pub waits: bool,
    /// What he has found out by doing it.
    pub(crate) steered: bool,
    pub(crate) fired: bool,
    hinted: f64,
    /// Seconds since it was decided, one way or the other.
    pub(super) over: f64,
    /// Seconds since he began to be found again.
    found: f64,
    /// The round that brought him down was in the nose: he gets out.
    nose: bool,
    new_best: bool,
    /// Seconds since a round of his came into the player's jet, and how much of a beating it has had.
    hurt_for: f64,
    me_done: f64,
    apart: f64,
    seen: Option<V3>,
    /// What the sight knows, for the picture.
    pub aim: Option<Aim>,
    /// The guns were down on the tick that has gone.
    pub firing: bool,
    his_firing: bool,
    /// Keep the final count readable even when a whole burst fits between pictures.
    ammo_until: f64,
    /// The fuel has ended the run: nobody comes back, and nobody else comes.
    spent: bool,
}

/// Pounds left when the run ends and the jet goes home, and what is too little to begin another one on.
pub const ENOUGH: [f64; 2] = [3_000.0, 4_500.0];

impl Fight {
    pub fn new(career: &Career) -> Fight {
        let best = (0..2).filter_map(|hands| career.best(KEPT, hands)).fold(0.0, f64::max) as usize;
        Fight {
            seed: 0,
            won: 0,
            best,
            time: 0.0,
            airspeed: Airspeed::default(),
            phase: Phase::Free,
            end: None,
            got_out: false,
            foe: None,
            guns: Guns::default(),
            smoke: Smoke::new(),
            out: None,
            was: None,
            his_was: None,
            his_accel: V3::ZERO,
            hint: Hint::None,
            waits: false,
            steered: false,
            fired: false,
            hinted: 0.0,
            over: 0.0,
            found: 0.0,
            nose: false,
            new_best: false,
            hurt_for: 0.0,
            me_done: 0.0,
            apart: 0.0,
            seen: None,
            aim: None,
            firing: false,
            his_firing: false,
            ammo_until: 0.0,
            spent: false,
        }
    }

    /// Show the ammunition through a burst and for a second afterwards.
    /// Keep the warning in view when less than a short burst remains.
    pub fn show_ammo(&self) -> bool {
        self.time < self.ammo_until || self.guns.gun.left < 60
    }

    /// Change in calibrated airspeed in six seconds at the current rate, m/s.
    /// Horizon from the G1000 pilot's guide, section 2.4. Filter time is a judgement.
    pub fn speed_trend(&self) -> f64 {
        self.airspeed.rate * 6.0
    }

    /// The load warning for a pilot still in control. During ground
    /// recovery the update from the terrain system takes its place.
    pub fn unload(&self, frame: &Frame) -> bool {
        self.phase.is_on() && !frame.gcas.flying && frame.gcas.time_to_go.is_none()
            && crate::body::needs_relief(&frame.pilot, frame.player.g)
    }

    pub fn other(&self) -> Option<&Foe> {
        self.foe.as_ref()
    }

    /// What he is called on the glass, and how good he is from the first.
    pub fn who(&self) -> (&'static str, usize) {
        let step = next_one(self.won);
        (step.sort.name(), usize::from(step.skill) + 1)
    }

    /// Where he is in the world, if he is flying.
    pub fn seen(&self) -> Option<V3> {
        self.seen
    }

    /// How the run ended, in a line for the door.
    pub fn line(&self) -> String {
        let fights = match self.won {
            0 => String::new(),
            1 => "ONE DOWN. ".into(),
            n => format!("{} DOWN. ", words(n)),
        };
        let why = match self.end {
            Some(End::Shot) => "YOU GOT OUT.",
            Some(End::Ground) => "THAT ONE ENDED ON THE GROUND.",
            Some(End::Collided) => "YOU RAN INTO EACH OTHER.",
            None => "",
        };
        let best = if self.won >= self.best || self.best == 0 { String::new() } else { format!(" BEST {}.", words(self.best)) };
        format!("{fights}{why}{best}")
    }

    /// A line that goes with a fight that has not been lost: how many down, and the best there has been.
    pub fn score(&self) -> String {
        match (self.won, self.best) {
            (0, 0) => "NOBODY DOWN YET.".into(),
            (0, best) => format!("BEST {}.", words(best)),
            (won, best) if won >= best => format!("{} DOWN. THE BEST YET.", words(won)),
            (won, best) => format!("{} DOWN. BEST {}.", words(won), words(best)),
        }
    }

    /// A new run, from where the player is. His jet is whole and his gun is full.
    pub fn begin(&mut self, flight: &mut Flight, land: &dyn Land) {
        self.begin_at(0, 0, flight, land);
    }

    /// The same from this far up the ladder: for whoever keeps pictures, and for hands that are played by script. `seed` makes
    /// it another fight of the same kind: his aim wanders another way.
    pub fn begin_at(&mut self, won: usize, seed: u64, flight: &mut Flight, land: &dyn Land) {
        (self.seed, self.won, self.time, self.phase, self.end, self.got_out) = (seed, won, 0.0, Phase::Merge, None, false);
        (self.hint, self.hinted, self.firing, self.his_firing) = (Hint::None, 0.0, false, false);
        (self.found, self.hurt_for, self.apart, self.over, self.nose, self.new_best) = (0.0, 0.0, 0.0, 0.0, false, false);
        self.airspeed = Airspeed::default();
        self.guns = Guns::default();
        self.smoke.clear();
        (self.foe, self.seen, self.aim, self.spent) = (None, None, None, false);
        (flight.hurt, flight.wing) = (Hurt::whole(), Wing::default());
        flight.ready_to_fight();
        self.arrive(flight, land);
    }

    /// The fight is over for now. He carries on in the jet he is in, with the gun it has.
    pub fn knock_off(&mut self) -> Option<Line> {
        if !self.phase.is_on() {
            return None;
        }
        self.phase = Phase::Left;
        (self.apart, self.found) = (0.0, 0.0);
        let said = self.call("Knock it off.");
        if let Some(foe) = &mut self.foe {
            foe.break_off();
        }
        said
    }

    /// The run is over: the player is down, and nothing flies the jet again until the door has been answered.
    pub fn is_over(&self) -> bool {
        self.phase == Phase::Lost
    }

    /// Long enough has been seen of it: the door can come up.
    pub fn is_seen_out(&self) -> bool {
        self.out.is_none() && self.is_over() && self.over > SEEN.1
    }

    /// The most brought down in a run is kept: true once for each time this run has gone further than any before it.
    pub fn was_a_new_best(&mut self) -> bool {
        std::mem::take(&mut self.new_best)
    }

    /// The other one, head on and closing.
    fn arrive(&mut self, flight: &mut Flight, land: &dyn Land) {
        self.ammo_until = 0.0;
        let step = next_one(self.won);
        let jet = &flight.jet;
        // Ahead of the way he is going, head on, a little to the left, and at his height: nose to nose each gives way to the
        // right, so they pass left to left.
        let along = jet.vel.flat().unit_or(jet.att.forward().flat().unit_or(V3::FORWARD));
        let at = jet.pos + along * AHEAD - V3::UP.cross(along) * ASIDE;
        // As fast as the player is: a jet like his, with nothing over him and nothing under him.
        let mut foe = Foe::new(jet.law, at, -along, jet.cas(), step, 7 + self.won as u64 + self.seed * 101);
        foe.flight.ready_to_fight();
        foe.flight.hurt = Hurt::whole();
        let mut friend = Friend::new(LEADER, Body::Person(Box::new(Self::person(&foe, land))), Vec::new());
        (friend.kind, friend.livery) = (JetKind::F22, LIVERIES[step.skill as usize]);
        flight.wing = Wing::of(vec![friend]);
        self.foe = Some(foe);
        (self.was, self.his_was, self.his_accel, self.aim) = (None, None, V3::ZERO, None);
    }

    fn person(foe: &Foe, land: &dyn Land) -> Person {
        Person { spot: crate::wing::Spot::of(&foe.flight.jet), frame: foe.flight.jet_frame(land) }
    }

    fn call(&self, text: &'static str) -> Option<Line> {
        self.foe.as_ref().map(|_| Line { who: next_one(self.won).sort.name(), text })
    }

    fn terms(&self) -> Terms {
        match self.phase {
            Phase::Merge => Terms::Merge,
            Phase::Fight | Phase::Won | Phase::Lost => Terms::Fight,
            Phase::Free | Phase::Left => Terms::Break,
        }
    }

    fn sight(&self, mine: &JetFrame, him: &JetFrame, help: Help) -> Aim {
        let track = gun::Track { pos: him.pos, vel: him.vel, accel: self.his_accel };
        gun::aimed(track.aim(mine.pos, mine.vel, mine.att.forward(), gun::SPREAD[0], M61), help)
    }

    /// One tick, after the player has moved. `hold` says whether the player's trigger is down, and `help` is the help his
    /// aim is given.
    pub fn step(&mut self, flight: &mut Flight, hold: bool, help: Help, land: &dyn Land) -> Noise {
        let mut noise = Noise::default();
        self.time += DT;
        self.smoke.pass();
        let mine = flight.jet_frame(land);
        if self.phase.has_him() { self.airspeed.measure(mine.cas); }
        let me = Sight::of(&mine);
        let terms = self.terms();
        // The other one flies, after the player has.
        let his = self.foe.as_mut().map(|foe| {
            let at = foe.flight.jet.pos;
            foe.step(&me, at.y - land.height(at.x, at.z) - FLOOR, land, terms);
            foe.flight.jet_frame(land)
        });
        self.his_accel = his.zip(self.his_was).map_or(V3::ZERO, |(h, was)| (h.vel - was.vel) / DT);
        let aim = his.map(|h| self.sight(&mine, &h, help));
        // The guns over the tick: each aircraft is taken to go straight across it.
        let was = self.was.unwrap_or_else(|| Shooter::new(mine.pos, mine.vel, mine.att, true));
        let his_was = self.his_was.unwrap_or_else(|| his.map_or_else(|| Shooter::new(V3::ZERO, V3::ZERO, Quat::IDENTITY, false), |h| Shooter::new(h.pos, h.vel, h.att, true)));
        let (his_gun, his_alive) = self.foe.as_mut().map_or((Trigger::full(M61), false), |foe| (foe.gun, foe.flight.crashed.is_none() && !foe.flight.hurt.gone()));
        let his_hold = self.foe.as_ref().is_some_and(|foe| foe.wants(terms != Terms::Fight));
        let player_fires = hold && self.guns.gun.left > 0 && mine.alive && !flight.hurt.gone();
        let mut guns = [self.guns.gun, his_gun];
        let mut struck = Struck::default();
        let jets = [
            Shooter { went: mine.pos - was.pos, stands: mine.att, flying: mine.alive && !flight.hurt.gone(), ..was },
            Shooter { went: his.map_or(V3::ZERO, |h| h.pos - his_was.pos), stands: his.map_or(his_was.stands, |h| h.att), flying: his_alive, ..his_was },
        ];
        self.guns.sky.tick(&mut guns, [player_fires, his_hold], &jets, M61, aim.and_then(|a| a.point.map(|(way, _)| help.for_now(a.off, way))).unwrap_or(None), &|at| land.height(at.x, at.z), &mut struck);
        (self.guns.gun, self.firing) = (guns[0], player_fires);
        if let Some(foe) = &mut self.foe {
            (foe.gun, self.his_firing) = (guns[1], his_hold && his_alive && his_gun.left > 0);
        }
        for (mine, at) in &struck.left {
            self.smoke.muzzle(*at, *mine);
            if *mine {
                self.guns.shots += 1;
                self.ammo_until = self.time + 1.0;
            }
        }
        noise.left = [struck.left.iter().filter(|(m, _)| *m).count() as u32, struck.left.iter().filter(|(m, _)| !*m).count() as u32];
        for (at, _) in &struck.ground {
            self.smoke.ground(*at);
        }
        noise.past = struck.past.len() as u32;
        noise.nearest_pass = struck.past.into_iter().min_by(|a, b| a.length_sq().total_cmp(&b.length_sq()));
        // What the strikes did. Nobody is hurt in a fight that is over for now: a round of the player's that finds him then
        // only tells him it is on again.
        if self.phase == Phase::Left && struck.hits.iter().any(|h| h.mine) && self.foe.as_ref().is_some_and(|f| f.flight.crashed.is_none()) {
            (self.phase, self.over, self.found, self.apart) = (Phase::Fight, 0.0, 0.0, 0.0);
            noise.said = self.call("Fight's on.");
        }
        for hit in &struck.hits {
            let (part, _) = hurt::lands(hit);
            if hit.mine && self.phase == Phase::Left {
                continue;
            }
            let blow = if hit.mine {
                let blow = self.foe.as_mut().map_or(Blow::Down, |foe| foe.flight.hurt.strike(part));
                (self.guns.hits, noise.struck[0], self.nose) = (self.guns.hits + 1, noise.struck[0] + 1, self.nose || blow == Blow::Down && part == Part::Nose);
                blow
            } else {
                let blow = flight.hurt.strike(part);
                (noise.struck[1], self.hurt_for, self.me_done) = (noise.struck[1] + 1, 2.0, flight.hurt.done);
                blow
            };
            self.smoke.struck(hit, blow);
        }
        self.smoke.trail(mine.pos, mine.vel, &flight.hurt, flight.hurt.gone(), 6);
        if let (Some(foe), Some(his)) = (&self.foe, his) {
            self.smoke.trail(his.pos, his.vel, &foe.flight.hurt, self.phase == Phase::Won && !self.got_out, 6);
        }
        self.smoke.fall(land);
        // Whoever has run into whoever.
        if let Some(friend) = flight.wing.friends.first_mut()
            && std::mem::take(&mut friend.fallen)
            && self.phase.is_on()
        {
            self.rammed(flight, &mut noise);
        }
        if let (Some(foe), true) = (&mut self.foe, his.is_some())
            && let Some(friend) = flight.wing.friends.first_mut()
        {
            friend.body = Body::Person(Box::new(Self::person(foe, land)));
        }
        self.hurt_for = (self.hurt_for - DT).max(0.0);
        // Judging a win can bring in a fresh opponent. Let arrival clear this pair of samples.
        self.was = Some(Shooter::new(mine.pos, mine.vel, mine.att, true));
        self.his_was = his.map(|h| Shooter::new(h.pos, h.vel, h.att, true));
        self.judge(&me, his, flight, land, &mut noise);
        self.think(&me, his, flight);
        noise
    }

    /// The two of them touched in the air. Both go down, and the run is over.
    fn rammed(&mut self, flight: &mut Flight, noise: &mut Noise) {
        if let Some(foe) = &mut self.foe {
            foe.flight.hurt.done = hurt::DOWN;
            foe.flight.collide();
        }
        flight.hurt.done = hurt::DOWN;
        (self.phase, self.end, self.over, self.apart) = (Phase::Lost, Some(End::Collided), 0.0, 0.0);
        noise.down = Some(Down::Me(End::Collided));
        noise.said = None;
    }

    fn judge(&mut self, me: &Sight, his: Option<JetFrame>, flight: &mut Flight, land: &dyn Land, noise: &mut Noise) {
        let Some(his) = his else { return };
        let far = (his.pos - me.pos).length();
        let under = |lb: f64| flight.jet.fuel.is_some_and(|left| left < lb);
        if self.phase.is_on() && under(ENOUGH[0]) && flight.crashed.is_none() && !flight.hurt.gone() {
            return self.runs_dry(flight, noise);
        }
        match self.phase {
            Phase::Free => {}
            Phase::Merge => {
                // The pass: they are opening, or he is behind the player's nose, or it is time. From here on both may fire.
                let opening = (his.pos - me.pos).dot(his.vel - me.vel) > 0.0;
                if self.time > MERGE || opening || (his.pos - me.pos).dot(me.nose) < 0.0 {
                    (self.phase, self.over, self.apart) = (Phase::Fight, 0.0, 0.0);
                    noise.said = self.call("Fight's on.");
                }
            }
            Phase::Fight => {
                let he_is_down = self.foe.as_ref().is_some_and(|foe| foe.flight.hurt.gone() || foe.flight.crashed.is_some());
                self.apart = if far > AWAY.0 { self.apart + DT } else { 0.0 };
                if flight.crashed.is_some() || flight.hurt.gone() {
                    let end = if flight.hurt.gone() { End::Shot } else { End::Ground };
                    (self.phase, self.end, self.over, self.apart) = (Phase::Lost, Some(end), 0.0, 0.0);
                    if end == End::Shot {
                        flight.collide();
                    }
                    (noise.down, noise.said) = (Some(Down::Me(end)), None);
                } else if he_is_down {
                    // Every third one, and anybody brought down by a round in the nose, gets out; the rest go down burning.
                    self.brought_down(self.nose || self.won % 3 == 2, his, noise);
                } else if self.apart > AWAY.1 {
                    // He has had enough, or the other one has lost him: nothing ends.
                    (self.phase, self.over) = (Phase::Left, 0.0);
                    noise.said = self.call("Knock it off.");
                    if let Some(foe) = &mut self.foe {
                        foe.break_off();
                    }
                }
            }
            Phase::Won => {
                self.over += DT;
                if self.over > SEEN.0 {
                    self.won += 1;
                    if self.won > self.best {
                        (self.best, self.new_best) = (self.won, true);
                    }
                    if flight.jet.fuel.is_some_and(|left| left < ENOUGH[1]) {
                        self.runs_dry(flight, noise);
                    } else {
                        self.again(flight, land);
                    }
                }
            }
            Phase::Lost => self.over += DT,
            Phase::Left => {
                let to = his.pos - me.pos;
                let facing = me.nose.dot(to / far.max(1.0)) > cos(deg(FOUND.0)) && me.vel.dot(to) > 0.0;
                self.found = if facing || far < FOUND.2 { self.found + DT } else { 0.0 };
                if self.found > FOUND.1 && !self.spent && flight.crashed.is_none() && his.alive {
                    (self.phase, self.over, self.found, self.apart) = (Phase::Fight, 0.0, 0.0, 0.0);
                    noise.said = self.call("Fight's on.");
                }
            }
        }
    }

    /// He is down. Whoever gets out leaves the aircraft where it was; the rest go down burning.
    fn brought_down(&mut self, out: bool, his: JetFrame, noise: &mut Noise) {
        (self.phase, self.got_out, self.over) = (Phase::Won, out, 0.0);
        if let Some(foe) = &mut self.foe {
            foe.flight.collide();
        }
        noise.down = Some(if out { Down::Out } else { Down::Him });
        if out {
            self.smoke.bale_out(his.pos + V3::UP * 2.0, his.vel);
        }
        self.smoke.fireball(his.pos, his.vel, out);
    }

    /// The next one, with the player's jet as it was to begin with.
    fn again(&mut self, flight: &mut Flight, land: &dyn Land) {
        (self.time, self.phase, self.over, self.apart) = (0.0, Phase::Merge, 0.0, 0.0);
        (self.hint, self.hinted, self.firing, self.his_firing, self.nose) = (Hint::None, 0.0, false, false, false);
        self.seen = None;
        (self.guns.gun, flight.hurt) = (Trigger::full(M61), Hurt::whole());
        self.guns.sky.clear();
        // The gun is filled for him. The tank is not: a run lasts as long as its fuel.
        self.arrive(flight, land);
    }

    /// Too little fuel to go on with. Whoever he was fighting lets him go.
    fn runs_dry(&mut self, flight: &mut Flight, noise: &mut Noise) {
        noise.said = self.phase.is_on().then(|| self.call("Knock it off.")).flatten();
        if self.phase == Phase::Won {
            // That one is down, and nobody takes his place.
            (self.phase, self.foe, self.seen, self.aim, flight.wing) = (Phase::Free, None, None, None, Wing::default());
        } else {
            self.phase = Phase::Left;
            if let Some(foe) = &mut self.foe {
                foe.break_off();
            }
        }
        (self.spent, self.over, self.apart, self.found) = (true, 0.0, 0.0, 0.0);
    }

    /// The fuel has ended the run.
    pub fn is_spent(&self) -> bool {
        self.spent
    }

    /// The one thing worth saying, if it has changed and has been left alone long enough.
    fn think(&mut self, me: &Sight, his: Option<JetFrame>, flight: &Flight) {
        // The body comes first, wherever he is: the sight closing in from the edges is worth a word in any flight.
        if flight.body.frame(flight.jet.g).tunnel > 0.25 {
            return self.say(Hint::Faint, true);
        }
        let Some(his) = his.filter(|_| self.phase.is_on()) else {
            return self.say(Hint::None, false);
        };
        let jet = &flight.jet;
        let to = his.pos - me.pos;
        let (far, off) = (to.length(), me.nose.angle_to(to));
        let corner = crate::duel::turning_speed(jet, 6.0);
        let hint = if self.phase == Phase::Merge {
            Hint::Merge
        } else if self.guns.gun.left == 0 {
            Hint::Empty
        } else if self.hurt_for > 0.0 {
            Hint::Hit
        } else if flight.hurt.thrust() < 1.0 {
            Hint::Wounded
        } else if self.his_firing && far < 1_500.0 {
            Hint::Firing
        } else if far < 1_500.0 && off > deg(100.0) {
            match next_one(self.won).sort {
                Sort::Run => Hint::Running,
                Sort::Roll => Hint::Rolling,
                Sort::Turn => Hint::Behind,
            }
        } else if self.foe.as_ref().is_some_and(|f| f.flight.hurt.thrust() < 0.75) {
            Hint::Burning
        } else if far > gun::FAR {
            Hint::Far
        } else if jet.cas() > 1.2 * corner {
            Hint::Fast
        } else if jet.cas() < 0.5 * corner {
            Hint::Slow
        } else {
            Hint::None
        };
        self.say(hint, matches!(hint, Hint::Hit | Hint::Wounded | Hint::Firing | Hint::Behind | Hint::Empty));
    }

    /// Take a new hint, if it is worth interrupting for or has been left alone long enough.
    fn say(&mut self, hint: Hint, urgent: bool) {
        self.hinted += DT;
        if hint != self.hint && (urgent || self.hinted > STAYS || self.hint == Hint::None) {
            (self.hint, self.hinted) = (hint, 0.0);
        }
    }

    /// Once a picture: what the sight knows and where he is in it. `help` is what the player's aim is given.
    pub fn watch(&mut self, frame: &Frame, help: Help) {
        let him = frame.jet(LEADER).filter(|_| self.phase.has_him());
        self.seen = him.map(|h| h.pos);
        self.aim = him.map(|h| self.sight(&frame.player, h, help));
    }

    /// What goes in the picture: the rounds in the air and the guns.
    pub fn show(&mut self, frame: &mut Frame) {
        let his = self.foe.as_ref();
        frame.rounds = self.guns.sky.all.iter().map(|r| guns_core::frame::RoundFrame { id: r.id, owner: if r.mine { frame.player.id } else { LEADER }, pos: r.pos, vel: r.vel, age: r.age as f32, tracer: r.id % 3 == 0 }).collect();
        frame.player.ejected = self.out.as_ref().is_some_and(|o| o.age > 0.0);
        frame.player.firing = self.firing;
        frame.player.ammo = self.guns.gun.left;
        frame.player.surfaces.gun_door = if self.guns.gun.left > 0 { 1.0 } else { 0.0 };
        if let Some(him) = frame.others.iter_mut().find(|j| j.id == LEADER) {
            if his.is_some() { him.side = guns_core::Side::Bandit; }
            him.firing = self.his_firing;
            him.ejected = self.got_out;
            him.ammo = his.map_or(0, |f| f.gun.left);
        }
    }

    /// Nobody is fought, as while the door is up. The gun stays in the jet.
    pub fn stand_down(&mut self) {
        (self.out, self.waits) = (None, false);
        self.phase = Phase::Free;
        (self.foe, self.end, self.hint, self.over, self.spent) = (None, None, Hint::None, 0.0, false);
        (self.guns.sky, self.smoke) = (Default::default(), Smoke::new());
    }

    /// Seconds since it was decided, one way or the other.
    pub fn settled(&self) -> f64 {
        self.over
    }

    /// Whether the other one's gun is firing.
    pub fn he_is_firing(&self) -> bool {
        self.his_firing
    }

    /// For whoever watches: the one thing worth saying.
    pub fn hint_word(&self) -> &'static str {
        self.hint.words().map_or("-", |(w, _)| w)
    }

    /// How much of a beating the player's jet has had, and his: 0..[`hurt::DOWN`].
    pub fn beatings(&self) -> (f64, f64) {
        (self.me_done, self.foe.as_ref().map_or(0.0, |f| f.flight.hurt.done))
    }

}

/// One to eleven in words, and the number after that.
fn words(n: usize) -> &'static str {
    ["ONE", "TWO", "THREE", "FOUR", "FIVE", "SIX", "SEVEN", "EIGHT", "NINE", "TEN", "ELEVEN"].get(n).copied().unwrap_or("MANY")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_leader_is_only_a_bandit_in_a_fight() {
        use guns_core::Side;
        let mut f = Fight::new(&Career::default());
        let mut frame = Frame { others: vec![JetFrame { id: LEADER, side: Side::Friend, ..Default::default() }], ..Default::default() };
        f.show(&mut frame);
        assert_eq!(frame.others[0].side, Side::Friend);
        f.begin(&mut Flight::new(guns_flight::Handling::Corrected), &crate::land::Plain);
        f.show(&mut frame);
        assert_eq!(frame.others[0].side, Side::Bandit);
    }

    #[test]
    fn measure_the_turn_on_steps_and_start_fresh_after_a_win() {
        use crate::land::Plain;
        let mut f = Fight::new(&Career::default());
        let mut flight = Flight::new(guns_flight::Handling::Corrected);
        f.begin(&mut flight, &Plain);
        let step = |f: &mut Fight, flight: &mut Flight| {
            f.step(flight, false, Help::NONE, &Plain);
        };
        step(&mut f, &mut flight);
        assert_eq!(f.his_accel, V3::ZERO);
        let prev = f.his_was.unwrap();
        step(&mut f, &mut flight);
        let his = f.foe.as_ref().unwrap().flight.jet_frame(&Plain);
        let accel = (his.vel - prev.vel) / DT;
        assert!(accel.length() > 0.01);
        assert_eq!(f.his_accel, accel);
        let frame = Frame { player: flight.jet_frame(&Plain), others: vec![JetFrame { id: LEADER, ..his }], ..Default::default() };
        let expected = gun::Track { pos: his.pos, vel: his.vel, accel }
            .aim(frame.player.pos, frame.player.vel, frame.player.att.forward(), gun::SPREAD[0], M61);
        for _ in 0..4 {
            f.watch(&frame, Help::NONE);
            assert_eq!(f.aim, Some(expected));
        }
        f.phase = Phase::Won;
        f.over = SEEN.0;
        step(&mut f, &mut flight);
        assert_eq!(f.phase, Phase::Merge);
        assert!(f.his_was.is_none() && f.aim.is_none());
        step(&mut f, &mut flight);
        assert_eq!(f.his_accel, V3::ZERO);
    }

    #[test]
    fn trend_follows_acceleration_then_settles_and_reverses() {
        let mut speed = Airspeed::default();
        let mut cas = 215.0;
        speed.measure(cas);
        assert_eq!(speed.rate, 0.0);
        for rate in [-8.0, 0.0, 4.0, -6.0] {
            for _ in 0..360 {
                cas += rate * DT;
                speed.measure(cas);
            }
            assert!((speed.rate-rate).abs() < 0.001);
        }
    }
}
