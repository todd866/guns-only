//! Close first-person gloves. The wrist is the sleeve endpoint. A pole or
//! brake passes across the curled palm 50 mm along the hand's forward axis.
use super::*;

pub(super) const LEATHER: [f32; 3] = [0.232, 0.128, 0.063];
pub(super) const SUEDE: [f32; 3] = [0.126, 0.068, 0.039];

// Follow the joint bisectors so the padded finger stays closed on the
// outside of each bend. The root is buried in the palm, the tip is rounded.
fn pads(path:[P;5],across:P,radius:f64,thumb:bool)->[[P;6];4] {
    // Inflate the index and thumb roots into a continuous leather saddle.
    // Compress the pads on a curled grip while keeping the joint centres.
    let section = |i:usize,size:f64| {
        let last=path[i+1].sub(path[i]);
        let prev=path[i].sub(path[i.saturating_sub(1)]);
        let mut tangent=prev.add(last);
        let mut centre=path[i];
        if i==3 {
            // Roll the last section over the pad. Leave the thumb's
            // broad bearing surface close to the saddle solver's pivot.
            let roll=if thumb {0.11}else{0.38};
            centre=centre.add(last.mul(roll));
            tangent=tangent.norm().lerp(last.norm(),roll);
        }else if !thumb && i>0 {
            // The padded outside of a bent knuckle follows a short arc
            // inside the corner made by the two straight bones.
            centre=centre.add(last.norm().sub(prev.norm()).mul(radius*0.16));
        }
        let (x,y)=ortho_frame(tangent,across);
        let web=if thumb {[1.39,1.23,1.04,1.][i]}else{1.};
        make_ring::<6>(centre,x,y,radius*size*web,radius*size*(1.09+0.12*web),0.055)
    };
    [section(0,1.04),section(1,1.08),section(2,0.96),section(3,if thumb {0.79}else{0.73})]
}

fn digit(m: &mut Mesh, pal: &Palette, path: [P; 5], across: P, radius: f64, thumb: bool) {
    let rings=pads(path,across,radius,thumb);
    let panel=|band,face|match face {
        3..=5=>(Fabric::Hide,if band==2 {SUEDE}else{LEATHER}),
        1 if thumb=>(Fabric::Hide,LEATHER),
        1=>(Fabric::Finger,if band==2 {pal.dark_metal}else{[0.094,0.11,0.135]}),
        _=>(Fabric::Finger,if band==2 {pal.glove}else{[0.032,0.041,0.054]}),
    };
    let end=surface::fingertip(m,rings.each_ref(),[0.,0.35,0.69,1.],path[4],panel);
    let tip=path[4].v();
    let axis=path[4].sub(path[3]).norm().v();
    for i in 0..6 {
        let (a,n)=end[i];
        let (b,q)=end[(i+1)%6];
        let (finish,dye)=panel(2,i);
        let kind=if matches!(finish,Fabric::Hide) {Fabric::Palm}else{Fabric::Rubber};
        let uv=[0.5,0.5];
        m.tailored([(a,n,uv),(b,q,uv),(tip,axis,uv)],dye,kind);
    }
}

// Centre the grip between the padded thumb and returning fingertips.
// This point is just above the crown, 9 mm in from the rounded tip.
pub(super) fn nose_grip(board:Basis,base:P)->P {
    board.map(base,0.,0.0785,0.811)
}

// The fingers close in fourteen ticks. The rest of the body takes
// eighteen to finish folding. Let the arm take the last part of the reach.
pub(super) fn catch_nose(air:f64,reach:f64)->f64 {
    // Ease in at the lip, with a longer interval at cruising speed.
    (0.68*reach+0.32*smooth01(reach,0.,1.))*smooth01(air,0.,0.12)
}

// Wrist pitch relative to the last strip of laminate. Keep the
// normal to the underside even when the rider rolls the whole board.
pub(super) fn nose(board:Basis)->Basis {
    let (z,_,h,_)=edge::BOARD[9];
    let (tip,_,end,_)=edge::BOARD[10];
    board.rot_r(0.79-guns_core::math::atan2(end-h,tip-z))
}

