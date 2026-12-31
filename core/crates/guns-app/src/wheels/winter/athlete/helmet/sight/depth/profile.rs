//! The outside camera must show a grab on a straight jump without the HUD.
//! Include the jacket, pack, sleeve and other hand as well as the board.
use super::*;

fn glove_fraction(s:&Seat,second:bool,p:&Pose,aspect:f64,i:usize)->f64 {
    let cam=s.camera(aspect);
    let mut body=Mesh::default();
    let mut hand=Mesh::default();
    let pal=palette(second);
    body.begin_view(&cam,aspect);
    s.draw_rider(&mut body,second,f64::from(s.ticks)*guns_core::DT,0,None);
    // Match the complete glove in the upload stream. Only those triangles
    // can be removed for the depth comparison, including in a split view.
    tailor::held_mitten(&mut hand,p,&pal,i);
    let glove=hand.streams()[0];
    let start=body.streams()[0].windows(glove.len()).step_by(3)
        .position(|w|w==glove).expect("the sampled mitten must be on the rendered rider")*3;
    visibility(cam,aspect,&hand,&body,start..start+glove.len())
}

fn profile(s:&Seat,second:bool,p:&Pose,aspect:f64)->[f64;4] {
    let cam=s.camera(aspect);
    let i=usize::from(second);
    let clear=glove_fraction(s,second,p,aspect,i);
    // Compare widths at a common height, including the narrow panes.
    let x=|v:P|cam.project(aspect,v.v()).unwrap().0*aspect*360.;
    let span=|pair:[P;2]|(x(pair[0])-x(pair[1])).abs();
    [clear,span(p.ankle),span(p.knee),(x(grip(p,i))-x(p.head_pos)).abs()]
}

#[test]
fn straight_nose_grab_shows_the_glove_and_both_bindings() {
    let mut worst=[f64::INFINITY;4];
    let mut views=0;
    for second in [false,true] {
        for switch in [false,true] {
            let mut s=Seat::new(1,if second {1.6}else{-1.6});
            s.run=PARK;s.ready();s.begin();s.switch=switch;
            s.line.grip=Grip::Front;
            let mut jumps=0;
            for _ in 0..6000 {
                s.grab=s.air>0 && s.air<=64;
                s.tick(false);
                if s.held==1 {jumps+=1;}
                if s.grab && [36,48,56,64].contains(&s.held) {
                    let mut p=spin::pose(&s,second);
                    glove::outside_nose(&mut p,Motion{grip:s.line.grip,reach:s.line.reach,..Default::default()});
                    let target=glove::nose_grip(p.board_b,p.board_origin);
                    let gap=target.sub(grip(&p,usize::from(second))).len();
                    assert!(gap<1e-6,"{jumps} {second} {switch} gap {gap}");
                    for aspect in [0.46,0.89,1.78] {
                        let v=profile(&s,second,&p,aspect);
                        views+=1;
                        for i in 0..4 {worst[i]=worst[i].min(v[i]);}
                    }
                }
                if jumps==4 && s.rider.grounded {break}
            }
            assert_eq!((jumps,s.falls,s.last.grab,s.last.spin),(4,0,true,0));
        }
    }
    assert_eq!(views,2*2*4*4*3);
    println!("minimum visible fraction and 720p spans over {views} views {worst:.3?}");
    let [clear,boots,knees,reach]=worst;
    assert!(clear>0.55 && boots>34. && knees>26. && reach>17.,"{worst:.3?}");
}

