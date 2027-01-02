//! What a player has done and what people think of them, kept from one visit to the next beside the
//! settings, in the same few lines of text. A line that makes no sense is skipped, so a damaged record
//! costs only what was damaged.

use crate::course::tape::Tape;
use crate::menu::Go;
use crate::mission::camera_work::Snap;
use crate::mission::list::{self, Mission};
use crate::mission::words::Words;
use guns_core::frame::Surfaces;
use guns_core::{JetFrame, JetId, Quat, V3, v3};

/// People whose opinion counts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Person {
    Boss,
    Chief,
    Tower,
    Halo,
    Dot,
}
const PEOPLE: [(&str, Person); 5] =
    [("boss", Person::Boss), ("chief", Person::Chief), ("tower", Person::Tower), ("halo", Person::Halo), ("dot", Person::Dot)];
/// Nobody thinks better or worse of anybody than this.
const REGARD: i32 = 5;

/// Until the squadron thinks of something.
pub const UNNAMED: &str = "PENDING";
/// Longer than this does not fit under a canopy.
const LONGEST_NAME: usize = 12;

/// A photograph in the album: everything it takes to print it again.
#[derive(Clone, Debug, PartialEq)]
pub struct Kept {
    pub mission: String,
    pub score: f64,
    /// Which of the words the photographer wrote under it: see [`Words::find`].
    pub mark: u32,
    pub snap: Snap,
}

/// Photographs an album holds. The best stay.
pub const ALBUM: usize = 12;
const MOST_LINES: usize = 64;

#[derive(Clone, Debug, PartialEq)]
struct Best {
    mission: String,
    /// 0 with a controller or keys, 1 with the remote.
    hands: usize,
    score: f64,
}

#[derive(Clone, Debug)]
pub struct Career {
    pub callsign: String,
    regard: [i32; PEOPLE.len()],
    bests: Vec<Best>,
    /// The shortest that something has taken, seconds.
    quickest: Vec<(Go, f64)>,
    /// What the hands did in that, as [`Tape::write`] has it.
    runs: Vec<(Go, String)>,
    /// Things done wrong, and how often. A name comes from one of these.
    mistakes: Vec<(String, u32)>,
    pub album: Vec<Kept>,
    pub words: Words,
    /// The photograph mission as it was last flown: which light, by its name in the list.
    pub light: &'static str,
    /// What has been flown.
    tried: Vec<Go>,
    /// The modes whose controls have been shown: see `diagram::Tracker`. One for each kind of controller.
    pub knows: [u32; 4],
    /// Best Turnagain Arm attack helicopter raid: (seed, score).
    pub raid_best: Option<(u64, u32)>,
    /// Fastest clear time (seconds) for each individual Turnagain Arm raid part replayed from the map.
    pub raid_part_best: [Option<f64>; 4],
    /// Learned one-time control hints for the attack helicopter raid.
    pub raid_lessons: u8,
    /// Number of attack helicopter raids begun, used to pick the next deterministic seed.
    pub raid_runs: u64,
}

impl Default for Career {
    fn default() -> Career {
        Career {
            callsign: UNNAMED.into(),
            regard: [0; PEOPLE.len()],
            bests: Vec::new(),
            quickest: Vec::new(),
            runs: Vec::new(),
            mistakes: Vec::new(),
            album: Vec::new(),
            words: Words::default(),
            light: list::MISSIONS[0].id,
            tried: Vec::new(),
            knows: [0; 4],
            raid_best: None,
            raid_part_best: [None; 4],
            raid_lessons: 0,
            raid_runs: 0,
        }
    }
}

// A run stores inputs, so changing the road or the driving rules changes
// the route it takes. Bump this tag whenever a Hatcher replay can diverge.
// A dot is outside the tape alphabet. Old builds skip the tagged line.
const HATCHER: &str = "hatcher-11.";

fn is_plain(word: &str) -> bool {
    !word.is_empty() && word.len() <= 24 && word.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
}

impl Career {
    pub fn read(bytes: &[u8]) -> Career {
        let mut out = Career::default();
        for line in String::from_utf8_lossy(bytes).lines() {
            let _ = out.read_line(line);
        }
        out.sort_album();
        out
    }

