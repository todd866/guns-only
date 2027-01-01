//! The deck under each chair follows the end of the haul rope. A level
//! platform at the upper station would slice through approaching boards.
use super::{Frame,Mesh,V3,v3,beam,fbox,COL_STEEL_DARK as IRON,COL_SAFETY_RED as RED};
use super::super::lift::Rope;

fn platform(line:&Rope,upper:bool,tram:bool)->Frame {
    let end=if upper {1.}else{0.};
    let p=line.at(end);
    let (fall,drop)=if tram {
        (0.,0.96)
    }else{
        let delta=line.at(end+(if upper {-6.5}else{6.5})/line.length)-p;
        let grade=delta.y/delta.dot(line.up);
        // The lowest point lies forward of the seat centre. Leave space
        // ahead of the hinge even with a fully unweighted board tail.
        (grade,1.45+0.52*grade.abs())
    };
    Frame::basis(p-V3::UP*drop,line.side,V3::UP,line.up+V3::UP*fall)
}

// Paint follows the pitch of the terminal. Rotate the whole marking
// for the return carrier so both arrows point in the direction of travel.
const PAINT:f64=0.009;
fn lane(m:&mut Mesh,f:&Frame,sign:f64,loading:bool) {
    let point=|x:f64,z:f64,y:f64|f.p(sign*(2.5+x),y,sign*z);
    let strip=|m:&mut Mesh,x:f64,w:f64,z:f64,end:f64,y:f64,col| {
        super::quad(m,point(x-w,z,y),point(x-w,end,y),point(x+w,end,y),point(x+w,z,y),col);
    };
    let blue=[0.024,0.19,0.25];
    strip(m,0.,1.26,-5.,5.,0.003,[0.57,0.68,0.79]);
    for x in [-1.22,1.22] {
        strip(m,x,0.045,-5.,5.,0.006,blue);
    }
    for x in [-0.66,-0.31,0.31,0.66] {
        strip(m,x,0.049,-5.,5.,0.005,[0.46,0.58,0.71]);
    }
    if loading {
        strip(m,0.,1.26,-0.24,0.06,0.007,IRON);
        strip(m,0.,1.26,-0.18,0.,PAINT,[1.,0.55,0.035]);
    }
    // Repeat beyond the seat so the approaching and departing riders
    // each see the direction, even with the chair covering the stop line.
    for z in [-3.6,-2.7,2.65,3.55] {
        for side in [-1.,1.] {
            let a=point(0.,z+0.46,PAINT);
            let b=point(0.,z+0.74,PAINT);
            let c=point(side*0.8,z+0.28,PAINT);
            let d=point(side*0.8,z,PAINT);
            if side>0. {super::quad(m,a,b,c,d,blue)}else{super::quad(m,d,c,b,a,blue)}
        }
    }
}

pub(super) fn draw(m:&mut Mesh,line:&Rope,upper:bool,tram:bool,height:&impl Fn(f64,f64)->f64) {
    let f=&platform(line,upper,tram);
    fbox(m,f,-4.5,4.5,-0.54,-0.07,-5.,5.,IRON,true);
    fbox(m,f,-4.5,4.5,-0.07,0.,-5.,5.,[0.73,0.8,0.9],true);
    for x in [-4.1,4.1] {
        for z in [-4.6,4.6] {
            let post=f.p(x,-0.49,z);
            let foot=v3(post.x,height(post.x,post.z)-0.6,post.z);
            beam(m,foot,post,0.26,IRON);
            beam(m,foot.lerp(post,0.58),f.p(x,-0.49,0.),0.13,IRON);
        }
        for z in [-4.,-2.,0.,2.,4.] {
            fbox(m,f,x-0.095,x+0.095,0.,0.054,z-0.1,z+0.1,IRON,false);
            beam(m,f.p(x,-0.01,z),f.p(x,0.88,z),0.034,IRON);
        }
        beam(m,f.p(x,0.43,-4.),f.p(x,0.43,4.),0.025,IRON);
        fbox(m,f,x-0.045,x+0.045,0.,0.13,-4.1,4.1,IRON,false);
        beam(m,f.p(x,0.88,-4.),f.p(x,0.88,4.),0.04,RED);
    }
    if !tram {
        lane(m,f,1.,!upper);
        lane(m,f,-1.,upper);
        return
    }
    for x in [-3.75,-1.25,1.25,3.75] {
        fbox(m,f,x-0.04,x+0.04,0.,0.01,-5.,5.,RED,false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::super::{LIFTS,athlete,lift};
    use guns_flight::snow::{Rider,Sport};

    #[test]
    fn terminal_detail_stays_within_one_small_static_tile() {
        for i in 0..LIFTS.len() {
            for upper in [false,true] {
                let mut mesh=Mesh::default();
                draw(&mut mesh,lift::rope(i),upper,i==3,&|_,_|0.);
                let faces=mesh.streams()[0].len()/3;
                assert!((1..=320).contains(&faces),"line {i}, upper {upper}, faces {faces}");
            }
        }
    }

    #[test]
    fn hanging_equipment_clears_the_snow_at_both_ends_of_every_open_line() {
        for i in 0..LIFTS.len() {
            if i==3 {continue}
            let line=lift::rope(i);
            for upper in [false,true] {
                let f=platform(line,upper,false);
                let mut gap=f64::INFINITY;
                for ticks in (0..=204).step_by(12) {
                    let step=f64::from(ticks)/(120.*line.seconds);
                    let t=if upper {1.-step}else{step};
                    let (p,_,_)=line.carrier(t,1.);
                    for second in [false,true] {
                        let seat=p+line.side*if second {0.48}else{-0.48};
                        for sport in [Sport::Board,Sport::Ski,Sport::Wing] {
                            let mut r=Rider::new(sport,seat.x,seat.y,seat.z);
                            r.yaw=line.up.heading();
                            let mut mesh=Mesh::default();
                            athlete::passenger(&mut mesh,&r,second,false,t*line.seconds,line.sway(t));
                            for &[[x,y,z],_,_] in mesh.streams()[0] {
                                let d=guns_core::v3(x.into(),y.into(),z.into())-f.o;
                                let along=line.up.dot(d);
                                if along.abs()<=5.5 {
                                    gap=gap.min(d.y-along*f.rz.y-PAINT);
                                }
                            }
                        }
                    }
                }
                assert!((0.04..0.65).contains(&gap),"line {i}, upper {upper}, gap {gap}");
            }
        }
    }
}
