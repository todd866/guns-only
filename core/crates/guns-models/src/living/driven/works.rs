//! Driver-only instruments and trim. Front faces look down -Z.
use super::*;
use core::f32::consts::TAU;

const FELT: Ink = ink([0.043,0.050,0.062], Stuff::Inside);
const BLACK: Ink = ink([0.006,0.008,0.013], Stuff::Inside);
const ALLOY: Ink = ink([0.30,0.32,0.34], Stuff::Inside);
const SLATE: Ink = ink([0.09,0.102,0.125], Stuff::Inside);
const IVORY: Ink = ink([0.24,0.234,0.196], Stuff::Tube);
const RED: Ink = ink([0.55,0.029,0.005], Stuff::Tube);
const GOLD: Ink = ink([0.68,0.32,0.021], Stuff::Tube);

fn face(s: &mut Solid, x: f32, y: f32, z: f32, w: f32, h: f32, paint: Ink) {
    s.face(&[[x-w,y-h,z],[x+w,y-h,z],[x+w,y+h,z],[x-w,y+h,z]], [x,y,z+0.1], &paint);
}

fn disc(s: &mut Solid, at: [f32;3], r: f32, n: usize, paint: Ink) {
    let [x,y,z] = at;
    let points: Vec<_> = (0..n).map(|i| {
        let (a,b) = (TAU*i as f32/n as f32).sin_cos();
        [x+a*r,y+b*r,z]
    }).collect();
    s.face(&points,[x,y,z+0.1],&paint);
}

/// Two recessed instruments with a red sector on the left and a central gear window.
pub fn binnacle() -> Solid {
    let mut s = Solid::default();
    // A rolled brow wraps down beside the two clocks. The lower
    // return is black so the silver edge stays clear of the shift lamps.
    s.block([-0.552,0.703,0.487],[-0.168,0.878,0.579],&BLACK);
    let brow = |i:u32,j:u32| {
        let t = i as f32/9.-1.;
        let shoulder = t.powi(8);
        let x = -0.36+0.209*t;
        let y = 0.921-0.024*t*t-0.096*shoulder;
        let z = 0.443+0.027*t*t;
        match j {
            0 => [x,y-0.028,z+0.066],
            1 => [x,y-0.018,z],
            2 => [x,y-0.010,z-0.004],
            3 => [x,y-0.003,z],
            4 => [x,y,z+0.013],
            _ => [x,y-0.064,0.74],
        }
    };
    let centre = [-0.36,0.77,0.54];
    s.skin([18,5],brow,centre,&FELT);
    s.skin([18,1],|i,j| {
        let [x,y,z] = brow(i,2);
        [x,y-0.003*j as f32,z-0.001]
    },centre,&SLATE);
    instruments(&mut s, false);
    s
}

/// The pickup has a 5,000 rpm diesel tach and a 100 mph speedometer.
/// The driver looks under a curved padded hood with a satin lip.
pub fn pickup(detail: bool) -> Solid {
    let mut s = Solid::default();
    s.block([-0.562,0.703,0.487],[-0.158,0.887,0.589],&BLACK);
    let profile = |i: u32| {
        let t = (i as f32 - 8.) / 8.;
        let shoulder = t.abs().powi(6);
        [-0.36 + 0.215*t, 0.917 - 0.028*t*t - 0.068*shoulder, 0.44 + 0.035*t*t]
    };
    let edge = |i: u32, j: u32| {
        let [x,y,z] = profile(i);
        match j {
            0 => [x,y-0.021,z+0.046],
            1 => [x,y-0.017,z],
            2 => [x,y-0.006,z-0.004],
            3 => [x,y,z+0.010],
            _ => [x,y-0.084,0.787],
        }
    };
    s.skin([16,4],edge,[-0.36,0.78,0.58],&FELT);
    s.skin([16,1],|i,j| {
        let [x,y,z] = edge(i,1);
        [x,y+0.004*j as f32,z-0.002]
    },[-0.36,0.78,0.58],&ALLOY);
    if detail {
        for i in 0..32 {
            let stitch = |t: f32| {
                let [x,y,z] = profile(i/2);
                let [u,v,w] = profile(i/2+1);
                let k = (i%2) as f32 * 0.5 + t;
                [x+(u-x)*k,y+(v-y)*k-0.008,z+(w-z)*k-0.005]
            };
            s.limb(stitch(0.),stitch(0.32),[0.0008;2],&SLATE);
        }
    }
    instruments(&mut s, true);
    s
}