    fn read_line(&mut self, line: &str) -> Option<()> {
        let mut words = line.split_ascii_whitespace();
        match words.next()? {
            "callsign" => {
                let name = words.next()?;
                if is_plain(name) && name.len() <= LONGEST_NAME {
                    self.callsign = name.to_ascii_uppercase();
                }
            }
            "regard" => {
                let who = words.next()?;
                let i = PEOPLE.iter().position(|(w, _)| *w == who)?;
                self.regard[i] = words.next()?.parse::<i32>().ok()?.clamp(-REGARD, REGARD);
            }
            "light" => self.light = list::find(words.next()?).filter(|m| !m.light[0].is_empty())?.id,
            "best" => {
                let (mission, hands) = (words.next()?, words.next()?.parse::<usize>().ok()?);
                let score = words.next()?.parse::<f64>().ok().filter(|s| (0.0..=100.0).contains(s))?;
                if is_plain(mission) && hands < 2 && self.bests.len() < MOST_LINES {
                    self.better(mission, hands, score);
                }
            }
            "quickest" => {
                let go = Go::read(words.next()?)?;
                self.quicker(go, words.next()?.parse::<f64>().ok().filter(|s| (1.0..=3_600.0).contains(s))?);
            }
            "run" => {
                let (go, tape) = (Go::read(words.next()?)?, words.next()?);
                // Preserve old inputs on a load/save round trip, but only
                // run_of can decide which physics may play them.
                let raw = if go == Go::Rally && let Some((tag,raw)) = tape.split_once('.') {
                    tag.strip_prefix("hatcher-")?.parse::<u32>().ok()?;
                    raw
                } else { tape };
                Tape::read(raw)?;
                self.runs.retain(|(g, _)| *g != go);
                self.runs.push((go, tape.into()));
            }
            "tried" => words.filter_map(Go::read).for_each(|go| {
                self.tries(go);
            }),
            "knows" => self.knows = [words.next()?.parse().ok()?, words.next()?.parse().ok()?, words.next()?.parse().ok()?,
                // Nobody was told the keys before.
                words.next().and_then(|w| w.parse().ok()).unwrap_or(0)],
            "raid-best" => {
                let seed = words.next()?.parse::<u64>().ok()?;
                let score = words.next()?.parse::<u32>().ok().filter(|&s| s <= 100)?;
                self.record_raid(seed, score);
            }
            "raid-part" => {
                let idx = words.next()?.parse::<usize>().ok().filter(|&i| i < 4)?;
                let secs = words.next()?.parse::<f64>().ok().filter(|s| (0.5..=3_600.0).contains(s))?;
                self.record_raid_part(idx, secs);
            }
            "raid-lessons" => {
                self.raid_lessons = words.next()?.parse::<u8>().ok()? & 0x0f;
            }
            "raid-runs" => {
                self.raid_runs = words.next()?.parse::<u64>().ok()?;
            }
            "mistake" => {
                let (what, times) = (words.next()?, words.next()?.parse().ok()?);
                if is_plain(what) && self.mistakes.len() < MOST_LINES && !self.mistakes.iter().any(|(w, _)| w == what) {
                    self.mistakes.push((what.into(), times));
                }
            }
            "said" => words.filter_map(|w| u32::from_str_radix(w, 36).ok()).for_each(|m| self.words.remember(m)),
            "photo" => {
                let mission = words.next()?;
                let score = words.next()?.parse::<f64>().ok().filter(|s| (0.0..=100.0).contains(s))?;
                let mark = u32::from_str_radix(words.next()?, 36).ok()?;
                let snap = unpack(words.next()?)?;
                if is_plain(mission) && self.album.len() < ALBUM {
                    self.album.push(Kept { mission: mission.into(), score, mark, snap });
                }
            }
            _ => {}
        }
        Some(())
    }

