//! The ends of the pitch ladder are world directions. A head turn
//! changes their projection but must not turn the marks on the glass.
use super::*;

const RADIUS: f64 = 0.0157;

struct Pole {
    vertical: V3,
    level: V3,
    across: V3,
}

impl Pole {
    fn new(att: guns_core::Quat) -> Option<Self> {
        let nose = att.forward();
        if nose.y.abs() < 0.9 { return None; }
        let sign = nose.y.signum();
        let vertical = v3(0.0,sign,0.0);
        // At the pole all headings coincide. Use the airframe's pitch
        // plane there instead of amplifying a vanishing horizontal vector.
        let flat = v3(nose.x,0.0,nose.z);
        let level = if flat.length_sq() < 1e-10 { att.up() * -sign } else { flat.unit() };
        let across = v3(level.z,0.0,-level.x);
        Some(Self { vertical, level, across })
    }

    fn ray(&self, x: f64, y: f64) -> V3 {
        self.vertical + (self.across*x + self.level*y)*tan(RADIUS)
    }

    fn strokes(&self, mut line: impl FnMut(V3,V3)) {
        let mut stroke = |x,y,u,v| line(self.ray(x,y),self.ray(u,v));
        if self.vertical.y > 0.0 {
            stroke(0.0,-1.0,0.0,2.0);
            stroke(-1.0,0.0,1.0,0.0);
            for side in [-1.0,1.0] {
                stroke(-0.58,0.58*side,0.58,-0.58*side);
            }
        } else {
            for i in 0..32 {
                let point = |j| guns_core::math::sin_cos(TAU*f64::from(j)/32.0);
                let (x,y) = point(i);
                let (u,v) = point(i+1);
                stroke(x,y,u,v);
            }
            for i in 0..12 {
                let y = (f64::from(i)-5.5)/6.5;
                let x = (1.0-y*y).sqrt();
                stroke(-x,y,x,y);
            }
            stroke(0.0,1.0,0.0,2.0);
        }
    }
}

/// Reject the whole symbol at the frame or near a protected indication.
/// A cut-off nadir circle could be mistaken for the flight path marker.
pub(super) fn draw(o: &mut Overlay, s: &Shown, k: f32, bounds: [f32;4], ink: Ink,
                   protected: &[(Option<[f32;2]>,f32)]) -> Option<([f32;2],f32)> {
    let pole = Pole::new(s.frame.player.att)?;
    let width = o.width;
    let project = |d| shows_at(s,width,s.camera.eye + d*1000.0);
    let [x,y] = project(pole.vertical)?;
    let [l,t,r,b] = bounds;
    let clear = (x-l).min(r-x).min(y-t).min(b-y);
    if clear < 12.0*k { return None; }
    let mut radius = 0.0_f32;
    for u in [-1.0,1.0] {
        for v in [-1.0,2.0] {
            let [a,c] = project(pole.ray(u,v))?;
            if a<l+k || a>r-k || c<t+k || c>b-k { return None; }
            radius = radius.max((a-x).hypot(c-y));
        }
    }
    if protected.iter().any(|&(p,d)| p.is_some_and(|[a,b]| (x-a).hypot(y-b)<d+radius)) { return None; }
    let mut index = 0;
    pole.strokes(|a,b| {
        if let (Some(p),Some(q)) = (project(a),project(b)) {
            // Leave daylight between the twelve stripes on a small display.
            let weight = if pole.vertical.y>0.0 { 1.9 } else if (32..44).contains(&index) { 0.55 } else { 1.45 };
            o.line(p,q,k*weight,ink);
        }
        index += 1;
    });
    Some(([x,y],radius+2.0*k))
}

#[cfg(test)]
mod tests {
    use super::*;
    use guns_core::Quat;

    #[test]
    fn the_long_arm_runs_to_level_and_the_stripes_stay_parallel_to_it() {
        for pitch in [-90.,-89.,-85.,-81.,81.,85.,89.,90.] {
            for bank in (-180..=180).step_by(15) {
                for yaw in [-179.,0.,137.] {
                    let att = Quat::from_heading_pitch_bank(deg(yaw),deg(pitch),deg(f64::from(bank)));
                    let pole = Pole::new(att).unwrap();
                    let mut lines = Vec::new();
                    pole.strokes(|a,b| lines.push((a,b)));
                    let up = pitch>0.0;
                    assert_eq!(lines.len(), if up { 4 } else { 45 });
                    let tip = if up { lines[0].1 } else { lines[44].1 };
                    assert!((tip.unit().elevation().abs() - (deg(90.0)-2.0*RADIUS)).abs()<0.00001);
                    if pitch.abs() < 90.0 { assert!(tip.unit().dot(att.forward()) > pole.vertical.dot(att.forward())); }
                    if !up {
                        for &(a,b) in &lines[32..44] {
                            assert!((a-b).dot(pole.level).abs() < 1e-9);
                            for end in [a,b] {
                                assert!((end.unit().elevation()+deg(90.0)-RADIUS).abs() < 1e-8);
                            }
                        }
                    }
                }
            }
        }
        assert!(Pole::new(Quat::IDENTITY).is_none());
    }
}
