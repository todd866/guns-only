//! The glove slides around the planted point on a sphere. Limit its arc
//! to the shoulder's reach, leaving the elbow free to flex under load.
use super::{P,smooth01};

const SHAFT:f64=1.08;

pub(super) fn rigid(hand:P,tip:P)->P {
    hand.add(tip.sub(hand).norm().mul(SHAFT))
}

pub(super) fn plant(shoulder:P,tip:P,want:P,weight:f64)->(P,f64) {
    let axis=shoulder.sub(tip);
    let d=axis.len();
    let reach=0.53;
    // Peel away before full extension when skating fast or turning away.
    let load=weight*smooth01(d, SHAFT-reach,SHAFT-0.36)
        *(1.-smooth01(d,SHAFT+0.34,SHAFT+reach));
    if load<=0. {return (want,0.)}
    let n=axis.mul(1./d);
    let desired=want.sub(tip).norm();
    let limit=(d*d+SHAFT*SHAFT-reach*reach)/(2.*d*SHAFT);
    let along=desired.dot(n);
    let grip=if along>=limit {
        tip.add(desired.mul(SHAFT))
    }else{
        let tangent=desired.sub(n.mul(along)).norm();
        tip.add(n.mul(SHAFT*limit)).add(tangent.mul(SHAFT*(1.-limit*limit).max(0.).sqrt()))
    };
    (grip,load)
}

pub(super) fn trail(hand:P,want:P,feet:P,up:P)->P {
    let tip=rigid(hand,want);
    let depth=feet.sub(tip).dot(up);
    if depth<=0. {return tip}
    // A low crouch must swing the pole back instead of burying the shaft.
    let drop=hand.sub(feet).dot(up).clamp(0.,SHAFT);
    let tangent=tip.sub(hand).add(up.mul(depth+drop));
    hand.sub(up.mul(drop)).add(tangent.norm().mul((SHAFT*SHAFT-drop*drop).max(0.).sqrt()))
}

#[test]
fn double_push_holds_snow_then_releases() {
    use super::{compute_pose,Motion,Rider,Sport};
    use super::super::traverse::Stroke;
    use guns_flight::snow::{Input,Surface};
    for (dx,dz,yaw) in [(0.,0.,0.),(0.16,-0.32,0.4),(-0.19,0.14,-0.52)] {
        let snow=|x,z|Surface{height:dx*x+dz*z,dx,dz,..Default::default()};
        let mut r=Rider::new(Sport::Ski,0.,0.,0.);
        r.grounded=true;
        r.yaw=yaw;
        let mut stroke=Stroke::default();
        let mut last:Option<[P;2]>=None;
        let mut anchors=None;
        let mut peak=0_f64;
        for tick in 0..108 {
            stroke.step(&mut r,Input{lean:1.,..Default::default()},snow);
            r.x+=r.vx/120.;
            r.z+=r.vz/120.;
            r.y=snow(r.x,r.z).height;
            let p=compute_pose(&r,false,[dx,dz],tick as f64/120.,Motion{
                plant:stroke.plant,press:stroke.press,..Default::default()
            });
            if tick==21 {anchors=Some(p.pole_tip)}
            for i in 0..2 {
                let tip=p.pole_tip[i];
                let hand=p.hand[i];
                assert!((tip.sub(hand).len()-SHAFT).abs()<1e-6);
                assert!((hand.sub(p.elbow[i]).len()-0.26).abs()<1e-6);
                assert!((p.elbow[i].sub(p.shoulder[i]).len()-0.29).abs()<1e-6);
                let gap=tip.1-snow(tip.0,tip.2).height;
                assert!(gap>= -1e-6);
                if (21..=56).contains(&tick) {
                    let drift=tip.sub(anchors.unwrap()[i]).len();
                    assert!(gap<1e-5 && drift<1e-5,"{tick} {yaw} {i}: gap {gap}, drift {drift}");
                }
                if tick==107 {assert!(gap>0.05)}
            }
            if let Some([a,b])=last {
                peak=peak.max(p.pole_tip[0].sub(a).len()).max(p.pole_tip[1].sub(b).len());
            }
            last=Some(p.pole_tip);
        }
        assert!(peak<0.14,"step {peak}");
    }
}

