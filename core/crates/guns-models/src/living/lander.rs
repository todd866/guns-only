//! Open bow and lowered ramp. The two tracked lanes point inland.
use super::{Solid, BODY, IRON, BLACK, GLASS};

pub fn craft() -> Solid {
    let mut s = Solid::default();
    s.block([-4.,-1.4,-8.],[4.,0.4,7.],&BODY);
    s.block([-3.6,0.4,-7.],[3.6,0.47,7.],&IRON);
    for side in [-1.,1.] {
        let x = side*3.7;
        s.block([x-0.35,0.35,-8.],[x+0.35,2.5,7.],&BODY);
        for i in 0..9 {
            let z = i as f32*1.6-7.;
            s.block([x-0.39,0.1,z],[x+0.39,2.52,z+0.14],&IRON);
        }
        for i in 0..14 {
            let z = 7.+i as f32*0.25;
            let x = side*1.35;
            s.block([x-0.55,0.31,z],[x+0.55,0.5,z+0.12],&BLACK);
        }
    }
    s.block([-3.5,0.4,-7.8],[3.5,3.5,-4.],&BODY);
    s.block([-3.2,3.45,-7.6],[3.2,4.45,-4.2],&GLASS);
    s.block([-3.5,4.4,-7.8],[3.5,4.7,-4.],&BODY);
    s.block([-0.08,4.65,-6.],[0.08,7.3,-5.84],&IRON);
    s.block([-1.4,7.2,-6.1],[1.4,7.45,-5.7],&IRON);
    s.block([-3.3,0.15,6.9],[3.3,0.41,10.5],&IRON);
    s
}