fn instruments(s: &mut Solid, truck: bool) {
    for x in [-0.456,-0.264] {
        let y = 0.805;
        // One sloped band replaces both backing discs. Interpolate the
        // rolled edge normals across it instead of tessellating a tiny fillet.
        let steel = ink([0.32,0.36,0.40],Stuff::Bezel);
        let start = s.corners.len() as u32;
        for i in 0..32 {
            let (a,b) = (TAU*i as f32/32.).sin_cos();
            for (r,z,slope) in [(0.062,0.477,-0.8),(0.070,0.485,0.8)] {
                s.corner([x+a*r,y+b*r,z],[a*slope,b*slope,-0.6],&steel,Joint::Fixed);
            }
            let j = start+2*i;
            let k = start+2*((i+1)%32);
            s.indices.extend([j,j+1,k+1,j,k+1,k]);
        }
        disc(s,[x,y,0.479],0.063,32,ink([0.009,0.013,0.019],Stuff::Dial));
        let tach = x < -0.36;
        let steps = if truck { 20 } else if tach { 32 } else { 28 };
        for i in 0..=steps {
            let (a,b) = (-125.0 + 250.0*i as f32/steps as f32).to_radians().sin_cos();
            let at = |r:f32,w:f32| [x+a*r+b*w, y+b*r-a*w, 0.477];
            let (r,w) = if i%4 == 0 { (0.046,0.0022) } else { (0.053,0.0012) };
            let redline = if truck { 18 } else { 27 };
            let mark = if tach && i >= redline { RED } else { IVORY };
            s.face(&[at(r,-w),at(r,w),at(0.060,w),at(0.060,-w)],[x,y,0.6],&mark);
        }
        // Printed major divisions in thousands of rpm or miles per hour.
        for k in 0..=if truck { 5 } else if tach { 4 } else { 3 } {
            let fraction = if truck { k as f32 / 5. } else if tach { k as f32/4. } else { k as f32*2./7. };
            let (a,b) = (-125.+250.*fraction).to_radians().sin_cos();
            let label = match (truck, tach) { (true,true) => k, (true,false) => 20*k, (false,true) => 2*k, _ => 40*k };
            let digits = if label >= 100 {3} else if label>=10 {2} else {1};
            for j in 0..digits {
                let digit = label/10_usize.pow(j)%10;
                let mask = [0x3f,0x06,0x5b,0x4f,0x66,0x6d,0x7d,0x07,0x7f,0x6f][digit];
                let cx = x+a*0.036 + ((digits-1) as f32*0.5 - j as f32)*0.010;
                for (i,(u,v)) in [(0,2),(1,1),(1,-1),(0,-2),(-1,-1),(-1,1),(0,0)].into_iter().enumerate() {
                    if mask & (1 << i) == 0 { continue; }
                    let (w,h) = if u == 0 { (0.003,0.00095) } else { (0.00095,0.003) };
                    face(s,cx+u as f32*0.003,y+b*0.036+v as f32*0.003,0.476,w,h,IVORY);
                }
            }
        }
        face(s,x,y-0.032,0.476,0.017,0.002,if tach { RED } else { IVORY });
    }
    face(s,-0.36,0.816,0.475,0.026,0.039,SLATE);
    face(s,-0.36,0.816,0.474,0.023,0.036,BLACK);
    for k in 0..5 { face(s,-0.36+(k as f32-2.)*0.020,0.876,0.473,0.008,0.004,SLATE); }
}