// The pose solver targets the centre of the pinch. Place the wrist
// behind it by the same distance as in the helmet view, preserving
// the shoulder socket. A pole grip here would miss the raised tip.
pub(super) fn outside_nose(p:&mut Pose,motion:Motion) {
    let i=usize::from(p.stance_sign<0.);
    let amount=catch_nose(motion.posture.map_or(1.,|a|a.0),motion.reach);
    p.nose=amount;
    let palm=p.hand_b[i].blend(nose(p.board_b),amount);
    let wrist=p.hand[i].sub(palm.f.mul(helmet::PALM*amount));
    let root=p.shoulder[i];
    let bend=p.elbow[i].sub(root).add(p.board_b.u.mul(0.079*amount));
    (p.elbow[i],p.hand[i])=solve_ik(root,wrist,UPPER_ARM,FOREARM,bend);
    p.hand_b[i]=palm;
}

pub(super) fn wrap(leading:bool,board:bool,motion:Motion)->f64 {
    if !board {1.}else if leading==matches!(motion.grip,Grip::Front) {
        smooth01(motion.reach,0.1,0.94)
    }else{0.}
}

pub(super) fn draw(m: &mut Mesh, p: &Pose, pal: &Palette, si: usize, r: &Rider, motion: Motion) -> std::ops::Range<usize> {
    let side = if si == 0 { -1. } else { 1. };
    let board = r.sport == Sport::Board;
    let leading = side * p.stance_sign < 0.;
    let indy=p.indy.hand(p,si);
    let wrap = wrap(leading,board,motion);
    let squeeze = match r.sport {
        Sport::Board => wrap,
        Sport::Wing => p.brake_pull[si],
        Sport::Ski => motion.press.max(motion.reach),
    }.clamp(0., 1.);

    // Open hands balance the board palm-down. Turn a grip hand edge-on
    // so that the index lies above the other fingers on the vertical shaft.
    let wrist = p.hand[si];
    let b = if board {
        let bank = side * (if leading { 0.09 } else { 0.25 }) - 0.21 * r.edge;
        p.hand_b[si].rot_f(bank * (1. - wrap)*(1.-indy)).rot_r(if leading { -0.05 } else { 0.11*(1.-indy) })
    } else {
        p.hand_b[si].rot_f(side * PI * 0.5)
    };
    let fore = wrist.sub(p.elbow[si]).norm();
    // Carry the axes back along the wrist by the shortest rotation. A
    // projected right vector alone flips when a pole lines up with the arm.
    let (rx,ry)=tailor::transport(b.f,fore,b.r);
    let cuff=|z,radius|make_ring::<10>(wrist.add(fore.mul(z)),rx,ry,radius,radius,0.);
    let liner=cuff(-0.044,0.036);
    let rim=cuff(-0.033,0.056);
    let cinch=cuff(-0.013,0.046);
    let at=|x,y,z|b.map(wrist,x,y,z);
    let palm=|y,z,width,depth|make_ring::<10>(at(0.,y,z),b.r,b.u,width,depth,0.09);
    let heel=palm(0.008*wrap,0.006,0.044,0.033);
    let back=palm(0.003+0.018*wrap-0.007*indy,0.038-0.010*wrap,0.048,0.029-0.004*indy);
    let knuckles=palm(0.005+0.021*wrap-0.009*indy,0.073-0.020*wrap-0.008*indy,0.046,0.018);
    surface::fitted(m,[&liner,&rim,&cinch], [0.,0.36,1.],|band,i|{
        let colour=if band==0 || i>=5 {pal.glove}else{[0.056,0.068,0.089]};
        (Fabric::Gauntlet,colour)
    });
    surface::fitted(m,[&cinch,&heel,&back,&knuckles],[0.,0.23,0.61,1.],|band,i|{
        let thumb_side=if si==0 {i==0 || i==9}else{i==4 || i==5};
        match (band,i) {
            (0,_)=>(Fabric::Knuckle,pal.glove),
            (_,_) if thumb_side=>(Fabric::Hide,SUEDE),
            (2,1..=3)=>(Fabric::Knuckle,[0.075,0.087,0.104]),
            (_,0..=4)=>(Fabric::Knuckle,[0.035,0.046,0.063]),
            _=>(Fabric::Hide,if band==2 {LEATHER}else{SUEDE}),
        }
    });
    cap_ring(m,&knuckles,pal.glove);

    // Index through little finger. The leading hand fans open. The other
    // has a relaxed cascade of successively more flexed fingers. Rotate
    // each phalanx instead of scaling a clenched fist into an open hand.
    let fan = (1. - wrap) * if leading { 0.17 } else { 0.085 };
    for (i, (x, length, pad)) in [
        (-0.031, 0.96, 0.0113), (-0.010, 1.03, 0.0115),
        (0.011, 0.97, 0.0110), (0.031, 0.81, 0.0098),
    ].into_iter().enumerate() {
        let order = i as f64 / 3.;
        let rest = if leading { 0.02 + 0.08 * order } else { 0.12 + 0.18 * order };
        let finger = b.rot_u(side * (2. * order - 1.) * fan);
        let root = at(side * x, 0.005 + 0.022 * wrap, 0.062 - 0.018 * wrap);
        let mut path = [root; 5];
        let joints = [(0.028, rest, 0.16), (0.025, rest + 0.18, 1.22),
                      (0.019, rest + 0.39, 2.10), (0.010, rest + 0.60, 2.62)];
        for (k, (span, loose, closed)) in joints.into_iter().enumerate() {
            let bend = loose + (closed - loose) * wrap + 0.045 * k as f64 * squeeze;
            let scale = length + (1. - length) * wrap * 0.65;
            path[k + 1] = path[k].add(finger.rot_r(bend).f.mul(span * scale));
        }
        if indy>0. {
            // Follow the same arc under the edge as the distant mitten.
            // The little finger stops short, without losing the edge.
            for (k,(y,z)) in p.indy.fingers().into_iter().enumerate() {
                let short=(1.-length)*(-y).max(0.);
                path[k]=path[k].lerp(at(side*x,y+short,z),indy);
            }
        }
        digit(m, pal, path, finger.r, pad*(1.-0.085*indy*p.indy.pressure), false);
    }

    // Oppose the thumb across the index and middle fingertips. The thumb
    // web starts inside the leather heel, on the inside of each wrist.
    let mut thumb = [
        (0.027, 0.002, 0.015, 0.025, 0.009, 0.007),
        (0.045, -0.004, 0.037, 0.042, -0.009, 0.024),
        (0.058, -0.011, 0.059, 0.038, -0.025, 0.040),
        (0.063, -0.014, 0.075, 0.022, -0.034, 0.053),
        (0.063, -0.018, 0.085, 0.012, -0.034, 0.057),
    ].map(|(x, y, z, gx, gy, gz)| at(-side * x, y, z).lerp(at(-side * gx, gy, gz), wrap));
    if indy>0. {
        for (joint,(x,y,z)) in thumb.iter_mut().zip(p.indy.thumb()) {
            *joint=joint.lerp(at(-side*x,y,z),indy);
        }
    }
    if board && !matches!(motion.grip,Grip::Standard) && wrap>0. {
        // An end grab pinches the raised shovel between the fingers and
        // thumb. Open the thumb at its saddle joint to brace the topsheet
        // instead of closing it through the laminate like a pole grip.
        let root=thumb[0];
        let at_angle=|angle:f64| {
            let brace=b.rot_r(angle*wrap);
            thumb.map(|joint|{
                let v=joint.sub(root);
                brace.map(root,v.dot(b.r),v.dot(b.u),v.dot(b.f))
            })
        };
        // The wrist can still be low on the way into the grip. Open the
        // saddle a little farther until the pad clears the rising tip.
        let surface=|z:f64,i:usize| {
            let (tail,_,h,t)=edge::BOARD[i];
            let (end,_,y,d)=edge::BOARD[i+1];
            h+t+0.003+(z-tail)*(y+d-h-t)/(end-tail)
        };
        let gap=|angle| {
            let path=at_angle(angle);
            let rings=pads(path,b.r,0.0145,true);
            rings.iter().flatten().chain([&path[4]]).map(|pt|{
                let p0=pt.sub(p.board_origin);
                let z=p0.dot(p.board_b.f);
                let i=if leading {8}else{0};
                p0.dot(p.board_b.u)-surface(z,i).max(surface(z,i+1))
            }).fold(f64::INFINITY,f64::min)
        };
        let mut angle=0.63;
        if gap(angle)<0. {
            let mut low=angle;
            let mut high=1.10;
            for _ in 0..5 {
                let mid=(low+high)*0.5;
                if gap(mid)<0.0003 {low=mid}else{high=mid}
            }
            angle=high;
        }
        // The heel of the pad is close to the pivot. Let the web slide
        // over the palm while the wrist finishes its reach.
        let lift=(0.0002-gap(angle)).clamp(0.,0.010)*wrap;
        thumb=at_angle(angle).map(|point|point.add(p.board_b.u.mul(lift)));
    }
    // Expose the thumb separately for contact checks. The other digits
    // belong on the opposite side of the board in the same projection.
    let start=m.streams()[0].len();
    digit(m, pal, thumb, b.r, 0.0145, true);
    start..m.streams()[0].len()
}