#[test]
fn ski_grips_clear_the_knees_and_poles_in_chase() {
    for (name,kind) in [("left",Grip::Front),("right",Grip::Back),("double",Grip::Standard)] {
        for switch in [false,true] {
            let mut worst=[1_f64,0.,1.];
            let mut count=0;
            for second in [false,true] {
                let mut s=Seat::new(0,if second {1.6}else{-1.6});
                s.run=PARK;s.ready();s.begin();s.switch=switch;
                s.line.grip=kind;
                let mut jumps=0;
                for _ in 0..6000 {
                    s.grab=s.air>0 && s.air<=64;
                    s.tick(false);
                    if s.held==1 {jumps+=1;}
                    if s.grab && [36,48,56,64].contains(&s.held) {
                        let mut p=spin::pose(&s,second);
                        let anchors=p.hand;
                        ski_grab::wrists(&mut p,Motion{grip:kind,switch_entry:s.line.switch_entry,
                            reach:s.line.reach,..Default::default()});
                        for (i,anchor) in anchors.into_iter().enumerate() {
                            if !holds(&s,second,i) {continue}
                            let side=if i==0 {-1.}else{1.};
                            let (width,up,along)=match kind {
                                Grip::Standard if s.line.switch_entry=>(0.048,0.021,-0.31),
                                Grip::Standard=>(0.04,0.026,0.33),
                                _=>(0.04,0.045,0.82),
                            };
                            let lip=p.ski_b[i].map(p.ski_origin[i],side*width,up,along);
                            let palm=grip(&p,i);
                            let gap=lip.sub(palm).len();
                            assert!(palm.sub(anchor).len()<1e-6);
                            assert!((p.pole_tip[i].sub(palm).len()-1.08).abs()<1e-6);
                            let knee=p.knee[i].sub(p.elbow[i]).len();
                            worst[1]=worst[1].max(gap);
                            worst[2]=worst[2].min(knee);
                            for aspect in [0.46,0.89,1.78] {
                                let clear=glove_fraction(&s,second,&p,aspect,i);
                                worst[0]=worst[0].min(clear);
                                count+=1;
                            }
                        }
                    }
                    if jumps==4 && s.rider.grounded {break}
                }
                assert_eq!((jumps,s.falls,s.last.grab,s.last.spin),(4,0,true,0));
            }
            println!("GRIP {name} switch {switch} views {count} visible, palm error, knee clearance {worst:.5?}");
            // The double folds closer than a tip. In switch the leading
            // edge of the shovel also covers part of each mitten.
            let minimum=match (kind,switch) {
                (Grip::Standard,true)=>0.28,
                (Grip::Standard,false)=>0.42,
                (_,true)=>0.65,
                (_,false)=>0.35,
            };
            let [visible,gap,knee]=worst;
            assert!(visible>minimum && gap<1e-6 && knee>0.20,"{name} {switch} {worst:.4?}");
            assert_eq!(count,if matches!(kind,Grip::Standard) {192}else{96});
        }
    }
}

#[test]
fn open_the_ski_grip_without_a_popping_elbow() {
    // Track limb motion at 120 Hz, subtracting the speed of the run and
    // turning with the chest. A steady palm can conceal a flipping elbow.
    for kind in [Grip::Front,Grip::Back,Grip::Standard] {
        for switch in [false,true] {
            for turn in [0.,-1.,1.] {
                let mut s=Seat::new(0,-1.6);
                s.run=PARK;s.ready();s.begin();s.switch=switch;
                s.line.grip=kind;
                let mut previous=[None::<[P;5]>;2];
                let mut peak=[0_f64;5];
                for tick in 0..1367 {
                    s.input.turn=if (1153..1339).contains(&tick) {turn}else{0.};
                    s.grab=(1177..1343).contains(&tick);
                    s.tick(false);
                    if tick<1176 {continue}
                    let mut p=spin::pose(&s,false);
                    let posture=s.line.posture(&s.rider,s.air,true,&mut [0.;2]);
                    ski_grab::wrists(&mut p,Motion{posture:Some(posture),grip:kind,
                        switch_entry:s.line.switch_entry,reach:s.line.reach,..Default::default()});
                    let b=p.torso_b;
                    let local=|v:P|P(v.dot(b.r),v.dot(b.u),v.dot(b.f));
                    for (i,prev) in previous.iter_mut().enumerate() {
                        if !holds(&s,false,i) {continue}
                        let root=p.shoulder[i];
                        let arm=[p.elbow[i].sub(root),p.hand[i].sub(root),p.hand_b[i].f,p.hand_b[i].u,
                            p.knee[i].sub(p.hip[i])].map(local);
                        if let Some(last)=prev {
                            for j in 0..arm.len() {
                                peak[j]=peak[j].max(arm[j].sub(last[j]).len());
                            }
                        }
                        *prev=Some(arm);
                    }
                }
                let [elbow,wrist,fingers,up,knee]=peak;
                // Distances in metres, direction changes as unit chords.
                // A half turn of the palm in one step would give 2.
                assert!(elbow<0.12 && wrist<0.16 && fingers<0.55 && up<0.15 && knee<0.11,
                    "{kind:?} switch {switch} turn {turn} {peak:.3?}");
                assert!(s.last.grab && s.falls==0);
            }
        }
    }
}

