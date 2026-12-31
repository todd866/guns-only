//! Who holds what, when several people sit in front of one screen. A place belongs to a person and not to a controller: it
//! outlives a flat battery, and a spare controller can take it up.

use guns_core::{Device, DeviceInput, Held, button};

pub const PLACES: usize = 4;

// Each seat needs a neutral frame after losing its controller. A held
// trigger on the new pad cannot drive, fire or confirm a rematch.
pub(crate) fn wait_for_release(waiting: bool, connected: bool, held: bool) -> bool {
    !connected || (waiting && held)
}
/// Observe physical input before the game or the join mask can manufacture
/// a neutral frame. A spare can replace a dead pad within the same poll.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(crate) enum LocalPad { #[default] Ready, Missing, Held, ChooseLeft, ChooseRight }

impl LocalPad {
    fn held(h: &DeviceInput) -> bool {
        h.buttons | h.pressed | h.keys | h.keys_pressed != 0
            || h.triggers.iter().any(|&v| v > 0.05)
            || h.left.iter().chain(&h.right).any(|v| v.abs() > 0.1)
    }

    pub(crate) fn observe(&mut self, party: &Party, seat: usize) {
        let input = party.hands[seat].as_ref();
        let held = input.is_some_and(Self::held);
        let waiting = *self != Self::Ready || party.news.contains(&News::Back(seat));
        *self = if !wait_for_release(waiting, input.is_some(), held) { Self::Ready }
            else if input.is_none() { Self::Missing } else { Self::Held };
    }

    pub(crate) fn hint(self) -> Option<&'static str> {
        match self {
            Self::ChooseLeft => Some("P1  PRESS A"),
            Self::ChooseRight => Some("P2  PRESS X"),
            Self::Missing => Some("RECONNECT OR PRESS A ON A SPARE"),
            Self::Held => Some("RELEASE CONTROLS"),
            Self::Ready => None,
        }
    }
}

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
    pad: LocalPad,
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
    // Extra players keep their seats for the next four-player activity.
    exploring: bool,
    // Keep the second prompt stable after the first child has chosen.
    choosing_sides: bool,
    /// Everything that was there in the last picture.
    known: Vec<u32>,
}

/// Something is moved or held on purpose.
pub fn in_use(i: &DeviceInput) -> bool {
    let sticks = [i.left, i.right, i.triggers].concat();
    i.buttons | i.pressed | i.keys | i.keys_pressed != 0 || i.touching & 1 != 0 || sticks.iter().any(|v| v.abs() > 0.2)
}

fn asks_to_join(i: &DeviceInput) -> bool {
    i.pressed & JOINS != 0 || i.keys_pressed & !guns_core::key::ESCAPE != 0
}

fn asks_for_menu(i: &DeviceInput) -> bool {
    i.pressed & button::MENU != 0 || i.keys_pressed & guns_core::key::ESCAPE != 0
}

// Keep in step with core/lean/Couch.lean. An untouched device is only a
// display default. Once two people have joined, inactivity never swaps them.
fn tv_route(shared: bool, exploring: bool, menu: bool, paired: bool, untouched: bool, active: bool) -> (bool, bool, usize) {
    (shared || exploring || menu || paired, !paired && untouched && active, if exploring { 2 } else { PLACES })
}

pub(crate) fn menu_winner(first: bool, next: bool) -> u8 {
    if first { 1 } else if next { 2 } else { 0 }
}

impl Couch {
    pub fn sort_tv(&mut self, held: &[Held], shared: bool, exploring: bool, menu: bool, dt: f64) -> Party {
        let untouched = self.places[0].is_some_and(|p| p.idle.is_infinite());
        let (protect, clear, capacity) = tv_route(shared, exploring, menu, self.people() > 1, untouched, held.iter().any(|h| in_use(&h.input)));
        if clear { self.places[0] = None; }
        self.seat(held, protect, dt, capacity)
    }

    /// A pad may still report a held stick or trigger after the app wakes.
    /// Preserve ownership and let each player release independently.
    pub(crate) fn wait_for_neutral(&mut self) {
        for place in self.places.iter_mut().flatten() {
            if place.pad == LocalPad::Ready { place.pad = LocalPad::Held; }
        }
    }

    pub(crate) fn controller_returned(&mut self, id: u32) {
        if let Some(seat) = self.place_of(id)
            && let Some(place) = &mut self.places[seat]
            && place.pad == LocalPad::Ready
        {
            place.pad = LocalPad::Held;
        }
    }

