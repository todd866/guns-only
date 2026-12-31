//! The solid horizon is the intersection of the camera rays with zero
//! world elevation. The broken edge cue is reserved for level out of view.
use super::*;

#[derive(Clone,Copy)]
pub(super) struct Horizon {
    centre: [f32;2],
    normal: [f32;2],
    distance: f32,
    extent: f32,
    // Distance from the eye to the ray along the camera's horizontal heading
    // on the projection plane, in the same units as the overlay.
    depth: f32,
}

impl Horizon {
    pub(super) fn new(camera: Camera, wide: f32, bounds: [f32;4]) -> Option<Self> {
        let [l,t,r,b] = bounds;
        let (w,h) = (0.5*(r-l),0.5*(b-t));
        let (x,y) = (l+w,t+h);
        let (u,v) = (camera.att.right().y as f32,-(camera.att.up().y as f32));
        let norm = u.hypot(v);
        if norm < 0.001 { return None; }
        let focal = HEIGHT*0.5/tan(0.5*camera.fov_y) as f32;
        let d = (focal*camera.att.forward().y as f32+u*(x-wide*0.5)+v*(y-HEIGHT*0.5))/norm;
        Some(Self {
            centre: [x,y], normal: [u/norm,v/norm], distance: d,
            extent: (w*u.abs()+h*v.abs())/norm, depth: focal/norm,
        })
    }

    /// Return the two lengths of visible sky either side of the track gap.
    /// Clip before deciding whether to replace the horizon with a pitch bar.
    /// In a steep turn the track itself can be well outside the window.
    pub(super) fn arms(self, wide: f32, bounds: [f32;4], margin: f32, bearing: f64, gap: f64, framed: bool)
        -> [Option<Segment>;2]
    {
        if self.distance.abs() >= self.extent { return [None;2]; }
        let [x,y] = self.centre;
        let [u,v] = self.normal;
        let origin = [x-u*self.distance,y-v*self.distance];
        let axis = [-v,u];
        let (mut lo,mut hi) = (f32::NEG_INFINITY,f32::INFINITY);
        for i in 0..2 {
            let a = bounds[i]+margin-origin[i];
            let b = bounds[i+2]-margin-origin[i];
            if a > b { return [None;2]; }
            if axis[i].abs() < 1e-6 {
                if a > 0.0 || b < 0.0 { return [None;2]; }
            } else {
                let (p,q) = (a/axis[i],b/axis[i]);
                lo = lo.max(p.min(q));
                hi = hi.min(p.max(q));
            }
        }
        // Measured along the horizon, an angle from camera heading projects
        // as depth*tan(angle). A ray behind the eye must never wrap back in.
        let offset = axis[0]*(wide*0.5-x)+axis[1]*(HEIGHT*0.5-y);
        let station = |angle: f64| {
            let a = bearing+deg(angle);
            if a <= -deg(90.0) { f32::NEG_INFINITY }
            else if a >= deg(90.0) { f32::INFINITY }
            else { offset+self.depth*tan(a) as f32 }
        };
        if !framed {
            lo = lo.max(station(-15.0));
            hi = hi.min(station(15.0));
        }
        let point = |d| [origin[0]+axis[0]*d,origin[1]+axis[1]*d];
        [(lo,hi.min(station(-gap))),(lo.max(station(gap)),hi)]
            .map(|(a,b)| (b>a).then(|| (point(a),point(b))))
    }

    pub(super) fn ghost(self, bounds: [f32;4], k: f32) -> Option<Ghost> {
        let [l,t,r,b] = bounds;
        // Don't drag the cue back into view when the pilot turns away.
        if r-l < 206.0*k || b-t < 238.0*k || self.distance.abs() <= self.extent { return None; }
        let [x,y] = self.centre;
        let [nx,ny] = self.normal.map(|n| -self.distance.signum()*n);
        let offset = self.extent-20.0*k;
        Some(Ghost { at: [x+nx*offset,y+ny*offset], toward: [nx,ny] })
    }
}

