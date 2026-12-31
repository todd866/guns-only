//! A folded storm hood. The collar moves with the chest. The rolled edge
//! can lift in the wake, while the heavy rear panel rests on the pack.
use super::*;

const HALF:usize=6;
const ROWS:usize=2*HALF+1;
const RIM:usize=12;
type Section=[P;RIM];

fn collar(m:&mut Mesh,p:&Pose,pal:&Palette) {
    let b=p.torso_b;
    let row=|height,width,depth,drop|{
        let c=b.map(p.shoulder_c,0.,height,0.008);
        let mut ring=make_ring::<16>(c,b.r,b.f,width,depth,0.07);
        for (i,v) in ring.iter_mut().enumerate() {
            // The neck rises behind the jaw, then dips at the zip garage.
            let front=v.sub(c).dot(b.f)/depth;
            let notch=if i==4 {0.013}else{0.};
            *v=v.sub(b.u.mul(drop*(0.014*front+notch)));
        }
        ring
    };
    let root=row(0.006,0.118,0.112,0.);
    let shell=row(0.067,0.110,0.107,0.80);
    let lip=row(0.083,0.102,0.101,1.);
    let facing=row(0.074,0.086,0.086,1.);
    surface::sew(m,&[&root,&shell,&lip,&facing],false,|band,i|match (band,i) {
        (2,_)=>tint(pal.gaiter,0.62),
        (1,_)=>tint(pal.jacket_main,1.16),
        (_,3|4)=>pal.jacket_main,
        _=>pal.jacket_yoke,
    });
}

// From the centre back to one side of the neck. The first pair locate
// the tucked seam. The next pair set the silhouette over the shoulder
// and the last two values are the heights of the roll and free hem.
// All measurements here are in millimetres relative to the shoulder.
const CUT:[[f64;6];HALF+1]=[
    [ 0.,-83.,  0.,-245., 61.,-67.],
    [33.,-78., 51.,-239., 68.,-60.],
    [59.,-67., 94.,-216., 74.,-44.],
    [76.,-51.,125.,-174., 82.,-20.],
    [86.,-34.,139.,-112., 79.,  8.],
    [89.,-12.,131., -55., 74., 18.],
    [83., 13.,101.,  12., 61., 29.],
];

pub(super) fn folds(p:&Pose,pack:Option<&load::Fit>)->[Section;ROWS] {
    let b=p.torso_b;
    let pivot=p.shoulder_c;
    std::array::from_fn(|i|{
        let k=i.abs_diff(HALF);
        let side=if i<HALF {-1.}else{1.};
        let [x,z,outer,reach,high,low]=CUT[k].map(|v|v*0.001);
        let inside=b.map(pivot,side*x,0.,z);
        let outside=b.map(pivot,side*outer,0.,reach);
        let span=outside.sub(inside);
        let back=[1.,1.,1.,0.78,0.24,0.,0.][k];
        // The overlap pulls the left half away from the nape. Let the
        // cloth ease back into the collar across several cut stations.
        let lap=side*[0.,0.004,0.006,0.003,0.,0.,0.][k];
        let mut upper=high+lap;
        // Raise one side as its wearer reaches for the board.
        let arm=usize::from(i>HALF);
        let lift=p.elbow[arm].sub(p.shoulder[arm]).norm().dot(b.u);
        upper+=0.014*smooth01(lift,-0.96,0.52)*[0.,0.2,0.64,1.,0.77,0.38,0.][k];
        let at=|t:f64,h:f64|inside.add(span.mul(t)).add(b.u.mul(h));
        let (motion,tail)=if let Some(fit)=pack {
            // Reference the moving pack frame directly. The centre hangs
            // outside the lid. The sides follow its taper towards the webbing.
            let hem=fit.axes.map(fit.base,side*outer,0.430+low,reach+0.145);
            (fit.hood.mul(back),at(1.,low).lerp(hem,back))
        }else{
            // On an open chair the pack is on the lap. Keep the hood in
            // the space between the upper back and the cushion.
            (P(0.,0.,0.),at(1.-0.47*back,low*0.34))
        };
        let rear=|t:f64,h:f64|{
            let mut v=at(t,h).add(motion.mul(t*0.35));
            if pack.is_none() {v=v.sub(span.mul(t*0.47*back));}
            if let Some(fit)=pack {
                // The pack's grab loop rises to 418 mm. Tension over this
                // point survives both the landing impulse and a twisting grab.
                let local=v.sub(fit.base);
                let y=local.dot(fit.axes.u);
                let floor=0.403+0.024*(1.-smooth01(local.dot(fit.axes.r).abs(),0.044,0.082));
                v=v.add(fit.axes.u.mul((floor-y).max(0.)*back));
            }
            v
        };
        // Pinch a pair of darts towards the nape. The diagonal creases
        // finish in the rolled edge instead of running all the way round.
        let pinch=[-0.015,0.012,0.021,-0.014,-0.006,0.004,0.][k]+2.*lap;
        let crown=rear(0.58+pinch,upper-0.008);
        let crest=rear(0.77+pinch,upper-0.021);
        let outer_roll=crest.lerp(tail,0.45-pinch).add(span.mul(0.085+pinch));
        let welt=tail.lerp(outer_roll,0.29).add(span.mul(0.040));
        // Return the lining over the lid before bringing it back to the
        // collar. A straight chord from tail to neck bisects the handle.
        let mut lining=rear(0.74,0.005);
        if let Some(fit)=pack {
            lining=lining.lerp(fit.axes.map(fit.base,side*outer,0.424,-0.076),back);
        }
        [
            at(0.,0.020),                       // tucked lining
            at(0.12,upper-0.005).add(motion.mul(0.08)),
            at(0.22,upper+0.004).add(motion.mul(0.13)),
            rear(0.32,upper+0.001),
            rear(0.46,upper-0.022),             // valley behind the binding
            crown,crest,outer_roll,welt,tail,lining,rear(0.36,0.002),
        ]
    })
}

