//! Somebody by script, and the game itself when it is one of the two: it has a hand and buttons like anybody.

use super::hand::Keys;
use super::signs::Sign;
use super::talk::{Role, Said, Talk, Turn};
use super::home::Leg;
use super::{Nordo, page};
use crate::glass::Glass;
use crate::remote;
use guns_core::{DT, Device, DeviceInput, Rng, button, key};
use guns_render::overlay::HEIGHT;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Manner {
    /// Makes each sign as the book has it, and reads it as it was.
    Clear,
    /// Wants the wheels down and is in a hurry, so his fist pumps. Does everything else well.
    Hurried,
    /// Takes the likeliest wrong thing for what he sees.
    Slips,
    /// An ordinary person: now and then in a hurry, and now and then wrong. The number decides when.
    Ordinary(u64),
    /// Asks for it again, once each time, and then gets it right.
    Unsure,
    Asleep,
}

#[derive(Clone, Debug)]
pub struct Guest {
    role: Role,
    manner: Manner,
    /// What he means to say, in the order that he comes to say it.
    wants: Vec<Said>,
    step: Option<(usize, u32, bool)>,
    t: f64,
}

/// A press: when, for how long, and of what.
type Press = (f64, f64, fn(&mut Keys));

fn finger(k: &mut Keys) {
    k.finger = true;
}

/// The buttons that make it, beginning at `t`, and when that is done.
fn presses(said: Said, hurried: bool, out: &mut Vec<Press>, mut t: f64) -> f64 {
    let mut figure = |n: u8, mut t: f64| {
        let many = if n > 5 { n - 5 } else { n };
        if n == 0 {
            out.push((t, 0.7, finger));
            return t + 1.9;
        }
        for _ in 0..many {
            out.push((t, 0.10, finger));
            t += 0.30;
        }
        if n > 5 {
            out.push((t, 0.10, |k| k.side = true));
        }
        // Long enough to be read, and then out of sight.
        t + 1.35
    };
    match said {
        Said::Number(a, b) => {
            t = figure(a, t);
            figure(b, t) - 0.3
        }
        Said::Sign(sign) => {
            let list: &[Press] = match sign {
                Sign::Gear if hurried => &[(0.0, 0.14, |k| k.thumb = true), (0.30, 0.14, |k| k.thumb = true), (0.60, 0.14, |k| k.thumb = true), (0.9, 0.5, |k| k.thumb = true)],
                Sign::Gear => &[(0.0, 1.0, |k| k.thumb = true)],
                Sign::LandNow => &[(0.0, 0.14, |k| k.thumb = true), (0.28, 0.14, |k| k.thumb = true), (0.56, 0.14, |k| k.thumb = true), (0.84, 0.14, |k| k.thumb = true), (1.12, 0.14, |k| k.thumb = true)],
                Sign::Flaps => &[(0.0, 1.1, |k| k.flat = true)],
                Sign::SpeedBrake => &[(0.0, 0.2, |k| k.flat = true), (0.5, 0.2, |k| k.flat = true), (1.0, 0.2, |k| k.flat = true)],
                Sign::Fuel => &[(0.0, 1.0, |k| k.drink = true)],
                Sign::Away => &[(0.0, 0.3, |k| k.push = true), (0.6, 0.3, |k| k.push = true)],
                _ => &[(0.0, 1.0, |k| k.ear = true)],
            };
            out.extend(list.iter().map(|(at, long, key)| (t + at, *long, *key)));
            t + list.last().map_or(0.0, |l| l.0 + l.1) + 1.4
        }
    }
}

impl Guest {
    /// Somebody for the game to be, who has made up what he will say.
    pub fn ordinary(role: Role, seed: u64) -> Guest {
        let mut rng = Rng::stream(seed, "guest", role as u64);
        let need = if rng.chance(0.5) { Sign::Gear } else { Sign::LandNow };
        let together = [Sign::Gear, Sign::Flaps, Sign::SpeedBrake][rng.below(3) as usize];
        // A load of fuel that the jet holds, and a runway that there can be.
        let figures = |n: u32| Said::Number((n / 10) as u8, (n % 10) as u8);
        let wants = if role == 0 { [Said::Sign(need), figures(6 + rng.below(33))] } else { [figures(1 + rng.below(36)), Said::Sign(together)] };
        Guest::new(role, Manner::Ordinary(seed), &wants)
    }

    /// Whether he gets this one wrong, or makes it in a hurry.
    fn errs(&self, step: usize, often: f64) -> bool {
        matches!(self.manner, Manner::Ordinary(seed) if Rng::stream(seed, "errs", (step * 2 + self.role) as u64).chance(often))
    }

    pub fn new(role: Role, manner: Manner, wants: &[Said]) -> Guest {
        Guest { role, manner, wants: wants.to_vec(), step: None, t: 0.0 }
    }

