//! Ordinary flight instruments: how fast, how high, which way, and where the jet is going. Then the
//! menus, and a card that says what the controls do.

pub(crate) mod combiner;
pub(crate) mod awareness;

// Distance, cross-track and glide path limits in metres for the landing exercise.
const FINAL_CHECK: [f64; 3] = guns_core::frame::ApproachFrame::FINAL_CHECK;
use crate::sheet;
use crate::camera::View;
use crate::career::Career;
use crate::circuit::{CLEAR, GEAR_LIMIT, aerobrake};
use crate::mission::page;
use crate::glass::{self, Glass};
use crate::ground_marks;
use crate::helo_play::HeloPlay;
use crate::helo_view::{self, Seen};
use crate::pair::Pair;
use crate::land::Land;
use crate::choose::{self, Chooser};
use crate::menu::{Daily, Choice, Menu, Page};
use crate::runway::{GLIDE, Landing, Runway, Touchdown};
use crate::remote::{self, Part};
use crate::remote_art;
use crate::settings::{Settings, Steer};
use crate::teach::caption::{self, Hold};
use crate::teach::grip;
use crate::teach::{Caption, Item, Teacher, Toward};
use crate::{comfort::Desk, desk};
use crate::timing::Second;
use guns_core::frame::{Leg, Side};
use guns_core::math::{TAU, cos, remainder, tan};
use guns_core::units::{FT, KT, NM, deg, to_deg, to_ft, to_kt};
use guns_core::{Device, Frame, JetFrame, JetKind, V3};
use guns_flight::Handling;
use guns_flight::helo::Help;
use guns_render::Camera;
use guns_render::overlay::{Align, HEIGHT, Ink, Overlay};

/// A card of words that can be laid over the picture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Card {
    Controls,
    Credits,
    /// How a phone is to be steered, asked once.
    Steer,
}