pub(super) fn draw(m:&mut Mesh,p:&Pose,pal:&Palette,pack:Option<&load::Fit>) {
    collar(m,p,pal);
    let rows=folds(p,pack);
    // Use the true fold tangent even inside the hollow. A radial normal
    // would turn the two sides of the valley into a smooth cylinder.
    let hand=p.torso_b.r.cross(p.torso_b.u).dot(p.torso_b.f).signum();
    let edge=|row:usize,j:usize|{
        let a=&rows[row];
        let along=rows[(row+1).min(ROWS-1)][j].sub(rows[row.saturating_sub(1)][j]);
        let across=a[(j+1)%RIM].sub(a[(j+RIM-1)%RIM]);
        let n=along.cross(across).mul(hand).norm();
        (a[j].v(),n.v())
    };
    let dye=|j|match j {
        0=>tint(pal.gaiter,0.58),
        1=>tint(pal.jacket_yoke,1.24),
        2=>tint(pal.jacket_main,1.35),
        3=>tint(pal.jacket_main,0.79),
        4=>tint(pal.jacket_main,0.69),
        5|6=>pal.jacket_main,
        7=>tint(pal.jacket_main,0.84),
        8=>tint(pal.jacket_yoke,1.22),
        _=>tint(pal.jacket_side,0.55),
    };
    // Bounce from the snow lifts the piping. Under the roll there is
    // little sky, especially where it presses against the pack.
    let light=[0.54,0.81,1.12,0.84,0.57,1.09,1.,0.91,0.61,0.41,0.41,0.43];
    let mut prev:[_;RIM]=std::array::from_fn(|j|edge(0,j));
    for i in 1..ROWS {
        let next:[_;RIM]=std::array::from_fn(|j|edge(i,j));
        for j in 0..RIM {
            let k=(j+1)%RIM;
            let dyed=|(v,n),idx| (v,n,tint(dye(j),light[idx]));
            let (a,b,c,d)=(dyed(prev[j],j),dyed(next[j],j),dyed(next[k],k),dyed(prev[k],k));
            m.shaded_patch([a,b,c]);
            m.shaded_patch([a,c,d]);
        }
        prev=next;
    }
    // Bury each short end of the roll in the storm collar.
    for row in [&rows[0],&rows[ROWS-1]] {cap_ring(m,row,pal.jacket_yoke);}
}
