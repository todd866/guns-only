//! The inside of the Swift canopy. Build once at load time, in the same draw as the tub.
//! Dimensions in mm relative to the front eye, sampled along the two bows of the exterior mesh.
use super::{Corner, V3, v3, math};

type Finish = [u16; 2];
// Centres of solid patches in the Swift cockpit atlas.
const SEAL: Finish = [736,972];
const ENAMEL: Finish = [784,972];
const FRAME: Finish = [688,924];
const EDGE: Finish = [688,972];
const STEEL: Finish = [304,924];
const WEBBING: Finish = [592,972];
const LOCK: Finish = [784,924];

struct Trim<'a> {
    part: u8,
    corners: &'a mut Vec<Corner>,
    indices: &'a mut Vec<u32>,
}

impl Trim<'_> {
    fn face(&mut self, points: [V3;4], outside: V3, finish: Finish) {
        let [a,b,c,d] = points;
        let mut normal = (b-a).cross(c-a).unit();
        let first = self.corners.len() as u32;
        let reversed = normal.dot(outside) < 0.0;
        if reversed { normal = -normal; }
        for p in [a,b,c,d] {
            self.corners.push(Corner { pos:p*0.001, normal, uv:finish.map(|x| x as f32/2048.0), owner:[self.part,0,0,0] });
        }
        let order = if reversed { [0,2,1,0,3,2] } else { [0,1,2,0,2,3] };
        self.indices.extend(order.map(|i| first+i));
    }

    fn printed(&mut self, points: [V3;4], normal: V3, [l,t,r,b]: [f32;4]) {
        let start = self.corners.len();
        self.face(points,normal,ENAMEL);
        for (vertex,uv) in self.corners[start..].iter_mut().zip([[l,t],[r,t],[r,b],[l,b]]) {
            vertex.uv = uv.map(|x| x/2048.);
        }
    }

    // Sweep a section normal to the path. Flat ends for sockets and screws, open ends at joints.
    fn sweep(&mut self, a: V3, b: V3, [u,v]: [V3;2], count: usize, finish: Finish, caps: bool) {
        let edge = |i| {
            let (s,c) = math::sin_cos(math::TAU*(i as f64+0.5)/count as f64);
            u*c + v*s
        };
        for i in 0..count {
            let (p,q) = (edge(i),edge(i+1));
            self.face([a+p,a+q,b+q,b+p],p+q,finish);
            if caps && i%2==0 {
                let r = edge(i+2);
                self.face([a,a+p,a+q,a+r],a-b,finish);
                self.face([b,b+p,b+q,b+r],b-a,finish);
            }
        }
    }

    fn rail(&mut self, a: V3, b: V3, radius: f64, finish: Finish) {
        let axis = (b-a).unit();
        let right = axis.cross(if axis.y.abs()>0.9 { V3::RIGHT } else { V3::UP }).unit();
        self.sweep(a,b,[right*radius,axis.cross(right)*radius],8,finish,false);
    }

    fn block(&mut self, centre: V3, size: V3, finish: Finish) {
        let z = V3::FORWARD*(size.z*0.5);
        let half = size*std::f64::consts::FRAC_1_SQRT_2;
        self.sweep(centre-z,centre+z,[V3::RIGHT*half.x,V3::UP*half.y],4,finish,true);
    }

    fn screw(&mut self, p: V3, toward: V3, radius: f64) {
        let u = V3::RIGHT*radius;
        let v = toward.cross(u);
        self.sweep(p,p+toward*2.0,[u,v],8,STEEL,true);
        self.sweep(p+toward*2.0,p+toward*2.6,[u*0.45,v*0.45],6,SEAL,true);
    }

    // Section through each instrument bezel. Leave the entire swept area of the pointer exposed.
    fn bezel(&mut self, centre: V3, radius: f64) {
        let up = v3(0.,0.9903,0.1392);
        let toward = up.cross(V3::RIGHT);
        let spoke = |i| {
            let (s,c) = math::sin_cos(math::TAU*i as f64/32.);
            V3::RIGHT*c+up*s
        };
        for i in 0..32 {
            let ring = |d: V3| [centre+d*(radius-2.)+toward*6.,centre+d*radius+toward*8.,
                               centre+d*(radius+2.)+toward*7.,centre+d*(radius+3.)+toward*2.];
            let (a,b) = (ring(spoke(i)),ring(spoke(i+1)));
            for (k,finish) in [FRAME,EDGE,ENAMEL].into_iter().enumerate() {
                self.face([a[k],a[k+1],b[k+1],b[k]],toward,finish);
            }
        }
        for i in [4,12,20,28] { self.screw(centre+spoke(i)*(radius+7.)+toward*2.,toward,3.); }
    }

    fn bow(&mut self, side: f64, front: bool) {
        let forward = [(0,174),(42,172),(107,160),(163,138),(213,105),(257,62),
                       (296,9),(328,-53),(354,-123),(373,-201),(384,-287),(388,-386)];
        let rear = [(0,344),(46,341),(115,328),(174,303),(228,265),(276,215),
                    (317,153),(353,81),(381,-2),(401,-94),(414,-194),(418,-311)];
        let (curve,z,depth,width) = if front { (forward,430.,-1.,32.) } else { (rear,-900.,1.,52.) };
        let eye = V3::FORWARD*depth;
        let section = |i: usize| {
            let at = |i: usize| v3(curve[i].0 as f64*side,curve[i].1 as f64,z);
            let tangent = if i==0 { V3::RIGHT*side } else { (at((i+1).min(11))-at(i-1)).unit() };
            let out = v3(-tangent.y*side,tangent.x*side,0.);
            let p = at(i);
            // Glazing rubber, rolled lip, flat retaining strip and outer weather strip.
            let profile = [(-6.,-9.),(-6.,16.),(-3.,21.),(3.,23.),(5.,24.),(width-4.,24.),(width,20.),(width+2.,12.)];
            (profile.map(|(r,d)|p+out*r+eye*(d*width/32.)),p+out*(width*0.5)+eye*(24.*width/32.),out)
        };
        for i in 0..11 {
            let (a,p,out) = section(i);
            let (b,q,_) = section(i+1);
            for (k,paint) in [SEAL,ENAMEL,FRAME,EDGE,ENAMEL,FRAME,SEAL].into_iter().enumerate() {
                let normal = match k { 0 => -out, 6 => out, _ => eye };
                self.face([a[k],a[k+1],b[k+1],b[k]],normal,paint);
            }
            if i>0 { self.screw((p+q)*0.5,eye,if front { 4.0 } else { 6.0 }); }
        }
    }
}

