//! Two guests leave the cabin in turn. Their boots meet the level pad,
//! independent of the grade under the deck.
use super::*;

const FIRST:f64=1.45;
const INTERVAL:f64=0.88;
pub(in super::super) const STAND:f64= -0.53;
const AMBER:Rgb=[0.88,0.54,0.02];
const CYAN:Rgb=[0.05,0.42,0.56];

mod kit;

pub(in super::super) fn exit_age(age:f64,i:usize)->f64 {age-FIRST-i as f64*INTERVAL}

fn walk(f:Frame,deck:V3,i:usize,age:f64,time:f64)->(Fan,Pose,[f64;2]) {
    let side=if i==0 {1.}else{-1.};
    let away=f.rx*side;
    let edge=(f.o-deck).dot(away).max(0.);
    let size=if i==0 {1.04}else{0.96};
    let breath=sin(time*2.4+i as f64);
    // One boot stays on the tread until the other is on the deck. The
    // two boot centres move to their own cells before the walking cycle.
    let emerge=smoothstep(age,STAND,0.);
    let down=smoothstep(age,0.,0.45);
    let follow=smoothstep(age,0.45,0.84);
    let pickup=smoothstep(age,0.50,0.92)*(1.-smoothstep(age,0.94,1.45));
    let stride=((age-1.03)/0.31).clamp(0.,11.);
    let phase=stride.min(10.)/10.;
    let settle=smoothstep(stride,6.2,9.4);
    let end=(6.18-edge).min(if i==0 {3.63}else{3.48});
    let length=if i==0 {2.66}else{2.30};
    // A curved walk round the ends of the skids. At the outermost
    // landing there is space to step forward but hardly any to the side.
    let path=|t:f64| f.p(side*(1.67+(end-1.67)*t*(1.60-0.60*t)),0.,0.19+length*t*(0.646+0.354*t));
    let start=path(0.);
    let foot=start-away*(0.51*(1.-0.55*down-0.45*follow))+V3::UP*(0.456*(1.-down)*0.78+0.1*(1.-follow))
        +(path(phase)-start);
    let look=|v:V3|atan2(-v.x,v.z);
    let tangent=|t:f64| {
        let d=away*((end-1.67)*(1.60-1.20*t))+f.rz*(length*(0.646+0.708*t));
        (d.unit_or(f.rz)+away*(0.18*(1.-t))).unit_or(f.rz)
    };
    let turn=|t:f64| {
        let to=tangent(t);
        atan2(-to.dot(V3::UP.cross(away)),to.dot(away))
    };
    let yaw=|t:f64|look(away)+turn(t)*smoothstep(age,0.84,1.61);
    let mut shoe=[0.;2];
    let stance=Frame::yaw(foot,yaw(phase));
    let boots=std::array::from_fn(|leg|{
        // Alternate fixed footfalls. Rotate each footprint at touchdown
        // only, keeping the supporting boot planted through a turn.
        let lead=(leg^i) as f64;
        let beat=stride+lead;
        let n=beat.floor();
        let t=beat-n;
        let moving=(n as i32)%2==0;
        let stop=n-lead;
        let progress=if moving {
            let a=(stop-1.).max(0.);
            a+((stop+1.).min(10.)-a)*smoothstep(t,0.,1.)
        }else{stop.min(10.)};
        let lift=if moving {0.090*sin(std::f64::consts::PI*t)}else{0.};
        let spread=if leg==0 {-1.}else{1.};
        let q=progress/10.;
        shoe[leg]=look(away)+turn(q)*smoothstep(q,0.,0.1);
        let lateral=V3::UP.cross(away).lerp(V3::UP.cross(tangent(q)),smoothstep(q,0.,0.22));
        let planted=path(q)+lateral*(0.149*spread);
        let step=if leg==i {down}else{follow};
        let ledge=f.p(side*1.16,0.445,0.19)+V3::UP.cross(away)*(0.149*spread);
        let seat=f.p(side*0.61,0.98,0.47)+V3::UP.cross(away)*(0.144*spread);
        // Clear the lip horizontally before the heel drops below the
        // floor. The second foot follows the first through the door.
        let t=age+if leg==i {0.09}else{0.};
        let out=smoothstep(t,-0.44,-0.20);
        let mut boot=seat.lerp(ledge,out);
        boot.y=seat.y+(ledge.y-seat.y)*smoothstep(t,-0.225,0.);
        boot.lerp(planted,step)+V3::UP*(size*0.109+0.011+lift+0.055*sin(step*std::f64::consts::PI))
    });
    let wave=if i==0 {settle*(1.-smoothstep(age,4.24,5.18))}else{0.};
    let pulse=sin(stride*std::f64::consts::PI);
    let high=0.848+0.028*pulse*pulse+0.008*breath-0.155*(1.-follow)-0.213*pickup;
    let hip=foot-(away*0.088+f.rz*0.053)*pickup+V3::UP*(0.011+size*high);
    let hip=f.p(side*0.38,1.16,0.47).lerp(hip,emerge);
    let twist= -side*0.78*pickup+0.085*pulse;
    let body=lean(Frame::yaw(hip,yaw(phase)+twist),0.11+0.21*(1.-follow)+0.38*pickup);
    let hips=[-1.,1.].map(|d|body.p(d*size*0.107,0.,0.));
    let knees=std::array::from_fn(|j|chain(boots[j],hips[j],stance.rz,0.422*size)[1]);
    let glance=if i==0 {0.34}else{-0.49};
    let head=lean(Frame::yaw(body.p(0.,0.664*size,0.02),yaw(phase)+twist+glance*settle),
        0.04*breath-0.14*wave+0.45*pickup);
    let arms=std::array::from_fn(|j|{
        let d=if j==0 {-1.}else{1.};
        let shoulder=body.p(d*size*0.195,size*0.438,0.);
        let target=if j!=i {
            // Lift above the rack before pulling the pair towards us.
            let clear=smoothstep(age,0.92,1.12);
            let grip=f.p(side*1.19,0.711+0.26*clear,-0.445);
            let reach=smoothstep(age,0.50,0.92)*(1.-smoothstep(age,1.12,1.48));
            body.p(d*0.354*size,0.225*size,0.138*size).lerp(grip,reach)
        }else{
            body.p(d*0.294,0.022,0.13+d*0.21*pulse)
                .lerp(body.p(d*(0.36+0.14*sin(age*8.)),0.82,0.13),wave)
        };
        chain(shoulder,target,body.rx*d-V3::UP-body.rz*0.4,0.30*size)
    });
    let fan=Fan{foot,bank:yaw(phase)/std::f64::consts::FRAC_PI_2,seed:0.,scale:size,
        coat:[AMBER,CYAN][i],trim:WOOL,hat:[INK,WOOL][i],skin:FACES[i],action:Action::Wave,
        right:i,pom:false,goggles:true};
    (fan,Pose{boots,knees,hips,body,head,arms},shoe)
}