#[derive(Clone,Copy)]
pub(super) struct Ghost {
    at: [f32;2],
    toward: [f32;2],
}

impl Ghost {
    /// Signed room on the centre side of the line.
    pub(super) fn room(self, [x,y]: [f32;2]) -> f32 {
        (self.at[0]-x)*self.toward[0]+(self.at[1]-y)*self.toward[1]
    }

    pub(super) fn draw(self, o: &mut Overlay, k: f32, ink: Ink) {
        let [x,y] = self.at;
        let [u,v] = self.toward;
        let point = |step: f32| [x-v*step*k, y+u*step*k];
        for i in -8..=8 {
            let mid = i as f32*23.0;
            o.line(point(mid-7.0),point(mid+7.0),2.8*k,ink);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use guns_core::Quat;

    #[test]
    fn rolled_and_offset_level_preserves_the_track_gap_and_the_open_display_span() {
        let bounds = [180.0,60.0,1560.0,960.0];
        for bank in (-180..=180).step_by(15) {
            for pitch in [-7.0,0.0,8.0] {
                for yaw in [-178.0,15.0,179.0] {
                    let att = Quat::from_heading_pitch_bank(deg(yaw),deg(pitch),deg(bank as f64));
                    let cam = Camera { eye: V3::ZERO, att, fov_y: deg(70.0), near: 0.05 };
                    let h = Horizon::new(cam,1920.0,bounds).unwrap();
                    let bearing = deg(6.0);
                    let arms = h.arms(1920.0,bounds,1.6,bearing,3.2,false);
                    let check = |[x,y]: [f32;2],angle| {
                        let dir = V3::from_heading(deg(yaw+angle)+bearing,0.0);
                        let (u,v) = cam.project(1920.0/1080.0,dir).unwrap();
                        assert!((x-(1.0+u as f32)*960.0).hypot(y-(1.0-v as f32)*540.0)<0.001);
                    };
                    let ((a,b),(c,d)) = (arms[0].unwrap(),arms[1].unwrap());
                    check(a,-15.0);
                    check(b,-3.2);
                    check(c,3.2);
                    check(d,15.0);
                    assert_eq!(h.arms(1920.0,bounds,1.6,deg(179.0),3.2,false),[None;2]);
                }
            }
        }
    }

    #[test]
    fn the_broken_horizon_is_on_the_side_of_level_even_inverted() {
        let bounds = [856.0,420.0,1064.0,660.0];
        for bank in (-180..=180).step_by(5) {
            for pitch in [-75.0,-30.0,-5.0,0.0,5.0,30.0,75.0] {
                let q = Quat::from_heading_pitch_bank(0.35,deg(pitch),deg(bank as f64));
                let cam = Camera { eye: V3::ZERO, att: q, fov_y: deg(70.0), near: 0.05 };
                let ghost = Horizon::new(cam,1920.0,bounds).and_then(|h| h.ghost(bounds,1.0));
                if pitch.abs() <= 5.0 {
                    assert!(ghost.is_none());
                    continue;
                }
                let g = ghost.unwrap();
                let project = |a| {
                    let (x,y) = cam.project(1920.0/1080.0,V3::from_heading(a,0.0)).unwrap();
                    [(1.0+x as f32)*960.0,(1.0-y as f32)*540.0]
                };
                let (a,b) = (g.room(project(0.15)),g.room(project(0.55)));
                assert!(a < 0.0 && (a-b).abs() < 0.01 && g.room([960.0,540.0])>0.0);
                let mut o = Overlay::new((1920,1080));
                g.draw(&mut o,1.0,GREEN);
                o.clip_lines_since(0,bounds);
                assert!(o.mark()>=2,"pitch {pitch} bank {bank}");
                let cut = [856.0,420.0,970.0,660.0];
                assert!(Horizon::new(cam,1920.0,cut).and_then(|h| h.ghost(cut,1.0)).is_none());
            }
        }
    }
}