// The exported sphere maps a full turn onto 490 texels, but the scale on
// the atlas covers only 180 degrees. Keep the far side in the solid colours.
fn pitch_row(row: f32) -> f32 {
    (270. + (row*2048. - 270.)*2.).clamp(30.,510.)/2048.
}

pub(super) fn calibrate(parts: &[super::Part], corners: &mut [Corner]) {
    for vertex in corners {
        match parts[vertex.owner[0] as usize].name.as_str() {
            "live_ball" => vertex.uv[1] = pitch_row(vertex.uv[1]),
            // The amber miniature aircraft is mounted ahead of the ball. Raise it
            // onto the ray from the eye through the centre, allowing for parallax.
            "dials" if vertex.uv == [496./2048.,972./2048.] && vertex.pos.x.abs()<0.035
                && (vertex.pos.y+0.3072).abs()<0.008 => vertex.pos.y += 0.0186,
            _ => {}
        }
    }
}

pub(super) fn line(part: u8, corners: &mut Vec<Corner>, indices: &mut Vec<u32>) {
    let mut t = Trim { part,corners,indices };
    for (x,y,z,r) in [(0.,-311.,584.,49.),(0.,-418.,569.,49.),(-107.,-311.,584.,48.),(107.,-311.,584.,48.),
                      (-107.,-414.,569.,43.),(107.,-414.,569.,43.),(-207.,-301.,585.,40.),(-207.,-390.,572.,38.),
                      (205.,-293.,586.,34.),(205.,-368.,576.,34.),(205.,-436.,566.,27.)] {
        t.bezel(v3(x,y,z),r);
    }
    // A screwed-on training card below the annunciator bank, clear of the stick.
    let top = v3(0.,-559.,527.);
    let bottom = top-v3(0.,115.,16.);
    let w = V3::RIGHT*116.;
    t.printed([top-w,top+w,bottom+w,bottom-w],-V3::FORWARD,[8.,1032.,504.,1272.]);
    for s in [-1.,1.] {
        for p in [top-v3(0.,6.,1.),bottom+v3(0.,6.,1.)] {
            t.screw(p+v3(111.*s,0.,0.),-V3::FORWARD,3.);
        }
        let at = |x,y,z| v3(s*x,y,z);
        t.bow(s,true);
        t.bow(s,false);
        // Inner windscreen posts and the two lengths of pressure seal along each sill.
        let post = [at(258.,76.,424.),at(216.,-89.,825.),at(122.,-457.,1203.)];
        for w in post.windows(2) { t.rail(w[0],w[1],15.,ENAMEL); }
        let a = at(404.,-296.,-913.);
        let b = at(371.,-374.,455.);
        let down = v3(0.,-470.,0.);
        t.face([a,b,b+down,a+down],at(-1.,0.,0.),ENAMEL);
        t.rail(a,b,19.,FRAME);
        t.rail(a+at(-15.,-9.,0.),b+at(-15.,-9.,0.),10.,SEAL);
        t.rail(a+at(-7.,15.,0.),b+at(-7.,15.,0.),5.,ENAMEL);
        for f in [0.08,0.32,0.8,0.96] {
            let p = a+(b-a)*f;
            t.block(p, v3(49.,42.,60.),ENAMEL);
            t.block(p+v3(0.,22.,0.),v3(32.,6.,42.),EDGE);
        }
        // Latch bracket and its lock pin on the bow feet.
        t.block(at(373.,-300.,408.),v3(48.,103.,54.),FRAME);
        t.block(at(371.,-298.,376.),v3(28.,71.,13.),SEAL);
        t.screw(at(371.,-275.,369.),-V3::FORWARD,7.);
        t.block(at(370.,-308.,364.),v3(18.,28.,10.),LOCK);
        let partition = [at(0.,239.,-898.),at(220.,170.,-895.),at(288.,-135.,-894.)];
        for w in partition.windows(2) { t.rail(w[0],w[1],12.,ENAMEL); }
        t.block(at(218.,165.,-888.),v3(31.,33.,13.),FRAME);
        t.screw(at(218.,165.,-881.),V3::FORWARD,6.);
        // Reinforced corners between the sill and the rear bulkhead.
        t.face([a,at(269.,-128.,-865.),at(258.,-471.,-865.),a+down],V3::FORWARD,FRAME);
        t.rail(a,at(269.,-128.,-865.),11.,ENAMEL);
        // Retaining straps, edge binding and buckles on the headrest.
        t.rail(at(192.,-210.,-566.),at(192.,-80.,-612.),10.,ENAMEL);
        t.block(at(124.,-173.,-551.),v3(36.,232.,22.),WEBBING);
        t.block(at(124.,-120.,-536.),v3(47.,37.,10.),STEEL);
        t.block(at(124.,-120.,-529.),v3(32.,20.,6.),SEAL);
        t.block(at(124.,-119.,-523.),v3(29.,9.,7.),WEBBING);
        // Glare shield piping and recessed demister slots.
        for i in 0..6 {
            let x = 34.+i as f64*23.;
            t.block(at(x,-199.-0.00008*x*x,591.),v3(10.,11.,52.),SEAL);
        }
        for i in 0..5 {
            let point = |x:f64| at(x,-203.-0.00016*x*x,483.+0.0007*x*x);
            let x = i as f64*50.;
            t.rail(point(x),point(x+50.),6.,FRAME);
            t.screw(point(x+25.)-V3::FORWARD*5.,-V3::FORWARD,3.5);
        }
    }
    t.block(v3(0.,-168.,-598.),v3(375.,222.,68.),ENAMEL);
    // The cushion wraps round the front plate. A welt follows the curve along each seam.
    for i in -6..6 {
        let pad = |k:i32,y| {
            let (sin,cos) = math::sin_cos(k as f64*0.22);
            v3(103.*sin,y,-569.+54.*cos)
        };
        let (a,b,c,d) = (pad(i,-65.),pad(i+1,-65.),pad(i+1,-266.),pad(i,-266.));
        let u = |k:i32| 256.-k as f32*40.;
        t.printed([a,b,c,d],V3::FORWARD,[u(i),1290.,u(i+1),1526.]);
        t.face([a,b,v3(b.x,b.y,-580.),v3(a.x,a.y,-580.)],V3::UP,ENAMEL);
        for y in [-73.,-159.,-252.] { t.rail(pad(i,y),pad(i+1,y),2.5,FRAME); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_ten_degrees_reaches_the_next_painted_line() {
        for (angle,paint) in [(-20.,324.),(-10.,297.),(0.,270.),(10.,243.),(20.,216.),(80.,52.)] {
            let row = (270. - angle*490./360.)/2048.;
            assert!((pitch_row(row)*2048.-paint).abs()<0.5);
        }
    }

    #[test]
    fn lining_stays_on_the_tub_and_out_of_the_forward_sightline() {
        let (mut corners,mut indices) = (Vec::new(),Vec::new());
        line(7,&mut corners,&mut indices);
        assert!(!indices.is_empty() && indices.len()<36_000);
        for triangle in indices.as_chunks::<3>().0 {
            let [a,b,c] = triangle.map(|i| corners[i as usize]);
            assert!((b.pos-a.pos).cross(c.pos-a.pos).dot(a.normal)>0.);
            for v in [a,b,c] {
                assert_eq!(v.owner[0],7);
                assert!(v.pos.length()>0.3);
                assert!(v.pos.z < 0. || v.pos.x.abs()>0.09*v.pos.z || v.pos.y.abs()>0.12*v.pos.z);
            }
        }
    }
}