    /// A swap or a return to the parked cars changes what a trigger controls.
    /// Preserve the neutral sample of a player who already let go.
    pub(crate) fn handoff(&mut self, hands: &[Option<DeviceInput>; PLACES]) {
        if self.people() != 2 { return }
        for (seat,hand) in hands.iter().enumerate() {
            self.handoff_seat(seat,hand.as_ref());
        }
    }

    pub(crate) fn handoff_seat(&mut self, seat: usize, hand: Option<&DeviceInput>) {
        if let Some(p) = &mut self.places[seat] && p.pad == LocalPad::Ready && hand.is_some_and(LocalPad::held) {
            p.pad = LocalPad::Held;
        }
    }

    /// Recovery belongs to a seat across pause, activities and nested returns.
    /// Keep ownership and device identity, but withhold commands until release.
    pub(crate) fn guard_controls(&mut self, party: &mut Party) -> [LocalPad; PLACES] {
        let mut states = [LocalPad::Ready; PLACES];
        for (i, slot) in self.places.iter_mut().take(if self.exploring { 2 } else { PLACES }).enumerate() {
            let Some(place) = slot else { continue };
            place.pad.observe(party, i);
            states[i] = place.pad;
            if place.pad != LocalPad::Ready { party.hands[i] = None; }
        }
        for (i, state) in states.iter_mut().take(2).enumerate() {
            if let Some(choice) = self.choice_for(i) { *state = choice; }
        }
        states
    }

    // If the OS re-created both identical controllers, their order cannot
    // identify the children. An original device returning still wins by ID.
    fn needs_choice(&self) -> bool {
        self.exploring && matches!((self.places[0], self.places[1]),
            (Some(a), Some(b)) if a.away && b.away && a.device == Device::Pad
                && b.device == Device::Pad && a.model == b.model)
    }

    fn choice_for(&self, i: usize) -> Option<LocalPad> {
        (self.choosing_sides && self.places[i]?.away)
            .then_some(if i == 0 { LocalPad::ChooseLeft } else { LocalPad::ChooseRight })
    }

    pub(crate) fn pause_recovery(&self) -> [Option<&'static str>; 2] {
        if !self.exploring || self.people() != 2 { return [None; 2]; }
        [0, 1].map(|i| match self.choice_for(i).unwrap_or(self.places[i]?.pad) {
            choice @ (LocalPad::ChooseLeft | LocalPad::ChooseRight) => choice.hint(),
            LocalPad::Missing => Some(if i == 0 { "P1 RECONNECT OR A" } else { "P2 RECONNECT OR A" }),
            LocalPad::Held => Some(if i == 0 { "P1  LET GO" } else { "P2  LET GO" }),
            _ => None,
        })
    }

    pub fn keep_only(&mut self, seat: usize) {
        if let Some(owner) = self.places[seat] {
            self.places.fill(None);
            self.places[0] = Some(owner);
        }
    }

    pub fn swap_drivers(&mut self) {
        if self.has(0) && self.has(1) { self.places.swap(0, 1); }
    }

    fn active(&self) -> &[Option<Place>] {
        if self.exploring { &self.places[..2] } else { &self.places }
    }

    /// How many people are playing, with or without a working controller.
    pub fn people(&self) -> usize {
        self.active().iter().flatten().count()
    }
    pub fn has(&self, place: usize) -> bool {
        self.active().get(place).is_some_and(|p| p.is_some())
    }
    pub fn device(&self, place: usize) -> Device {
        self.active().get(place).copied().flatten().map_or(Device::None, |p| p.device)
    }
    pub fn model(&self, place: usize) -> u32 {
        self.active().get(place).copied().flatten().map_or(0, |p| p.model)
    }
    /// Whose this controller is, for its lamp and its motors.
    pub fn place_of(&self, id: u32) -> Option<usize> {
        self.active().iter().position(|p| p.is_some_and(|p| p.id == id && !p.away))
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
        self.seat(held, shared, dt, PLACES)
    }