    pub fn write(&self) -> String {
        let mut out = format!("callsign {}\n", self.callsign);
        for ((who, _), regard) in PEOPLE.iter().zip(self.regard).filter(|(_, r)| *r != 0) {
            out += &format!("regard {who} {regard}\n");
        }
        if self.light != list::MISSIONS[0].id {
            out += &format!("light {}\n", self.light);
        }
        for b in &self.bests {
            out += &format!("best {} {} {:.1}\n", b.mission, b.hands, b.score);
        }
        for (go, seconds) in &self.quickest {
            out += &format!("quickest {} {seconds:.2}\n", go.word().unwrap_or_default());
        }
        for (go, tape) in &self.runs {
            out += &format!("run {} {tape}\n", go.word().unwrap_or_default());
        }
        if !self.tried.is_empty() {
            let words: Vec<_> = self.tried.iter().filter_map(|go| go.word()).collect();
            out += &format!("tried {}\n", words.join(" "));
        }
        if self.knows != [0; 4] {
            out += &format!("knows {} {} {} {}\n", self.knows[0], self.knows[1], self.knows[2], self.knows[3]);
        }
        if let Some((seed, score)) = self.raid_best {
            out += &format!("raid-best {seed} {score}\n");
        }
        for (i, secs) in self.raid_part_best.iter().enumerate() {
            if let Some(secs) = secs {
                out += &format!("raid-part {i} {secs:.2}\n");
            }
        }
        if self.raid_lessons != 0 {
            out += &format!("raid-lessons {}\n", self.raid_lessons);
        }
        if self.raid_runs != 0 {
            out += &format!("raid-runs {}\n", self.raid_runs);
        }
        for (what, times) in &self.mistakes {
            out += &format!("mistake {what} {times}\n");
        }
        let said: Vec<String> = self.words.said().iter().map(|m| base36(*m)).collect();
        if !said.is_empty() {
            out += &format!("said {}\n", said.join(" "));
        }
        for k in &self.album {
            out += &format!("photo {} {:.1} {} {}\n", k.mission, k.score, base36(k.mark), pack(&k.snap));
        }
        out
    }

    /// This is being flown. True the first time.
    pub fn tries(&mut self, go: Go) -> bool {
        let first = !self.tried.contains(&go);
        if first {
            self.tried.push(go);
        }
        first
    }
    /// A record from before this was kept still has the scores.
    pub fn has_tried(&self, go: Go) -> bool {
        self.tried.contains(&go) || self.bests.iter().any(|b| Go::of_mission(&b.mission) == Some(go))
    }

    pub fn is_named(&self) -> bool {
        self.callsign != UNNAMED
    }

    pub fn regard(&self, who: Person) -> i32 {
        PEOPLE.iter().position(|(_, p)| *p == who).map_or(0, |i| self.regard[i])
    }
    pub fn think(&mut self, who: Person, by: i32) {
        if let Some(i) = PEOPLE.iter().position(|(_, p)| *p == who) {
            self.regard[i] = (self.regard[i] + by).clamp(-REGARD, REGARD);
        }
    }

    /// The best medal earned in a mission, whatever was held: 0 for none.
    pub fn medal(&self, mission: &Mission) -> usize {
        let of = |hands: usize| self.best(mission.id, hands).map_or(0, |score| mission.medals[hands].iter().filter(|m| score >= **m).count());
        of(0).max(of(1))
    }
    pub fn is_open(&self, mission: &Mission) -> bool {
        mission.opens_after.and_then(list::find).is_none_or(|before| self.medal(before) > 0)
    }
    /// The next light that is open, after the one last flown.
    pub fn turn_light(&mut self) {
        let open: Vec<_> = list::lights(&list::MISSIONS[0]).filter(|m| self.is_open(m)).map(|m| m.id).collect();
        let now = open.iter().position(|id| *id == self.light).unwrap_or(0);
        self.light = open.get((now + 1) % open.len().max(1)).copied().unwrap_or(self.light);
    }
    /// The line of the menu that says which light it is, and how to come by another.
    pub fn light_line(&self) -> String {
        let name = list::find(self.light).map_or("", |m| m.light[0]);
        let shut = list::lights(&list::MISSIONS[0]).find(|m| !self.is_open(m));
        shut.map_or_else(|| format!("LIGHT: {name}"), |m| format!("LIGHT: {name}. BRONZE BRINGS {}", m.light[0]))
    }