#[test]
fn fingertip_returns_the_panel_normal_and_keeps_the_reach() {
    // Draw one digit in isolation. A straight distal joint should still
    // turn the normals forward as the leather rolls over the last pad.
    let path=[0.,0.028,0.053,0.072,0.082].map(|z|P(0.,0.,z));
    for (thumb,radius) in [(false,0.0113),(true,0.0145)] {
        let mut mesh=Mesh::default();
        digit(&mut mesh,&palette(false),path,P(1.,0.,0.),radius,thumb);
        let verts=mesh.streams()[0];
        assert_eq!(verts.len(),42*3);
        let (panels,cap)=verts.split_at(36*3);
        for (i,tri) in cap.as_chunks::<3>().0.iter().enumerate() {
            let row=&panels[(12+i)*6..];
            let [a,b,tip]=*tri;
            assert_eq!(&a[..2],&row[5][..2]);
            assert_eq!(&b[..2],&row[2][..2]);
            assert!(a[0][2]>0.072 && a[0][2]<0.082);
            assert!(a[1][2]>0.2 && a[1][2]<0.65);
            assert_eq!(tip[0],path[4].v().to_f32());
            assert_eq!(tip[1],[0.,0.,1.]);
            let kind=if i>=3 || thumb && i==1 {Fabric::Palm}else{Fabric::Rubber};
            for v in tri {
                assert_eq!(v[2][0],row[5][2][0]);
                assert_eq!(v[2][1],f32::from(kind as u8)+0.25);
                assert_eq!(v[2][2],0.5);
            }
        }
    }
}

