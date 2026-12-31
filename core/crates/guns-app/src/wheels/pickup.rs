use super::*;
use crate::dogfight::site::Site;

pub(super) struct Pickup {
    site: Site,
    along: f64,
    speed: f64,
}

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
        wheels.pickup = Some(Pickup { site, along, speed: 12.0 });
        wheels
    }

    pub(super) fn collect(&mut self, land: &dyn Land) {
        let Some(person) = self.person().copied() else { return };
        let Some(pickup) = &mut self.pickup else { return };
        let road = &land.built().unwrap().roads;
        let forward = pickup.site.right.cross(V3::UP);
        let target = (pickup.site.along + (person.pos - pickup.site.field).dot(forward))
            .clamp(0.0, road.ways[pickup.site.way].length - 2.0);
        let distance = target - pickup.along;
        if distance.abs() < 0.1 && pickup.speed.abs() < 0.6 {
            pickup.speed = 0.0;
            return;
        }
        let speed = (distance.abs() * 6.0).sqrt().min(12.0) * distance.signum();
        pickup.speed += (speed - pickup.speed).clamp(-5.0 * DT, 5.0 * DT);
        let step = pickup.speed * DT;
        let next = (pickup.along + step).clamp(0.0, road.ways[pickup.site.way].length);
        let (at, heading) = pose(land, &pickup.site, next);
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