    /// Record a completed Turnagain Arm raid result with its seed. True when it is a new best.
    pub fn record_raid(&mut self, seed: u64, score: u32) -> bool {
        if self.raid_best.is_none_or(|(_, best)| score > best) {
            self.raid_best = Some((seed, score));
            true
        } else {
            false
        }
    }

    /// Record a fastest time (seconds) for one of the four Turnagain Arm raid parts played alone from the map.
    pub fn record_raid_part(&mut self, part: usize, secs: f64) -> bool {
        if part < self.raid_part_best.len()
            && secs.is_finite()
            && secs > 0.0
            && self.raid_part_best[part].is_none_or(|best| secs < best)
        {
            self.raid_part_best[part] = Some(secs);
            true
        } else {
            false
        }
    }

    pub fn best(&self, mission: &str, hands: usize) -> Option<f64> {
        self.bests.iter().find(|b| b.mission == mission && b.hands == hands).map(|b| b.score)
    }
    /// Note a score. True when it beats one that was there before.
    pub fn better(&mut self, mission: &str, hands: usize, score: f64) -> bool {
        match self.bests.iter_mut().find(|b| b.mission == mission && b.hands == hands) {
            Some(b) if score > b.score => {
                b.score = score;
                true
            }
            Some(_) => false,
            None => {
                self.bests.push(Best { mission: mission.into(), hands, score });
                false
            }
        }
    }

    /// The shortest that this has taken, seconds.
    pub fn quickest(&self, go: Go) -> Option<f64> {
        self.quickest.iter().find(|(g, _)| *g == go).map(|(_, s)| *s)
    }
    /// Note how long it took. True when nothing was quicker.
    pub fn quicker(&mut self, go: Go, seconds: f64) -> bool {
        let is = self.quickest(go).is_none_or(|best| seconds < best);
        if is {
            self.quickest.retain(|(g, _)| *g != go);
            self.quickest.push((go, seconds));
        }
        is
    }

    /// Fastest replay with compatible physics. The lifetime record
    /// remains in quickest even if its inputs can no longer be used.
    pub fn run_of(&self, go: Go) -> Option<Tape> {
        let (_, word) = self.runs.iter().find(|(g, _)| *g == go)?;
        Tape::read(if go == Go::Rally { word.strip_prefix(HATCHER)? } else { word })
    }
    pub fn keep_run(&mut self, go: Go, tape: &Tape) {
        self.runs.retain(|(g, _)| *g != go);
        let tag = if go == Go::Rally { HATCHER } else { "" };
        self.runs.push((go, format!("{tag}{}",tape.write())));
    }

    pub fn mistake(&mut self, what: &str) {
        if let Some((_, times)) = self.mistakes.iter_mut().find(|(w, _)| w == what) {
            *times = times.saturating_add(1);
        } else if self.mistakes.len() < MOST_LINES {
            self.mistakes.push((what.into(), 1));
        }
    }
    pub fn mistakes(&self) -> &[(String, u32)] {
        &self.mistakes
    }

    /// Put a photograph in the album if it is among the best.
    pub fn keep(&mut self, photo: Kept) {
        if !self.album.iter().any(|k| k.snap == photo.snap) {
            self.album.push(photo);
            self.sort_album();
        }
    }
    fn sort_album(&mut self) {
        self.album.sort_by(|a, b| b.score.total_cmp(&a.score));
        self.album.truncate(ALBUM);
    }
}

fn base36(mut n: u32) -> String {
    let mut out = Vec::new();
    loop {
        out.push(b"0123456789abcdefghijklmnopqrstuvwxyz"[(n % 36) as usize]);
        n /= 36;
        if n == 0 {
            out.reverse();
            return out.into_iter().map(char::from).collect();
        }
    }
}

/// Numbers in a packed photograph.
const NUMBERS: usize = 43;