pub struct Shown<'a> {
    pub circuit: Option<bool>,
    pub menu: &'a Menu,
    pub frame: &'a Frame,
    pub camera: Camera,
    pub view: View,
    pub settings: &'a Settings,
    pub device: Device,
    pub card: Option<Card>,
    pub note: Option<&'static str>,
    pub crashed: Option<f64>,
    /// What broke it, in words, if there is something to learn.
    pub fault: Option<&'static str>,
    /// The helicopter, when it is flown and not the jet.
    pub helo: Option<&'a HeloPlay>,
    /// The tug or the truck, when it is that.
    pub wheels: Option<(&'a crate::wheels::Wheels, crate::wheels::page::View<'a>)>,
    /// On foot, or in his truck.
    pub foot: Option<(&'a crate::foot::Foot, crate::foot::page::View<'a>)>,
    /// The small drone.
    pub quad: Option<(&'a crate::quad::Practice, crate::quad::page::View<'a>)>,
    /// Firefighting drones launched from a parked truck roof.
    pub fire_drones: Option<(&'a crate::blaze::drones::Flock, crate::blaze::drones::page::View)>,
    /// The rally stage.
    pub rally: Option<(&'a crate::rally::Rally, Option<Glass>)>,
    /// A jet on tow, when it is that.
    pub tow: Option<(&'a crate::tow::Tow, crate::tow::page::View<'a>)>,
    /// Two people with a jet each.
    pub pair: Option<&'a Pair>,
    /// Two jets with one radio, when it is that.
    pub nordo: Option<&'a crate::nordo::Nordo>,
    /// The C-17 on the ground, when it is that.
    pub back: Option<(&'a crate::back::Back, crate::back::page::View<'a>)>,
    /// The small aeroplane on the river.
    pub bush: Option<(&'a crate::bush::Bush, crate::bush::page::View<'a>)>,
    /// The pylon air race over Alaskan water.
    pub race: Option<(&'a crate::race::AirRace, crate::race::page::View<'a>)>,
    pub air_fire: Option<(&'a crate::blaze::air::AirFire, &'a crate::blaze::Blaze, crate::blaze::air::page::View)>,
    /// What each of several people has to try.
    pub sofa: &'a crate::teach::sofa::Sofa,
    /// Whoever last did something in the menu: a place on the couch.
    pub chooser: usize,
    pub recovery: [Option<&'static str>; 2],
    pub land: &'a dyn Land,
    /// The jet's own stick is in the player's hands: nothing levels the wings, and the card of controls says so.
    pub own: bool,
    /// The dogfight, and the last word said on the radio in it.
    pub fight: (&'a crate::dogfight::Fight, Option<(crate::mission::words::Line, f64)>),
    /// World position of the padlocked aircraft, when padlock view is locked.
    pub padlock: Option<V3>,
    pub runway: Option<Runway>,
    /// The last landing, once its grade is sure.
    pub landed: Option<(Landing, Touchdown)>,
    /// And whether he can drive back to the ramp from there.
    pub way_back: bool,
    /// What the next press does, when there is one thing to do and no list: home, or out of the jet.
    pub asks: Option<&'static str>,
    /// The jet brings itself down to the runway after a fight, and he may lean on it.
    pub brought: bool,
    /// Calibrated airspeed to raise the nose at, m/s.
    pub rotate: f64,
    /// The mission being flown.
    pub mission: Option<page::View<'a>>,
    /// The photograph of the album that is open.
    pub album: (&'a Career, usize, bool),
    /// Away from the valley, where the album is.
    pub north: bool,
    /// How much of the picture is hidden in white, 0..1.
    pub veil: f32,
    pub timing: Option<&'a Second>,
    pub machine: &'a str,
    /// The station that the radio in a truck is at.
    pub radio: &'a str,
    /// What a press of the remote's middle does to the speed, by the number.
    pub boost: &'static str,
    /// Nobody can say what is printed on the buttons of a controller that is used.
    pub by_place: bool,
    /// State of the faint corner controller picture.
    pub diagram: crate::diagram::DiagramView,
    pub space_rows: Option<&'static [(&'static str, &'static str)]>,
    pub learn: Learn<'a>,
    /// The phone it is drawn for, if it is one.
    pub glass: Option<Glass>,
}

/// What is being taught, which decides how much of the display there is.
pub struct Learn<'a> {
    pub teacher: &'a Teacher,
    pub caption: Caption,
    /// What there is to try, what the hands are doing, and whether to draw that.
    pub play: Option<&'a crate::teach::play::Play>,
    pub grip: crate::teach::Grip,
    pub hands: bool,
    pub desk: Option<Desk>,
    /// The mail, while somebody is at it.
    pub office: Option<(&'a crate::inbox::office::Office, &'a crate::inbox::Inbox)>,
    /// The line lit on the page of things to fly, while it is open.
    pub elsewhere: Option<Chooser>,
    /// Words on the radio, and whether the player may say the next ones.
    pub radio: (Option<&'a crate::tower::Said>, bool),
    /// Where a thumb has put the ring the jet flies to.
    pub ring: Option<V3>,
    /// Too early to talk of runways.
    pub no_runway: bool,
    /// Has not yet landed by themselves.
    pub learner: bool,
    /// How to leave the lesson, for the first few seconds.
    pub way_out: bool,
    /// Learning to land: whether to show the way to fly, and the angle and speed to fly it at.
    pub landing: Option<(bool, bool)>,
    /// Seconds, for whatever moves.
    pub time: f64,
}

impl Learn<'_> {
    /// Something stands above the words: the way out, or what the compass is.
    pub fn above(&self) -> bool {
        self.way_out || self.teacher.lit(Item::Compass).is_some()
    }
}

impl Shown<'_> {
    pub fn sees(&self, item: Item) -> bool {
        // Direct entry into the circuit can bypass every teaching flight.
        // The pilot still needs the same glass with the hints switched off.
        if self.circuit.is_some() && combiner::fitted(self)
            && matches!(item, Item::Compass | Item::Speed | Item::Height | Item::Power
                | Item::Ladder | Item::Ground | Item::Load | Item::Runway)
        {
            return true;
        }
        // Out of a fight and on the way down to land, whatever he has been taught.
        if self.brought && !matches!(item, Item::Load | Item::Power) {
            return true;
        }
        // Open air, dogfights, rejoins and duels always show speed and power so the power bar is always readable.
        let needed = matches!(item, Item::Speed | Item::Power) && (self.own || self.fight.0.phase.has_him() || self.mission.as_ref().is_some_and(|m| m.run.rejoin().is_some() || m.run.duel().is_some()));
        // The trail departure and the laps of the runway are flown on the numbers, and the calls in the first are read off them.
        let numbers = matches!(item, Item::Speed | Item::Power | Item::Height | Item::Compass) && self.mission.as_ref().is_some_and(|m| m.run.trail().is_some() || m.run.closed().is_some());
        // With the wheels out or on the ground there is a speed to keep to, and the words say so: to lift the nose, to touch down.
        let jet = &self.frame.player;
        let wheels = item == Item::Speed && !self.frame.taxi.on
            && (jet.on_ground || jet.surfaces.gear_status() != guns_core::frame::GearIndication::Up);
        let flight = combiner::fitted(self) && !self.learn.learner && self.mission.is_none()
            && matches!(item, Item::Compass | Item::Speed | Item::Height | Item::Ladder | Item::Ground | Item::Load);
        flight || needed || numbers || wheels || self.learn.teacher.shows(item)
    }
}

pub const GREEN: Ink = [0.10, 1.0, 0.22, 0.95];
pub const WHITE: Ink = [0.92, 0.95, 1.0, 1.0];
pub const QUIET: Ink = [0.55, 0.62, 0.72, 1.0];
pub const AMBER: Ink = [1.0, 0.45, 0.04, 1.0];
pub const EDGE: Ink = [0.0, 0.02, 0.03, 0.55];
pub const CARD: Ink = [0.004, 0.010, 0.020, 0.72];

/// Televisions may cut off the edges of the picture. Nothing goes closer to a side than this.
pub const SAFE: f32 = 90.0;
const MIDDLE: f32 = HEIGHT * 0.5;

/// Only the picture remembers when advice appeared. A new flight starts its own clock.
#[derive(Default)]
pub(crate) struct Advice(std::cell::RefCell<(String, f64)>);

impl Advice {
    fn visible(&self, words: &str, now: f64) -> bool {
        let mut last = self.0.borrow_mut();
        if last.0 != words || now < last.1 {
            *last = (words.to_owned(),now);
        }
        now-last.1 < 6.
    }
}

pub fn draw(s: &Shown, display: (u32, u32)) -> Overlay {
    picture(s,display,&Advice::default())
}

pub(crate) fn picture(s: &Shown, display: (u32, u32), advice_time: &Advice) -> Overlay {
    crate::words::install();
    let mut o = Overlay::new(display);
    o.by_place = s.by_place;
    if s.helo.is_some() && s.crashed.is_some() && s.menu.page == Page::Flying {
        let words = s.fault.unwrap_or("TOO HARD");
        let wide = (o.width-48.).min(640.);
        let left = (o.width*0.26-wide*0.5).max(24.);
        sheet::card(&mut o, [left,426.], [wide,100.]);
        sheet::fact(&mut o, [left+20.,476.,wide-40.], 1., words, false);
        return o;
    }
    if s.fight.0.waits && s.menu.page == Page::Flying {
        crate::dogfight::page::how(&mut o, s.fight.0, s.device, HEIGHT * 0.74);
        return o;
    }
    if s.fight.0.out.is_some() && s.menu.page == Page::Flying {
        crate::dogfight::page::draw(&mut o, s, WHITE);
        return o;
    }
    if s.veil > 0.0 {
        let wide = o.width;
        o.panel([0.0, 0.0], [wide, HEIGHT], 0.0, [0.80, 0.74, 0.66, s.veil]);
    }
    match (s.menu.page, &s.mission) {
        (Page::Viewing, Some(m)) => page::viewing(&mut o, m, display),
        (Page::Album, _) => page::album(&mut o, s.album.0, s.album.1, s.album.2, display, s.device, s.glass.as_ref()),
        _ => {}
    }
    let navigation = combiner::navigation::active(s);
    // The numbers wait while there is a menu: under it they could not be read, and neither could the menu.
    let seen = s.menu.page == Page::Flying && s.pair.is_none();
    if let Some(pair) = s.pair.filter(|_| s.menu.page == Page::Flying) {
        let ships = pair.panes();
        let panes = guns_render::panes::cut(display, ships.len());
        let cameras: Vec<Camera> = ships.iter().zip(&panes).map(|(ship, [_, _, w, h])| pair.camera(*ship, f64::from(*w) / f64::from((*h).max(1))).0).collect();
        crate::pair::page::draw(&mut o, pair, &panes, &cameras, s, display);
    }
    if let Some((tow, view)) = &s.tow {
        if s.menu.page == Page::Flying {
            crate::tow::page::draw(&mut o, tow, view);
        }
    } else if let Some((quad, view)) = &s.quad {
        if s.menu.page == Page::Flying {
            crate::quad::page::draw(&mut o, quad, view);
        }
    } else if let Some((rally, glass)) = &s.rally {
        if s.menu.page == Page::Flying {
            crate::rally::page::draw(&mut o, rally, *glass);
        }
    } else if let Some((foot, view)) = &s.foot {
        if s.menu.page == Page::Flying {
            crate::foot::page::draw(&mut o, foot, view);
        }
    } else if let Some((flock, view)) = &s.fire_drones {
        if s.menu.page == Page::Flying {
            crate::blaze::drones::page::draw(&mut o, flock, view);
            return o;
        }
    } else if let Some((wheels, view)) = &s.wheels {
        if s.menu.page == Page::Flying {
            crate::wheels::page::draw(&mut o, wheels, view);
            if wheels.awaiting_pickup() { return o; }
            if wheels.is_open_world() && (!wheels.is_walking() || wheels.explore.map_view == crate::wheels::explore::MapView::Full) {
                // Free drive returns before the flight overlays. A solo
                // driver can still ask for the pad diagram with L3.
                if wheels.panes() == 1 && wheels.explore.map_view != crate::wheels::explore::MapView::Full {
                    crate::diagram::draw(&mut o, s);
                }
                return o;
            }
        }
    } else if let Some(nordo) = s.nordo {
        if s.menu.page == Page::Flying {
            crate::nordo::page::draw(&mut o, nordo, s.glass);
        }
    } else if let Some((back, view)) = &s.back {
        if s.menu.page == Page::Flying {
            crate::back::page::draw(&mut o, back, view);
        }
    } else if let Some((bush, view)) = &s.bush {
        if s.menu.page == Page::Flying {
            crate::bush::page::draw(&mut o, bush, view);
        }
    } else if let Some((air, blaze, view)) = &s.air_fire {
        if s.menu.page == Page::Flying {
            let panes = air.panes();
            if panes.len() > 1 {
                let rects = guns_render::panes::cut(display, panes.len());
                crate::blaze::air::page::draw_panes(&mut o, air, blaze, &rects, display, view.feet);
            } else {
                crate::blaze::air::page::draw(&mut o, air, blaze, view);
            }
        }
    } else if let Some((race, view)) = &s.race {
        if s.menu.page == Page::Flying {
            if race.racers.len() > 1 {
                let panes = guns_render::panes::cut(display, race.panes().len());
                let cameras: Vec<Camera> = race.panes().into_iter().map(|p| race.camera(p, view.land)).collect();
                crate::race::page::draw_panes(&mut o, race, &panes, &cameras, view.land, display);
            } else {
                crate::race::page::draw(&mut o, race, view);
            }
        }
    } else if let Some(helo) = s.helo.filter(|_| seen) {
        let inside = s.view == View::Cockpit;
        let (flight, small) = (&helo.flight, s.glass.is_some());
        if let Some(storm) = &helo.storm && s.menu.page == Page::Flying && s.crashed.is_none() {
            storm.draw(&mut o, s);
        }
        let raid_engaged = helo.raid.as_ref().is_some_and(|r| r.engaged);
        if helo.storm.is_none() && helo.scene.is_none() && helo.crew.is_none() && (!raid_engaged || inside) {
            helo_view::write(&mut o, &Seen { flight, frame: s.frame, camera: &s.camera, land: s.land, inside, feet: false, small, middle: helo.hands.middle() });
        }
        if let Some(raid) = helo.raid.as_ref().filter(|r| r.engaged) && s.menu.page == Page::Flying && s.crashed.is_none() {
            crate::raid::page::draw(&mut o, raid, &s.frame.player, &s.camera, s.device, inside);
        }
        if let Some(g) = s.glass.as_ref().filter(|_| helo.scene.is_none() && helo.storm.is_none() && !raid_engaged) {
            glass::helicopter(&mut o, s, g, helo);
        }
    } else if seen && s.padlock.is_some() && !s.fight.0.phase.combat_view()
        && !s.mission.as_ref().is_some_and(|m| m.run.duel().is_some())
    {
        // A runway or route point already has a bearing. Leave the view through
        // the turn clear and keep aircraft attitude on the canopy strip.
        if s.menu.page == Page::Flying {
            awareness::draw(&mut o, s);
            if let Some(m) = &s.mission { page::flying(&mut o, m); }
        }
    } else if seen && (s.view != View::Cockpit || s.frame.start.step.displays_powered()) {
        // The HUD shares power with the panel. Ground crew prompts and
        // controls are drawn separately so a dark start remains recoverable.
        let from = o.mark();
        let ink = if s.view == View::Cockpit { GREEN } else { WHITE };
        // With one thing to look at, nothing else is on the glass.
        let bare = s.mission.as_ref().is_some_and(|m| (m.run.is_live() || m.run.low().is_some()) && m.easy && m.run.rejoin().is_none() && m.run.duel().is_none());
        let dials = has_dials(s.view, &s.frame.player);
        let combat = s.fight.0.phase.combat_view();
        if bare || dials || combat || navigation {
        } else if combiner::fitted(s) && s.sees(Item::Ladder) {
            combiner::through_glass(&mut o, s, ink);
        } else if s.view == View::Cockpit && s.sees(Item::Ladder) {
            attitude(&mut o, s, ink);
        } else if s.sees(Item::Ring) && s.frame.approach.leg == Leg::None {
            simple_attitude(&mut o, s, ink);
        }
        // Give the moving ladder a clear channel between heading and air data.
        if !combat && combiner::fitted(s) && !s.sees(Item::Ladder) {
            let [l, t, r, b] = combiner::aperture(s, o.width).unwrap_or_default();
            let k = ((r - l) / 420.0).min((b - t) / 360.0).min(1.35);
            let (top, foot) = if s.fight.0.phase.has_him() { (58.0, 110.0) } else if s.sees(Item::Runway) { (78.0, 149.0) } else { (46.0, 149.0) };
            o.clip_lines_since(from, [l.max(4.0), (t + top*k).max(4.0), r.min(o.width-4.0), (b-foot*k).min(HEIGHT-4.0)]);
        }
        if s.view == View::Cockpit && !s.frame.player.on_ground && !combiner::fitted(s) {
            nose_mark(&mut o, s, ink);
        }
        let mut warning_on_glass = false;
        match &s.glass {
            _ if bare => {}
            _ if navigation => warning_on_glass = combiner::navigation::draw(&mut o, s, ink, display.1),
            _ if combat => combiner::combat(&mut o, s, ink),
            _ if combiner::fitted(s) => combiner::instruments(&mut o, s, ink),
            Some(g) => glass::numbers(&mut o, s, g, ink),
            None if dials => {}
            None => numbers(&mut o, s, ink),
        }
        let alone = s.frame.wing.lead.is_none() || s.frame.approach.leg != Leg::None;
        if !combat && !navigation && s.mission.is_none() && s.sees(Item::Runway) && !s.learn.no_runway && alone && !(combiner::fitted(s) && s.fight.0.phase.has_him()) {
            let start = o.mark();
            runway(&mut o, s, ink);
            combiner::mask(&mut o, s, start);
        }
        if !combat {
            marks(&mut o, s);
            crate::wing::marks::draw(&mut o, s, ink);
            ground_marks::draw(&mut o, s, ink);
        }
        if combat && !combiner::projected(s) {
            o.outline_since(from, [0.0, 0.012, 0.018, 0.78], o.edge_width(3.0));
        }
        if !combat || s.card.is_none() {
            crate::dogfight::page::draw(&mut o, s, ink);
        }
        if let Some(target) = s.padlock.filter(|_| !s.fight.0.phase.has_him()) {
            padlock_mark(&mut o, s, target);
        }
        if combiner::projected(s) {
            if combiner::fight_glass(s) { combiner::mask(&mut o, s, from); }
            project(&mut o, s, from);
        } else if !combat { o.shade_since(from, EDGE); }
        if !combat { ground_marks::distance(&mut o, s); }
        if combiner::fight_glass(s) && s.card.is_none() {
            crate::dogfight::page::annunciation(&mut o, s, warning_on_glass);
        }
        if s.padlock.is_some() && s.menu.page == Page::Flying { awareness::draw(&mut o, s); }
        if let Some(m) = s.mission.as_ref().filter(|_| s.menu.page == Page::Flying) {
            page::flying(&mut o, m);
        }
    }
    let centre = o.width * 0.5;
    if let Some(what) = s.asks {
        crate::dogfight::page::ask(&mut o, what, s.device);
        if let Some((landing, _)) = s.landed {
            let k = s.glass.map_or(1.0, |g| g.unit() / 1.6);
            o.text(&format!("{}   {}", landing.reason, landing.grade), [centre, guns_render::overlay::HEIGHT * 0.86 - 76.0], Align::Middle, 26.0 * k, WHITE);
        }
    } else if let Some((landing, touchdown)) = s.landed.filter(|_| s.menu.page == Page::Flying && s.crashed.is_none()) {
        match &s.glass {
            Some(g) => glass::landed(&mut o, g, &landing, &touchdown),
            None => landed(&mut o, s.device, s.way_back, &landing, &touchdown),
        }
    }
    if let Some(scene) = s.helo.and_then(|h| h.scene.as_ref()).filter(|_| s.menu.page == Page::Flying) {
        crate::scene::page::draw(&mut o, scene, s);
    }
    if let Some((helo, crew)) = s.helo.and_then(|h| Some((h, h.crew.as_ref()?))).filter(|_| s.menu.page == Page::Flying && s.crashed.is_none()) {
        crate::crew::page::draw(&mut o, crew, &helo.flight, s);
    }
    if let Some((words, grade)) = s.helo.and_then(HeloPlay::result).filter(|_| s.menu.page == Page::Flying) {
        done(&mut o, s, words, grade);
    }
    if let Some(t) = s.crashed.filter(|_| s.helo.is_none()) {
        // Fade out while the next flight is made ready. Where there is something to read, whoever reads it sees where it was.
        let share = |from: f64, to: f64| ((t - from) / (to - from)).clamp(0.0, 1.0) as f32;
        let dark = if s.fault.is_some() {
            0.45 * share(0.0, 0.4) + 0.55 * share(crate::app::FAULT_SECONDS - 0.3, crate::app::FAULT_SECONDS)
        } else { share(0.0, 1.2) };
        let wide = o.width;
        o.panel([0.0, 0.0], [wide, HEIGHT], 0.0, [0.0, 0.0, 0.0, dark]);
        if let Some(fault) = s.fault.filter(|_| s.menu.page == Page::Flying) {
            note(&mut o, s, fault, AMBER);
        }
    }
    match (s.menu.page, &s.glass) {
        (Page::Paused, _) if let Some((office, inbox)) = s.learn.office => {
            let room = crate::inbox::office::Room { glass: s.glass, wide: o.width };
            office.draw(&mut o, inbox, &room, s.device == Device::Touch);
        }
        (Page::Title, Some(g)) => glass::title(&mut o, s, g),
        (Page::Paused, Some(g)) if let Some(at) = &s.learn.elsewhere => choose::draw_on_glass(&mut o, s, g, at),
        (Page::Paused, None) if let Some(at) = &s.learn.elsewhere => {
            choose::draw(&mut o, s, at);
        }
        (Page::Paused, Some(g)) if let Some(d) = &s.learn.desk => {
            let rows = desk::page(d, s.settings, s.device, &|c| words::choice(c, s));
            let named: Vec<(String, String)> = rows.iter().map(|(a, b)| (a.to_owned(), b.to_owned())).collect();
            let rows: Vec<(&str, &str)> = named.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect();
            glass::desk(&mut o, s, g, &rows, d.item);
        }
        (Page::Paused, Some(g)) if s.card.is_none() => glass::pause(&mut o, s, g),
        (_, Some(g)) => match s.card {
            Some(Card::Controls) => glass::controls(&mut o, s, g),
            Some(Card::Credits) => glass::credits(&mut o, g),
            Some(Card::Steer) => glass::steer(&mut o, g),
            None => {}
        },
        (Page::Title, None) => {
            title(&mut o, s);
            controls(&mut o, words::controls(s.device, s.settings.easy), centre, 560.0);
        }
        (Page::Paused, None) if let Some(d) = &s.learn.desk => {
            desk::draw(&mut o, d, s.settings, s.device, &|c| words::choice(c, s));
        }
        (Page::Paused, None) if s.card.is_none() => {
            pause(&mut o, s);
            // At the wheel the controls stand beside the page, in words large enough for a couch.
            // Where there is room for it: a television, and not a narrow window. On a phone it is a line of settings.
            let (left, across) = pause_card(o.width);
            let wide = o.width;
            let room = wide - SAFE - (left + across + 40.0);
            if s.menu.driving && matches!(s.device, Device::Pad | Device::Keyboard) && room >= 520.0 {
                crate::wheels::lessons::controls_card(&mut o, s.device, [left + across + 40.0, 130.0, wide - SAFE, HEIGHT - 130.0]);
            }
        }
        _ => match s.card {
            Some(Card::Controls) => {
                let rows = words::card(s);
                // The two seats can have different devices and only one may be driving.
                // Match the selected bindings so walkers and remote users keep their own guide.
                if s.fight.0.phase.combat_controls() && matches!(s.device, Device::Keyboard | Device::None)
                    && let Ok(keys) = <&FightKeys>::try_from(rows)
                {
                    combat_keys(&mut o, keys);
                } else if rows == words::rally(Device::Pad) || rows == words::at_the_wheel(Device::Pad) {
                    crate::diagram::driving_controls(&mut o, s, rows);
                } else {
                    controls(&mut o, rows, centre, 300.0);
                }
                if s.device == Device::Remote {
                    // As it is held for all that.
                    let at = [centre, 300.0 + rows.len() as f32 * 40.0 + 130.0];
                    remote_art::draw(&mut o, at, 3.2, s.settings.comfort.ring, 1.0, &remote_art::Lit::default(), 0.0);
                }
            }
            Some(Card::Credits) => credits(&mut o, centre),
            // Only a phone is asked.
            Some(Card::Steer) => {}
            None => {}
        },
    }
    // Ground crews have separate roles and lessons. Keep the diagram on pause.
    let shared_ground_crew = s.tow.is_some() || s.back.is_some() || s.helo.is_some_and(|h| h.crew.is_some());
    if s.menu.page == Page::Flying && s.crashed.is_none() && s.card.is_none() && !s.fight.0.phase.is_on() {
        let mut hold = Hold::new(s.device, &s.settings.comfort, s.glass, o.width, s.learn.time, s.learn.above());
        // In the helicopter and the small aeroplane the lever on a controller is the right stick; the jet keeps the triggers.
        hold.flying = s.helo.is_some() || s.bush.is_some();
        hold.helicopter = s.helo.is_some();
        let mut hold = if s.glass.is_none() && has_dials(s.view, &s.frame.player) { hold.beside(o.width) } else { hold };
        let learn = &s.learn;
        let small = learn.play.is_some_and(|p| p.waits());
        if let Some(play) = learn.play {
            // What to do is drawn large, or waits in the corner. What is said goes where it always does.
            let words = Caption { control: None, ..learn.caption.clone() };
            caption::draw(&mut o, &words, &hold, words_go_up(s.view, &s.frame.player));
            if !small {
                o.where_clear(|o| grip::asks(o, play, learn.caption.control.map(|c| (c, learn.caption.label)), &hold));
            }
        } else {
            let final_call = s.view == View::Cockpit && s.frame.player.kind == JetKind::F22
                && s.frame.approach.leg == Leg::Final && s.device == Device::Remote && s.glass.is_none()
                && learn.radio.0.is_none() && learn.caption.line.is_some();
            if final_call { hold = hold.on_final(o.width); }
            caption::draw(&mut o, &learn.caption, &hold, final_call || words_go_up(s.view, &s.frame.player));
        }
        let split_drive = s.wheels.as_ref().is_some_and(|(w, _)| w.panes() > 1);
        // In a fight he looks at the other one, not at his hands.
        let fights = s.fight.0.phase.is_on() || s.mission.as_ref().is_some_and(|m| m.run.duel().is_some());
        let drawn = !split_drive && draws_hands(s) && !fights;
        if drawn {
            let easy = (s.settings.easy || s.device == Device::Remote) && !s.own;
            let live = |o: &mut Overlay| grip::live(o, &learn.grip, &hold, learn.play.and_then(|p| p.now()), s.helo.is_some() || s.quad.is_some(), s.wheels.is_some() || s.foot.is_some() || s.rally.is_some(), easy);
            o.where_clear(live);
        }
        // Two people have their own headings there, and the way is in the menu.
        if s.rally.is_none() && s.wheels.is_none() && !split_drive && !shared_ground_crew && s.pair.is_none() && s.race.as_ref().is_none_or(|(r, _)| r.racers.len() <= 1) && s.helo.is_none_or(|h| h.crew.is_none()) {
            // On glass it is the button itself. Everybody else has it on the pause page.
            if s.device == Device::Touch {
                o.where_clear(|o| grip::way_to_controls(o, &hold, grip::reach(drawn)));
            }
        }
        if navigation && s.frame.approach.leg == Leg::Final {
            hold = hold.above_heading(s.glass,o.width);
        }
        if let Some(guided) = s.circuit {
            circuit_strip(&mut o, s, guided);
        } else {
            caption::radio(&mut o, s.learn.radio, &hold, words_go_up(s.view, &s.frame.player), s.learn.caption.control.is_some());
        }
        if s.learn.way_out && s.learn.caption.line.is_none() && s.learn.radio.0.is_none() {
            note(&mut o, s, caption::way_out(s.device), WHITE);
        }
    }
    if s.menu.page != Page::Flying || s.crashed.is_some() {
        // Messages from the air wait until the menu is out of the way.
    } else if s.learn.caption.line.is_some() || s.learn.radio.0.is_some() || s.learn.way_out
        || s.mission.as_ref().is_some_and(|m| m.run.speech.showing().is_some())
        || s.helo.is_some_and(|h| h.scene.is_some() || h.crew.is_some()) {
        // Leave the spoken line on its own.
    } else if crate::dogfight::page::terrain(s) {
        // The fight already shows the warning in the heading slot.
    } else if s.frame.gcas.flying && s.crashed.is_none() && s.pair.is_none() {
        note(&mut o, s, "FLYUP", AMBER);
    } else if let Some((words, true)) = s.helo.and_then(|h| h.advice(s.device, s.land)) {
        note(&mut o, s, words, AMBER);
    } else if s.circuit.is_some() {
        // The circuit has its own single line.
    } else if let Some(words) = s.note.filter(|_| s.learn.caption.line.is_none()) {
        note(&mut o, s, words, WHITE);
    } else if let Some((words, urgent)) = s.helo.and_then(|h| h.advice(s.device, s.land)) {
        if urgent || advice_time.visible(words,s.frame.time) {
            note(&mut o, s, words, if urgent { AMBER } else { GREEN });
        }
    } else if let Some((words, ink)) =
        advice(s).filter(|_| s.mission.is_none() && s.back.is_none() && s.nordo.is_none() && s.bush.is_none() && s.race.is_none() && s.pair.is_none() && s.wheels.is_none() && s.foot.is_none() && s.quad.is_none() && s.rally.is_none() && s.tow.is_none() && s.learn.landing.is_none() && s.learn.caption == Caption::default() && s.settings.help && s.crashed.is_none())
        && (ink == AMBER || s.frame.taxi.on || advice_time.visible(&words,s.frame.time))
    {
        note(&mut o, s, &words, ink);
    }
    if let Some(m) = s.mission.as_ref().filter(|_| s.menu.page == Page::Flying) {
        o.where_clear(|o| page::title(o, m));
    }
    // The split HUD already shows the bindings for each actual controller.
    // While something is asked for, that is the one thing.
    let asked = s.learn.play.is_some() || s.helo.and_then(|h| h.scene.as_ref()).is_some_and(|scene| scene.lesson().is_some());
    if s.menu.page != Page::Flying || (!asked && !shared_ground_crew && s.wheels.as_ref().is_none_or(|(w, _)| w.panes() == 1)) {
        // It gives way to anything that is said, with some air between them.
        o.where_clear_by(40.0, |o| crate::diagram::draw(o, s));
    }
    // A phone has no way to ask for it, and no room.
    if let Some(second) = s.timing.filter(|_| s.glass.is_none()) {
        timing(&mut o, s, second, display);
    }
    o
}

/// The trainer has round dials and no glass to read. On a phone, where they are too small, the numbers are there too.
pub(crate) fn has_dials(view: View, jet: &JetFrame) -> bool {
    view == View::Cockpit && jet.kind == JetKind::Swift
}

/// What is said goes above the middle: from behind it would be on the jet, and in the trainer on the dials.
pub(crate) fn words_go_up(view: View, jet: &JetFrame) -> bool {
    view == View::Chase || has_dials(view, jet)
}

// The same phosphor and dimmer for the full HUD and the single ring
// that comes into view while tracking back across the nose.
pub(crate) fn project(o: &mut Overlay, s: &Shown, from: usize) {
    // Looking into the sky needs more light than looking down at the
    // ground. Keep the pilot's dimmer as the baseline for both.
    let up = s.camera.att.forward().y;
    let daylight = guns_core::math::smoothstep(up, -0.5, 0.1) as f32;
    let drive = f32::from(s.settings.hud) / 10.0;
    o.project_since(from, drive + 0.35 * daylight * drive * (1.0 - drive), |[r,g,b,_]| {
        if r == 1.0 { 1.0 }
        else if [r,g,b] == WHITE[..3] { 0.76 }
        else if [r,g,b] == QUIET[..3] { 0.26 }
        else { 0.54 }
    });
}

/// Whether the live drawing of the controls is in the corner.
fn draws_hands(s: &Shown) -> bool {
    s.learn.hands && s.settings.help && s.wheels.is_none() && s.rally.is_none() && s.back.is_none() && s.foot.as_ref().is_none_or(|f| f.0.drives) && s.nordo.is_none() && s.bush.is_none() && s.race.is_none() && s.pair.is_none() && s.tow.is_none() && s.helo.is_none_or(|h| h.crew.is_none())
}

/// Read the aircraft, never move it. Only one next action is shown.
fn circuit_action(f: &Frame) -> Option<&'static str> {
    use guns_core::frame::GearIndication;
    let (a,j) = (&f.approach,&f.player);
    if !j.alive { return None; }
    let gear = j.surfaces.gear_indication;
    Some(match a.leg {
        Leg::Initial => "INITIAL 06: HOLD 300 KT",
        Leg::Break => "BREAK LEFT: REDUCE POWER",
        Leg::Downwind | Leg::Base | Leg::Final if gear != Some(GearIndication::Down) => {
            if gear == Some(GearIndication::Lowering) { "CHECK GEAR LOCKS" }
            else if j.cas >= GEAR_LIMIT { "SLOW BELOW 250 KT" }
            else { "LOWER GEAR" }
        }
        Leg::Downwind => "HOLD DOWNWIND",
        Leg::Base => "TURN LEFT TO FINAL",
        Leg::Final if a.flare => "FLARE",
        Leg::Final if a.lateral.abs() > 30. => "ALIGN WITH RUNWAY",
        Leg::Final if a.vertical.abs() > 20. => "CHECK GLIDE PATH",
        Leg::Final => "HOLD APPROACH",
        Leg::RollOut if a.grade.is_some() => "CIRCUIT COMPLETE",
        Leg::RollOut => "IDLE AND BRAKE",
        _ => return None,
    })
}

/// Keep the next action above the panel. Give it up when the circuit ends.
fn circuit_strip(o: &mut Overlay, s: &Shown, guided: bool) {
    if !guided || s.frame.approach.grade.is_some() { return; }
    let Some(action) = circuit_action(s.frame) else { return };
    if s.learn.caption.line.is_none() {
        note(o,s,action,WHITE);
    }
}

fn note(o: &mut Overlay, s: &Shown, words: &str, ink: Ink) {
    if let Some(g) = &s.glass {
        return glass::note(o, g, words, if ink == AMBER { AMBER } else { WHITE }, draws_hands(s), combiner::projected(s));
    }
    if let Some((on,action)) = words.split_once(": ")
        && matches!(on,"Ⓐ" | "ENTER" | "MIDDLE" | "THE MIDDLE" | "PLAY / PAUSE" | "HOLD D-PAD DOWN")
    {
        let on = on.strip_prefix("THE ").unwrap_or(on);
        o.where_clear(|o| sheet::keys(o,o.width*0.5,222.,o.width-48.,1.,&[(on,action)]));
    } else {
        sheet::cue(o,words,ink == AMBER,1.);
    }
}

/// Horizon and climb lines where they really are, where the nose points, and where the jet is going.
fn attitude(o: &mut Overlay, s: &Shown, ink: Ink) {
    let (jet, eye) = (&s.frame.player, s.camera.eye);
    let (wide, size) = (o.width, glass::small(s.glass.as_ref()));
    let on_screen = |dir: V3| shows_at(s, wide, eye + dir * 1000.0);
    let Some(nose) = on_screen(jet.att.forward()) else { return };
    // The glass is only so big. Keep to a circle round the nose.
    let reach = 235.0 * (tan(deg(30.0)) / tan(s.camera.fov_y * 0.5)) as f32;
    let on_glass = |p: [f32; 2]| {
        (40.0..wide - 40.0).contains(&p[0]) && ((p[0] - nose[0]).powi(2) + (p[1] - nose[1]).powi(2)).sqrt() < reach
    };

    let combat = combiner::fitted(s) && s.fight.0.phase.has_him();
    if !combat {
    for (a, b) in [([-26.0, 0.0], [-11.0, 0.0]), ([-11.0, 0.0], [-5.5, 9.0]), ([-5.5, 9.0], [0.0, 0.0])] {
        for side in [1.0, -1.0] {
            o.line([nose[0] + a[0] * side, nose[1] + a[1]], [nose[0] + b[0] * side, nose[1] + b[1]], 2.4, ink);
        }
    }
    }
    let along = jet.vel.unit_or(jet.att.forward());
    let heading = along.heading();
    for step in -9..=9 {
        let climb = deg(step as f64 * 10.0);
        // A degree of heading narrows toward straight up; keep the lines the same length.
        let narrow = cos(climb).max(0.05);
        let at = |across: f64| on_screen(V3::from_heading(heading + deg(across) / narrow, climb));
        let (inner, outer) = if step == 0 { (2.6, 11.0) } else { (2.6, 6.2) };
        for side in [1.0, -1.0] {
            let (Some(a), Some(b)) = (at(inner * side), at(outer * side)) else { continue };
            if !on_glass(a) || !on_glass(b) {
                continue;
            }
            if step < 0 {
                // Below the horizon the lines are broken.
                for part in [0.0, 0.4, 0.8] {
                    let mix = |t: f32| [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
                    o.line(mix(part), mix((part + 0.22f32).min(1.0)), 2.0, ink);
                }
            } else {
                o.line(a, b, 2.0, ink);
            }
            if step != 0
                && let Some(end) = at((outer + 1.1) * side)
            {
                o.figures(&format!("{}", step * 10), [end[0], end[1] + size * 0.5], Align::Middle, size, ink);
            }
        }
    }
    if combat { return; }
    // This one goes lower than the rest: with the nose high in the flare it is what the pilot lands by.
    if let Some(at) = on_screen(along)
        .filter(|p| on_glass(*p) || (p[0] - nose[0]).abs() < reach && (0.0..1.83 * reach).contains(&(p[1] - nose[1])))
    {
        path_marker(o, at, glass::marks(s.glass.as_ref()), ink);
    }
}

/// Where the nose is when the pilot's head has left it: a small mark at the edge that it went over. The glass has gone the same way.
fn nose_mark(o: &mut Overlay, s: &Shown, ink: Ink) {
    let wide = o.width;
    let clear = s.glass.as_ref().map_or([SAFE, 64.0, wide - SAFE, HEIGHT - 64.0], |g| g.clear(wide));
    // While any of it can be seen where it really is, that is enough.
    let inside = |p: [f32; 2]| (16.0..wide - 16.0).contains(&p[0]) && (16.0..HEIGHT - 16.0).contains(&p[1]);
    let forward = s.frame.player.att.forward();
    if shows_at(s, wide, s.camera.eye + forward * 1_000.0).is_some_and(inside) {
        return;
    }
    let to = s.camera.att.unrotate(forward);
    let (x, y) = (to.x as f32, -to.y as f32);
    let long = (x * x + y * y).sqrt().max(1e-6);
    let (x, y) = (x / long, y / long);
    let (centre, k) = ([(clear[0] + clear[2]) * 0.5, (clear[1] + clear[3]) * 0.5], glass::marks(s.glass.as_ref()));
    let far = |half: f32, d: f32| if d.abs() > 1e-4 { half / d.abs() } else { f32::MAX };
    let out = far((clear[2] - clear[0]) * 0.5, x).min(far((clear[3] - clear[1]) * 0.5, y));
    let at = [centre[0] + x * out, centre[1] + y * out];
    // The nose as it is drawn on the glass, and an arrow outward.
    let from = [at[0] - x * 26.0 * k, at[1] - y * 26.0 * k];
    for (a, b) in [([-26.0, 0.0], [-11.0, 0.0]), ([-11.0, 0.0], [-5.5, 9.0]), ([-5.5, 9.0], [0.0, 0.0])] {
        for side in [k, -k] {
            o.line([from[0] + a[0] * side, from[1] + a[1] * k], [from[0] + b[0] * side, from[1] + b[1] * k], 2.4 * k, ink);
        }
    }
    for side in [-1.0, 1.0] {
        let back = [at[0] - x * 9.0 * k - y * 9.0 * k * side, at[1] - y * 9.0 * k + x * 9.0 * k * side];
        o.line(at, back, 2.4 * k, ink);
    }
}

/// Where a place in the world shows on the screen, if it is ahead.
pub(crate) fn shows_at(s: &Shown, wide: f32, place: V3) -> Option<[f32; 2]> {
    let (x, y) = s.camera.project(wide as f64 / HEIGHT as f64, place)?;
    Some([(x as f32 + 1.0) * 0.5 * wide, (1.0 - y as f32) * 0.5 * HEIGHT])
}

/// Where the jet is going, whatever its nose is doing.
pub fn path_marker(o: &mut Overlay, [x, y]: [f32; 2], k: f32, ink: Ink) {
    let (r, wing, fin, thick) = (9.0 * k, 24.0 * k, 19.0 * k, 2.4 * k);
    o.ring([x, y], r, thick, ink);
    o.line([x - wing, y], [x - r, y], thick, ink);
    o.line([x + r, y], [x + wing, y], thick, ink);
    o.line([x, y - r], [x, y - fin], thick, ink);
}

/// Behind words and numbers that have to be read over white cloud.
pub const BACKING: Ink = [0.02, 0.03, 0.05, 0.34];

/// Actual speed brake travel in the air, or the wheel brake command on the ground.
pub fn braking(jet: &JetFrame) -> bool {
    jet.surfaces.brake > 0.3 || jet.on_ground && jet.throttle <= 0.0
}

fn numbers(o: &mut Overlay, s: &Shown, ink: Ink) {
    let jet = &s.frame.player;
    let centre = o.width * 0.5;
    // Beside the glass in the cockpit, out of the jet's way behind it.
    let (aside, y) = if s.view == View::Cockpit { (430.0, MIDDLE + 12.0) } else { (centre - SAFE - 130.0, HEIGHT - 120.0) };
    // They belong to the glass, and go with it when the pilot looks a little to one side.
    let nose = shows_at(s, o.width, s.camera.eye + jet.att.forward() * 1_000.0).map_or(centre, |p| p[0]);
    let glass = if s.view == View::Cockpit && (nose - centre).abs() < 700.0 { nose } else { centre };
    let left = (glass - aside).max(SAFE + 130.0);
    let right = (glass + aside).min(o.width - SAFE - 40.0) - 60.0;
    let metric = s.settings.comfort.metric;
    let small = 22.0;
    // Over white cloud white numbers need something behind them.
    if s.mission.as_ref().is_some_and(|m| m.run.trail().is_some()) {
        for x in [left - 118.0, right - 122.0] {
            o.panel([x, y - 46.0], [252.0, 96.0], 10.0, BACKING);
        }
        o.panel([centre - 205.0, 74.0], [410.0, 100.0], 10.0, BACKING);
    }
    // The first time a number is there it says what it counts, once, in both sorts of units.
    let gloss = |item: Item| s.learn.teacher.lit(item);
    if s.sees(Item::Speed) {
        // On a taxiway the wind is no part of how fast it goes.
        let speed = if s.frame.taxi.on { jet.vel.length() } else { jet.cas };
        let (speed, unit) = if metric { (speed * 3.6, "KM/H") } else { (to_kt(speed), "KT") };
        o.figures(&format!("{speed:.0}"), [left, y], Align::Right, 34.0, ink);
        o.figures(unit, [left + 14.0, y], Align::Left, small, ink);
        if let Some(age) = gloss(Item::Speed) {
            caption::point_out(o, [left - 90.0, y - 36.0, left + 60.0, y + 4.0], age);
            if s.learn.teacher.explains(Item::Speed) {
                let words = format!("SPEED. {:.0} KNOTS = {:.0} KM/H", to_kt(jet.cas), jet.cas * 3.6);
                o.figures(&words, [SAFE, y - 76.0], Align::Left, small, ink);
            }
        }
    }
    // Always, for somebody whose one button means a lot or a little.
    if !s.boost.is_empty() && s.sees(Item::Speed) {
        let lit = s.boost == remote::ALL_ON;
        let (bx, align) = if s.view == View::Chase { (SAFE, Align::Left) } else { (left + 60.0, Align::Right) };
        o.figures(s.boost, [bx, y - 48.0], align, 19.0, if lit { AMBER } else { ink });
    }
    if s.sees(Item::Height) {
        let high = |m: f64| if metric { ((m / 5.0).round() * 5.0, "M") } else { ((to_ft(m) / 10.0).round() * 10.0, "FT") };
        let (height, unit) = high(jet.pos.y);
        o.figures(&format!("{height:.0}"), [right + 60.0, y], Align::Right, 34.0, ink);
        o.figures(unit, [right + 74.0, y], Align::Left, small, ink);
        if let Toward::Height(to) = s.learn.teacher.toward()
            && s.learn.teacher.busy()
        {
            // The height asked for, and which way it lies.
            let (wanted, unit) = high(to);
            o.figures(&format!("TO {wanted:.0} {unit}"), [right + 60.0, y + 46.0], Align::Right, small, AMBER);
            if (to - jet.pos.y).abs() > 200.0 * FT {
                let up = if to > jet.pos.y { -1.0 } else { 1.0 };
                let (x, m) = (right + 86.0, y + 36.0);
                o.line([x, m - 12.0 * up], [x, m + 12.0 * up], 3.5, AMBER);
                for side in [-9.0, 9.0] {
                    o.line([x, m + 12.0 * up], [x + side, m + 2.0 * up], 3.5, AMBER);
                }
            }
        }
        if let Some(age) = gloss(Item::Height) {
            caption::point_out(o, [right - 60.0, y - 36.0, right + 112.0, y + 4.0], age);
            if s.learn.teacher.explains(Item::Height) {
                let words = format!("HEIGHT. {:.0} FEET = {:.0} METRES", to_ft(jet.pos.y).round(), jet.pos.y);
                o.figures(&words, [2.0 * centre - SAFE, y - 76.0], Align::Right, small, ink);
            }
        }
    }
    // Close to the ground, how close. The other number counts from the sea.
    if s.sees(Item::Ground) && !jet.on_ground && jet.surfaces.gear == 0.0 && (jet.agl < 1_500.0 * FT || matches!(s.learn.teacher.toward(), Toward::Ground(_))) {
        let (above, unit) = if metric { (jet.agl, "M") } else { (to_ft(jet.agl), "FT") };
        let lift = 44.0;
        let at = [right + 60.0, y + 44.0];
        o.figures(&format!("GROUND {:.0} {unit}", ((above / 10.0).round() * 10.0).max(0.0)), at, Align::Right, small, ink);
        if let Some(age) = gloss(Item::Ground) {
            let wide = Overlay::figures_width("GROUND 3000 FT", small);
            caption::point_out(o, [at[0] - wide, at[1] - small - 4.0, at[0], at[1] + 4.0], age);
            o.figures("HOW FAR DOWN THE GROUND IS", [2.0 * centre - SAFE, y - 32.0 - lift], Align::Right, small, ink);
        }
    }
    // The load, while there is any to speak of.
    if s.sees(Item::Load) && (jet.g > 2.0 || jet.g < 0.0) {
        o.figures(&format!("{:.0} G", jet.g), [left, y - if gloss(Item::Speed).is_some() { 120.0 } else if !s.boost.is_empty() { 82.0 } else { 54.0 }], Align::Right, 26.0, ink);
    }

    // Power, as a simple bar under the speed: past the notch it lights up in afterburner.
    if s.sees(Item::Power) {
        let (bar, foot) = (132.0, y + 26.0);
        let start = left - bar;
        let notch = start + bar * 0.5;
        let burner = jet.power > 1.02 || jet.burner > 0.05;
        let brake = braking(jet);
        // Subtle track and military-power detent tick.
        o.line([start, foot], [left, foot], 3.0, [ink[0], ink[1], ink[2], 0.35]);
        o.line([notch, foot - 8.0], [notch, foot + 8.0], 2.0, if burner { AMBER } else { ink });
        // Dry portion (0..1) in HUD ink; afterburner portion (1..2) lights up bright orange-gold with a warm glow.
        let dry_end = start + bar * (jet.power as f32 * 0.5).clamp(0.0, 0.5);
        o.line([start, foot], [dry_end, foot], 6.0, ink);
        if jet.power > 1.0 {
            let ab_end = start + bar * (jet.power as f32 * 0.5).clamp(0.5, 1.0);
            o.line([notch, foot], [ab_end, foot], 16.0, [1.0, 0.52, 0.04, 0.36]);
            o.line([notch, foot], [ab_end, foot], 9.0, [1.0, 0.72, 0.14, 1.0]);
        }
        // Small tick for commanded lever so squeezing RT/LT gives immediate visual feedback while the engine spools.
        let lever_x = start + bar * (jet.throttle as f32 * 0.5).clamp(0.0, 1.0);
        o.line([lever_x, foot - 7.0], [lever_x, foot + 7.0], 2.4, if jet.throttle > 1.0 { [1.0, 0.80, 0.20, 1.0] } else { WHITE });
        // All the way back the end of the bar is the brake.
        if brake {
            o.line([start, foot], [start + 16.0, foot], 12.0, AMBER);
        }
        let (doing, label_ink) = if burner { ("BURNER", AMBER) } else if brake { ("BRAKE", AMBER) } else { ("POWER", ink) };
        o.figures(doing, [left + 14.0, foot + 9.0], Align::Left, 21.0, label_ink);
        // Thousands of pounds, as anybody would say it. One thing at a time: not on the first flight.
        let fuel = s.frame.sortie.fuel;
        if fuel > 0.0 && !s.learn.no_runway {
            o.figures(&format!("FUEL {:.1}", fuel / 1000.0), [start, foot + 62.0], Align::Left, 21.0, if fuel < 3_000.0 { AMBER } else { ink });
        }
    }

    // Under the speed, the speed to fly. Under the height, the wheels.
    let a = &s.frame.approach;
    if s.mission.is_none() && s.settings.help && s.learn.landing.is_none_or(|(_, speed)| speed) && a.speed > 0.0 && !jet.on_ground && s.sees(Item::Runway) && !s.learn.no_runway {
        let off = (jet.cas - a.speed).abs() > 15.0 * KT;
        o.figures(&format!("FLY {:.0}", to_kt(a.speed)), [left, y + 58.0], Align::Right, 17.0, if off { AMBER } else { ink });
    }
    let gear = jet.surfaces.gear_status();
    if gear != guns_core::frame::GearIndication::Up && !s.frame.taxi.on {
        let (words, ink) = if gear.in_transit() { ("GEAR MOVING", AMBER) } else { ("GEAR DOWN", ink) };
        o.figures(words, [right + 60.0, y + 34.0], Align::Right, 17.0, ink);
    }

    // Heading, on a strip that slides past a mark.
    if !s.sees(Item::Compass) {
        return;
    }
    let heading = (to_deg(jet.att.forward().heading()) - s.land.map().variation).rem_euclid(360.0);
    let (top, per_degree) = (118.0, 11.0);
    let first = ((heading - 17.0) / 5.0).ceil() as i32;
    for i in first..=((heading + 17.0) / 5.0).floor() as i32 {
        let x = centre + (i as f64 * 5.0 - heading) as f32 * per_degree;
        let long = i % 2 == 0;
        o.line([x, top], [x, top - if long { 14.0 } else { 8.0 }], 2.0, ink);
        if long {
            o.figures(&format!("{:02}", (i / 2).rem_euclid(36)), [x, top - 24.0], Align::Middle, 16.0, ink);
        }
    }
    o.line([centre, top + 6.0], [centre - 7.0, top + 17.0], 2.0, ink);
    o.line([centre, top + 6.0], [centre + 7.0, top + 17.0], 2.0, ink);
    o.figures(&format!("{:03}", heading.round() as i32 % 360), [centre, top + 48.0], Align::Middle, 26.0, ink);
    if let Some(age) = gloss(Item::Compass) {
        caption::point_out(o, [centre - 210.0, top - 44.0, centre + 210.0, top + 52.0], age);
        o.figures("COMPASS. NORTH IS 000, EAST 090", [centre, top + 100.0], Align::Middle, small, ink);
    }
    if let Toward::Heading(to) = s.learn.teacher.toward()
        && s.learn.teacher.busy()
    {
        // Held at the end of the strip while it is further round.
        let round = to_deg(remainder(to - jet.att.forward().heading(), TAU)).clamp(-19.0, 19.0) as f32;
        diamond(o, [centre + round * per_degree, top + 16.0], 9.0);
    }
}

/// For somebody who is learning: a line where level is, and a ring where the jet is going. From behind the
/// jet as well as inside it.
fn simple_attitude(o: &mut Overlay, s: &Shown, ink: Ink) {
    let wide = o.width;
    let jet = &s.frame.player;
    let along = jet.vel.unit_or(jet.att.forward());
    // The whole marker clear of the edges, and of the notch.
    let edge = 40.0 * glass::marks(s.glass.as_ref());
    let [left, top, right, foot] = s.glass.as_ref().map_or([0.0, 0.0, wide, HEIGHT], |g| g.clear(wide));
    let inside = |p: &[f32; 2]| (left + edge..right - edge).contains(&p[0]) && (top + edge..foot - edge).contains(&p[1]);
    let toward = |dir: V3| shows_at(s, wide, s.camera.eye + dir * 5_000.0).filter(inside);
    let level = |across: f64| toward(V3::from_heading(along.heading() + deg(across), 0.0));
    for side in [1.0, -1.0] {
        if let (Some(a), Some(b)) = (level(3.0 * side), level(12.0 * side)) {
            o.line(a, b, 2.4, ink);
        }
    }
    let Some([x, y]) = toward(along) else { return };
    path_marker(o, [x, y], glass::marks(s.glass.as_ref()), ink);
    if let Some(age) = s.learn.teacher.lit(Item::Ring) {
        caption::point_out(o, [x - 26.0, y - 24.0, x + 26.0, y + 14.0], age);
    }
}

/// The place somebody is being asked to go to, and the ring a thumb has put out.
fn marks(o: &mut Overlay, s: &Shown) {
    let wide = o.width;
    if let Some(at) = s.learn.ring.and_then(|dir| shows_at(s, wide, s.camera.eye + dir * 5_000.0)).filter(|p| p[0].clamp(40.0, wide - 40.0) == p[0] && p[1].clamp(40.0, HEIGHT - 40.0) == p[1]) {
        o.ring(at, 26.0, 3.0, WHITE);
    }
    // Whoever is being followed: a name over him, or an arrow to where he is.
    if let Some(friend) = s.frame.others.iter().find(|j| j.side == Side::Friend).filter(|_| s.learn.teacher.follows() || s.learn.play.is_some_and(|p| p.seat == crate::teach::play::Seat::Jet)) {
        match shows_at(s, wide, friend.pos).filter(|p| p[0] > wide * 0.1 && p[0] < wide * 0.9 && p[1] > 120.0 && p[1] < 800.0) {
            Some([x, y]) => {
                for side in [-10.0, 10.0] {
                    o.line([x, y - 40.0], [x + side, y - 52.0], 2.5, WHITE);
                }
                if let Some(g) = &s.glass {
                    let k = glass::marks(Some(g));
                    if y-62.-24.*k > g.clear(wide)[1]+70.*g.unit() {
                        sheet::reading(o, [x, y-62.-20.*k], k, "HALO", false);
                    }
                } else {
                    o.figures("HALO", [x, y - 62.0], Align::Middle, 20.0, WHITE);
                }
            }
            None => aside(o, s, friend.pos, "HALO"),
        }
    }
    let Toward::Place(place) = s.learn.teacher.toward() else { return };
    if !s.learn.teacher.busy() {
        return;
    }
    let edge = 330.0f32.min(wide * 0.12);
    let on = shows_at(s, wide, place).filter(|p| (edge..wide - edge).contains(&p[0]) && (180.0..700.0).contains(&p[1]));
    match on {
        Some(at) => {
            diamond(o, at, 20.0 + 5.0 * (s.learn.time * 4.0).sin() as f32);
            o.figures("HERE", [at[0], at[1] + 56.0], Align::Middle, 22.0, GREEN);
        }
        None => {
            aside(o, s, place, "");
        }
    }
}

/// Something off to one side of the picture: an arrow says which.
fn aside(o: &mut Overlay, s: &Shown, place: V3, name: &str) {
    let (wide, edge) = (o.width, 330.0f32.min(o.width * 0.12));
    let right = remainder((place - s.frame.player.pos).heading() - s.camera.att.forward().heading(), TAU) > 0.0;
    let (x, d) = if right { (wide - edge, 1.0) } else { (edge, -1.0) };
    // Above the numbers, which are level with the middle in the cockpit.
    let y = MIDDLE - 150.0;
    for side in [-24.0, 24.0] {
        o.line([x, y], [x - 24.0 * d, y + side], 5.0, GREEN);
    }
    o.figures(name, [x - 40.0 * d, y + 10.0], if right { Align::Right } else { Align::Left }, 22.0, WHITE);
}

/// Padlock badge and off-screen edge arrow when locked onto an aircraft outside the dogfight HUD.
fn padlock_mark(o: &mut Overlay, s: &Shown, target: V3) {
    let k = glass::marks(s.glass.as_ref());
    let area = s.glass.as_ref().map_or([SAFE, 60.0, o.width - SAFE, HEIGHT - 60.0], |g| g.clear(o.width));
    let seen = shows_at(s, o.width, target).filter(|p| p[0] > area[0] && p[0] < area[2] && p[1] > area[1] && p[1] < area[3]);
    let gold: Ink = [1.0, 0.86, 0.10, 1.0];
    match seen {
        Some(at) => {
            diamond(o, at, 22.0 * k);
            o.figures("PADLOCK", [at[0], (at[1] - 32.0 * k).max(area[1] + 24.0)], Align::Middle, 20.0 * k, gold);
        }
        None => {
            let side = s.camera.att.unrotate(target - s.camera.eye);
            let (x, y) = (side.x as f32, side.y as f32);
            let long = (x * x + y * y).sqrt().max(1e-6);
            let (way, big) = ([x / long, y / long], 28.0 * k);
            let out = 3.0 * big;
            let (cx, cy) = (0.5 * (area[0] + area[2]), 0.5 * (area[1] + area[3]));
            let (across, up) = (0.5 * (area[2] - area[0]) - out, 0.5 * (area[3] - area[1]) - out);
            let to = 1.0 / (way[0].abs() / across).max(way[1].abs() / up).max(1e-6);
            let middle = [cx + way[0] * to, cy - way[1] * to];
            let tip = [middle[0] + way[0] * 0.6 * big, middle[1] - way[1] * 0.6 * big];
            for turn in [1.0, -1.0] {
                o.line(tip, [tip[0] - (way[0] - way[1] * turn * 0.8) * big, tip[1] + (way[1] + way[0] * turn * 0.8) * big], 5.5 * k, gold);
            }
            let size = 20.0 * k;
            let half = Overlay::figures_width("PADLOCK", size) * 0.5;
            o.figures("PADLOCK", [middle[0].min(area[2] - half).max(area[0] + half), (middle[1] + 2.0 * big).min(area[3] - size).max(area[1] + size)], Align::Middle, size, gold);
        }
    }
}

/// Where the runway is, and near it, how to reach it.
fn runway(o: &mut Overlay, s: &Shown, ink: Ink) {
    let (jet, a) = (&s.frame.player, &s.frame.approach);
    let (wide, centre) = (o.width, o.width * 0.5);
    let Some(runway) = s.runway.filter(|_| !jet.on_ground) else { return };
    let to = runway.threshold - jet.pos;
    // A diamond on the heading strip, held at its end when the runway is further round.
    let round = to_deg(remainder(to.heading() - jet.att.forward().heading(), TAU)).clamp(-19.0, 19.0) as f32 / 19.0;
    let away = format!("RUNWAY {:.1} NM", to.flat().length() / NM);
    let k = glass::marks(s.glass.as_ref());
    if combiner::fitted(s) {
        if let Some([l,t,r,b]) = combiner::aperture(s, wide) {
            let k = ((r-l)/420.0).min((b-t)/360.0).min(1.35);
            let cx = (l+r)*0.5;
            diamond(o,[cx+round*19.0*combiner::CARD_DEGREE*k,t+69.0*k],6.0*k);
            let half = 0.5*Overlay::figures_width(&away,16.0*k);
            if cx-half > 4.0 && cx+half < wide-4.0 && t+77.0*k > 4.0 && t+94.0*k < HEIGHT-4.0 {
                o.figures(&away,[cx,t+94.0*k],Align::Middle,16.0*k,ink);
            }
        }
    } else if let Some(g) = &s.glass {
        glass::runway(o, g, round, &away, ink);
    } else {
        diamond(o, [centre + round * 209.0, 134.0], 8.0);
        o.figures(&away, [centre, 194.0], Align::Middle, 15.0, ink);
    }
    if a.leg == Leg::None {
        return;
    }

    // Everything here is flown by the path marker, so it shows from behind the jet too.
    let eye = s.camera.eye;
    let toward = |dir: V3| shows_at(s, wide, eye + dir * 1000.0);
    let marker = toward(jet.vel.unit_or(jet.att.forward()));
    if let Some(at) = marker.filter(|_| s.view == View::Chase) {
        path_marker(o, at, k, ink);
    }
    if a.leg == Leg::Final {
        // Put this dashed line and the marker on the near end of the runway, and that is the glide path.
        for i in [-3.5, -2.5, -1.5, 1.5, 2.5, 3.5] {
            let at = |across: f64| toward(V3::from_heading(runway.heading + deg(across), -deg(GLIDE)));
            if let (Some(a), Some(b)) = (at(i - 0.3), at(i + 0.3)) {
                o.line(a, b, 2.0, ink);
            }
        }
        if let Some(at) = marker.filter(|_| s.learn.landing.is_none_or(|(_, speed)| speed)) {
            angle_bracket(o, at, k, to_deg(jet.alpha - s.settings.handling.on_speed()) as f32, ink);
        }
    }
    if !s.settings.help {
        return;
    }
    if a.active {
        // The runway's outline, which shows long before the tarmac does.
        let half = runway.width * 0.5;
        let corner = |along: f64, cross: f64| {
            shows_at(s, wide, runway.point(along, cross))
                .filter(|p| p[0] > 0.0 && p[0] < wide && p[1] > 0.0 && p[1] < HEIGHT)
        };
        let corners = [corner(0.0, -half), corner(runway.length, -half), corner(runway.length, half), corner(0.0, half)];
        for i in 0..4 {
            if let (Some(a), Some(b)) = (corners[i], corners[(i + 1) % 4]) {
                o.line(a, b, 1.6, GREEN);
            }
        }
    }
    // Where to put the marker. In a hard turn that is further round than the screen, so it waits at the edge
    // of a circle that keeps clear of the numbers.
    if let (Some(m), true) = (marker, a.steer != V3::ZERO && s.learn.landing.is_none_or(|(way, _)| way)) {
        let mut at = toward(a.steer).unwrap_or_else(|| {
            let right = remainder(a.steer.heading() - jet.vel.heading(), TAU) > 0.0;
            [if right { wide } else { 0.0 }, MIDDLE]
        });
        let (dx, dy) = (at[0] - m[0], at[1] - m[1]);
        let far = (dx * dx + dy * dy).sqrt();
        let reach = CUE_REACH.min(wide * 0.32);
        if far > reach {
            at = [m[0] + dx * reach / far, m[1] + dy * reach / far];
            let along = |d: f32| [m[0] + dx * d * k / far, m[1] + dy * d * k / far];
            o.line(along(34.0), along(80.0), 2.4 * k, GREEN);
        }
        diamond(o, at, 15.0 * k);
    }
}

const CUE_REACH: f32 = 220.0;

pub fn diamond(o: &mut Overlay, [x, y]: [f32; 2], r: f32) {
    let points = [[x - r, y], [x, y - r], [x + r, y], [x, y + r]];
    for i in 0..4 {
        o.line(points[i], points[(i + 1) % 4], 2.2, GREEN);
    }
}

/// Beside the marker, which sits in the middle of it at the right angle of attack: high in the bracket is
/// slow, and low is fast.
fn angle_bracket(o: &mut Overlay, [x, y]: [f32; 2], k: f32, slow: f32, ink: Ink) {
    let degree = 12.0 * k;
    let middle = y + slow.clamp(-5.0, 5.0) * degree;
    let (left, right) = (x - 46.0 * k, x - 34.0 * k);
    for off in [-2.0, 0.0, 2.0] {
        o.line([left, middle + off * degree], [right, middle + off * degree], 2.0 * k, ink);
    }
    o.line([left, middle - 2.0 * degree], [left, middle + 2.0 * degree], 2.0 * k, ink);
}

/// The one thing to do next, on the ground and round the circuit.
fn advice(s: &Shown) -> Option<(String, Ink)> {
    let (jet, a) = (&s.frame.player, &s.frame.approach);
    // It lands itself: there is nothing to be told.
    if s.brought {
        return None;
    }
    let per = |pad: &'static str, remote: &'static str, touch: &'static str, keys: &'static str| match s.device {
        Device::Pad => pad,
        Device::Remote => remote,
        Device::Touch => touch,
        _ => keys,
    };
    // A phone can be flown in three ways: with a thumb that says where to go, with one that is the stick, and tilted.
    let touch = |points: &'static str, stick: &'static str, tilted: &'static str| {
        if s.settings.comfort.tilted { tilted } else if s.settings.easy { points } else { stick }
    };
    let say = |words: &str| Some((words.to_string(), GREEN));
    let warn = |words: &str| Some((words.to_string(), AMBER));
    use guns_core::frame::GearIndication;
    let gear = jet.surfaces.gear_status();
    // The jet works the gear for a single thumb.
    let by_hand = !matches!(s.device, Device::Remote | Device::Touch);
    if gear != GearIndication::Up && !jet.on_ground && jet.cas > GEAR_LIMIT + 5.0 * KT && by_hand {
        return warn("TOO FAST FOR THE GEAR");
    }
    if s.frame.taxi.on {
        return ground_marks::advice(s);
    }
    if let Some(wait) = ground_marks::advice(s) {
        return Some(wait);
    }
    match a.leg {
        Leg::None => crate::wing::marks::advice(s),
        Leg::LineUp => say(per("HOLD RT FOR POWER", "THE MIDDLE: TAKE OFF", touch("TAP + TO TAKE OFF", "HOLD + FOR POWER", "LEVER UP FOR POWER"), "HOLD W FOR POWER")),
        Leg::Roll => Some((format!("ROTATE AT {:.0}", to_kt(s.rotate)), GREEN)),
        Leg::Rotate => {
            say(per("PULL BACK GENTLY", "IT LIFTS OFF BY ITSELF", touch("SLIDE UP TO LIFT OFF", "SLIDE DOWN TO LIFT OFF", "TILT IT NEARER TO LIFT OFF"), "HOLD DOWN TO LIFT OFF"))
        }
        Leg::Away if gear != GearIndication::Down || !by_hand => None,
        Leg::Away if jet.vel.y > 1.0 && jet.agl > CLEAR => say(per("GEAR UP: D-PAD DOWN", "", "", "GEAR UP: G")),
        Leg::Away => say("LET IT CLIMB"),
        Leg::Home => say("FOLLOW THE DIAMOND HOME"),
        Leg::Initial => {
            let r = s.runway?;
            Some((
                format!(
                    "INITIAL: LEVEL AT {:.0} FEET, 300 KNOTS",
                    (to_ft(r.threshold.y + r.circuit) / 100.0).round() * 100.0
                ),
                GREEN,
            ))
        }
        Leg::Break if s.runway?.break_left => say("BREAK LEFT: 3 G, HOLD YOUR HEIGHT"),
        Leg::Break => say("BREAK RIGHT: 3 G, HOLD YOUR HEIGHT"),
        Leg::Downwind | Leg::Base | Leg::Final if gear == GearIndication::Up && by_hand => say(if jet.cas < GEAR_LIMIT {
            per("GEAR DOWN: D-PAD DOWN", "", "", "GEAR DOWN: G")
        } else {
            "SLOW BELOW 250 FOR THE GEAR"
        }),
        Leg::Downwind if a.wait => say("KEEP GOING: LEAVE A MILE BEHIND HIM"),
        Leg::Downwind => say("DOWNWIND: HOLD 200 KNOTS"),
        Leg::Base => say("TURN DOWN TO THE RUNWAY"),
        Leg::Final if a.flare => say(per("PULL GENTLY", "RING TOWARD YOU, GENTLY", touch("SLIDE UP GENTLY", "SLIDE DOWN GENTLY", "TILT IT NEARER, GENTLY"), "PULL GENTLY")),
        // The rule is wings level and on the line by a mile out, or not at all.
        Leg::Final if a.distance < FINAL_CHECK[0] && (a.lateral.abs() > FINAL_CHECK[1] || a.vertical.abs() > FINAL_CHECK[2]) => warn(per(
            "NOT LINED UP: GO AROUND",
            "NOT LINED UP: HOLD THE MIDDLE",
            "NOT LINED UP: GO AROUND",
            "NOT LINED UP: GO AROUND",
        )),
        Leg::Final if a.fast > 12.0 * KT => warn("TOO FAST"),
        Leg::Final if a.fast < -10.0 * KT => warn(if by_hand { "TOO SLOW: ADD POWER" } else { "TOO SLOW" }),
        // A projected final already has guidance at the flight path marker.
        // Keep speed, flare and go-around calls above, omit the generic hint.
        Leg::Final if combiner::navigation::active(s) => None,
        Leg::Final => say("FINAL: MARKER ON THE NEAR END"),
        Leg::RollOut if by_hand && aerobrake(jet.cas, &s.runway?, jet.pos) => say("KEEP THE NOSE UP TO SLOW DOWN"),
        // The lever stays where it was put, on the runway as well.
        Leg::RollOut if jet.throttle > 0.12 && by_hand => say(per("POWER ALL THE WAY BACK: LT", "", "", "POWER ALL THE WAY BACK: S")),
        Leg::RollOut if jet.throttle > 0.12 && !s.settings.easy && s.device == Device::Touch => say(touch("", "POWER ALL THE WAY BACK: -", "LEVER ALL THE WAY DOWN")),
        Leg::RollOut if jet.vel.length() > 10.0 => say("NOSE DOWN, POWER ALL THE WAY BACK"),
        Leg::RollOut => None,
    }
}

fn landed(o: &mut Overlay, device: Device, way_back: bool, landing: &Landing, t: &Touchdown) {
    let centre = o.width * 0.5;
    let top = 290.0;
    backdrop(o, centre, top, 620.0, 316.0);
    let bad = t.fault.is_some();
    o.text(landing.reason, [centre, top + 56.0], Align::Middle, 24.0, if bad { AMBER } else { GREEN });
    o.text(&format!("{}", landing.grade), [centre, top + 138.0], Align::Middle, 64.0, WHITE);
    for (i, fact) in words::touchdown(t).iter().enumerate() {
        o.text(fact, [centre, top + 184.0 + i as f32 * 28.0], Align::Middle, 17.0, QUIET);
    }
    let again = match device {
        Device::Pad => "Ⓐ: LAND AGAIN",
        Device::Remote => "MIDDLE: LAND AGAIN",
        _ => "ENTER: LAND AGAIN",
    };
    let ramp = match device {
        Device::Pad => "D-PAD DOWN: TO THE RAMP",
        Device::Keyboard => "G: TO THE RAMP",
        Device::Remote => "PLAY / PAUSE: TO THE RAMP",
        // They have no button for it.
        _ => "",
    };
    if way_back && !ramp.is_empty() {
        o.text(again, [centre, top + 258.0], Align::Middle, 20.0, WHITE);
        o.text(ramp, [centre, top + 290.0], Align::Middle, 20.0, WHITE);
    } else {
        o.text(again, [centre, top + 272.0], Align::Middle, 20.0, WHITE);
    }
}

/// A job in the helicopter is done, and how well if there is a number for it.
fn done(o: &mut Overlay, s: &Shown, words: &str, grade: Option<u32>) {
    let again = words::another(s.device);
    if let Some(g) = &s.glass {
        return glass::done(o, g, words, grade, again, GREEN);
    }
    let centre = o.width * 0.5;
    let (top, more) = (200.0, if grade.is_some() { 84.0 } else { 0.0 });
    backdrop(o, centre, top, 560.0, 136.0 + more);
    o.text(words, [centre, top + 52.0], Align::Middle, 26.0, GREEN);
    if let Some(grade) = grade {
        o.text(&format!("{grade}"), [centre, top + 126.0], Align::Middle, 56.0, WHITE);
    }
    o.text(again, [centre, top + 100.0 + more], Align::Middle, 20.0, WHITE);
}

fn title(o: &mut Overlay, s: &Shown) {
    let centre = o.width * 0.5;
    let from = o.mark();
    o.text("GUNS ONLY", [centre, 300.0], Align::Middle, 96.0, WHITE);
    o.text(words::start(s.device), [centre, 400.0], Align::Middle, 28.0, GREEN);
    o.shade_since(from, EDGE);
}

/// Where the card of the pause page stands on a picture `wide` units across: its left and how wide it is. It is at the
/// left third of the picture, so that what is flown or driven stays clear of it.
pub fn pause_card(wide: f32) -> (f32, f32) {
    // Never wider than the picture less its two margins, so that it stays whole in a narrow window.
    (SAFE, (wide / 3.0).clamp((wide - 2.0 * SAFE).min(420.0), 680.0).max(0.0))
}

/// The picture that stands for a row of the pause page.
pub fn icon(choice: Choice) -> sheet::Icon {
    use sheet::Icon;
    match choice {
        Choice::Resume => Icon::Resume,
        Choice::Restart | Choice::NewFight => Icon::Restart,
        Choice::SavedDrive | Choice::Car => Icon::Car,
        Choice::Map => Icon::MapPin,
        Choice::Rally | Choice::KnockItOff | Choice::Day | Choice::EndDay => Icon::Flag,
        Choice::Weather => Icon::Sun,
        Choice::Else | Choice::Flight | Choice::Home => Icon::Jet,
        Choice::Mail => Icon::Mail,
        Choice::Album => Icon::Picture,
        Choice::View | Choice::HudScales | Choice::PracticeSight | Choice::Padlock => Icon::Eye,
        Choice::Comfort => Icon::Settings,
        Choice::Skip | Choice::Leave | Choice::End => Icon::Back,
        Choice::HelicopterHelp | Choice::HelicopterControls => Icon::Helicopter,
        Choice::Seats | Choice::Credits | Choice::Players => Icon::People,
        Choice::Sound | Choice::Radio => Icon::Speaker,
        Choice::Steer => Icon::Wheel,
        Choice::Classic => Icon::Rocket,
    }
}

fn pause(o: &mut Overlay, s: &Shown) {
    let choices = s.menu.choices();
    let all: Vec<String> = choices.iter().map(|c| words::choice(*c, s)).collect();
    let lit = s.menu.item;
    // One card at the left third of the picture: nothing of what is behind it is needed, and nothing covers it.
    let (left, wide) = pause_card(o.width);
    let centre = left + wide * 0.5;
    // At most five lines, as tall as a thumb likes, and the card the same way round them all.
    let row = ((HEIGHT - 200.0) / all.len().max(1) as f32).min(66.0);
    let top = (HEIGHT - row * all.len() as f32) * 0.5;
    // With two people the blank top of the pause card names their seats, so that changing hands never moves the rows.
    let together = s.menu.rover_pair || s.recovery.iter().any(Option::is_some) || s.menu.driving && s.wheels.as_ref().is_some_and(|(w, _)| w.panes() == 2);
    let above = if together { 70.0 } else { 16.0 };
    backdrop(o, centre, top - above, wide, row * all.len() as f32 + above + 16.0);
    if together {
        let labels = if o.width >= HEIGHT { ["P1 LEFT", "P2 RIGHT"] } else { ["P1 TOP", "P2 BOTTOM"] };
        for (i, label) in labels.iter().enumerate() {
            let x = left + wide * if i == 0 { 0.27 } else { 0.73 };
            let ink = crate::crew::page::COLOURS[i];
            let label = s.recovery[i].unwrap_or(label);
            let size = 24.0 * (wide * 0.42 / Overlay::text_width(label, 24.0)).min(1.0);
            o.text(label, [x, top - above + 48.0], Align::Middle, size, ink);
            if s.chooser == i && s.recovery[i].is_none() {
                let half = Overlay::text_width(label, size) * 0.5;
                o.line([x - half, top - above + 58.0], [x + half, top - above + 58.0], 4.0, ink);
            }
        }
    }
    // Each row has its picture at the left, standing in the middle of the row, and its words after it.
    let (pad, side, gap) = (16.0, 30.0, 14.0);
    let turning = s.menu.driving && choices.contains(&Choice::Car) && s.device != Device::Touch;
    for (i, words) in all.iter().enumerate() {
        // The row, and the words standing in the middle of it.
        let area = [left + pad, top + i as f32 * row, left + wide - pad, top + (i as f32 + 1.0) * row];
        let lit = i == lit;
        // The row that is lit is gold, with dark words on it; the others are plain on the card.
        let ink = sheet::row(o, area, lit);
        sheet::icon(o, icon(choices[i]), [area[0] + 14.0, (area[1] + area[3]) * 0.5 - side * 0.5], side, ink);
        // A row that turns leaves room for its two arrows.
        let arrows = if turning && choices[i] == Choice::Car { 56.0 } else { 0.0 };
        let size = 26.0 * ((area[2] - area[0] - 2.0 * pad - side - gap - arrows) / Overlay::text_width(words, 26.0).max(1.0)).min(1.0);
        o.text(words, [area[0] + pad + side + gap, sheet::middle(area, size)], Align::Left, size, ink);
        if arrows > 0.0 {
            // Which way it changes: a small triangle at each side of the row's end.
            let y = (area[1] + area[3]) * 0.5;
            for (x, way) in [(area[2] - 46.0, -1.0), (area[2] - 20.0, 1.0)] {
                let (tip, back) = ([x + way * 8.0, y], [x, y - 8.0]);
                o.line(back, tip, 2.5, ink);
                o.line([x, y + 8.0], tip, 2.5, ink);
                o.line([x, y - 8.0], [x, y + 8.0], 2.5, ink);
            }
        }
    }
}

/// What helped hands do. The control words are those of the drawings in teach/caption.rs.
const HELPED: [&[(&str, &str)]; 2] = [
    &[
        ("LEFT STICK", "LEAN TO TURN, PULL BACK TO CLIMB"),
        ("LET GO", "FLIES LEVEL BY ITSELF"),
        ("RIGHT STICK", "LOOK ROUND"),
        ("RT / LT", "FASTER / SLOWER"),
        ("R3", "COCKPIT OR CHASE VIEW"),
        ("D-PAD DOWN", "WHEELS"),
        ("Ⓑ", "SAY THAT AGAIN"),
        ("MENU", "PAUSE"),
    ],
    &[
        ("LEFT / RIGHT", "LEAN TO TURN"),
        ("DOWN / UP", "CLIMB / GO DOWN"),
        ("LET GO", "FLIES LEVEL BY ITSELF"),
        ("W / S", "FASTER / SLOWER"),
        ("I J K L", "LOOK ROUND"),
        ("C", "COCKPIT OR CHASE VIEW"),
        ("G", "WHEELS"),
        ("H", "SAY THAT AGAIN"),
        ("ESC", "PAUSE"),
    ],
];

/// With the jet's own stick in the hands, in a dogfight and flying about: nothing comes between the hand and the jet, and the
/// gun has a button of its own.
const PAD_FIGHT: &[Binding] = &[
    ("LEFT STICK", "ROLL, AND PULL OR PUSH"),
    ("RIGHT STICK", "LOOK ROUND"),
    ("RT", "POWER / BURNER"),
    ("LT", "LESS / BRAKE"),
    ("RB", "THE GUN"),
    ("Ⓐ", "PADLOCK VIEW"),
    ("HOLD Ⓧ", "PULL PAST THE LIMIT"),
    ("R3", "COCKPIT OR CHASE VIEW"),
    ("D-PAD DOWN", "GEAR"),
    ("D-PAD RIGHT", "THE TIMING DISPLAY"),
    ("MENU", "PAUSE"),
    ("HOLD LB", "SPEED BRAKE"),
    ("HOLD Ⓐ", "LOOK AHEAD IN LOCK"),
];

const OWN: [&[(&str, &str)]; 2] = [
    PAD_FIGHT.split_at(PAD_FIGHT.len()-2).0,
    &[
        ("LEFT / RIGHT", "ROLL. THE BANK STAYS"),
        ("DOWN / UP", "PULL / PUSH"),
        ("SPACE", "THE GUN"),
        ("S", "HELD: SLOW, BRAKE TOO"),
        ("IN A FIGHT", "DOWN + TAP UP: -0.5G"),
        ("T", "PADLOCK VIEW"),
        ("A / D OR Q / E", "RUDDER"),
        ("I J K L", "LOOK ROUND"),
        ("HOLD X", "PULL PAST THE LIMIT"),
        ("C", "COCKPIT OR CHASE VIEW"),
        ("G", "GEAR"),
        ("H", "THIS CARD"),
    ],
];

// Each layout uses the keys under that hand, including the direction
// selected for nose up. Keep the instructions on H, clear of the sight.
type Binding = (&'static str, &'static str);
type FightKeys = [Binding; 20];

const fn fight_keys(hand: crate::comfort::Reach, up: bool) -> FightKeys {
    use crate::comfort::Reach;
    let (roll, power, burner, brake, gun, lock, look, extra) = match hand {
        Reach::Both => ("LEFT / RIGHT", "W / S", "W AGAIN", "HOLD S", "SPACE", "T", "I J K L", ("A / D OR Q / E", "RUDDER")),
        Reach::Left => ("A / D", "T / G", "T AGAIN", "HOLD G", "SHIFT", "X", "SPACE + WASD", ("R", "GEAR")),
        Reach::Right => ("LEFT / RIGHT", "P / L", "P AGAIN", "HOLD L", "SPACE", "J", "ENTER + ARROWS", ("K", "GEAR")),
    };
    let glance = match hand { Reach::Both => "HOLD T", Reach::Left => "HOLD X", Reach::Right => "HOLD J" };
    let (pitch, ease) = match (hand, up) {
        (Reach::Left, false) => ("S / W", "S + TAP W"),
        (Reach::Left, true) => ("W / S", "W + TAP S"),
        (_, false) => ("DOWN / UP", "DOWN + TAP UP"),
        (_, true) => ("UP / DOWN", "UP + TAP DOWN"),
    };
    [
        (roll, "ROLL"), (pitch, "PULL / PUSH"), (ease, "EASE BY 0.5 G"),
        (power, "MORE / LESS POWER"), (burner, "AFTERBURNER"), (brake, "IDLE THEN BRAKE"),
        (gun, "GUN"), (lock, "PADLOCK / RELEASE"), (look, "LOOK ROUND"),
        extra, ("C", "PILOT OR CHASE VIEW"), ("H", "CLOSE CONTROLS"),
        (if matches!(hand, Reach::Right) { "8 / 9 / 0" } else { "1 / 2 / 3" }, "IDLE / MIL / BURNER"),
        ("HOLD B", "SPEED BRAKE"), (glance, "LOOK AHEAD IN LOCK"),
        ("RING", "PUT IT ON THE TARGET"), ("BRIGHT RING", "FIRE"), ("VC + / -", "CLOSING / OPENING"),
        ("BRACKETS", "DIM / BRIGHTEN HUD"), ("V", "HUD OR COCKPIT"),
    ]
}

const fn touch_fight(tilt: bool) -> [Binding; 14] {
    [
        if tilt { ("TILT", "ROLL AND PITCH") } else { ("FIRST DRAG", "ROLL AND PITCH") },
        if tilt { ("DRAG", "LOOK ROUND") } else { ("SECOND DRAG", "LOOK ROUND") },
        ("POWER", "DRAG OR TAP A MARK"), ("AB", "AFTERBURNER"), ("MIL", "FULL DRY POWER"),
        ("BELOW IDLE", "IDLE AND BRAKE"), ("HOLD BRAKE", "BRAKE AT SET POWER"),
        ("HOLD GUN", "FIRE"), ("TAP LOCK", "TRACK / RELEASE"), ("HOLD LOCK", "LOOK AHEAD IN LOCK"),
        ("RING", "PUT IT ON THE TARGET"), ("BRIGHT RING", "FIRE"),
        ("VC + / -", "CLOSING / OPENING"), ("TAP THE VIEW", "PAUSE"),
    ]
}

const TOUCH_FIGHT: [[Binding; 14]; 2] = [touch_fight(false), touch_fight(true)];

const FIGHT_KEYS: [[FightKeys; 2]; 3] = {
    use crate::comfort::Reach::*;
    [
        [fight_keys(Both, false), fight_keys(Both, true)],
        [fight_keys(Left, false), fight_keys(Left, true)],
        [fight_keys(Right, false), fight_keys(Right, true)],
    ]
};

/// Rows for flying with the jet's own stick in open air or a dogfight.
pub(crate) fn own_rows(device: Device) -> &'static [(&'static str, &'static str)] {
    match device {
        Device::Remote => remote::card(Part::Own),
        Device::Pad => OWN[0],
        _ => OWN[1],
    }
}

