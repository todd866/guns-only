//! Who holds what, when several people sit in front of one screen. A place belongs to a person and not to a controller: it
//! outlives a flat battery, and a spare controller can take it up.

use guns_core::{Device, DeviceInput, Held, button};

pub const PLACES: usize = 4;
/// A first controller left alone for this long, in something that one person flies, has been put down for another.
const PUT_DOWN: f64 = 6.0;
/// One person with a remote and a controller changes between them quicker than that: a press, once the other has been still for
/// as long as it takes to reach.
const REACHES: f64 = 0.5;

/// Buttons that say "me too". Back opens the menu for anybody, and Play on a remote may be meant for the music.
const JOINS: u32 = button::A | button::B | button::X | button::Y | button::LB | button::RB | button::OPTIONS | button::CLICK;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Place {
    id: u32,
    model: u32,
    device: Device,
    /// Seconds since it was last touched.
    idle: f64,
    /// Its controller has gone, and somebody or something else has to do the work.
    away: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum News {
    Joined(usize),
    /// The controller has gone.
    Lost(usize),
    Back(usize),
}

/// What everybody does in one picture.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Party {
    /// By place. None is nobody, or somebody whose controller has gone.
    pub hands: [Option<DeviceInput>; PLACES],
    pub news: Vec<News>,
    /// Somebody other than the first has asked for the menu.
    pub menu: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Couch {
    places: [Option<Place>; PLACES],
    /// Everything that was there in the last picture.
    known: Vec<u32>,
}

/// Something is moved or held on purpose.
pub fn in_use(i: &DeviceInput) -> bool {
    let sticks = [i.left, i.right, i.triggers].concat();
    i.buttons | i.pressed | i.keys | i.keys_pressed != 0 || i.touching != 0 || sticks.iter().any(|v| v.abs() > 0.2)
}

fn asks_to_join(i: &DeviceInput) -> bool {
    i.pressed & JOINS != 0 || i.keys_pressed & !guns_core::key::ESCAPE != 0
}

fn asks_for_menu(i: &DeviceInput) -> bool {
    i.pressed & button::MENU != 0 || i.keys_pressed & guns_core::key::ESCAPE != 0
}

impl Couch {
    /// How many people are playing, with or without a working controller.
    pub fn people(&self) -> usize {
        self.places.iter().flatten().count()
    }
    pub fn has(&self, place: usize) -> bool {
        self.places.get(place).is_some_and(|p| p.is_some())
    }
    pub fn device(&self, place: usize) -> Device {
        self.places.get(place).copied().flatten().map_or(Device::None, |p| p.device)
    }
    pub fn model(&self, place: usize) -> u32 {
        self.places.get(place).copied().flatten().map_or(0, |p| p.model)
    }
    /// Whose this controller is, for its lamp and its motors.
    pub fn place_of(&self, id: u32) -> Option<usize> {
        self.places.iter().position(|p| p.is_some_and(|p| p.id == id && !p.away))
    }

    /// This person has had enough. Whoever is left moves up only if the first goes.
    pub fn leave(&mut self, place: usize) {
        if self.people() < 2 || !self.has(place) {
            return;
        }
        self.places[place] = None;
        if place == 0 {
            let next = self.places.iter().position(|p| p.is_some()).unwrap_or(0);
            self.places.swap(0, next);
        }
    }

    /// Give everything that is held to whoever holds it. `shared` when what is being played has room for more than one.
    pub fn sort(&mut self, held: &[Held], shared: bool, dt: f64) -> Party {
        let mut party = Party::default();
        let find = |id: u32| held.iter().find(|h| h.id == id);
        for (i, place) in self.places.iter_mut().enumerate() {
            let Some(p) = place else { continue };
            let here = find(p.id);
            if here.is_none() && !p.away {
                p.away = true;
                party.news.push(News::Lost(i));
            } else if here.is_some() && p.away {
                p.away = false;
                party.news.push(News::Back(i));
            }
            p.idle = if here.is_some_and(|h| in_use(&h.input)) { 0.0 } else { p.idle + dt };
            if let Some(h) = here.filter(|h| h.input.device != 0) {
                p.device = Device::from_u32(h.input.device);
            }
        }

        // Before anybody has done anything the first place goes to whatever suits the game best.
        if self.places[0].is_none() {
            let worth = |h: &&Held| (in_use(&h.input), [0, 3, 2, 1, 1][(h.input.device as usize).min(4)]);
            // The first of equals.
            if let Some(h) = held.iter().rev().max_by_key(worth) {
                // Nobody has touched it yet, so whoever touches something else is the first person and not the second.
                let idle = if in_use(&h.input) { 0.0 } else { f64::INFINITY };
                self.places[0] = Some(Place { idle, ..Place::of(h) });
            }
        }

        for h in held {
            match self.places.iter().position(|p| p.is_some_and(|p| p.id == h.id)) {
                Some(i) => self.used_again(i, h, shared),
                None => self.stranger(h, shared, &mut party),
            }
        }
        for h in held {
            if let Some(i) = self.place_of(h.id) {
                let mut input = h.input;
                if party.news.contains(&News::Joined(i)) || party.news.contains(&News::Back(i)) {
                    // The press that says "me too" says nothing else.
                    (input.pressed, input.keys_pressed) = (0, 0);
                }
                party.menu |= i > 0 && asks_for_menu(&input);
                party.hands[i] = Some(input);
            } else {
                party.menu |= asks_for_menu(&h.input);
            }
        }
        self.known.clear();
        self.known.extend(held.iter().map(|h| h.id));
        party
    }

    /// Somebody who has a place uses their controller. In something for one it may be the first person, who has put the
    /// other down.
    fn used_again(&mut self, i: usize, h: &Held, shared: bool) {
        let first_idle = self.places[0].is_some_and(|p| p.away || p.idle > PUT_DOWN);
        if i > 0 && !shared && first_idle && in_use(&h.input) {
            // Whoever the first was can join again with a press.
            (self.places[0], self.places[i]) = (self.places[i], None);
        }
    }

    /// A controller that is nobody's.
    fn stranger(&mut self, h: &Held, shared: bool, party: &mut Party) {
        let waiting = |same: bool| move |p: &Option<Place>| p.is_some_and(|p| p.away && (!same || h.model != 0 && p.model == h.model));
        let new = !self.known.contains(&h.id);
        let join = asks_to_join(&h.input);
        // The same model has just come back: it is the one that went. Any other has to be pressed.
        let place = self.places.iter().position(waiting(true)).filter(|_| new || join).or_else(|| self.places.iter().position(waiting(false)).filter(|_| join));
        if let Some(i) = place {
            self.places[i] = Some(Place::of(h));
            party.news.push(News::Back(i));
            return;
        }
        let alone = self.people() == 1;
        let other_kind = self.places[0].is_some_and(|p| p.idle > REACHES && p.device != Device::from_u32(h.input.device));
        if alone && !shared && other_kind && h.input.pressed & !button::MENU != 0 {
            self.places[0] = Some(Place::of(h));
            return;
        }
        if alone && !shared && self.places[0].is_some_and(|p| p.idle > PUT_DOWN) {
            if in_use(&h.input) {
                self.places[0] = Some(Place::of(h));
            }
            return;
        }
        if join && let Some(i) = self.places.iter().position(|p| p.is_none()) {
            self.places[i] = Some(Place::of(h));
            party.news.push(News::Joined(i));
        }
    }
}

impl Place {
    fn of(h: &Held) -> Place {
        Place { id: h.id, model: h.model, device: Device::from_u32(h.input.device), idle: 0.0, away: false }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRAME: f64 = 1.0 / 60.0;
    const PAD: DeviceInput = DeviceInput { device: 1, buttons: 0, pressed: 0, keys: 0, keys_pressed: 0, left: [0.0; 2], right: [0.0; 2], triggers: [0.0; 2], touch: [0.0; 2], touching: 0, pads: 1 };
    const REMOTE: DeviceInput = DeviceInput { device: 2, ..PAD };

    fn pad(id: u32) -> Held {
        Held { id, model: 77, input: PAD }
    }
    fn remote(id: u32) -> Held {
        Held { id, model: 5, input: REMOTE }
    }
    fn press(h: Held, b: u32) -> Held {
        Held { input: DeviceInput { pressed: b, buttons: b, ..h.input }, ..h }
    }
    fn steer(h: Held) -> Held {
        Held { input: DeviceInput { left: [0.8, 0.0], ..h.input }, ..h }
    }
    fn wait(c: &mut Couch, held: &[Held], shared: bool, seconds: f64) {
        for _ in 0..(seconds * 60.0) as u32 {
            assert_eq!(c.sort(held, shared, FRAME).news, []);
        }
    }

    #[test]
    fn a_pad_comes_before_the_remote_until_something_is_touched() {
        let mut c = Couch::default();
        c.sort(&[remote(1), pad(2)], false, FRAME);
        assert_eq!((c.device(0), c.people()), (Device::Pad, 1));
        let mut c = Couch::default();
        c.sort(&[press(remote(1), button::CLICK), pad(2)], false, FRAME);
        assert_eq!(c.device(0), Device::Remote);
        // The pad has been lying there all the time.
        let mut c = Couch::default();
        c.sort(&[remote(1), pad(2)], false, FRAME);
        c.sort(&[press(remote(1), button::CLICK), pad(2)], false, FRAME);
        assert_eq!((c.device(0), c.people()), (Device::Remote, 1));
    }

    #[test]
    fn four_join_with_one_press_each_and_a_fifth_has_no_place() {
        let mut c = Couch::default();
        let all: Vec<Held> = (1..=5).map(pad).collect();
        c.sort(&all, true, FRAME);
        for i in 1..5 {
            let mut now = all.clone();
            now[i] = press(now[i], button::A);
            let party = c.sort(&now, true, FRAME);
            assert_eq!(party.news, if i < 4 { vec![News::Joined(i)] } else { vec![] });
            if i < 4 {
                assert_eq!(party.hands[i].unwrap().pressed, 0, "joining is all that it does");
            }
        }
        assert_eq!(c.people(), 4);
        assert_eq!((c.place_of(4), c.place_of(5)), (Some(3), None));
    }

    #[test]
    fn one_person_who_changes_controllers_is_still_one() {
        let mut c = Couch::default();
        c.sort(&[steer(pad(1)), remote(2)], false, FRAME);
        wait(&mut c, &[pad(1), remote(2)], false, 8.0);
        let party = c.sort(&[pad(1), press(remote(2), button::CLICK)], false, FRAME);
        assert_eq!((c.people(), c.device(0), party.hands[0].unwrap().pressed), (1, Device::Remote, button::CLICK));
        // In something for two the same press is somebody else.
        let mut c = Couch::default();
        c.sort(&[steer(pad(1)), remote(2)], true, FRAME);
        wait(&mut c, &[pad(1), remote(2)], true, 8.0);
        c.sort(&[pad(1), press(remote(2), button::CLICK)], true, FRAME);
        assert_eq!((c.people(), c.device(1)), (2, Device::Remote));
    }

    #[test]
    fn whoever_was_taken_for_a_second_person_can_fly_alone() {
        let mut c = Couch::default();
        c.sort(&[steer(pad(1)), remote(2)], false, FRAME);
        c.sort(&[pad(1), press(remote(2), button::CLICK)], false, FRAME);
        assert_eq!(c.people(), 2);
        wait(&mut c, &[pad(1), remote(2)], false, 7.0);
        let party = c.sort(&[pad(1), press(remote(2), button::CLICK)], false, FRAME);
        assert_eq!((c.device(0), party.hands[0].unwrap().pressed), (Device::Remote, button::CLICK));
    }

    #[test]
    fn a_flat_battery_keeps_the_place() {
        let mut c = Couch::default();
        c.sort(&[pad(1), pad(2), remote(3)], true, FRAME);
        c.sort(&[pad(1), press(pad(2), button::A), remote(3)], true, FRAME);
        let party = c.sort(&[pad(1), remote(3)], true, FRAME);
        assert_eq!((party.news, party.hands[1], c.people()), (vec![News::Lost(1)], None, 2));
        wait(&mut c, &[pad(1), remote(3)], true, 30.0);
        // It comes back as something new, of the same model, and nobody presses anything.
        assert_eq!(c.sort(&[pad(1), pad(9), remote(3)], true, FRAME).news, [News::Back(1)]);
        // It goes again, and the remote is picked up in its place.
        c.sort(&[pad(1), remote(3)], true, FRAME);
        let party = c.sort(&[pad(1), press(remote(3), button::CLICK)], true, FRAME);
        assert_eq!((party.news, c.people(), c.device(1)), (vec![News::Back(1)], 2, Device::Remote));
    }

    #[test]
    fn the_first_may_go_and_the_second_plays_on() {
        let mut c = Couch::default();
        c.sort(&[pad(1), pad(2)], true, FRAME);
        c.sort(&[pad(1), press(pad(2), button::X)], true, FRAME);
        let party = c.sort(&[steer(pad(2))], true, FRAME);
        assert_eq!((party.hands[0], party.hands[1].unwrap().left[0]), (None, 0.8));
        c.leave(0);
        assert_eq!((c.people(), c.place_of(2)), (1, Some(0)));
        c.leave(0);
        assert_eq!(c.people(), 1, "the last cannot go");
    }

    #[test]
    fn anybody_opens_the_menu() {
        let mut c = Couch::default();
        c.sort(&[steer(pad(1)), pad(2)], false, FRAME);
        let party = c.sort(&[pad(1), press(pad(2), button::MENU)], false, FRAME);
        assert!(party.menu && c.people() == 1);
        assert!(!c.sort(&[press(pad(1), button::MENU), pad(2)], false, FRAME).menu, "the first has their own way");
    }

    #[test]
    fn nothing_held_is_nobody() {
        let mut c = Couch::default();
        assert_eq!(c.sort(&[], false, FRAME), Party::default());
        c.sort(&[pad(1)], false, FRAME);
        assert_eq!(c.sort(&[], false, FRAME).hands[0], None);
    }
}