fn numbers(s: &Snap) -> [f64; NUMBERS] {
    let (j, p) = (&s.jet, &s.jet.surfaces);
    let f = f64::from;
    [
        j.pos.x, j.pos.y, j.pos.z, j.vel.x, j.vel.y, j.vel.z, j.att.w, j.att.x, j.att.y, j.att.z, j.rates.x, j.rates.y, j.rates.z,
        j.g, j.alpha, j.power, f(j.burner), f(j.vapour), f(j.vortex), j.agl,
        f(p.leading_flap), f(p.flaperon[0]), f(p.flaperon[1]), f(p.aileron[0]), f(p.aileron[1]), f(p.tail[0]), f(p.tail[1]),
        f(p.rudder[0]), f(p.rudder[1]), f(p.nozzle[0]), f(p.gear), f(p.head[0]), f(p.head[1]), f(p.brake),
        s.aim.x, s.aim.y, s.aim.z, s.spin.x, s.spin.y, s.spin.z, s.fov, s.time, j.tas,
    ]
}

/// Letters and digits that need no care anywhere.
const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

fn pack(s: &Snap) -> String {
    let bytes: Vec<u8> = numbers(s).iter().flat_map(|n| (*n as f32).to_le_bytes()).collect();
    let mut out = String::with_capacity(bytes.len() * 4 / 3 + 4);
    for three in bytes.chunks(3) {
        let n = three.iter().enumerate().fold(0u32, |n, (i, b)| n | u32::from(*b) << (16 - 8 * i));
        (0..=three.len()).for_each(|i| out.push(char::from(LETTERS[(n >> (18 - 6 * i)) as usize & 63])));
    }
    out
}