// A mitten can be visible between the knees while its entire sleeve
// disappears. Count the arm in its half of the lower frame, including
// the cuff. The rasteriser clips the shoulder at the near plane.
#[test]
fn see_both_sleeves_leading_to_the_double_grab() {
    for second in [false,true] {
        let pal=palette(second);
        for switch in [false,true] {
            let mut s=Seat::new(0,if second {1.6}else{-1.6});
            s.run=PARK;s.ready();s.begin();s.first_person=true;s.switch=switch;
            s.line.grip=Grip::Standard;
            let mut views=0;
            for _ in 0..1367 {
                s.grab=s.air>0;
                s.tick(false);
                if ![36,56,80].contains(&s.held) {continue}
                assert!(s.line.reach>0.9999 && s.spin==0.);
                for aspect in [0.46,0.89,16./9.] {
                    let (cam,p)=rider(&s,second,aspect);
                    let half=(cam.fov_y*0.5).tan();
                    let width=half*aspect.min(0.8_f64);
                    let v=cam.att.right();
                    let mut legs=Mesh::default();
                    draw_legs(&mut legs,&p,&pal);
                    draw_boots(&mut legs,&p,&pal,false);
                    draw_skis_and_bindings(&mut legs,&p,&pal);
                    for i in 0..2 {
                        let mut sleeve=Mesh::default();
                        tailor::shell(&mut sleeve,&p,&pal,i,P(v.x,v.y,v.z));
                        let right=(i==1)^switch;
                        let crop=Crop{cam,x:if right {0.}else{-width},y:-half,
                            sx:N as f64/width,sy:N as f64/half};
                        let arm=crop.raster(&sleeve,0..0);
                        let kit=crop.raster(&legs,0..0);
                        let mut total=0;
                        let mut clear=0;
                        for (&a,&k) in arm.iter().flatten().zip(kit.iter().flatten()) {
                            if a>0. {total+=1;}
                            if a>k {clear+=1;}
                        }
                        assert!(clear>=16 && clear*4>=total*3,
                            "second {second} switch {switch} aspect {aspect} side {i} saw {clear}/{total}");
                        views+=1;
                    }
                }
            }
            assert_eq!(views,18);
        }
    }
}

// The skier can feather the grab control across the lip. Only flight
// time and terrain should move the chase camera during the reach.
#[test]
fn repeated_grabs_leave_the_chase_on_the_same_flight_path() {
    for storm in [false,true] {
        let start=||{
            let mut s=Seat::new(0,-1.6);
            s.run=PARK;s.ready();s.begin();
            s.line.grip=Grip::Standard;
            s
        };
        let (mut free,mut tapping)=(start(),start());
        let mut jumps=0;
        let mut held=0;
        for _ in 0..6000 {
            let previous=free.air;
            tapping.grab=tapping.air>0 && (tapping.air/38).is_multiple_of(2);
            free.tick(storm);
            tapping.tick(storm);
            if tapping.line.reach>0.9999 {held+=1;}
            if previous>0 && free.air==0 {jumps+=1;}
            if free.air>0 || previous>0 {
                assert_eq!(free.air,tapping.air);
                for aspect in [0.46,0.89,1.78] {
                    assert_eq!(free.camera(aspect),tapping.camera(aspect));
                }
            }
            if jumps==4 {break}
        }
        assert_eq!(jumps,4);
        assert!(held>100);
    }
}