// The same pair rides in the rack, slides through the mitten and swings
// round with its owner. The wrist stays clear of the heel piece.
fn ski_frame(f:Frame,p:Option<Pose>,i:usize,age:f64)->Frame {
    let side=if i==0 {1.}else{-1.};
    let rack=f.p(side*1.17,0.653,-1.075);
    let mut skis=Frame::basis(rack,f.rx,f.ry,f.rz);
    if let Some(p)=p {
        let lift=smoothstep(age,0.90,1.04);
        let turn=smoothstep(age,1.24,1.94);
        let up=f.ry;
        let ahead=f.rz.lerp(p.body.rz,turn).unit_or(f.rz);
        let right=up.cross(ahead).unit_or(f.rx);
        // Tip the pair up as the boots clear the skid. Both tails
        // pass outside the trouser leg, even seen along the skis.
        let tilt=0.31+0.69*smoothstep(age,1.34,2.86);
        let tip=right.cross(up)*cos(tilt)+up*sin(tilt);
        let axis=f.rz.lerp(tip,turn).unit_or(f.rz);
        let right=up.cross(axis).unit_or(f.rx);
        let normal=axis.cross(right);
        let hand=p.arms[1-i][2];
        let grip=hand-normal*0.058-axis*(0.63*(1.-smoothstep(age,1.12,1.57)));
        skis=Frame::basis(rack.lerp(grip,lift),right,normal,axis);
    }
    skis
}