/// The corner drawing, its live button highlights and the control card
/// must agree. A one-handed pad uses a bumper for power.
pub(crate) fn stick_rows(device: Device, combat: bool, reach: crate::comfort::Reach) -> &'static [Binding] {
    if device == Device::Pad && combat && reach == crate::comfort::Reach::Both { PAD_FIGHT } else { own_rows(device) }
}

/// What a phone that is tilted does, in the jet and in the helicopter.
const TILTED: [&[(&str, &str)]; 2] = [
    &[
        ("TILT SIDEWAYS", "ROLL. LEVEL THE PHONE TO STOP"),
        ("TILT NEARER / AWAY", "NOSE UP / DOWN"),
        ("THE LEVER", "POWER. PAST THE NOTCH IT BURNS"),
        ("SLIDE A THUMB", "LOOK ROUND"),
        ("CENTRE", "HOW YOU HOLD IT NOW IS LEVEL"),
        ("TAP", "THE MENU"),
    ],
    &[
        ("TILT THE PHONE", "THE HELICOPTER TILTS WITH IT"),
        ("LEVEL THE PHONE", "IT LEVELS, AND DRIFTS ON"),
        ("THE LEVER", "UP / DOWN"),
        ("SLIDE A THUMB", "TURN"),
        ("TAP OVER SOMEONE", "LOWER THE HOOK"),
        ("TAP", "THE MENU"),
    ],
];