    /// What he holds down for the next tick.
    pub fn keys(&mut self, talk: &Talk) -> Keys {
        let mut keys = Keys::default();
        if self.manner == Manner::Asleep {
            return keys;
        }
        let signing = matches!(talk.turn, Turn::Signs(_));
        let now = (talk.step, talk.times_again(), signing);
        if self.step != Some(now) {
            (self.step, self.t) = (Some(now), 0.0);
        }
        self.t += DT;
        let mine = talk.signer() == self.role;
        match &talk.turn {
            Turn::Signs(_) if mine => {
                let nth = (0..talk.step).filter(|s| super::talk::ORDER[*s].0 == self.role).count();
                let Some(said) = self.wants.get(nth) else { return keys };
                let mut list = Vec::new();
                let end = presses(*said, self.manner == Manner::Hurried || self.errs(talk.step, 0.35), &mut list, 0.9);
                list.push((end, 0.12, |k| k.nod = true));
                list.iter().filter(|(at, long, _)| (*at..at + long).contains(&self.t)).for_each(|(_, _, press)| press(&mut keys));
            }
            Turn::Reads(options) if !mine && (1.8..1.92).contains(&self.t) => {
                let Some(said) = talk.said() else { return keys };
                let took = if self.manner == Manner::Slips || self.errs(talk.step, 0.38) { Talk::slip(said, talk.about()) } else { said };
                if self.manner == Manner::Unsure && talk.times_again() == 0 {
                    keys.again = true;
                    return keys;
                }
                match options.iter().position(|o| *o == took) {
                    Some(0) => keys.finger = true,
                    Some(1) => keys.thumb = true,
                    Some(2) => keys.side = true,
                    _ => keys.flat = true,
                }
            }
            _ => {}
        }
        keys
    }
}

/// An ordinary person with something in his hands, for tests and pictures: he presses only what a person could.
pub struct Hands {
    place: usize,
    device: Device,
    seed: u64,
    guest: Option<(Role, u64, Guest)>,
    before: Keys,
    /// The picture's width in the overlay's units, and the glass, for whoever has only fingers.
    wide: f32,
    glass: Option<Glass>,
}

impl Hands {
    pub fn new(place: usize, device: Device, seed: u64, wide: f32, glass: Option<Glass>) -> Hands {
        Hands { place, device, seed, guest: None, before: Keys::default(), wide, glass }
    }

    /// What is in the hands for one picture of a sixtieth of a second.
    pub fn input(&mut self, n: &Nordo) -> DeviceInput {
        let mut input = DeviceInput { device: self.device as u32, pads: 1, ..Default::default() };
        let Some(role) = n.seats.iter().position(|s| *s == Some(self.place)) else { return input };
        if self.guest.as_ref().is_none_or(|(r, round, _)| (*r, *round) != (role, n.round())) {
            self.guest = Some((role, n.round(), Guest::ordinary(role, n.round() + self.seed)));
        }
        let (_, _, guest) = self.guest.as_mut().expect("just made");
        let mut keys = Keys::default();
        let mut stick = [0.0f32; 2];
        match n.home.leg {
            Leg::Joining(_) => stick[0] = if role == 0 { -0.8 } else { 0.0 },
            // Two ticks to a picture.
            Leg::Beside => {
                keys = guest.keys(&n.talk);
                guest.keys(&n.talk);
            }
            Leg::Down if role == 1 => keys.finger = n.home.may_show() && n.is_not_showing() && n.home.high() < 95.0 && !self.before.finger,
            Leg::Down => stick[1] = 0.4,
            _ => {}
        }
        let was = std::mem::replace(&mut self.before, keys);
        let held = [(keys.finger, was.finger), (keys.thumb, was.thumb), (keys.side, was.side), (keys.flat, was.flat), (keys.nod || keys.again, was.nod || was.again)];
        let down = held.iter().position(|(now, was)| *now && !*was);
        let bits: [u32; 5] = match self.device {
            Device::Pad => [button::A, button::B, button::X, button::Y, if keys.again { button::LB } else { button::DOWN }],
            Device::Remote => [button::CLICK, button::RIGHT, button::LEFT, button::UP, if keys.again { button::PLAY_PAUSE } else { button::DOWN }],
            _ => [key::J, key::L, key::K, key::I, if keys.again { key::H } else { key::SPACE }],
        };
        let all = held.iter().zip(bits).filter(|((now, _), _)| *now).fold(0, |sum, (_, bit)| sum | bit);
        let new = down.map_or(0, |i| bits[i]);
        match self.device {
            Device::Touch => {
                input.left = stick;
                if let Some(i) = down {
                    let [l, t, r, f] = page::pads(5, self.wide, self.glass)[i];
                    (input.touch, input.pressed) = ([(l + r) / self.wide - 1.0, 1.0 - (t + f) / HEIGHT], button::A);
                }
            }
            Device::Pad => (input.buttons, input.pressed, input.left) = (all, new, stick),
            Device::Remote => (input.buttons, input.pressed, input.left, input.touching) = (all, new, stick, remote::TURNED),
            _ => {
                let way = |x: f32, more: u32, less: u32| if x > 0.2 { more } else if x < -0.2 { less } else { 0 };
                (input.keys, input.keys_pressed) = (all | way(stick[0], key::RIGHT, key::LEFT) | way(stick[1], key::UP, key::DOWN), new);
            }
        }
        input
    }
}