fn carry(m:&mut Mesh,f:Frame,i:usize) {
    let pair=[[[0.76,0.032,0.025],CYAN],[AMBER,WOOL]][i];
    for (j,rgb) in pair.into_iter().enumerate() {
        // Bases face inward. Both ends turn up, with a narrow waist,
        // a dark rubber tail block and two separate binding jaws.
        let sign=if j==0 {-1.}else{1.};
        let section=|z:f64,w:f64,rise:f64|{
            let y=sign*rise;
            [f.p(-w,y,z),f.p(w,y,z),f.p(w,y+0.018*sign,z),f.p(-w,y+0.018*sign,z)]
        };
        let mut a=section(-0.872,0.036,0.019);
        for (z,w,h,top) in [(-0.816,0.056,0.005,INK),(-0.56,0.057,0.,rgb),
            (-0.34,0.048,0.,rgb),(0.17,0.046,0.,rgb),(0.47,0.054,0.,rgb),
            (0.575,0.058,0.,INK),(0.61,0.059,0.,WOOL),(0.763,0.062,0.,rgb),
            (0.849,0.057,0.029,rgb),(0.9,0.033,0.061,rgb),(0.914,0.004,0.072,rgb)] {
            let b=section(z,w,h);
            for (k,colour) in [INK,INK,top,INK].into_iter().enumerate() {
                let v=(k+1)%4;
                if j==1 {quad(m,a[k],a[v],b[v],b[k],colour);}
                else {quad(m,a[v],a[k],b[k],b[v],colour);}
            }
            a=b;
        }
        let (lo,hi)=if j==0 {(-0.076,-0.018)}else{(0.018,0.076)};
        fbox(m,&f,-0.048,0.048,lo,hi,0.12,0.22,INK,true);
        fbox(m,&f,-0.046,0.046,lo,hi,-0.21,-0.125,INK,true);
    }
}

