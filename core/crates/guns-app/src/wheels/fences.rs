//! Breakaway fence panels. Only live cars can open a gap, never a camera or replay.
use super::{Car, Near, Solid, Wheels, car_solid, under::FENCE};
use guns_core::{Frame, math::sin_cos};

#[derive(Default)]
pub(super) struct Fences {
    down: Vec<Panel>,
    revision: u64,
}

struct Panel {
    at: [f64;2],
    start: f64,
    side: f64,
}

// Test both pairs of axes. A corner-only test misses the nose crossing a
// narrow panel. The pedestrian clearance is wider than the actual rails.
fn contact(body: Solid, fence: Solid) -> bool {
    let [x,z] = [body.at[0]-fence.at[0],body.at[1]-fence.at[1]];
    let [w,l] = body.half;
    let [r,h] = [0.035,fence.half[1]];
    let (a,b) = sin_cos(body.heading-fence.heading);
    let (a,b) = (a.abs(),b.abs());
    let (s,c) = sin_cos(fence.heading);
    if (x*c-z*s).abs()>r+w*b+l*a || (x*s+z*c).abs()>h+w*a+l*b { return false; }
    let (s,c) = sin_cos(body.heading);
    (x*c-z*s).abs()<=w+r*b+h*a && (x*s+z*c).abs()<=l+r*a+h*b
}

impl Fences {
    fn hit(&mut self, car: &Car, near: &Near, time: f64) {
        if car.vel.x*car.vel.x+car.vel.z*car.vel.z < 0.01 { return; }
        let mut body = None;
        for &panel in &near.solids {
            if panel.who != FENCE || (car.pos.x-panel.at[0]).abs()>7. || (car.pos.z-panel.at[1]).abs()>7. { continue; }
            let hull = *body.get_or_insert_with(|| car_solid(car));
            if hull.top < panel.top-2.5 || hull.top-1.9 > panel.top || !contact(hull,panel)
                || self.down.iter().any(|p| p.at==panel.at) { continue; }
            let (s,c) = sin_cos(panel.heading);
            let across = car.vel.x*c-car.vel.z*s;
            let side = if across.abs()>0.05 { across } else {
                (panel.at[0]-hull.at[0])*c-(panel.at[1]-hull.at[1])*s
            };
            if self.down.len()==32 { self.down.remove(0); }
            self.down.push(Panel { at:panel.at, start:time, side:side.signum() });
            self.revision += 1;
        }
    }

    fn clear(&self, near: &mut Near) {
        if near.fence_revision != self.revision {
            near.open_gaps(self.down.iter().map(|p| p.at),self.revision);
        }
    }

    pub(super) fn show(&self, frame: &mut Frame, time: f64) {
        frame.fallen_fences.extend(self.down.iter().map(|p| {
            let t = ((time-p.start)/0.24).clamp(0.,1.);
            let (s,c) = sin_cos(p.side*1.55*t*(2.-t));
            [p.at[0] as f32,p.at[1] as f32,s as f32,c as f32]
        }));
    }
}

impl Wheels {
    pub(super) fn break_fences(&mut self) {
        if !self.is_walking() && self.jet_for(0).is_none() && self.afloat().is_none() {
            self.fences.hit(&self.car,&self.near,self.time);
        }
        if let Some(world) = &mut self.world && let Some(c) = &mut world.companion {
            if c.person().is_none() && world.air[1].is_none() {
                self.fences.hit(&c.car,&c.near,self.time);
            }
            self.fences.clear(&mut c.near);
        }
        self.fences.clear(&mut self.near);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn side_clearance_and_oblique_contact() {
        let fence = Solid {half:[0.3,2.],..Solid::post([0.;2],0.)};
        let mut car = Solid {half:[0.9,1.9],..Solid::post([1.,0.],0.)};
        assert!(!contact(car,fence));
        car.heading = std::f64::consts::FRAC_PI_4;
        assert!(contact(car,fence));
        car.at = [1.8,-3.7];
        assert!(!contact(car,fence));
        car.at = [-1.8,0.];
        assert!(contact(car,fence));
    }
}
