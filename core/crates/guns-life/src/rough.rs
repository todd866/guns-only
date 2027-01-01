//! Local cross sections shared by the tyre patches and the scenery meshes.
use guns_core::math::{sin, sq, smoothstep};
use crate::Shape;

pub const WATER:f64 = 0.19;
pub const BRIDGE_X:f64 = 5.;
pub const FORD:[f64;2] = [-44185.,-19645.];

pub fn channel(x:f64,z:f64) -> f64 {
    (sq(x/12.)+sq((z-0.65*sin(x*0.52))/3.5)).sqrt()
}

pub fn surface(shape:Shape,x:f64,z:f64) -> f64 {
    match shape {
        Shape::TrailRock => {
            let r = sq(x/0.61)+sq(z/0.83);
            0.19-0.24*r+0.026*x
        }
        Shape::Ruts => {
            let offset = (x+0.15*sin(z*1.6)).abs();
            let ridge = 0.15*smoothstep((offset-0.82).abs(),0.06,0.52);
            (ridge+0.035+0.026*sin(4.*z+x))*(1.-smoothstep(offset,1.14,1.78+0.18*sin(3.*z)))
                *(1.-smoothstep(z.abs(),1.1,2.8-0.5*sin(5.*x)))-0.033
        }
        Shape::Ford => {
            let r = channel(x,z);
            (0.32+0.017*sin(x*2.+z))*(1.-smoothstep((r-1.).abs(),0.01,0.32))-0.06
        }
        Shape::TimberBridge => 0.43-0.145*(z.abs()-5.).max(0.),
        _ => 0.,
    }
}

pub const LINE: &[[f64;2]] = &[
    [-43972.,-19378.],[-43992.,-19388.],[-44040.,-19399.],[-44087.,-19388.],
    [-44132.,-19386.],[-44155.,-19396.],[-44168.,-19416.],[-44176.,-19481.],
    [-44168.,-19520.],[-44133.,-19567.],[-44110.,-19630.],[-44104.,-19655.],
    [-44119.,-19690.],[-44148.,-19704.],[-44175.,-19692.],[-44185.,-19667.],
    [-44185.,-19615.],[-44203.,-19555.],[-44256.,-19501.],[-44263.,-19479.],
    [-44265.,-19438.],[-44250.,-19404.],[-44198.,-19371.],[-44148.,-19369.],
    [-44086.,-19370.],[-44039.,-19379.],[-43977.,-19378.],
];