pub fn pointer() -> Solid {
    let mut s = Solid::default();
    s.face(&[[-0.003,-0.016,0.],[0.003,-0.016,0.],[0.0015,0.053,0.],[-0.0015,0.053,0.]],[0.,0.,0.1],&GOLD);
    disc(&mut s,[0.,0.,-0.002],0.011,16,ALLOY);
    disc(&mut s,[0.,0.,-0.003],0.008,16,BLACK);
    s
}

pub fn segment() -> Solid {
    let mut s = Solid::default();
    face(&mut s,0.,0.,0.,0.011,0.00275,own(1.,Stuff::Tube));
    s
}

/// A suede-covered ring with a twelve o'clock tape mark and a bolted metal boss.
pub fn rim() -> Solid {
    let mut s = Solid::default();
    let ring = |u:f32,j:u32,r:f32| {
        let (a,b) = (TAU*u).sin_cos();
        let (c,d) = (TAU*j as f32/6.).sin_cos();
        [a*(0.186+r*d),b*(0.186+r*d),r*c]
    };
    s.skin([40,6],|i,j|ring(i as f32/40.,j,0.016),[0.,-0.186,0.],&ink([0.055,0.054,0.062],Stuff::Suede));
    // Close both seams with analytic normals. Sky exposure depends on
    // the world normal in the shader, never on where the wheel started.
    for (i,v) in s.corners.iter_mut().enumerate() {
        let [x,y,z] = ring((i%41%40) as f32/40., (i/41%6) as u32, 0.016);
        v.at = [x,y,z];
        let inset = 1.-0.186/x.hypot(y);
        for (dst,n) in v.normal[..3].iter_mut().zip([x*inset,y*inset,z]) {
            *dst = (127.*n/0.016).round() as i8;
        }
    }
    let spoke = ink([0.115,0.137,0.165],Stuff::Spoke);
    let collar = ink([0.42,0.46,0.51],Stuff::Spoke);
    s.skin([2,6],|i,j|ring((i as f32-1.)*0.009,j,0.017),[0.,0.186,0.],&ink([0.92,0.39,0.028],Stuff::Inside));
    for angle in [1.60_f32,-1.60,TAU*0.5] {
        let (a,b) = angle.sin_cos();
        let point = |r:f32,w:f32,z:f32| [a*r+b*w,b*r-a*w,z];
        s.face(&[point(0.02,-0.033,-0.019),point(0.181,-0.015,0.),point(0.181,0.015,0.),
            point(0.02,0.033,-0.019)],[0.,0.,0.1],&spoke);
        for (r,size) in [(0.082,0.011),(0.117,0.008),(0.144,0.005)] {
            disc(&mut s,point(r,0.,(r-0.181)*0.126-0.002),size,8,BLACK);
        }
    }
    disc(&mut s,[0.,0.,-0.023],0.055,24,collar);
    disc(&mut s,[0.,0.,-0.024],0.051,24,BLACK);
    disc(&mut s,[0.,0.,-0.025],0.033,20,FELT);
    for i in 0..6 {
        let (a,b) = (TAU*i as f32/6.).sin_cos();
        disc(&mut s,[0.042*a,0.042*b,-0.026],0.004,6,collar);
    }
    for h in [-1.,1.] {
        s.limb([0.,-0.006,-0.029],[0.018*h,0.008,-0.029],[0.0025;2],&ALLOY);
    }
    s
}

// An aspheric insert fits the existing housing. Set its optical normal
// halfway between the ray to the driver's eye and the desired rear view.
// Positive u looks further outboard on both doors.
fn mirror_normal([x,y,z]: [f32;3]) -> [f32;3] {
    let unit = |[a,b,c]: [f32;3]| {
        let len = (a*a+b*b+c*c).sqrt();
        [a/len,b/len,c/len]
    };
    let eye = unit([-0.36-x,1.10-y,-0.18-z]);
    let u = (x.abs()-0.925)/0.071;
    let v = (y-1.013)/0.039;
    let rear = if x.abs()<0.50 {
        unit([0.52*(x+0.27)/0.078,0.193*(y-1.19)/0.023-0.018,-1.])
    } else { unit([x.signum()*(0.19+0.47*u),0.26*v-0.035,-1.]) };
    unit(core::array::from_fn(|k| eye[k]+rear[k]))
}

