//! A grounded fall carries the chase camera around to the planted hand.
//! Rebuild from the usual chase view every frame, including during a resize.
use super::*;
use guns_core::{Quat,math::{atan2,lerp,smoothstep,tan}};
use guns_render::Camera;

pub(super) fn follow(chase:Camera,p:V3,side:f64,remaining:u32,aspect:f64)->Camera {
    let left=f64::from(remaining);
    let age=144.-left;
    let mix=smoothstep(age,0.,56.)*smoothstep(left,0.,58.);
    if mix==0. {return chase}

    // Shorten the boom along an arc. A straight line between the two
    // eye positions would cut inside the ski tails halfway through.
    let wide=smoothstep(aspect,0.48,1.18);
    let (yaw,pitch,bank)=chase.att.heading_pitch_bank();
    let heading=yaw-side.clamp(-1.,1.)*mix*(0.46+0.42*wide);
    let lens=1.08-0.23*wide;
    let room=1.36/(aspect.max(0.28)*tan(lens*0.5));
    let offset=chase.eye-p;
    let back=lerp(v3(offset.x,0.,offset.z).length(),room.max(3.42-0.36*wide),mix);
    let mut eye=p-V3::from_heading(heading,0.)*back;
    eye.y+=lerp(offset.y,1.57,mix);
    eye.y=eye.y.max(height(eye.x,eye.z)+1.12);

    // Lower the sightline with the shoulders, then rise ahead of the
    // push. Ease the residual carve bank out separately from the pan.
    let target=0.36+0.28*(1.-smoothstep(age,0.,53.))+0.31*smoothstep(age,66.,128.);
    let tilt=lerp(pitch,atan2(p.y+target-eye.y,back),mix);
    let att=Quat::from_heading_pitch_bank(heading,tilt,bank*(1.-mix));
    Camera{eye,att,fov_y:lerp(chase.fov_y,lens,mix),near:chase.near}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_hands_and_the_full_gear_fit_through_the_push() {
        for side in [-1.,1.] {
            for aspect in [0.46,0.89,1.34,1.78,2.21] {
                for yaw in [-0.47,0.,0.62] {
                    let p=v3(-205.,height(-205.,1711.),1711.);
                    let heading=V3::from_heading(yaw,0.);
                    let cross=V3::UP.cross(heading);
                    let mut eye=p-heading*5.2;
                    eye.y=height(eye.x,eye.z)+1.65;
                    let chase=Camera{eye,att:Quat::from_heading_pitch_bank(yaw,-0.44,0.035*side),fov_y:1.07,near:0.07};
                    let ground=surface(p.x,p.z,false);
                    let snow=|x:f64,z:f64|{
                        let d=cross*x+heading*z;
                        p+d+V3::UP*(ground.dx*d.x+ground.dz*d.z)
                    };
                    let mut last=chase;
                    for tick in 0..=144 {
                        let c=follow(chase,p,side,144-tick,aspect);
                        if tick==0 || tick==144 {assert_eq!(c,chase);}
                        let d=c.eye-p;
                        assert!(d.dot(heading)< -1.5 && d.dot(cross)*side> -1e-7);
                        assert!(c.eye.y-height(c.eye.x,c.eye.z)>1.11);
                        assert!((c.eye-last.eye).length()<0.19 && c.att.dot(last.att).abs()>0.9995);
                        assert!((c.fov_y-last.fov_y).abs()<0.008);
                        assert!(c.att.right().y.abs()<0.036);
                        if (56..=86).contains(&tick) {
                            assert!(c.att.right().y.abs()<1e-8);
                            for point in [snow(-0.58,0.42),snow(0.58,0.42),snow(0.38,-1.08),
                                snow(-0.38,-1.08),snow(0.,1.08),p+V3::UP*1.20] {
                                let (x,y)=c.project(aspect,point).unwrap();
                                assert!(x.abs()<0.97 && y.abs()<0.86,"{side} {aspect} {yaw} {tick} {x} {y}");
                            }
                        }
                        last=c;
                    }
                }
            }
        }
    }
}
