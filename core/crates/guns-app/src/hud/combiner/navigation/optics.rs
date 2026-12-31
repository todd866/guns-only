// The projector is aligned to the aeroplane. The supports have parallax,
// while the image is a bundle of parallel rays. Fit the scale in angular
// space once. Moving the eye can mask a graduation but cannot move it.
use super::*;

#[derive(Clone,Copy)]
pub(super) struct Lens {
    rotation: guns_core::Quat,
    centre: [f32;2],
    focal: f32,
}

impl Lens {
    #[cfg(test)]
    pub(super) fn flat() -> Self {
        Self { rotation:guns_core::Quat::IDENTITY, centre:[0.0;2], focal:1.0 }
    }
}

impl Instrument {
    pub(super) fn for_eye(s: &Shown, width: f32) -> Option<Self> {
        let [l,t,r,b] = aperture(s,width)?;
        let clip = [l.max(4.0),t.max(4.0),r.min(width-4.0),b.min(HEIGHT-4.0)];
        if clip[2]<=clip[0] || clip[3]<=clip[1] { return None; }
        let rotation = s.camera.att.conjugate()*s.frame.player.att;
        // Don't extend a plane past the side of the camera.
        if rotation.forward().z < 0.4 { return None; }
        let focal = (f64::from(HEIGHT)*0.5/tan(s.camera.fov_y*0.5)) as f32;
        let lens = Lens { rotation, centre:[width*0.5,MIDDLE], focal };
        // The C and the outer altitude graduation sit near 15 degrees.
        // The two pointer tips define the aircraft waterline at zero elevation.
        let k = focal*(tan(deg(15.0)) as f32/193.0);
        Some(Self { lens, x:width*0.5, y:MIDDLE, k, clip, scales:true,
            lettering:1.0, keep:[(None,0.0);2] })
    }

    // Unrotated points have the same units as the overlay. No world
    // position enters this transform, including the pilot's eye.
    pub(super) fn image(&self, [x,y]: [f32;2]) -> [f32;2] {
        let Lens {rotation,centre:[cx,cy],focal} = self.lens;
        let d = rotation.rotate(v3((x-cx) as f64,(cy-y) as f64,focal as f64));
        let scale = focal/d.z as f32;
        [cx+d.x as f32*scale,cy-d.y as f32*scale]
    }

    pub(super) fn line(&self, o: &mut Overlay, a: [f32;2], b: [f32;2], width: f32, ink: Ink) {
        o.line(self.image(a),self.image(b),width,ink);
    }

    fn corners(&self, [x,y]: [f32;2], w: f32, h: f32) -> [[f32;2];4] {
        [[x-w,y-h],[x+w,y-h],[x-w,y+h],[x+w,y+h]].map(|p| self.image(p))
    }

    pub(super) fn visible(&self, at: [f32;2], w: f32, h: f32) -> bool {
        let [l,t,r,b] = self.clip;
        self.corners(at,w,h).iter().all(|&[x,y]| x>l && x<r && y>t && y<b)
    }

    pub(super) fn clear(&self, at: [f32;2], w: f32, h: f32) -> bool {
        if self.keep.iter().all(|(p,_)| p.is_none()) { return true; }
        let corners = self.corners(at,w*self.k,h*self.k);
        self.keep.iter().all(|&(at,gap)| at.is_none_or(|[x,y]| {
            let d = gap*self.k;
            corners.iter().all(|p| p[0]<x-d) || corners.iter().all(|p| p[0]>x+d)
                || corners.iter().all(|p| p[1]<y-d) || corners.iter().all(|p| p[1]>y+d)
        }))
    }

    // World-referenced strokes already have camera coordinates. Only
    // transform the limits of the clear space between the two tapes.
    pub(super) fn window(&self, half: f32, top: f32, foot: f32) -> [f32;4] {
        let [a,b,c,d] = self.corners(self.at(0.0,(top+foot)*0.5),half*self.k,(foot-top)*0.5*self.k);
        let [l,t,r,end] = self.clip;
        [a[0].max(c[0]).max(l), a[1].max(b[1]).max(t), b[0].min(d[0]).min(r), c[1].min(d[1]).min(end)]
    }
}