/// Dashboard, demister, vents, toggle guards and roll cage.
pub fn trim() -> Solid {
    let mut s = Solid::default();
    let roll = [(0.52,0.48),(0.494,0.756),(0.505,0.812),(0.519,0.837),
        (0.544,0.856),(0.581,0.869),(0.651,0.879),(0.91,0.927)];
    s.skin([1,7],|i,j| {
        let (z,y) = roll[j as usize];
        [if i==0 {-0.69} else {0.69},y,z]
    },[0.,0.67,0.72],&ink([0.052,0.061,0.073],Stuff::Fascia));
    both(|h| s.face(&roll.map(|(z,y)| [h*0.69,y,z]),[0.,0.67,0.72],&BLACK));
    // Shade the rolled dash top from the shaded fascia up to the windscreen.
    for v in &mut s.corners {
        v.color[3] = (255. * (0.22 + 4.6*(v.at[1]-0.748)).clamp(0.15,1.)) as u8;
    }
    for (y,z,h,paint) in [(0.775,0.487,0.006,SLATE),(0.760,0.486,0.003,ALLOY),(0.692,0.49,0.054,BLACK)] {
        face(&mut s,0.,y,z,0.685,h,paint);
    }
    for x in [-0.631,-0.041,0.09,0.618] {
        // The recess and sloping vanes share one filtered surface.
        face(&mut s,x,0.806,0.48,0.049,0.033,ink([0.065,0.078,0.092],Stuff::Louvre));
        // A separate thumb tab stands proud of the louvres.
        face(&mut s,x,0.806,0.472,0.009,0.003,ALLOY);
    }
    face(&mut s,0.025,0.695,0.468,0.124,0.052,SLATE);
    face(&mut s,0.025,0.695,0.467,0.12,0.048,BLACK);
    for j in 0..5 {
        let x = -0.067 + 0.046*j as f32;
        disc(&mut s,[x,0.696,0.464],0.014,10,SLATE);
        s.limb([x,0.695,0.463],[x,0.708,0.443],[0.004;2],&ALLOY);
        face(&mut s,x,0.729,0.461,0.01,0.002,if j == 0 { RED } else { ALLOY });
    }
    both(|h| {
        // The lamp pods now terminate under the bonnet. No exposed caps.
        // Keep the mirror housing, gasket and glass at separate depths.
        let back = [0.925*h,1.013,0.53];
        let lens = |u:f32,v:f32| {
            let x = u*0.071*(1.-0.155*v.powi(4));
            let y = v*0.039*(1.-0.107*u.powi(4));
            [h*(0.925+x),1.013+y,0.468-0.27*x+0.107*y+0.005*u*u+0.004*v*v]
        };
        let rubber: Vec<_> = (0..8).map(|i| {
            let mut p = super::seven::mirror(h,i,false);
            p[2] -= 0.003;
            p
        }).collect();
        s.face(&rubber,back,&BLACK);
        let start = s.corners.len();
        s.skin([10,6],|i,j|lens(i as f32/5.-1.,j as f32/3.-1.),back,&ink([1.;3],Stuff::Silvered));
        for c in &mut s.corners[start..] {
            c.normal[..3].copy_from_slice(&mirror_normal(c.at).map(|v| (127.*v).round() as i8));
        }
        // Return the padded dash into a stepped door cap, with a brushed
        // belt and a woven pull loop below the side glass.
        let door = |x,y,z| [h*x,y,z];
        let outside = [h*0.85,0.68,0.];
        for (a,b,finish) in [
            ((0.704,0.51),(0.671,0.736),BLACK),
            ((0.671,0.736),(0.666,0.758),SLATE),
            ((0.666,0.758),(0.672,0.765),ALLOY),
        ] {
            s.face(&[door(a.0,a.1,-0.47),door(a.0,a.1,0.57),door(b.0,b.1,0.57),door(b.0,b.1,-0.47)],outside,&finish);
        }
        // Crown the pad, then turn down into the glass channel. The
        // final strip follows the waist even where it falls towards the nose.
        s.skin([2,5],|i,j| {
            let z = -0.47+0.63*i as f32;
            let [x,y,_] = super::seven::window_sill(h,z);
            match j {
                0 => door(0.672,0.765,z),
                1 => door(0.675,y-0.066,z),
                2 => door(0.681,y-0.037,z),
                3 => door(0.695,y-0.019,z),
                4 => door(0.718,y-0.013,z),
                _ => [x,y,z],
            }
        },outside,&ink([0.051,0.061,0.076],Stuff::DoorPad));
        s.limb(door(0.68,0.736,0.23),door(0.632,0.652,0.14),[0.012;2],&RED);
        s.limb(door(0.632,0.652,0.14),door(0.68,0.736,0.07),[0.012;2],&RED);
        // Line the inside face of the A-pillar. The exterior paint
        // stays on the other side of the screen seal.
        let rail=|u:f32,t:f32| [h*(0.717-0.166*t+0.031*u),
            0.866+0.469*t,0.762-0.652*t-0.039*u];
        for (lo,hi,finish) in [(-0.48,-0.33,BLACK),(-0.33,0.72,FELT),(0.72,1.,SLATE)] {
            s.face(&[rail(lo,0.),rail(hi,0.),rail(hi,1.),rail(lo,1.)],[h,1.1,1.],&finish);
        }
        // The padded hoop is shared with the exterior cabin.
    });
    // Only the pivots stand proud of the scuttle. The blades sweep
    // across the front pane in the glazing pass and park below its seal.
    for (x,z) in [(0.,0.906),(0.644,0.851)] {
        s.limb([x,0.897,z],[x,0.918,z-0.011],[0.018,0.012],&BLACK);
    }
    // A compact competition mirror clamps to the cage above the driver.
    // Bow the glass slightly inside a clipped, rubber-edged housing.
    let back=[-0.27,1.19,0.35];
    // The driver looks up and across at this mirror. Keep the whole
    // stalk on the windscreen side of the tilted glass until above it.
    s.limb([-0.27,1.287,0.203],[-0.27,1.241,0.308],[0.007;2],&BLACK);
    s.limb([-0.27,1.241,0.308],[-0.27,1.202,0.286],[0.007,0.009],&BLACK);
    // Keep the clipped frame independent of the lens taper. Extending
    // that fourth-power curve beyond the glass pulls the rim inside it.
    let point=|x:f32,y:f32,d:f32| {
        [-0.27+0.078*x,1.19+0.023*y,0.273-0.008*x-0.003*y+0.003*x*x+d]
    };
    for (w,h,z,finish) in [(1.085,1.27,0.008,BLACK),(1.035,1.105,0.004,SLATE)] {
        let border=[(-1.,-0.68),(-0.93,-1.),(0.93,-1.),(1.,-0.68),
                    (1.,0.68),(0.93,1.),(-0.93,1.),(-1.,0.68)];
        s.face(&border.map(|(u,v)|point(u*w,v*h,z)),back,&finish);
    }
    let start=s.corners.len();
    s.skin([8,3],|i,j| {
        let (u,v)=(i as f32*0.25-1.,j as f32/1.5-1.);
        point(u*(1.-0.044*v.powi(4)),v*(1.-0.15*u.powi(4)),0.)
    },back,&ink([1.;3],Stuff::Silvered));
    for c in &mut s.corners[start..] {
        c.normal[..3].copy_from_slice(&mirror_normal(c.at).map(|v| (127.*v).round() as i8));
    }
    s.limb([-0.55,1.29,0.20],[0.55,1.29,0.20],[0.022;2],&FELT);
    s
}