/// What is said on a screen of any shape.
pub mod words {
    use super::*;

    pub fn start(device: Device) -> &'static str {
        match device {
            Device::Pad => "PRESS Ⓐ TO FLY",
            Device::Remote => "CLICK TO FLY",
            Device::Touch => "TAP TO FLY",
            _ => "PRESS ENTER TO FLY",
        }
    }

    /// The help in the helicopter, in the menu and by itself.
    pub fn helicopter_help(help: Help) -> (&'static str, &'static str) {
        match help {
            Help::Easy => ("EASY", "HELP: EASY"),
            Help::Steady => ("SOME", "HELP: SOME. ONLY THE TURNING IS STEADIED"),
            Help::None => ("NONE", "HELP: NONE"),
        }
    }

    pub fn another(device: Device) -> &'static str {
        match device {
            Device::Pad => "Ⓐ: DO IT AGAIN",
            Device::Remote => "MIDDLE: DO IT AGAIN",
            Device::Touch => "TAP: DO IT AGAIN",
            _ => "ENTER: DO IT AGAIN",
        }
    }

    pub fn choice(choice: Choice, s: &Shown) -> String {
        match choice {
            // To the road, in the car that was last driven, where it was left.
            Choice::SavedDrive if s.menu.fight => "DRIVE".into(),
            Choice::SavedDrive => "BACK TO THE CAR".into(),
            Choice::Resume => "RESUME".into(),
            Choice::NewFight => "NEW FIGHT".into(),
            // Two players: a press does what the line says. Left and right, or the ends of the line, say which.
            Choice::Players if s.learn.desk.is_none_or(|d| d.players) => {
                format!("PLAYERS: {}", if s.menu.driving { "SWAP CONTROLLERS" } else { "CHANGE SEATS" })
            }
            Choice::Players if s.menu.driving || s.menu.rover_pair => "PLAYERS: PLAY SOLO ON THIS CONTROLLER".into(),
            Choice::Players => format!("PLAYERS: PLAYER {} LEAVES", s.chooser + 1),
            Choice::Restart if s.wheels.as_ref().is_some_and(|(w, _)| w.winter.is_some()) => "LEAVE ALYESKA".into(),
            Choice::Restart if s.menu.driving && s.menu.several => "DRIVE TOGETHER".into(),
            Choice::Restart if s.menu.driving => "DRIVE".into(),
            Choice::Restart => "START AGAIN".into(),
            // At the wheel. The car in hand is named, and left and right change it.
            Choice::Car => {
                let car = s.wheels.as_ref().filter(|_| s.menu.driving).map_or("", |(w, _)| {
                    crate::wheels::cars::name(if s.chooser == 1 { w.companion().map_or(w.which, |c| c.which) } else { w.which })
                });
                if car.is_empty() { "CAR".into() } else { format!("CAR: {car}") }
            }
            Choice::Map => "MAP".into(),
            Choice::Rally => "RALLY".into(),
            Choice::Weather => "WEATHER".into(),
            Choice::KnockItOff => "KNOCK IT OFF".into(),
            Choice::Padlock if s.padlock.is_some() => "RELEASE LOCK".into(),
            Choice::Padlock => format!("LOCK {}", s.menu.reference.unwrap_or("VIEW")),
            Choice::PracticeSight => if s.settings.practice_sight { "GUN SIGHT ON" } else { "GUN SIGHT OFF" }.into(),
            Choice::HudScales => if s.settings.scales { "HUD SCALES ON" } else { "HUD SCALES OFF" }.into(),
            Choice::Day if s.menu.day == Daily::Offered => "BEGIN THE DAY".into(),
            Choice::Day => "ON WITH THE DAY".into(),
            Choice::Flight => "STRAIGHT TO THE FLIGHT".into(),
            Choice::EndDay => "END THE DAY".into(),
            Choice::Mail => "MAIL".into(),
            Choice::Else => "FLY AND MORE".into(),
            Choice::Album if s.north => "ALBUM: IN THE VALLEY".into(),
            Choice::Album => format!("ALBUM: {}", s.album.0.album.len()),
            Choice::Seats if s.menu.driving => "SWAP CONTROLLERS".into(),
            Choice::Seats => "CHANGE SEATS".into(),
            Choice::Leave if s.menu.driving || s.menu.rover_pair => "PLAY SOLO ON THIS CONTROLLER".into(),
            Choice::Leave => format!("PLAYER {} LEAVES", s.chooser + 1),
            Choice::HelicopterHelp if let Some(p) = s.pair => format!("PLAYER {}: {}", s.chooser + 1, if p.easy[s.chooser] { "EASY FLYING" } else { "OWN CONTROLS" }),
            Choice::HelicopterHelp if s.chooser > 0 || s.menu.crew => {
                let help = s.helo.and_then(|h| h.crew.as_ref()).map_or(s.settings.helicopter, |c| c.hands[s.chooser].help);
                format!("HELP FOR PLAYER {}: {}", s.chooser + 1, helicopter_help(help).0)
            }
            Choice::HelicopterHelp => format!("HELP: {}", helicopter_help(s.settings.helicopter).0),
            Choice::HelicopterControls => "CONTROLS".into(),
            Choice::Comfort => "SETTINGS".into(),
            Choice::Skip => "SKIP THIS FLIGHT".into(),
            Choice::View => match s.settings.view {
                View::Cockpit if s.fight.0.phase.combat_view() && !s.settings.fight_cockpit => "VIEW: HUD",
                View::Cockpit => "VIEW: COCKPIT",
                View::Chase => "VIEW: CHASE",
            }.into(),
            Choice::Steer => format!("STEER: {}", if s.settings.steer == Some(Steer::Tilt) { "TILT" } else { "THUMB" }),
            Choice::Sound if s.settings.gain() == 0.0 => "SOUND: OFF".into(),
            Choice::Sound => format!("SOUND: {}%", s.settings.volume as u32 * 10),
            Choice::Home => "GO HOME AND LAND".into(),
            Choice::Radio if s.menu.driving => {
                let truck = s.wheels.as_ref().map(|(w, _)| w.radio.channel().map_or("OFF".into(), |c| c.name.to_owned())).unwrap_or_default();
                format!("RADIO: {truck}")
            }
            Choice::Radio => format!("RADIO: {}", s.radio),
            Choice::Credits => "CREDITS".into(),
            Choice::End if let Some(label) = s.menu.return_to => label.into(),
            // Out of the drive itself the last line is the main menu; out of a trip, back to where it began.
            Choice::End if s.menu.driving && s.menu.return_to.is_none() => "MAIN MENU".into(),
            Choice::End if s.menu.fronted => "MAIN MENU".into(),
            Choice::End => "END FLIGHT".into(),
            Choice::Classic => "CLASSIC GAME".into(),
        }
    }

    /// The figures of a landing.
    pub fn touchdown(t: &Touchdown) -> [String; 2] {
        let feet = |m: f64| (m / FT).abs();
        let side = if t.place.cross < 0.0 { "LEFT" } else { "RIGHT" };
        [
            format!("SINK {:.0} FT/MIN AT {:.0} DEGREES", feet(t.sink) * 60.0, to_deg(t.alpha)),
            format!("{:.0} FT {side}, {:.0} FT ALONG", feet(t.place.cross), feet(t.place.along)),
        ]
    }

    /// What the controls do in whatever is being flown.
    pub fn card(s: &Shown) -> &'static [(&'static str, &'static str)] {
        if let Some(rows) = s.space_rows {
            return rows;
        }
        if let Some((w, _)) = &s.wheels && let Some(snow) = &w.winter {
            return snow.bindings(s.chooser, s.device);
        }
        if s.tow.is_some() {
            return on_tow(s.device);
        }
        if s.quad.is_some() {
            return drone(s.device);
        }
        if s.rally.is_some() {
            return rally(s.device);
        }
        if let Some((foot, _)) = &s.foot && !foot.drives {
            return walking(s.device);
        }
        if let Some((w, _)) = &s.wheels {
            if let Some(c) = w.companion().filter(|_| s.chooser == 1) {
                return if c.person().is_some() { exploring(c.device,false) } else { at_the_wheel(c.device) };
            }
            if w.is_walking() { return exploring(w.device,w.at_base() && w.panes()==1); }
        }
        if s.wheels.is_some() || s.foot.is_some() {
            return at_the_wheel(s.device);
        }
        if s.nordo.is_some() {
            return by_hand(s.device);
        }
        if s.device == Device::Remote && (s.bush.is_some() || s.race.is_some() || s.pair.is_some() || s.learn.landing.is_some()) {
            return remote::card(if s.race.is_some() { Part::Race } else if s.bush.is_some() { Part::Bush } else if s.pair.is_some() { Part::Pair } else { Part::Landing });
        }
        if let Some((back, _)) = &s.back {
            // Whoever asked may hold something else than the first person.
            let theirs = back.devices[s.chooser];
            return behind(if s.chooser == 0 || theirs == Device::None { s.device } else { theirs });
        }
        if s.bush.is_some() {
            return in_bush(s.device);
        }
        if s.own && s.device == Device::Touch && s.fight.0.phase.combat_controls() {
            return &TOUCH_FIGHT[usize::from(s.settings.comfort.tilted)];
        }
        match (s.settings.comfort.tilted, s.helo.is_some()) {
            (true, true) => TILTED[1],
            (true, false) => TILTED[0],
            (_, true) if s.menu.crew => in_crew(s.device),
            (_, true) if s.helo.is_some_and(|h| h.raid.as_ref().is_some_and(|r| r.engaged)) => in_raid(s.device),
            (_, true) if s.helo.is_some_and(|h| h.hands.eased) => in_tandem(s.device),
            (_, true) => in_helicopter(s.device),
            // With the jet's own stick in the hands the card is the one for flying it that way, whatever help is set.
            _ if s.own && s.fight.0.phase.has_him() && matches!(s.device, Device::Keyboard | Device::None) => {
                use crate::comfort::Reach;
                let hand = match s.settings.comfort.reach { Reach::Both => 0, Reach::Left => 1, Reach::Right => 2 };
                let rows = &FIGHT_KEYS[hand][usize::from(s.settings.comfort.up)];
                if s.fight.0.phase.combat_controls() { rows } else { &rows[..12] }
            }
            _ if s.own => stick_rows(s.device, s.fight.0.phase.combat_controls(), s.settings.comfort.reach),
            _ => controls(s.device, s.settings.easy),
        }
    }

    pub fn controls(device: Device, help: bool) -> &'static [(&'static str, &'static str)] {
        match device {
            Device::Touch if !help => &[
                ("SLIDE ACROSS", "ROLL. LIFT, AND IT STOPS ROLLING"),
                ("SLIDE DOWN", "PULL: THE NOSE COMES UP"),
                ("SLIDE UP", "PUSH"),
                ("+ / -", "POWER. IT STAYS. RIGHT BACK: BRAKE"),
                ("A SECOND THUMB", "LOOK ROUND"),
                ("TAP", "PAUSE"),
            ],
            Device::Pad if help => HELPED[0],
            Device::Keyboard | Device::None if help => HELPED[1],
            Device::Pad => &[
                ("LEFT STICK", "ROLL, AND PULL OR PUSH"),
                ("RIGHT STICK", "LOOK ROUND"),
                ("RT / LT", "POWER. IT STAYS. RIGHT BACK: BRAKE"),
                ("HOLD Ⓧ", "PULL PAST THE LIMIT"),
                ("R3", "COCKPIT OR CHASE VIEW"),
                ("Ⓐ", "PADLOCK / RELEASE"),
                ("D-PAD DOWN", "GEAR"),
                ("MENU", "PAUSE"),
            ],
            Device::Remote => remote::card(Part::Jet),
            Device::Touch => &[
                ("SLIDE A THUMB", "LEAN AND TURN"),
                ("SLIDE UP / DOWN", "CLIMB / DIVE"),
                ("LIFT YOUR THUMB", "LEVELS OFF BY ITSELF"),
                ("+ / -", "FASTER / SLOWER"),
                ("SLIDE A SECOND THUMB", "LOOK ROUND"),
                ("TAP THE WORDS", "SAY THAT AGAIN"),
                ("TAP", "THE MENU"),
            ],
            _ => &[
                ("LEFT / RIGHT", "ROLL. LET GO, AND IT STOPS ROLLING"),
                ("DOWN / UP", "PULL / PUSH"),
                ("W / S", "POWER. IT STAYS. RIGHT BACK: BRAKE"),
                ("A / D OR Q / E", "RUDDER"),
                ("I J K L", "LOOK ROUND"),
                ("HOLD SPACE", "PULL PAST THE LIMIT"),
                ("C", "COCKPIT OR CHASE VIEW"),
                ("T", "PADLOCK / RELEASE"),
                ("G", "GEAR"),
                ("R", "START AGAIN"),
                ("H", "THIS CARD"),
            ],
        }
    }

    /// The tug with a jet behind it, and whoever walks at the wing.
    pub fn on_tow(device: Device) -> &'static [(&'static str, &'static str)] {
        match device {
            Device::Pad => &[
                ("DRIVING: LEFT STICK", "STEER"),
                ("RT / LT", "GO / BRAKE"),
                ("Ⓨ, STANDING", "TEN FEET BACK"),
                ("R3", "THE OTHER VIEW"),
                ("AT THE WING: LEFT STICK", "THE OTHER WING"),
                ("Ⓐ", "STOP"),
            ],
            Device::Remote => remote::card(Part::Tow),
            Device::Touch => &[("SLIDE", "STEER"), ("+ / -", "GO / BRAKE"), ("TAP MENU", "THE REST")],
            _ => &[
                ("DRIVING: LEFT / RIGHT", "STEER"),
                ("UP / DOWN", "GO / BRAKE"),
                ("R, STANDING", "TEN FEET BACK"),
                ("C", "THE OTHER VIEW"),
                ("AT THE WING: ARROWS", "THE OTHER WING"),
                ("SPACE", "STOP"),
            ],
        }
    }

    /// The rally car. Face buttons map to their physical positions in the diagram.
    pub fn rally(device: Device) -> &'static [(&'static str, &'static str)] {
        match device {
            Device::Pad => &[("LEFT STICK OR D-PAD", "STEER"), ("RT", "GO"), ("LT", "BRAKE. HELD: BACKWARDS"), ("Ⓐ", "HANDBRAKE"), ("Ⓨ", "RESET"), ("D-PAD UP", "VIEW"), ("R3", "VIEW"), ("RIGHT STICK", "LOOK ROUND")],
            Device::Remote => &[("RING", "STEER. IT GOES BY ITSELF"), ("MIDDLE", "FULL POWER FOR FOUR SECONDS"), ("PLAY / PAUSE", "BRAKE. RING PRESSED OVER: SLIDE")],
            Device::Touch => &[("SLIDE", "STEER"), ("+ / -", "GO / BRAKE. THUMB RIGHT OVER: SLIDE"), ("TAP MENU", "THE REST")],
            _ => &[("LEFT / RIGHT", "STEER"), ("UP / DOWN", "GO / BRAKE. HELD: BACKWARDS"), ("SPACE", "HANDBRAKE"), ("T", "PUT ME BACK ON THE ROAD"), ("C", "THE OTHER VIEW"), ("R", "START AGAIN"), ("I J K L", "LOOK ROUND")],
        }
    }

    /// The tug and the truck.
    pub fn drone(device: Device) -> &'static [(&'static str, &'static str)] {
        match device {
            Device::Pad => &[("LEFT STICK", "GO. LET GO: STOP"), ("RIGHT STICK", "TURN, UP AND DOWN"), ("RT LT", "UP AND DOWN AS WELL"), ("D-PAD LEFT", "FLY IT ALL BY HAND, OR NOT"), ("R3", "ITS OWN EYE, OR FROM BEHIND")],
            Device::Remote => remote::card(Part::Drone),
            Device::Touch => &[("SLIDE", "GO THAT WAY. LIFT: STOP"), ("A SECOND THUMB", "TURN, UP AND DOWN"), ("TAP", "MENU")],
            _ => &[("ARROWS", "GO. LET GO: STOP"), ("A D", "TURN"), ("W S", "UP AND DOWN"), ("T", "FLY IT ALL BY HAND, OR NOT"), ("C", "ITS OWN EYE, OR FROM BEHIND")],
        }
    }
    pub fn exploring(device: Device, solo_base: bool) -> &'static [(&'static str, &'static str)] {
        if solo_base {
            return match device {
                Device::Pad => &[("LEFT STICK","WALK OR RUN"),("RIGHT STICK","LOOK"),("Ⓐ","USE"),("Ⓧ","FLY"),("Ⓨ","4X4")],
                Device::Remote => &[("RING","WALK OR RUN"),("MIDDLE","USE"),("PLAY/PAUSE","FLY")],
                _ => &[("ARROWS","WALK OR RUN"),("ENTER","USE"),("G","FLY")],
            };
        }
        match device {
            Device::Pad => &[("LEFT STICK", "WALK OR RUN"), ("RIGHT STICK", "LOOK"), ("Ⓐ", "USE OR JOIN"), ("Ⓧ", "GAMES OR PASS")],
            Device::Remote => &[("RING", "WALK OR RUN"), ("MIDDLE", "USE OR JOIN"), ("PLAY/PAUSE", "GAMES OR PASS")],
            _ => &[("ARROWS", "WALK OR RUN"), ("ENTER", "USE OR JOIN"), ("G", "GAMES OR PASS")],
        }
    }

    pub fn walking(device: Device) -> &'static [(&'static str, &'static str)] {
        match device {
            Device::Pad => &[("LEFT STICK", "WALK. ALL THE WAY: RUN"), ("RIGHT STICK", "LOOK"), ("Ⓐ", "WHAT THE SCREEN SAYS"), ("R3", "THE OTHER VIEW")],
            Device::Remote => remote::card(Part::Foot),
            Device::Touch => &[("SLIDE", "WALK. ALL THE WAY: RUN"), ("TAP THE WORDS", "DO WHAT THEY SAY"), ("TAP MENU", "THE REST")],
            _ => &[("ARROWS", "WALK. KEPT DOWN: RUN"), ("SPACE", "WHAT THE SCREEN SAYS"), ("C", "THE OTHER VIEW"), ("I J K L", "LOOK")],
        }
    }

    pub fn at_the_wheel(device: Device) -> &'static [(&'static str, &'static str)] {
        match device {
            Device::Pad => &[
                ("LEFT STICK", "STEER"),
                ("RT", "GO"),
                ("LT", "BRAKE. HELD: BACKWARDS"),
                ("Ⓐ", "HANDBRAKE"),
                ("Ⓧ", "HORN"),
                ("Ⓨ", "THE CAR"),
                ("R3", "THE OTHER VIEW"),
                ("RIGHT STICK", "LOOK ROUND"),
            ],
            Device::Remote => remote::card(Part::Wheels),
            Device::Touch => &[("SLIDE", "STEER"), ("+", "GO"), ("-", "BRAKE. HELD: BACKWARDS"), ("TAP MENU", "THE REST")],
            _ => &[
                ("LEFT / RIGHT", "STEER"),
                ("UP", "GO"),
                ("DOWN", "BRAKE. HELD: BACKWARDS"),
                ("SPACE", "HANDBRAKE"),
                ("H", "HORN"),
                ("X", "THE CAR"),
                ("C", "THE OTHER VIEW"),
                ("I J K L", "LOOK ROUND"),
            ],
        }
    }

    /// Two jets with one radio: what a hand does, for whoever signs, and the stick for whoever flies on the other's wing.
    pub fn by_hand(device: Device) -> &'static [(&'static str, &'static str)] {
        match device {
            Device::Pad => &[
                ("TAP Ⓐ", "A FINGER MORE EACH TIME"),
                ("HOLD Ⓐ", "A FIST"),
                ("Ⓑ", "THUMB DOWN"),
                ("Ⓧ", "ON ITS SIDE: FIVE MORE"),
                ("Ⓨ", "FLAT HAND"),
                ("D-PAD DOWN", "NOD: THAT'S IT"),
                ("LB", "SHOW ME THAT AGAIN"),
                ("LEFT STICK", "STAY ON HIS WING"),
            ],
            Device::Remote => remote::card(Part::Signs),
            Device::Touch => &[
                ("TAP A WORD", "DO THAT WITH A HAND"),
                ("ONE TAP", "HOLDS IT"),
                ("QUICK TAPS", "A FINGER MORE EACH TIME"),
                ("SLIDE", "STAY ON HIS WING"),
            ],
            _ => &[
                ("TAP J", "A FINGER MORE EACH TIME"),
                ("HOLD J", "A FIST"),
                ("L", "THUMB DOWN"),
                ("K", "ON ITS SIDE: FIVE MORE"),
                ("I", "FLAT HAND"),
                ("SPACE", "NOD: THAT'S IT"),
                ("H", "SHOW ME THAT AGAIN"),
                ("ARROWS", "STAY ON HIS WING"),
            ],
        }
    }

    /// Backing up a C-17: the one who drives, and the one on the ramp.
    pub fn behind(device: Device) -> &'static [(&'static str, &'static str)] {
        match device {
            Device::Remote => remote::card(Part::Back),
            Device::Touch => &[
                ("DRIVING: TAP", "LET IT ROLL, AND STOP"),
                ("SLIDE", "STEER"),
                ("+ / -", "FASTER / SLOWER"),
                ("ON THE RAMP: TAP A WORD", "SAY IT"),
                ("SLIDE", "LOOK AT A WING"),
            ],
            Device::Pad => &[
                ("DRIVING: Ⓐ", "LET IT ROLL, AND STOP"),
                ("LEFT STICK", "STEER"),
                ("RT / LT", "FASTER / BRAKE"),
                ("ON THE RAMP: Ⓨ", "STRAIGHT BACK"),
                ("Ⓧ / Ⓑ", "TURN TOWARDS FOUR / ONE"),
                ("Ⓐ", "STOP"),
                ("RB", "HOW FAR"),
                ("LEFT STICK", "LOOK AT A WING"),
            ],
            _ => &[
                ("DRIVING: SPACE", "LET IT ROLL, AND STOP"),
                ("LEFT / RIGHT", "STEER"),
                ("DOWN / UP", "FASTER / BRAKE"),
                ("ON THE RAMP: I", "STRAIGHT BACK"),
                ("J / L", "TURN TOWARDS FOUR / ONE"),
                ("K", "STOP"),
                ("H", "HOW FAR"),
                ("A / D", "LOOK AT A WING"),
            ],
        }
    }

    /// Both seats, for whoever forgot.
    pub fn in_crew(device: Device) -> &'static [(&'static str, &'static str)] {
        match device {
            Device::Remote => remote::card(Part::Crew),
            Device::Pad | Device::Touch => &[
                ("FLYING: LEFT STICK", "GO THAT WAY. LET GO TO STOP"),
                ("FLYING: RIGHT STICK UP / DOWN", "CLIMB / DESCEND"),
                ("FLYING: RIGHT STICK LEFT / RIGHT", "TURN"),
                ("HOIST: LT / RT", "HOOK DOWN / UP"),
                ("LEFT STICK", "PUSH THE CABLE AGAINST A SWING"),
                ("RIGHT STICK", "TELL THE PILOT WHICH WAY"),
                ("Ⓐ / Ⓑ", "THE NEXT CALL / HOLD YOUR POSITION"),
                ("Ⓨ", "CHANGE SEATS, IF BOTH PRESS IT"),
            ],
            _ => &[
                ("FLYING: ARROWS", "GO THAT WAY. LET GO TO STOP"),
                ("W / S", "UP / DOWN"),
                ("A / D", "TURN"),
                ("HOIST: S / W", "HOOK DOWN / UP"),
                ("ARROWS", "PUSH THE CABLE AGAINST A SWING"),
                ("I J K L", "TELL THE PILOT WHICH WAY"),
                ("X", "CHANGE SEATS, IF BOTH PRESS IT"),
            ],
        }
    }

    pub fn in_bush(device: Device) -> &'static [(&'static str, &'static str)] {
        match device {
            Device::Pad => &[
                ("LEFT STICK", "ELEVATOR, AILERONS"),
                ("RIGHT STICK UP / DOWN", "THROTTLE. IT STAYS"),
                ("RT / LT", "RUDDER"),
                ("BOTH TRIGGERS", "TOE BRAKES"),
                ("D-PAD UP / DOWN", "TRIM NOSE DOWN / UP"),
                ("D-PAD LEFT / RIGHT", "RUDDER TRIM"),
                ("RB / Ⓧ", "FLAPS DOWN / UP"),
                ("HOLD LB: RIGHT STICK", "LOOK ROUND"),
                ("Ⓨ", "LOOK AT THE BAR"),
                ("R3", "COCKPIT OR CHASE VIEW"),
            ],
            Device::Remote => remote::card(Part::Bush),
            Device::Touch => &[
                ("SLIDE", "STEER AND CLIMB"),
                ("TAP", "TIME IT"),
                ("+ / -", "POWER / BRAKES"),
                ("TAP MENU", "THE REST"),
            ],
            _ => &[
                ("ARROWS", "ELEVATOR, AILERONS"),
                ("W / S", "THROTTLE. IT STAYS"),
                ("A / D", "RUDDER"),
                ("SHIFT + W / S", "TRIM NOSE DOWN / UP"),
                ("SHIFT + A / D", "RUDDER TRIM"),
                ("G / T", "FLAPS DOWN / UP"),
                ("I J K L", "LOOK ROUND"),
                ("C", "COCKPIT OR CHASE VIEW"),
                ("R", "START AGAIN"),
            ],
        }
    }

    /// The attack helicopter in normal flight (no weapons): flown for the player on every device.
    pub fn in_tandem(device: Device) -> &'static [(&'static str, &'static str)] {
        match device {
            Device::Pad => &[
                ("LEFT STICK", "GO THAT WAY. LET GO TO STOP"),
                ("RIGHT STICK UP / DOWN", "UP / DOWN"),
                ("RIGHT STICK LEFT / RIGHT", "TURN"),
                ("R3", "COCKPIT OR CHASE VIEW"),
            ],
            Device::Remote => remote::card(Part::Tandem),
            Device::Touch => &[
                ("SLIDE A THUMB", "GO THAT WAY"),
                ("LIFT YOUR THUMB", "IT STOPS"),
                ("+ / -", "UP / DOWN"),
            ],
            _ => &[
                ("ARROWS", "GO THAT WAY. LET GO TO STOP"),
                ("W / S", "UP / DOWN"),
                ("A / D", "TURN"),
                ("I J K L", "LOOK ROUND"),
                ("C", "COCKPIT OR CHASE VIEW"),
            ],
        }
    }

    /// The attack helicopter during the Turnagain Arm raid, adding the chin gun, rockets, and closer look.
    pub fn in_raid(device: Device) -> &'static [(&'static str, &'static str)] {
        match device {
            Device::Pad => &[
                ("LEFT STICK", "GO THAT WAY. LET GO TO STOP"),
                ("RIGHT STICK UP / DOWN", "UP / DOWN"),
                ("RIGHT STICK LEFT / RIGHT", "TURN"),
                ("RT", "GUN"),
                ("RB", "ROCKETS"),
                ("LT", "LOOK CLOSER"),
                ("R3", "COCKPIT OR CHASE VIEW"),
            ],
            Device::Remote => remote::card(Part::Raid),
            Device::Touch => &[
                ("SLIDE A THUMB", "GO THAT WAY"),
                ("LIFT YOUR THUMB", "IT STOPS"),
                ("HOLD", "GUN"),
                ("TAP", "ROCKETS"),
                ("SECOND FINGER", "DROP LOW"),
            ],
            _ => &[
                ("ARROWS", "GO THAT WAY. LET GO TO STOP"),
                ("W / S", "UP / DOWN"),
                ("A / D", "TURN"),
                ("SPACE", "GUN"),
                ("X", "ROCKETS"),
                ("Z", "LOOK CLOSER"),
                ("I J K L", "LOOK ROUND"),
                ("C", "COCKPIT OR CHASE VIEW"),
            ],
        }
    }

    pub fn in_helicopter(device: Device) -> &'static [(&'static str, &'static str)] {
        match device {
            Device::Pad => &[
                ("LEFT STICK", "LEAN THAT WAY"),
                ("RIGHT STICK UP / DOWN", "UP / DOWN. IT STAYS"),
                ("RIGHT STICK LEFT / RIGHT", "TURN. LET GO: BACK TO THE MIDDLE"),
                ("LB", "STEADY. THE STICKS SPRING BACK TO HERE"),
                ("HOLD RB: RIGHT STICK", "LOOK ROUND"),
                ("LT", "WHEEL BRAKES"),
                ("D-PAD DOWN / UP", "HOOK DOWN / UP"),
                ("Ⓨ", "LOOK AT THE BOAT OR THE SPOT"),
                ("D-PAD LEFT", "STABILISATION ON OR OFF"),
                ("R3", "COCKPIT OR CHASE VIEW"),
            ],
            Device::Remote => remote::card(Part::Helicopter),
            Device::Touch => &[
                ("SLIDE A THUMB", "GO THAT WAY"),
                ("LIFT YOUR THUMB", "IT STOPS"),
                ("+ / -", "UP / DOWN"),
                ("SLIDE A SECOND THUMB", "TURN"),
                ("TAP OVER SOMEONE", "LOWER THE HOOK"),
                ("TAP", "THE MENU"),
            ],
            _ => &[
                ("ARROWS", "LEAN THAT WAY. IT STAYS"),
                ("W / S", "UP / DOWN. IT STAYS"),
                ("A / D", "TURN. IT STAYS"),
                ("SPACE", "LEVEL AND STRAIGHT AGAIN"),
                ("SHIFT + SPACE", "STEADY: THIS IS LEVEL FROM NOW ON"),
                ("G / H", "HOOK DOWN / UP"),
                ("I J K L", "LOOK ROUND"),
                ("C", "COCKPIT OR CHASE VIEW"),
                ("R", "START AGAIN"),
            ],
        }
    }

    /// The notices, broken into lines no wider than `wide`, with an empty one after each.
    pub fn credits(size: f32, wide: f32) -> Vec<String> {
        let mut lines: Vec<String> = Vec::new();
        for notice in CREDITS {
            let mut line = String::new();
            for word in notice.split(' ') {
                let longer = if line.is_empty() { word.to_string() } else { format!("{line} {word}") };
                if Overlay::text_width(&longer, size) > wide {
                    lines.push(std::mem::replace(&mut line, word.to_string()));
                } else {
                    line = longer;
                }
            }
            lines.push(line);
            lines.push(String::new());
        }
        lines
    }
}