    fn seat(&mut self, held: &[Held], shared: bool, dt: f64, capacity: usize) -> Party {
        if capacity == 2 && !self.exploring && !self.has(1)
            && let Some(next) = (2..PLACES).find(|&i| self.has(i)) {
            self.places.swap(1, next);
        }
        self.exploring = capacity == 2;
        let mut party = Party::default();
        let find = |id: u32| held.iter().find(|h| h.id == id);
        for (i, place) in self.places[..capacity].iter_mut().enumerate() {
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

        // Count candidates before anyone claims a seat. A press earlier in
        // this frame must not make an ambiguous match appear unique.
        let before = self.places;
        let choose = choice_pending(self.needs_choice(), self.choosing_sides,
            self.exploring && self.people() == 2, self.active().iter().flatten().any(|p| p.away));
        // Reserve unique returns before a spare's join press can claim the
        // first empty side. Count against the original poll, including seats
        // temporarily hidden during a two-player trip.
        for (i, seat) in before[..capacity].iter().enumerate() {
            let Some(lost) = seat.filter(|p| p.away) else { continue };
            let missing = before[..capacity].iter().flatten()
                .filter(|p| p.away && p.model == lost.model).count();
            let mut arriving = held.iter().filter(|h| h.model == lost.model
                && !self.known.contains(&h.id) && !before.iter().flatten().any(|p| p.id == h.id));
            if reserve_return(choose, lost.model, missing, arriving.clone().count())
                && let Some(h) = arriving.next() {
                self.places[i] = Some(Place::of(h));
                party.news.push(News::Back(i));
            }
        }
        let request = |h: &Held| {
            if before[..2].iter().flatten().any(|p| p.id == h.id) { return None; }
            // The remote has a centre click but no X. Give it the vacant
            // place, preferring the left only when both are available.
            if h.input.pressed & button::CLICK != 0 {
                return before[..2].iter().position(|p| p.is_some_and(|p| p.away));
            }
            let i = requested_side(&h.input)?;
            before[i].is_some_and(|p| p.away).then_some(i)
        };
        for h in held {
            match self.active().iter().position(|p| p.is_some_and(|p| p.id == h.id)) {
                Some(i) if before[i].is_some_and(|p| p.id != h.id) => continue,
                Some(i) => self.used_again(i, h, shared),
                None => {
                    if choose {
                        // Resolve every request against the same snapshot. Two
                        // requests for the same side cannot silently swap seats.
                        let Some(i) = request(h) else { continue };
                        if held.iter().filter(|other| request(other) == Some(i)).count() != 1 {
                            continue;
                        }
                        self.places[i] = Some(Place::of(h));
                        party.news.push(News::Back(i));
                    } else {
                        self.stranger(h, shared, &mut party);
                    }
                    // A waiting controller may have taken over a missing hand.
                    if self.place_of(h.id).is_some() {
                        for p in &mut self.places[capacity..] {
                            if p.is_some_and(|p| p.id == h.id) { *p = None; }
                        }
                    }
                }
            }
        }
        self.choosing_sides = choose && self.active().iter().flatten().any(|p| p.away);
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
        let join = asks_to_join(&h.input);
        // If model alone cannot identify the pair, wait for a button.
        let place = self.active().iter().position(waiting(true))
            .or_else(|| self.active().iter().position(waiting(false))).filter(|_| join);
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
        // A spare can recover a lost controller above, even when every pane is taken.
        if join && let Some(i) = self.active().iter().position(|p| p.is_none()) {
            self.places[i] = Some(Place::of(h));
            party.news.push(News::Joined(i));
        }
    }
}

fn choice_pending(start: bool, pending: bool, paired: bool, missing: bool) -> bool {
    paired && missing && (start || pending)
}

fn side_choice(left: bool, right: bool) -> Option<usize> {
    match (left, right) {
        (true, false) => Some(0),
        (false, true) => Some(1),
        _ => None,
    }
}

fn requested_side(i: &DeviceInput) -> Option<usize> {
    side_choice(i.pressed & button::A != 0, i.pressed & button::X != 0)
}

fn reserve_return(choosing: bool, model: u32, missing: usize, arriving: usize) -> bool {
    !choosing && model != 0 && missing == 1 && arriving == 1
}

impl Place {
    fn of(h: &Held) -> Place {
        Place { id: h.id, model: h.model, device: Device::from_u32(h.input.device), idle: 0.0, away: false, pad: LocalPad::Ready }
    }
}

#[test]
fn tv_routes_match_lean() {
    let mut rows = String::new();
    for mask in 0u32..64 {
        let [s, e, m, p, u, a] = [32, 16, 8, 4, 2, 1].map(|bit| mask & bit != 0);
        let (protect, clear, capacity) = tv_route(s, e, m, p, u, a);
        rows.push_str(&format!("{protect} {clear} {capacity} {}\n", menu_winner(u, a)));
    }
    for missing in 0..=3 {
        for arriving in 0..=3 {
            for choosing in [false, true] {
                for model in [1, 0] {
                    rows.push_str(&format!("{}\n", reserve_return(choosing, model, missing, arriving)));
                }
            }
        }
    }
    for left in [false, true] {
        for right in [false, true] {
            rows.push_str(&format!("{}\n", side_choice(left, right).map_or(0, |i| i + 1)));
        }
    }
    for mask in 0..16 {
        let [start, pending, paired, missing] = [8, 4, 2, 1].map(|bit| mask & bit != 0);
        rows.push_str(&format!("{}\n", choice_pending(start, pending, paired, missing)));
    }
    assert_eq!(rows, include_str!("../../../lean/vectors/couch.txt"));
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
    fn four_seats_survive_a_two_pane_trip_without_hidden_menu_input() {
        let mut c = Couch::default();
        let hands = [pad(1), pad(2), remote(3), pad(4)];
        c.sort_tv(&[steer(pad(1)), pad(2), remote(3), pad(4)], false, false, true, FRAME);
        let join = [pad(1), press(pad(2), button::A), press(remote(3), button::CLICK), press(pad(4), button::A)];
        c.sort_tv(&join, false, false, true, FRAME);
        assert_eq!(c.people(), 4);
        c.sort_tv(&hands, true, true, false, FRAME);
        let menu = c.sort_tv(&join, true, true, true, FRAME);
        assert_eq!(c.people(), 2);
        assert_eq!(menu.hands.map(|h| h.is_some()), [true, true, false, false]);
        assert_eq!([c.place_of(3), c.place_of(4)], [None, None]);
        assert_eq!(c.device(2), Device::None);
        let back = c.sort_tv(&hands, true, false, true, FRAME);
        assert_eq!(back.news, []);
        assert_eq!(hands.map(|h| c.place_of(h.id)), [Some(0), Some(1), Some(2), Some(3)]);
    }

    #[test]
    fn a_waiting_player_can_replace_a_missing_pad_without_owning_two_seats() {
        let mut c = Couch::default();
        c.sort(&[pad(1)], true, FRAME);
        c.sort(&[pad(1), press(pad(2), button::A), press(remote(3), button::CLICK)], true, FRAME);
        c.sort_tv(&[pad(1), remote(3)], true, true, false, FRAME);
        let recover = c.sort_tv(&[pad(1), press(remote(3), button::CLICK)], true, true, false, FRAME);
        assert_eq!(recover.news, [News::Back(1)]);
        assert_eq!(recover.hands[1].unwrap().pressed, 0);
        c.sort_tv(&[pad(1), remote(3)], true, false, true, FRAME);
        assert_eq!(c.people(), 2);
        assert_eq!(c.place_of(3), Some(1));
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
    fn two_spares_can_choose_opposite_sides_in_either_order() {
        for reverse in [false, true] {
            let mut c = Couch::default();
            let mut poll = |hands: &[Held]| {
                let mut party = c.sort_tv(hands, true, true, false, FRAME);
                let states = c.guard_controls(&mut party);
                (party, states)
            };
            poll(&[press(pad(1),button::A), pad(2)]);
            poll(&[pad(1), press(pad(2),button::A)]);
            let (_, states) = poll(&[]);
            assert_eq!(states[0].hint(), Some("P1  PRESS A"));
            assert_eq!(states[1].hint(), Some("P2  PRESS X"));
            for key in [button::A, button::X, button::A | button::X, button::B] {
                let (party, _) = poll(&[press(pad(3),key), press(pad(4),key)]);
                assert!(party.news.is_empty());
                poll(&[pad(3), pad(4)]);
            }
            let mut claims = [press(pad(3),button::X), press(pad(4),button::A)];
            if reverse { claims.reverse(); }
            let (party, states) = poll(&claims);
            assert_eq!(states[..2], [LocalPad::Held; 2]);
            assert!(party.hands.iter().all(Option::is_none));
            let (party, _) = poll(&[pad(4), pad(3)]);
            assert!(party.hands[..2].iter().all(Option::is_some));
            assert_eq!((c.place_of(4),c.place_of(3)), (Some(0),Some(1)));
        }
    }

    #[test]
    fn staggered_spares_keep_the_other_prompt_and_cannot_take_the_occupied_side() {
        for first in 0..2 {
            let mut c = Couch::default();
            let poll = |c: &mut Couch, hands: &[Held]| {
                let mut party = c.sort_tv(hands, true, true, true, FRAME);
                c.guard_controls(&mut party)
            };
            poll(&mut c, &[press(pad(1), button::A), pad(2)]);
            poll(&mut c, &[pad(1), press(pad(2), button::A)]);
            poll(&mut c, &[]);
            let keys = [button::A, button::X];
            let remaining = 1 - first;
            let prompt = c.pause_recovery()[remaining];
            assert!(prompt.is_some());
            poll(&mut c, &[press(pad(3), keys[first])]);
            assert_eq!(c.place_of(3), Some(first));
            for key in [0, keys[first], button::B, button::A | button::X] {
                let states = poll(&mut c, &[press(pad(4), key), pad(3)]);
                assert_eq!(c.place_of(4), None);
                assert_eq!(states[remaining].hint(), prompt);
                assert_eq!(c.pause_recovery()[remaining], prompt);
                assert_eq!(c.pause_recovery()[first], None);
            }
            poll(&mut c, &[pad(3), pad(4)]);
            poll(&mut c, &[pad(3), press(pad(4), keys[remaining])]);
            assert_eq!(c.place_of(4), Some(remaining));
            assert_eq!(c.place_of(3), Some(first));
            poll(&mut c, &[pad(3), pad(4)]);
            assert_eq!(c.pause_recovery(), [None; 2]);
            // Later single-pad losses still use normal automatic replacement.
            poll(&mut c, &[pad(3), pad(5)]);
            assert_eq!(c.place_of(5), Some(remaining));
        }
    }

    #[test]
    fn a_waiting_spare_cannot_displace_a_unique_return_of_the_same_model() {
        for reverse in [false, true] {
            let mut c = Couch::default();
            c.sort_tv(&[steer(pad(1)), pad(2), pad(3)], true, true, false, FRAME);
            c.sort_tv(&[pad(1), press(pad(2), button::A), pad(3)], true, true, false, FRAME);
            let mut hands = [press(pad(3), button::A), pad(2), steer(pad(4))];
            if reverse { hands.reverse(); }
            let mut party = c.sort_tv(&hands, true, true, false, FRAME);
            assert_eq!(party.news, [News::Lost(0), News::Back(0)]);
            assert_eq!([4, 2, 3].map(|id| c.place_of(id)), [Some(0), Some(1), None]);
            assert_eq!(c.guard_controls(&mut party)[0], LocalPad::Held);
            assert!(party.hands[0].is_none() && party.hands[1].is_some());
        }
    }

    #[test]
    fn a_hidden_player_returning_idle_keeps_their_original_seat() {
        let mut c = Couch::default();
        c.sort(&[steer(pad(1)), press(remote(2), button::CLICK), press(pad(3), button::A)], true, FRAME);
        c.sort_tv(&[remote(2)], true, true, false, FRAME);
        let party = c.sort_tv(&[pad(3), remote(2)], true, true, false, FRAME);
        assert!(party.hands[0].is_none());
        c.sort(&[pad(1), remote(2), pad(3)], true, FRAME);
        assert_eq!([1, 2, 3].map(|id| c.place_of(id)), [Some(0), Some(1), Some(2)]);
    }

    #[test]
    fn matching_pads_need_a_press_when_identity_is_lost() {
        for reversed in [false, true] {
            let mut c = Couch::default();
            c.sort(&[pad(1), pad(2)], true, FRAME);
            c.sort(&[pad(1), press(pad(2), button::A)], true, FRAME);
            c.sort(&[], true, FRAME);
            let mut arrivals = [pad(4), pad(3)];
            if reversed { arrivals.reverse(); }
            assert!(c.sort(&arrivals, true, FRAME).news.is_empty());
            for (seat, id) in [1, 2].into_iter().enumerate() {
                assert!(c.places[seat].is_some_and(|p| p.id == id && p.away));
            }
            assert_eq!(c.sort(&[pad(4), press(pad(3), button::A)], true, FRAME).news, [News::Back(0)]);
            assert_eq!(c.sort(&[press(pad(4), button::A), pad(3)], true, FRAME).news, [News::Back(1)]);
            assert_eq!((c.place_of(3), c.place_of(4)), (Some(0), Some(1)));
        }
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