#[test]
fn linked_turns_touch_once_per_edge_with_the_same_point_in_both_cameras() {
    use super::{compute_pose,helmet,Motion,Rider,Sport};
    use super::super::{Seat,traverse::Stroke};
    use guns_flight::snow::{Input,Surface};
    for (speed,dx,dz) in [(8.,0.,-0.18),(13.,0.11,-0.32),(19.,-0.15,-0.24)] {
        let mut seat=Seat::new(0,0.);
        seat.begin();
        seat.first_person=true;
        let start=seat.rider;
        let snow=|x,z|Surface{height:start.y+dx*(x-start.x)+dz*(z-start.z),dx,dz,..Default::default()};
        let mut r=Rider::new(Sport::Ski,start.x,start.y,start.z);
        r.vz=speed;
        r.vy=speed*dz;
        let mut stroke=Stroke::default();
        let mut touches=vec![];
        let mut anchor=None;
        let mut frames=[0;2];
        let mut last=None;
        let mut jump=0_f64;
        for tick in 0..295 {
            let turn=match tick {0..75=>1.,75..185=>-1.,_=>1.};
            let input=Input{turn,..Default::default()};
            let before=r;
            stroke.step(&mut r,input,snow);
            assert_eq!(r,before);
            r.step(input,snow);
            assert!(r.grounded && !r.fallen);
            seat.rider=r;
            let motion=Motion{plant:stroke.plant,..Default::default()};
            let mut p=compute_pose(&r,false,[dx,dz],tick as f64/120.,motion);
            if let Some((a,b))=last {
                jump=jump.max(p.pole_tip[0].sub(a).len()).max(p.pole_tip[1].sub(b).len());
            }
            last=Some((p.pole_tip[0],p.pole_tip[1]));
            let mut loaded=false;
            for i in 0..2 {
                let tip=p.pole_tip[i];
                assert!((p.hand[i].sub(tip).len()-SHAFT).abs()<1e-6);
                assert!((p.hand[i].sub(p.elbow[i]).len()-0.26).abs()<1e-6);
                assert!((p.elbow[i].sub(p.shoulder[i]).len()-0.29).abs()<1e-6);
                assert!(tip.1>=snow(tip.0,tip.2).height-1e-6);
                if let Some((q,w))=stroke.plant.and_then(|plant|plant.at(i)) && w==1. {
                    assert!(!loaded);
                    loaded=true;
                    if anchor.is_none() {touches.push(i);}
                    assert_eq!(*anchor.get_or_insert(q),q);
                    frames[i]+=1;
                    assert!((q-tip.v()).length()<1e-5,"speed {speed} tick {tick}: {}",(q-tip.v()).length());
                    assert!(stroke.plant.unwrap().at(1-i).is_none());
                }
            }
            if !loaded {anchor=None;}
            let aspect=if speed>15. {0.46}else{1.78};
            helmet::helmet_sleeves(&mut p,seat.camera(aspect),aspect,&r,motion);
            for i in 0..2 {
                let tip=p.pole_tip[i];
                assert!((helmet::grip(&p,i).sub(tip).len()-SHAFT).abs()<1e-6);
                if let Some((q,1.))=stroke.plant.and_then(|plant|plant.at(i)) {
                    assert!((q-tip.v()).length()<1e-5,"helmet {speed} tick {tick}");
                }
            }
        }
        eprintln!("ski {speed} m/s: {touches:?} held {frames:?} max tip step {jump}");
        assert_eq!(touches,[0,1]);
        assert!(frames.into_iter().all(|n|n>=2));
        assert!(jump<0.25);
        assert!(stroke.plant.is_none());
    }
}

#[test]
fn a_correction_is_not_a_turn_and_an_airborne_skier_has_no_anchor() {
    use super::{Rider,Sport};
    use super::super::traverse::Stroke;
    use guns_flight::snow::{Input,Surface};
    let snow=|_,_|Surface::default();
    for sport in [Sport::Ski,Sport::Board] {
        let mut r=Rider::new(sport,0.,0.,0.);
        r.vz=12.;
        let mut stroke=Stroke::default();
        for tick in 0..230 {
            let turn=match tick {60..64 | 142.. =>-1.,_=>1.};
            let jump=tick==152;
            let input=Input{turn,jump,..Default::default()};
            stroke.step(&mut r,input,snow);
            if sport==Sport::Board || jump || !r.grounded || (70..142).contains(&tick) {
                assert!(stroke.plant.is_none(),"{sport:?} tick {tick}");
            }else if tick==151 {
                assert!(stroke.plant.is_some());
            }
            if let Some(p)=stroke.plant {assert!(p.at(0).unwrap().1<1.);}
            r.step(input,snow);
        }
    }
}

#[test]
fn a_short_turn_can_load_the_next_edge_before_the_old_basket_releases() {
    use super::{Rider,Sport};
    use super::super::traverse::Stroke;
    use guns_flight::snow::{Input,Surface};
    // At 7 m/s the first basket is still releasing when the skier
    // reverses. Check both starting hands.
    for lead in [-1.,1.] {
        let mut stroke=Stroke::default();
        let mut r=Rider::new(Sport::Ski,0.,0.,0.);
        r.vz=7.;
        let snow=|_,z|Surface{height: -0.07*z,dz: -0.07,..Default::default()};
        let mut hands=vec![];
        let mut last=None;
        for tick in 0..170 {
            let input=Input{turn:if (70..94).contains(&tick) {-lead}else{lead},..Default::default()};
            stroke.step(&mut r,input,snow);
            let contact=stroke.plant.and_then(|p|(0..2).find(|&i|p.at(i).is_some_and(|(_,w)|w==1.)));
            if let Some(i)=contact && last!=contact {
                assert_eq!(i,usize::from(input.turn>0.));
                hands.push(i);
            }
            last=contact;
            r.step(input,snow);
        }
        assert_eq!(hands,[usize::from(lead<0.),usize::from(lead>0.)]);
    }
}