#[test]
fn door_caps_join_the_window_without_spending_more_than_the_trim_budget() {
    let cab = trim();
    assert!(cab.indices.len() <= 700*3, "{} triangles",cab.indices.len()/3);
    for h in [-1.,1.] {
        for z in [-0.47,0.16,0.79] {
            let sill = super::seven::window_sill(h,z);
            assert!(cab.corners.iter().any(|c| c.normal[3] == Stuff::DoorPad as i8 &&
                (0..3).all(|i| (c.at[i]-sill[i]).abs()<0.0001)));
        }
    }
}

#[test]
fn both_mirrors_cover_the_following_lane_from_the_drivers_eye() {
    let cab = trim();
    for h in [-1.,1.] {
        let mut count = 0;
        for c in &cab.corners {
            let [x,y,z] = c.at;
            if c.normal[3]!=Stuff::Silvered as i8 || x*h < 0.50 { continue; }
            count += 1;
            let [a,b,d,_] = c.normal.map(f32::from);
            let dot = ((x+0.36)*a+(y-1.10)*b+(z+0.18)*d)/(a*a+b*b+d*d);
            let back = 2.*dot*d-(z+0.18);
            assert!(back > 0.5);
            let right = (x+0.36-2.*dot*a)/back;
            let rise = (y-1.10-2.*dot*b)/back;
            assert!((right*h-0.19-0.47*(x.abs()-0.925)/0.071).abs()<0.025);
            assert!((rise+0.035-0.26*(y-1.013)/0.039).abs()<0.025);
        }
        assert_eq!(count,77);
    }
}

