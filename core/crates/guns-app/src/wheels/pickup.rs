use super::*;
use crate::dogfight::site::Site;
use guns_render::guns_world::base;

pub(super) struct Pickup {
    /// The road it comes along. Without one it stands where it is, with nobody in it.
    site: Option<Site>,
    along: f64,
    speed: f64,
}

/// From the jet to the truck that stands across its bows, and to him beside the door: ahead of the jet, and to its left. He
/// looks back over the truck at what he flew.
const TRUCK: [f64; 2] = [16.0, 2.0];
const STANDS: [f64; 2] = [18.4, 2.4];
/// Further from the truck than this he has gone for a walk.
const WALKS_OFF: f64 = 8.0;

fn pose(land: &dyn Land, site: &Site, along: f64) -> ([f64; 2], f64) {
    let roads = &land.built().unwrap().roads;
    let ([x,z], heading) = roads.along(site.way, along);
    let offset = V3::UP.cross(V3::from_heading(heading, 0.0)) * roads.ways[site.way].right_lane();
    ([x + offset.x, z + offset.z], heading)
}

impl Wheels {
    pub(crate) fn rescue(land: &dyn Land, save: &DriveSave, site: Site, at: V3) -> Wheels {
        let along = site.along - 130.0;
        let (start, heading) = pose(land, &site, along);
        let mut wheels = Self::depart_from(land, Some(save), Which::Truck, start, heading);
        wheels.sky = save.sky;
        let person = Person::at([at.x,at.z], (wheels.car.pos - at).heading(), land);
        wheels.world.as_mut().unwrap().walk.arrive(person);
        wheels.pickup = Some(Pickup { site: Some(site), along, speed: 12.0 });
        wheels
    }

    /// On the ramp in front of a row of fighters, out of the one that has just landed: see [`base::OWN`].
    pub(crate) fn beside_the_jet(land: &dyn Land, save: &DriveSave, jet: &JetFrame) -> Wheels {
        let ([east, north], heading) = (base::OWN.0, deg(base::OWN.1));
        let (ahead, left) = (V3::from_heading(heading, 0.0), -V3::UP.cross(V3::from_heading(heading, 0.0)));
        let from = |[on, aside]: [f64; 2]| v3(east, 0.0, north) + ahead * on + left * aside;
        let (truck, man) = (from(TRUCK), from(STANDS));
        let mut wheels = Self::depart_from(land, Some(save), Which::Truck, [truck.x, truck.z], (-left).heading());
        wheels.sky = save.sky;
        let mut stood = JetFrame { id: JetId(OWN_JET), on_ground: true, running: 0.0, vel: V3::ZERO, throttle: 0.0, burner: 0.0, ..*jet };
        stood.pos = v3(east, land.height(east, north) + base::standing(jet.kind), north);
        stood.att = Quat::from_heading_pitch_bank(heading, 0.0, 0.0);
        stood.surfaces = Default::default();
        stood.surfaces.gear = 1.0;
        wheels.own_jet = Some(stood);
        wheels.world.as_mut().unwrap().walk.arrive(Person::at([man.x, man.z], (truck - man).heading(), land));
        wheels.pickup = Some(Pickup { site: None, along: 0.0, speed: 0.0 });
        wheels.explore.fade_in = 0.35;
        wheels
    }

    /// His own, where he left it.
    pub(crate) fn own_jet(&self) -> Option<&JetFrame> {
        self.own_jet.as_ref()
    }

    /// Somebody else drives the truck up to him.
    pub(super) fn is_fetched(&self) -> bool {
        self.pickup.as_ref().is_some_and(|p| p.site.is_some())
    }

    pub(super) fn collect(&mut self, land: &dyn Land) {
        let Some(person) = self.person().copied() else { return };
        let Some(pickup) = &mut self.pickup else { return };
        let Some(site) = &pickup.site else {
            if (person.pos - self.car.pos).flat().length() > WALKS_OFF { self.pickup = None; }
            return;
        };
        let road = &land.built().unwrap().roads;
        let forward = site.right.cross(V3::UP);
        let target = (site.along + (person.pos - site.field).dot(forward))
            .clamp(0.0, road.ways[site.way].length - 2.0);
        let distance = target - pickup.along;
        if distance.abs() < 0.1 && pickup.speed.abs() < 0.6 {
            pickup.speed = 0.0;
            return;
        }
        let speed = (distance.abs() * 6.0).sqrt().min(12.0) * distance.signum();
        pickup.speed += (speed - pickup.speed).clamp(-5.0 * DT, 5.0 * DT);
        let step = pickup.speed * DT;
        let next = (pickup.along + step).clamp(0.0, road.ways[site.way].length);
        let (at, heading) = pose(land, site, next);
        let gap = (v3(at[0],person.pos.y,at[1]) - person.pos).flat().length();
        if gap < 3.4 && (self.car.pos - person.pos).flat().length() >= gap {
            pickup.speed = 0.0;
            return;
        }
        pickup.along = next;
        self.near.look(v3(at[0],0.0,at[1]), land);
        let y = self.near.footing(at, land.height(at[0],at[1]), land, None).height;
        self.car = Car::new(self.which.make(), at, heading, y + 0.05);
        self.before = self.now;
        self.now = Pose::of(&self.car);
    }

    pub(crate) fn awaiting_pickup(&self) -> bool { self.pickup.is_some() }

    pub fn pickup_ready(&self) -> bool {
        self.pickup.as_ref().is_some_and(|p| p.speed.abs() < 0.5)
            && self.person().is_some_and(|p| (p.pos - self.car.pos).flat().length() < 5.0)
    }
}