// The inner lip must pass under the sleeve and the rim must come back
// out through it. Test the actual lit mesh, including turns through a grab.
#[test]
fn liner_stays_tucked_and_digits_keep_contact_through_a_full_reach() {
    use super::super::Seat;
    let point=|a:[f32;3]|{let [x,y,z]=a.map(f64::from);P(x,y,z)};
    let mut mesh=Mesh::default();
    for gear in [0,1,2] {
        let mut seat=Seat::new(gear,0.);
        seat.begin();
        seat.first_person=true;
        seat.rider.grounded=false;
        seat.rider.y+=10.;
        seat.rider.vz=19.;
        if gear==2 {seat.rider.wing=1.;}
        for second in [false,true] {
            for grip in [Grip::Front,Grip::Back,Grip::Standard] {
                for step in 0..=32 {
                    let reach=1.-(step as f64/16.-1.).abs();
                    let edge=step as f64/20.-0.8;
                    seat.rider.edge=edge;
                    seat.line.grip=grip;
                    seat.line.reach=reach;
                    let cam=seat.camera(1.78);
                    let r=&seat.rider;
                    let motion=Motion{grip,reach,press:reach,pull:reach,toggle:edge,helmet:Some((cam,1.78)),
                        ..Default::default()};
                    let mut p=compute_pose(r,second,[0.,-0.32],0.,motion);
                    helmet::helmet_sleeves(&mut p,cam,1.78,r,motion);
                    for i in 0..2 {
                        let fore=p.hand[i].sub(p.elbow[i]).norm();
                        let profile=|xyz| {
                            let v=point(xyz).sub(p.hand[i]);
                            let z=v.dot(fore);
                            (z,v.sub(fore.mul(z)).len())
                        };
                        mesh.begin_view(&cam,1.78);
                        tailor::shell(&mut mesh,&p,&palette(second),i,p.torso_b.f);
                        let cuff=|g:f32|g.floor()==f32::from(Fabric::Gauntlet as u8);
                        let mut low=f64::MAX;
                        let mut high=0_f64;
                        let mut lip=f64::MAX;
                        for &[pos,_,uv] in mesh.streams()[0] {
                            if uv[2]==1. && cuff(uv[1]) {
                                let (z,radius)=profile(pos);
                                low=low.min(radius);
                                high=high.max(radius);
                                lip=lip.min(z);
                            }
                        }
                        assert!(low>0. && low<=high);
                        let (mut inner,mut rim)=(0,0);
                        mesh.begin_view(&cam,1.78);
                        draw(&mut mesh,&p,&palette(second),i,r,motion);
                        let verts=mesh.streams()[0];
                        assert!(verts.len()<=960);
                        let anchor=helmet::grip(&p,i);
                        let mut closest=f64::MAX;
                        for &[pos,n,uv] in verts {
                            assert!((point(n).len()-1.).abs()<1e-5);
                            assert!(point(pos).sub(p.hand[i]).len()<0.18);
                            if cuff(uv[1]) {
                                let (z,radius)=profile(pos);
                                if uv[2]==0. {assert!(z<lip && radius<low*0.90);inner+=1;}
                                if uv[2]==0.36 {assert!(z<lip && radius*0.95>high);rim+=1;}
                            }else if uv[1]>=f32::from(Fabric::Hide as u8) {
                                closest=closest.min(point(pos).sub(anchor).len());
                            }
                        }
                        assert!(inner>=10 && rim>=10);
                        let (triangles,rest)=verts.as_chunks::<3>();
                        assert!(rest.is_empty());
                        for tri in triangles {
                            let a=point(tri[0][0]);
                            assert!(point(tri[1][0]).sub(a).cross(point(tri[2][0]).sub(a)).len()>1e-9);
                        }
                        if r.sport!=Sport::Board || reach==1. {
                            assert!(closest<0.03,"gear {gear} hand {i} reach {reach} gap {closest}");
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn only_the_board_hand_reaching_for_the_edge_closes() {
    let r = Rider::new(Sport::Board, 0., 0., 0.);
    for second in [false, true] {
        let pose = compute_pose(&r, second, [0.; 2], 0., Motion::default());
        for si in 0..2 {
            let length = |grip, reach| {
                let mut mesh = Mesh::default();
                let motion = Motion { grip, reach, ..Motion::default() };
                draw(&mut mesh, &pose, &palette(second), si, &r, motion);
                let vertices = mesh.streams()[0];
                assert!(vertices.len() <= 960);
                vertices.iter().map(|[point, _, _]| {
                    let [x, y, z] = point.map(f64::from);
                    let offset = P(x, y, z).sub(pose.hand[si]);
                    assert!(offset.len() < 0.18);
                    offset.dot(pose.hand_b[si].f)
                }).fold(0., f64::max)
            };
            let open = length(Grip::Standard, 0.);
            let (grab, free) = if si == usize::from(second) {
                (Grip::Front, Grip::Back)
            } else {
                (Grip::Back, Grip::Front)
            };
            assert_eq!(open, length(free, 1.));
            assert!(open > length(grab, 1.) + 0.035);
        }
    }
}