#[test]
fn centre_mirror_rim_surrounds_the_glass_from_the_seat() {
    let cab=trim();
    let lens=cab.corners.iter().position(|v| v.normal[3]==Stuff::Silvered as i8 && v.at[0].abs()<0.50).unwrap();
    let project=|[x,y,z]:[f32;3]| [(x+0.36)/(z+0.18),(y-1.10)/(z+0.18)];
    // Two clipped octagons precede the 9 by 4 glass grid. Every glass
    // vertex must fall strictly inside every projected edge of both rims.
    for rim in cab.corners[lens-16..lens].as_chunks::<8>().0 {
        for (a,b) in rim.iter().zip(rim.iter().cycle().skip(1)) {
            let [x,y]=project(a.at);
            let [u,v]=project(b.at);
            for c in &cab.corners[lens..lens+36] {
                let [s,t]=project(c.at);
                assert!((u-x)*(t-y) > (v-y)*(s-x), "exposed lens at {:?}", c.at);
            }
        }
    }
}

#[test]
fn centre_mirror_covers_the_lane_and_horizon() {
    let mut count=0;
    for c in trim().corners {
        let [x,y,z]=c.at;
        if c.normal[3]!=Stuff::Silvered as i8 || x.abs()>=0.50 {continue;}
        let [a,b,d,_]=c.normal.map(f32::from);
        let dot=((x+0.36)*a+(y-1.10)*b+(z+0.18)*d)/(a*a+b*b+d*d);
        let back=2.*dot*d-(z+0.18);
        assert!(back>0.35);
        // Neutral gaze, 57 degree vertical field and a half-width TV pane.
        // Leave space above the lens for the timing strip and below for the road.
        let (sin,cos) = 5.8_f32.to_radians().sin_cos();
        let half = (28.5_f32.to_radians()).tan()*((z+0.18)*cos-(y-1.10)*sin);
        assert!((x+0.36).abs() < half*0.88);
        let up = ((y-1.10)*cos+(z+0.18)*sin)/half;
        assert!((0.35..0.75).contains(&up));
        assert!(((x+0.36-2.*dot*a)/back-0.52*(x+0.27)/0.078).abs()<0.025);
        assert!(((y-1.10-2.*dot*b)/back+0.018-0.193*(y-1.19)/0.023).abs()<0.025);
        count+=1;
    }
    assert_eq!(count,36);
}

#[test]
fn rim_normals_close_across_the_grip_and_crown() {
    let wheel = rim();
    let n = |i:usize,j:usize| wheel.corners[j*41+i].normal;
    for i in 0..=40 { assert_eq!(n(i,0),n(i,6)); }
    for j in 0..=6 { assert_eq!(n(0,j),n(40,j)); }
    assert_eq!(n(0,0)[1],127);
    assert_eq!(n(20,0)[1],-127);
    assert_eq!(n(0,3)[1],-127);
}