fn handling(law: Handling) -> &'static str {
    match law {
        Handling::Original => "ORIGINAL",
        Handling::Corrected => "CORRECTED",
    }
}

/// A page that covers the middle of the picture: the picture behind is left a third as bright, and the card is on top.
fn backdrop(o: &mut Overlay, centre: f32, top: f32, width: f32, height: f32) {
    sheet::dim(o);
    sheet::card(o, [centre - width * 0.5, top], [width, height]);
}

/// The flight is paused. Keep the inputs for one task together, including
/// both ways of selecting power. Use the same rows as the controller guide.
fn combat_keys(o: &mut Overlay, keys: &FightKeys) {
    let [roll, pitch, ease, power, burner, idle, gun, lock, look, extra, view, help, stops, brake, glance, ring, fire, closure, light, cockpit] = *keys;
    let groups: [(&str, &[Binding]); 4] = [
        ("FLIGHT", &[roll, pitch, ease, extra]),
        ("POWER", &[stops, power, burner, idle, brake]),
        ("VIEW", &[look, lock, glance, cockpit, view, help]),
        ("GUNS AND HUD", &[gun, ring, fire, closure, light]),
    ];
    let width = |s| Overlay::text_width(s, 1.0);
    let key = keys.iter().map(|r| width(r.0)).fold(0.0, f32::max);
    let action = keys.iter().map(|r| width(r.1)).fold(0.0, f32::max);
    let column = key + 1.4 + action;
    let across = o.width >= 1280.0;
    let wide = if across { 2.0*column+8.0 } else { column+4.0 };
    let tall = if across { 28.5 } else { 53.0 };
    let unit = ((o.width-40.0).max(1.0)/wide).min((HEIGHT-80.0)/tall).min(23.0);
    let left = (o.width-wide*unit)*0.5;
    let at = |x: f32,y: f32| [left+x*unit,(HEIGHT-tall*unit)*0.5+y*unit];
    sheet::card(o, at(0.0,0.0), [wide*unit,tall*unit]);
    let mut top = 2.35;
    for (i,(name,rows)) in groups.into_iter().enumerate() {
        let x = if across && i%2 == 1 { column+6.0 } else { 2.0 };
        if across { top = if i < 2 { 2.35 } else { 15.0 }; }
        o.text(name, at(x,top), Align::Left, unit, GREEN);
        o.line(at(x+width(name)+0.8,top-0.5),at(x+column,top-0.5),0.07*unit,[0.25,0.44,0.48,0.6]);
        for &(control,what) in rows {
            top += 1.95;
            o.text(control, at(x,top), Align::Left, unit, WHITE);
            o.text(what, at(x+key+1.4,top), Align::Left, unit, QUIET);
        }
        top += 3.2;
    }
}