pub(in super::super) fn unload(m:&mut Mesh,f:Frame,deck:V3,age:f64,time:f64)->[bool;2] {
    std::array::from_fn(|i|{
        let elapsed=exit_age(age,i);
        let person=(elapsed>=STAND).then(||walk(f,deck,i,elapsed,time));
        if let Some((ref guest,p,shoe))=person {kit::draw(m,guest,p,shoe);}
        carry(m, ski_frame(f,person.map(|(_,p,_)|p),i,elapsed),i);
        elapsed>=0.
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_seats_empty_once_and_the_guests_stay_on_the_pad() {
        let deck=v3(146.,570.,-55.);
        for shift in [-4.5,0.,4.5] {
            let f=Frame::yaw(deck+V3::RIGHT*shift,std::f64::consts::PI);
            let mut mesh=Mesh::default();
            for (age,expected) in [(0.,[false,false]),(1.42,[false,false]),(1.95,[true,false]),
                (2.88,[true,true]),(19.,[true,true])] {
                assert_eq!(unload(&mut mesh,f,deck,age,age+23.),expected);
            }
            for guest in 0..2 {
                let mut last=None;
                for tick in 0..720 {
                    let age=f64::from(tick)*guns_core::DT;
                    let (kit,p,_)=walk(f,deck,guest,age,age+23.);
                    let low=p.boots[0].y.min(p.boots[1].y);
                    if age>=0.48 {assert!((low-deck.y-kit.scale*0.109-0.011).abs()<1e-6);}
                    for foot in p.boots {
                        assert!((foot.x-deck.x).hypot(foot.z-deck.z)<7.15);
                    }
                    if let Some(prev)=last {
                        let prev:[V3;2]=prev;
                        assert!((prev[0]-p.boots[0]).length()<0.034);
                        assert!((prev[1]-p.boots[1]).length()<0.034);
                    }
                    last=Some(p.boots);
                }
            }
        }
    }

    // Check the opaque aircraft itself. A bounding rectangle around the
    // cabin misses the fin, while the tail's box would block empty air.
    fn behind_airframe(m:&Mesh,eye:V3,point:V3)->bool {
        let d=point-eye;
        m.streams()[0].as_chunks::<3>().0.iter().any(|face|{
            let v=|i:usize|{
                let [x,y,z]=face[i][0].map(f64::from);
                v3(x,y,z)
            };
            let a=v(0);
            let e=v(1)-a;
            let g=v(2)-a;
            let n=d.cross(g);
            let det=e.dot(n);
            if det.abs()<1e-9 {return false}
            let u=(eye-a).dot(n)/det;
            if !(0.0..=1.).contains(&u) {return false}
            let h=(eye-a).cross(e);
            let v=d.dot(h)/det;
            let t=g.dot(h)/det;
            v>=0. && u+v<=1. && (0.0..1.).contains(&t)
        })
    }

    #[test]
    fn the_unloading_shot_separates_the_skiers_and_clears_the_airframe() {
        use super::super::super::super::{PILOT,Phase,RUNS};
        use super::super::super::bird;
        let mut smallest=1_f64;
        let mut lowest=1_f64;
        let mut pair=(0,0.,0.,0.);
        for run in 0..RUNS.len() {
            for shift in [-4.5,-1.6,0.,1.6,4.5] {
                let mut seat=Seat::new(PILOT,0.);
                seat.run=run;
                seat.ready();
                let deck=seat.motor.landing.deck;
                let f=Frame::yaw(deck+V3::RIGHT*shift,std::f64::consts::PI);
                seat.rider.x=f.o.x;
                seat.rider.y=f.o.y;
                seat.rider.z=f.o.z;
                seat.rider.yaw=std::f64::consts::PI;
                seat.motor.flight=1.;
                seat.phase=Phase::Finish;
                seat.ticks=4440;
                for tick in [540,615,750] {
                    seat.motor.landing.parked=tick;
                    let age=seat.motor.landing.on_pad();
                    let mut aircraft=Mesh::default();
                    bird::helicopter(&mut aircraft,&f,age+37.,age,[true,true]);
                    for aspect in [390./844.,8./9.,16./9.] {
                        let camera=seat.camera(aspect);
                        let mut heads=[0.;2];
                        for (i,head) in heads.iter_mut().enumerate() {
                            let (_,p,_)=walk(f,deck,i,age-FIRST-i as f64*INTERVAL,age+37.);
                            *head=camera.project(aspect,p.head.o).unwrap().0;
                            for point in [p.head.o,p.body.p(0.,0.32,0.),p.boots[0],p.boots[1]] {
                                let (x,y)=camera.project(aspect,point).unwrap();
                                lowest=lowest.min(y);
                                assert!(x.abs()<0.94 && (-0.32..0.72).contains(&y),
                                    "run {run} offset {shift} aspect {aspect} guest {i} at {age} projects to {x} {y}");
                                assert!(!behind_airframe(&aircraft,camera.eye,point),
                                    "run {run} offset {shift} aspect {aspect} guest {i} at {age} hidden at {x} {y}");
                            }
                        }
                        let gap=(heads[1]-heads[0]).abs();
                        if gap<smallest {
                            smallest=gap;
                            pair=(run,shift,aspect,age);
                        }
                    }
                }
            }
        }
        assert!(smallest>0.33,"separation {smallest}, lowest boot {lowest}, at {pair:?}");
        println!("minimum separation {smallest:.3}, lowest boot {lowest:.3}");
    }

    #[test]
    fn the_back_boot_stays_on_the_tread_until_the_leading_foot_lands() {
        let f=Frame::yaw(v3(120.,44.,140.),std::f64::consts::PI);
        for i in 0..2 {
            for tick in 0..=64 {
                let age=STAND+f64::from(tick)*guns_core::DT;
                let (g,p,_)=walk(f,f.o,i,age,12.);
                for boot in p.boots {
                    let sole=boot.y-0.109*g.scale-f.o.y;
                    let x=(boot-f.o).dot(f.rx).abs();
                    if x<1.07 {assert!(sole>=0.98,"sole {sole} in sill at {x}");}
                }
                assert!(p.head.o.y+0.19*g.scale<f.o.y+2.18);
            }
            let (g,p,shoe)=walk(f,f.o,i,0.46,12.);
            let sole=|j:usize|p.boots[j].y-f.o.y-0.109*g.scale;
            assert!((sole(i)-0.011).abs()<1e-6);
            assert!(sole(1-i)>0.44);
            let mut m=Mesh::default();
            kit::draw(&mut m,&g,p,shoe);
            let triangles=m.streams()[0].len()/3;
            assert!(triangles<3000);
            println!("skier {i} has {triangles} triangles");
        }
    }

    #[test]
    fn supported_boot_holds_its_heading_and_skis_lift_before_they_turn() {
        let f=Frame::yaw(v3(-8.,40.,10.),std::f64::consts::PI);
        for i in 0..2 {
            let mut prev=None;
            let mut fixed=[0,0];
            for t in 0..680 {
                let age=t as f64*guns_core::DT;
                let (_,p,shoe)=walk(f,f.o,i,age,12.+age);
                if let Some((feet,angles))=prev {
                    let (feet,angles):([V3;2],[f64;2])=(feet,angles);
                    for j in 0..2 {
                        if (feet[j]-p.boots[j]).length()<1e-8 {
                            assert!((shoe[j]-angles[j]).abs()<1e-7);
                            fixed[j]+=1;
                        }
                    }
                }
                prev=Some((p.boots,shoe));
                let pair=ski_frame(f,Some(p),i,age);
                assert!(pair.rx.dot(pair.rz).abs()<1e-8 && (pair.ry.length()-1.).abs()<1e-8);
                let x=(pair.o-f.o).dot(f.rx).abs();
                if (1.25..1.41).contains(&x) && age<1.46 {
                    assert!(pair.o.y-f.o.y>0.85,"rack strike {age} {x} {:?}",pair.o-f.o);
                }
                if age>1.57 {
                    assert!((pair.o-p.arms[1-i][2]).length()<0.06);
                }
            }
            assert!(fixed.iter().all(|n|*n>280));
        }
    }
}