fn unpack(text: &str) -> Option<Snap> {
    let mut bytes = Vec::with_capacity(NUMBERS * 4);
    for four in text.as_bytes().chunks(4) {
        let mut n = 0u32;
        for (i, c) in four.iter().enumerate() {
            n |= (LETTERS.iter().position(|l| l == c)? as u32) << (18 - 6 * i);
        }
        (0..four.len().saturating_sub(1)).for_each(|i| bytes.push((n >> (16 - 8 * i)) as u8));
    }
    if bytes.len() != NUMBERS * 4 {
        return None;
    }
    let n: Vec<f64> = bytes.as_chunks::<4>().0.iter().map(|b| f64::from(f32::from_le_bytes(*b))).collect();
    let at = |i: usize| v3(n[i], n[i + 1], n[i + 2]);
    let f = |i: usize| (n[i] as f32).clamp(-2.0, 2.0);
    let whole = n.iter().all(|v| v.is_finite() && v.abs() < 1e6);
    let (aim, fov) = (at(34), n[40]);
    if !whole || (aim.length() - 1.0).abs() > 0.01 || !(0.01..0.6).contains(&fov) {
        return None;
    }
    let jet = JetFrame {
        id: JetId(1),
        pos: at(0),
        vel: at(3),
        att: Quat::new(n[6], n[7], n[8], n[9]).normalized(),
        rates: at(10),
        g: n[13],
        alpha: n[14],
        power: n[15],
        throttle: n[15],
        burner: f(16),
        vapour: f(17),
        vortex: f(18),
        agl: n[19],
        tas: n[42],
        surfaces: Surfaces {
            leading_flap: f(20),
            flaperon: [f(21), f(22)],
            aileron: [f(23), f(24)],
            tail: [f(25), f(26)],
            rudder: [f(27), f(28)],
            nozzle: [f(29); 2],
            gear: f(30),
            head: [f(31), f(32)],
            brake: f(33),
            ..Default::default()
        },
        ..Default::default()
    };
    let spin: V3 = at(37);
    Some(Snap { jet, time: n[41], aim: aim.unit(), spin: spin.clamp_length(5.0), fov, taken: true })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn other_gearboxes_survive_a_save_without_entering_the_stage() {
        let mut tape = Tape::default();
        tape.push(crate::course::tape::Held::default());
        for tag in ["","hatcher-0.","hatcher-1.","hatcher-2.","hatcher-3.","hatcher-4.","hatcher-5.","hatcher-6.","hatcher-7.","hatcher-8.","hatcher-9.","hatcher-10.","hatcher-99."] {
            let line = format!("run alaska-rally {tag}{}\n",tape.write());
            let career = Career::read(line.as_bytes());
            assert!(career.run_of(Go::Rally).is_none());
            assert!(career.write().contains(&line));
        }
        let mut career = Career::default();
        career.keep_run(Go::Drone,&tape);
        assert_eq!(Career::read(career.write().as_bytes()).run_of(Go::Drone),Some(tape));
    }

    #[test]
    fn the_quickest_is_kept_and_nothing_slower() {
        let mut c = Career::default();
        assert!(c.quicker(Go::Drone, 31.25) && !c.quicker(Go::Drone, 40.0) && c.quicker(Go::Drone, 22.5));
        assert_eq!(Career::read(c.write().as_bytes()).quickest(Go::Drone), Some(22.5));
        assert_eq!(Career::read(b"quickest alaska-drone nan\nquickest alaska-moon 3\nquickest alaska-drone -4").quickest(Go::Drone), None);
    }

    fn photo(score: f64) -> Kept {
        let jet = JetFrame { pos: v3(-39_000.123, 712.5, -22_000.7 + score), vel: v3(80.0, 3.0, -200.0), att: Quat::from_heading_pitch_bank(2.5, 0.1, 1.2), burner: 1.0, ..Default::default() };
        Kept { mission: "topside".into(), score, mark: 77, snap: Snap { jet, time: 31.25, aim: v3(0.6, -0.05, 0.8).unit(), spin: v3(0.0, 0.5, 0.0), fov: 0.05, taken: true } }
    }

    #[test]
    fn what_is_written_is_read_back() {
        let mut c = Career { callsign: "MARGE".into(), ..Default::default() };
        c.better("topside", 1, 71.3);
        c.think(Person::Chief, -2);
        c.think(Person::Dot, 99);
        c.mistake("crashed");
        c.mistake("crashed");
        c.words.say("crash", &[]);
        c.keep(photo(80.0));
        let back = Career::read(c.write().as_bytes());
        assert_eq!(back.write(), c.write());
        assert_eq!((back.callsign.as_str(), back.best("topside", 1), back.best("topside", 0)), ("MARGE", Some(71.3), None));
        assert_eq!((back.regard(Person::Chief), back.regard(Person::Dot)), (-2, REGARD));
        assert_eq!(back.mistakes(), [("crashed".to_string(), 2)]);
        let (a, b) = (&back.album[0].snap, &c.album[0].snap);
        assert!((a.jet.pos - b.jet.pos).length() < 0.01 && a.jet.att.dot(b.jet.att).abs() > 0.99999 && (a.fov - b.fov).abs() < 1e-6);
    }

    #[test]
    fn a_damaged_record_costs_only_what_is_damaged() {
        let mut c = Career::default();
        c.better("topside", 0, 55.0);
        c.keep(photo(80.0));
        let good = c.write();
        // Every way of cutting it short, and every byte turned into another.
        for at in 0..good.len() {
            Career::read(&good.as_bytes()[..at]);
            let mut bytes = good.clone().into_bytes();
            bytes[at] ^= 0x15;
            Career::read(&bytes);
        }
        let hurt = format!("best topside 0 900\nbest topside nan\ncallsign \nphoto topside 50 1 AAAA\nregard boss 9999999999\nregard boss 40\n{good}");
        let back = Career::read(hurt.as_bytes());
        assert_eq!((back.best("topside", 0), back.album.len(), back.callsign.as_str()), (Some(55.0), 1, UNNAMED));
        assert_eq!(back.regard(Person::Boss), REGARD);
    }

    #[test]
    fn the_album_keeps_the_best_and_stays_small() {
        let mut c = Career::default();
        (0..40).for_each(|i| c.keep(photo(f64::from(i * 7 % 40) + 50.0)));
        assert_eq!(c.album.len(), ALBUM);
        assert!(c.album.iter().all(|k| k.score >= 78.0));
        assert!(c.write().len() < 6_000, "{}", c.write().len());
    }
}
