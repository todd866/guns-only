//! Leave the whole drive in place while the travellers fly. The stand travels with the aircraft.
use super::*;
use crate::helo::Sortie;

/// The helicopter's number among the solid things that stand about.
const STAND: u32 = 9_498;

#[derive(Clone, Copy)]
pub(super) struct Stand {
    at: V3,
    heading: f64,
}

impl Stand {
    pub(super) fn new(land: &dyn Land) -> Option<Self> {
        let (x,z) = Sortie::APRON;
        (*land.map() == maps::ALASKA).then(|| Self { at: v3(x,land.height(x,z),z), heading: deg(Sortie::APRON_HEADING) })
    }

    /// Its body. Whoever climbs down walks away under the stub wings and the rotor.
    fn solid(self) -> Solid {
        let at = self.at-V3::from_heading(self.heading,0.0)*2.0;
        Solid { at: [at.x,at.z], heading: self.heading, half: [1.3,7.2], top: f64::MAX, vel: V3::ZERO, who: STAND }
    }

    pub(super) fn body(self) -> Body {
        Body {
            shape: Shape::ParkedTandem, at: self.at, turn: Quat::from_heading_pitch_bank(self.heading,0.0,0.0),
            tint: [0.062,0.075,0.048], scale: 1.0, pose: [0.0;4], vel: V3::ZERO,
        }
    }
}

impl Wheels {
    /// It is solid where it stands now.
    pub(super) fn stand_tandem(&mut self) {
        self.parked.retain(|s| s.who != STAND);
        self.parked.extend(self.world.as_ref().and_then(|w| w.stand).map(Stand::solid));
    }

    /// What the second player's button does just now, on foot or in a car that has stopped.
    pub(super) fn second_prompt(&self) -> Option<&'static str> {
        if self.at_tandem(1) { return Some(crate::words::TANDEM) }
        let c = self.companion()?;
        if c.person().is_some() { self.nearby_car(1).map(|(_,label)| label) }
        else { (c.car.vel.length() < 0.6).then(|| self.way_out(1)) }
    }

    pub(super) fn at_tandem(&self, seat: usize) -> bool {
        let Some(world) = &self.world else { return false };
        let Some(stand) = world.stand else { return false };
        if self.jet_for(seat).is_some() || self.winter.is_some() || self.marines.is_some() { return false; }
        let (car,person) = if seat == 0 { (&self.car,self.person()) }
            else if let Some(c) = self.companion() { (&c.car,c.person()) }
            else { return false };
        let door = stand.at + V3::from_heading(stand.heading,0.0)*2.1;
        if let Some(person) = person {
            (person.pos-door).length() < 4.8 && self.nearby_car(seat).is_none()
        } else {
            car.vel.length()<0.6 && (car.pos-door).length()<5.5 && self.craft().is_none()
        }
    }

    pub(crate) fn boards_tandem(&self, seat: usize, hand: &DeviceInput, wide: f32, glass: Option<Glass>) -> bool {
        let pressed = match Device::from_u32(hand.device) {
            Device::Remote => hand.pressed & if self.walker_at(seat) { button::CLICK } else { button::UP } != 0,
            Device::Touch => hand.pressed & button::A != 0 && crate::glass::under(&page::action_box(wide,glass),wide,hand),
            _ => together::action(hand),
        };
        // An open list, an invitation and the map have the button first.
        let busy = self.world.as_ref().is_none_or(|w| w.games.holds_driver(seat)) || self.explore.map_view == explore::MapView::Full && !self.walker_at(seat);
        pressed && !busy && self.at_tandem(seat)
    }

    pub(crate) fn parked_tandem(&self) -> Option<Sortie> {
        let stand = self.world.as_ref()?.stand?;
        Some(Sortie { heading: stand.heading, ..Sortie::gunship((stand.at.x,stand.at.z),0.0,0.0) })
    }

    pub(crate) fn disembark(&mut self, seat: usize, jet: &JetFrame, land: &dyn Land) {
        let Some(world) = &mut self.world else { return };
        let heading = jet.att.forward().heading();
        let at = v3(jet.pos.x,land.height(jet.pos.x,jet.pos.z),jet.pos.z);
        world.stand = Some(Stand { at,heading });
        let (walk,car) = if seat == 0 { (&mut world.walk,&self.car) }
            else if let Some(c) = &mut world.companion { (&mut c.walk,&c.car) }
            else { return };
        let right = jet.att.right().flat();
        let door = at + jet.att.forward().flat()*2.1;
        let side = if (car.pos-door).dot(right)<0.0 { -1.0 } else { 1.0 };
        let p = door+right*(2.45*side);
        walk.arrive(Person::at([p.x,p.z],heading,land));
        world.cut = true;
        world.save_dirty = true;
        self.stand_tandem();
    }
}