fn controls(o: &mut Overlay, rows: &[(&str, &str)], centre: f32, top: f32) {
    let step = 40.0;
    sheet::card(o, [centre-450.0, top], [900.0, rows.len() as f32*step+44.0]);
    for (i, (control, what)) in rows.iter().enumerate() {
        let y = top + 48.0 + i as f32 * step;
        o.text(control, [centre - 20.0, y], Align::Right, 19.0, WHITE);
        o.text(what, [centre + 20.0, y], Align::Left, 19.0, QUIET);
    }
}

/// The notices that the landscape's licences ask for, word for word. See assets/world/ATTRIBUTION.md and assets/sky/ATTRIBUTION.md.
const CREDITS: [&str; 9] = [
    "Lettering: Overpass (© 2021 The Overpass Project Authors), SIL Open Font License 1.1, scripts.sil.org/OFL",
    "Elevation: produced using Copernicus WorldDEM-30 © DLR e.V. 2010-2014 and © Airbus Defence and Space GmbH 2014-2018 \
     provided under COPERNICUS by the European Union and ESA; all rights reserved",
    "The organisations in charge of the Copernicus programme by law or by delegation do not incur any liability for any use of \
     the Copernicus WorldDEM-30",
    "Land cover and fields: © ESA WorldCover project 2021 / Contains modified Copernicus Sentinel data (2021) processed by \
     ESA WorldCover consortium",
    "Modified for this game: reprojected, smoothed and simplified; settlements, roads and airfields replaced with invented land \
     cover; a fictional runway added. Not for navigation.",
    "Alaska: roads, railway, airfields, buildings, fields and water's edges © OpenStreetMap contributors, available under the Open \
     Database License, openstreetmap.org/copyright. Building heights, colours and roofs invented.",
    "WorldCover: Creative Commons Attribution 4.0, creativecommons.org/licenses/by/4.0",
    "Sound: shaped from public-domain recordings by the United States military and the National Park Service, who do not \
     endorse this game; engine synthesis method after Firing Order (© 2026 Meenic, MIT, read 25 Dec 2026)",
    "Stars: Yale Bright Star Catalogue, 5th Revised Ed. (Hoffleit & Warren, 1991), VizieR catalogue V/50, CDS, Strasbourg, \
     France (DOI: 10.26093/cds/vizier). Not for navigation.",
];

fn credits(o: &mut Overlay, centre: f32) {
    let (size, wide, step) = (16.5, 1060.0, 29.0);
    let lines = words::credits(size, wide);
    let tall = lines.len() as f32 * step + 30.0;
    let top = (HEIGHT - tall) * 0.5;
    backdrop(o, centre, top, wide + 90.0, tall);
    for (i, line) in lines.iter().enumerate() {
        o.text(line, [centre - wide * 0.5, top + 46.0 + i as f32 * step], Align::Left, size, WHITE);
    }
}

fn timing(o: &mut Overlay, s: &Shown, t: &Second, display: (u32, u32)) {
    let jet = &s.frame.player;
    let lines = [
        format!("{:.1} FPS  LONGEST GAP {:.1} MS", t.pictures_per_second, t.worst_gap),
        format!("WORK {:.2} MS  MOST {:.2}", t.cost.think + t.cost.draw, t.worst_work),
        format!("THINK {:.2}  DRAW {:.2}  WAIT {:.2}", t.cost.think, t.cost.draw, t.cost.wait),
        format!("{} X {}  {}", display.0, display.1, s.machine),
        format!("G {:.1}  ALPHA {:.0}  MACH {:.2}  {}", jet.g, to_deg(jet.alpha), jet.mach, handling(s.settings.handling)),
    ];
    let from = o.mark();
    for (i, line) in lines.iter().enumerate() {
        o.text(line, [SAFE, 90.0 + i as f32 * 26.0], Align::Left, 14.0, WHITE);
    }
    o.shade_since(from, EDGE);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::land::Plain;

    #[test]
    fn the_fight_card_fits_all_keyboard_layouts_both_ways_up() {
        for keys in FIGHT_KEYS.iter().flatten() {
            assert!(keys.contains(&("HOLD B", "SPEED BRAKE")));
            assert!(keys.contains(&("V", "HUD OR COCKPIT")));
            assert!(keys.iter().any(|(k,a)| matches!(*k, "1 / 2 / 3" | "8 / 9 / 0") && *a == "IDLE / MIL / BURNER"));
            for (w,h) in [(1366,768),(1024,768),(900,900),(393,852),(852,393)] {
                let mut o = Overlay::new((w,h));
                combat_keys(&mut o, keys);
                let [l,t,r,b] = o.text_bounds();
                assert!(l > 0.0 && t > 0.0 && r < w as f32 && b < h as f32);
                if h >= 720 && w >= 900 { assert!(o.smallest_text() >= 12.0); }
            }
        }
    }

    /// Each card and none, in the jet and in the helicopter over a ship and with its job done.
    fn cards() -> impl Iterator<Item = (Option<Card>, Option<HeloPlay>)> {
        [None, Some(Card::Controls), Some(Card::Credits), Some(Card::Steer)].into_iter().flat_map(|card| {
            let ship = HeloPlay::new(crate::helo::Sortie::deck(0.5), Help::Easy, &Plain);
            let mut home = HeloPlay::new(crate::helo::Sortie::home(), Help::Easy, &Plain);
            home.finish();
            let crew = HeloPlay::crew(Help::Easy, &Plain);
            [None, Some(ship), Some(home), Some(crew)].map(|helo| (card, helo))
        })
    }

    fn remote_cards(device: Device) -> impl Iterator<Item = &'static remote::Row> {
        remote::PARTS.into_iter().filter(move |_| device == Device::Remote).flat_map(remote::card)
    }

    /// Either side of the middle of the page, on a television and on a phone held upright.
    #[test]
    fn the_controls_of_all_that_is_not_flown_fit_on_the_page() {
        for device in [Device::Pad, Device::Keyboard, Device::Remote, Device::Touch] {
            for (control, what) in words::behind(device).iter().chain(words::by_hand(device)).chain(words::at_the_wheel(device)).chain(words::on_tow(device)).chain(words::in_bush(device)).chain(OWN.iter().flat_map(|t| t.iter())).chain(remote_cards(device)) {
                for words in [control, what] {
                    assert!(Overlay::text_width(words, 19.0) < 420.0, "{words}");
                    assert!(Overlay::text_width(words, 10.0) < 290.0 || device == Device::Remote, "{words}");
                }
            }
        }
    }

    use guns_render::guns_world::maps;
    use crate::runway::Place;
    use guns_core::v3;

    fn field() -> (Runway, Touchdown) {
        let runway = Runway {
            threshold: v3(100.0, 0.0, 3_000.0),
            heading: 0.0,
            length: 2_800.0,
            width: 45.0,
            break_left: true,
            circuit: 457.0,
        };
        let touchdown =
            Touchdown { sink: 3.9, alpha: 0.2, slow: 0.0, place: Place { along: 1_500.0, cross: -20.0 }, fault: None };
        (runway, touchdown)
    }

    /// Every screen, on every shape of display, with every device: nothing may leave the picture.
    #[test]
    fn everything_stays_on_the_screen() {
        let radio = crate::tower::Said { who: "TOWER", text: "A long line from a tower, as long as any that it has, with a number and a wind in it, to see that it fits on this.".into() };
        let mut frame = Frame::default();
        let mut teacher = Teacher::default();
        teacher.known.meet_all();
        let career = Career::default();
        frame.player.surfaces.gear = 1.0;
        frame.player.pos = V3::UP * 300.0;
        (frame.approach.active, frame.approach.leg) = (true, Leg::Final);
        frame.approach.steer = V3::from_heading(1.0, 0.0);
        let (runway, touchdown) = field();
        let camera = Camera { eye: V3::ZERO, att: Default::default(), fov_y: 1.0, near: 0.1 };
        for display in [(1920, 1080), (2560, 1664), (3840, 2160), (1280, 960)] {
            for page in [Page::Title, Page::Flying, Page::Paused, Page::Album] {
                for device in [Device::None, Device::Pad, Device::Remote] {
                    for view in [View::Cockpit, View::Chase] {
                        for (card, helo) in cards() {
                            let menu = Menu { page, item: 0, saved_drive: false, classic: true, tilts: true, first: false, backs: false, rover_pair: false, mail: true, fronted: true, return_to: None, driving: false, day: crate::menu::Daily::Walks, helicopter: helo.is_some(), crew: helo.as_ref().is_some_and(|h| h.crew.is_some()), several: true, album: true, radio: true, home: true, views: false, fight: false, reference: None, practice: helo.is_none(), turned: 0, game: false };
                            let settings = Settings { view, ..Default::default() };
                            let (second, machine) = (Second::default(), "APPLE M5");
                            let free = crate::dogfight::Fight::new(&Career::default());
                            let shown = Shown {
                                circuit: None,
                                fight: (&free, None),
                                padlock: None,
                                own: false,
                                back: None,
                                bush: None,
                                race: None,
                                air_fire: None,
                                nordo: None,
                                wheels: None,
                                foot: None,
                                quad: None,
                                fire_drones: None,
                                rally: None,
                                tow: None,
                                sofa: &Default::default(),
                                menu: &menu,
                                frame: &frame,
                                camera,
                                view,
                                settings: &settings,
                                device,
                                card,
                                note: Some("CORRECTED HANDLING"),
                                crashed: None,
                                fault: None,
                                helo: helo.as_ref(),
                                pair: None,
                                chooser: 0,
                                recovery: [None; 2],
                                land: &Plain,
                                runway: Some(runway),
                                landed: (view == View::Chase).then(|| (touchdown.landing(), touchdown)),
                                way_back: false,
                                asks: None,
                                brought: false,
                                rotate: 70.0,
                                mission: None,
                                album: (&career, 0, false),
                                north: false,
                                veil: 0.5,
                                timing: Some(&second),
                                machine,
                                radio: "SOME STATION",
                                boost: remote::ALL_ON,
                                by_place: true,
                                space_rows: None,
                                diagram: crate::diagram::DiagramView { by_place: true, ..Default::default() },
                                learn: Learn {
                                    teacher: &teacher,
                                    caption: Caption::default(),
                                    desk: None,
                                    office: None,
                                    play: None,
                                    grip: Default::default(),
                                    hands: false,
                                    elsewhere: None,
                                    radio: (Some(&radio), true),
                                    ring: None,
                                    no_runway: false,
                                    learner: true,
                                    landing: (view == View::Chase).then_some((true, true)),
                                    way_out: true,
                                    time: 1.0,
                                },
                                glass: None,
                            };
                            let [left, top, right, bottom] = draw(&shown, display).bounds();
                            let (w, h) = (display.0 as f32, display.1 as f32);
                            assert!(
                                left >= 0.0 && top >= 0.0 && right <= w && bottom <= h,
                                "{display:?} {page:?} {device:?} {card:?} {view:?}: [{left}, {top}, {right}, {bottom}] in {w} by {h}"
                            );
                        }
                    }
                }
            }
        }
    }

    /// The same on phones held either way, whatever is in the player's hands.
    #[test]
    fn everything_stays_on_a_phone() {
        let radio = crate::tower::Said { who: "TOWER", text: "A long line from a tower, as long as any that it has, with a number and a wind in it, to see that it fits on this.".into() };
        let mut frame = Frame::default();
        let mut teacher = Teacher::default();
        teacher.known.meet_all();
        let career = Career::default();
        let caption = Caption {
            line: Some(crate::teach::Line { who: "HALO", text: "Down here. Bottom number's how far to the ground. 500.".into() }),
            control: Some(crate::teach::Move::Fly([1.0, 1.0])),
            urge: 1.0,
            ..Default::default()
        };
        frame.player.surfaces.gear = 0.5;
        frame.player.pos = V3::UP * 300.0;
        (frame.approach.active, frame.approach.leg, frame.approach.speed) = (true, Leg::Final, 70.0);
        frame.approach.steer = V3::from_heading(1.0, 0.0);
        let (runway, touchdown) = field();
        let camera = Camera { eye: V3::ZERO, att: Default::default(), fov_y: 1.4, near: 0.1 };
        let phones = [
            ((1688, 780), 390.0, [47.0, 0.0, 47.0, 21.0]),
            ((780, 1688), 844.0, [0.0, 47.0, 0.0, 34.0]),
            ((750, 1106), 553.0, [0.0; 4]),
        ];
        for (display, tall, edges) in phones {
            for page in [Page::Title, Page::Flying, Page::Paused] {
                for device in [Device::Touch, Device::Pad, Device::Keyboard] {
                    for view in [View::Cockpit, View::Chase] {
                        // The hoist for two is not offered there.
                        for (card, helo) in cards().filter(|(_, h)| h.as_ref().is_none_or(|h| h.crew.is_none())) {
                            let menu = Menu { page, item: 0, saved_drive: false, classic: true, tilts: true, first: false, backs: false, rover_pair: false, mail: true, fronted: true, return_to: None, driving: false, day: crate::menu::Daily::Walks, helicopter: helo.is_some(), crew: helo.as_ref().is_some_and(|h| h.crew.is_some()), several: true, album: true, radio: true, home: true, views: false, fight: false, reference: None, practice: helo.is_none(), turned: 0, game: false };
                            let mut settings = Settings::default();
                            settings.comfort.tilted = view == View::Cockpit;
                            let free = crate::dogfight::Fight::new(&Career::default());
                            let shown = Shown {
                                circuit: None,
                                fight: (&free, None),
                                padlock: None,
                                own: false,
                                back: None,
                                bush: None,
                                race: None,
                                air_fire: None,
                                nordo: None,
                                wheels: None,
                                foot: None,
                                quad: None,
                                fire_drones: None,
                                rally: None,
                                tow: None,
                                sofa: &Default::default(),
                                menu: &menu,
                                frame: &frame,
                                camera,
                                view,
                                settings: &settings,
                                device,
                                card,
                                note: Some(glass::NEXT_HINT),
                                crashed: None,
                                fault: None,
                                helo: helo.as_ref(),
                                pair: None,
                                chooser: 0,
                                recovery: [None; 2],
                                land: &Plain,
                                runway: Some(runway),
                                landed: Some((touchdown.landing(), touchdown)),
                                way_back: false,
                                asks: None,
                                brought: false,
                                rotate: 70.0,
                                mission: None,
                                album: (&career, 0, false),
                                north: false,
                                veil: 0.0,
                                timing: None,
                                machine: "",
                                radio: "SOME STATION",
                                boost: remote::ALL_ON,
                                by_place: true,
                                space_rows: None,
                                diagram: crate::diagram::DiagramView { by_place: true, ..Default::default() },
                                learn: Learn {
                                    teacher: &teacher,
                                    caption: caption.clone(),
                                    play: None,
                                    grip: Default::default(),
                                    hands: true,
                                    office: None,
                                    desk: (card.is_none() && view == View::Chase).then(Desk::default),
                                    radio: (Some(&radio), true),
                                    elsewhere: (card.is_none() && view == View::Cockpit)
                                        .then(|| Chooser::new(if helo.is_some() { Some(crate::Go::Still) } else { None }, if device != Device::Pad { &maps::ALASKA } else { &maps::CANYON }, true, 1)),
                                    ring: None,
                                    no_runway: false,
                                    learner: true,
                                    landing: (view == View::Chase).then_some((true, true)),
                                    way_out: true,
                                    time: 1.0,
                                },
                                glass: Some(Glass { tall, edges }),
                            };
                            let [left, top, right, bottom] = draw(&shown, display).bounds();
                            let (w, h) = (display.0 as f32, display.1 as f32);
                            assert!(
                                left >= 0.0 && top >= 0.0 && right <= w && bottom <= h,
                                "{display:?} {page:?} {device:?} {card:?} {view:?}: [{left}, {top}, {right}, {bottom}] in {w} by {h}"
                            );
                        }
                    }
                }
            }
        }
    }
}
