//! Binding parts stay on their ski or board, including the heel cup and
//! catches of an empty step-in. All dimensions are in the deck's frame.
use super::*;

// Rings look counterclockwise along the direction of extrusion when
// viewed from the far end. Keep the inside of every strap closed.
fn panels<const N:usize>(m:&mut Mesh,rows:&[[P;N]],end:[f32;3],mut draw:impl FnMut(&mut Mesh,usize,usize,[P;4])) {
    let mut back=rows[0];
    back.reverse();
    cap_ring(m,&back,end);
    for (i,pair) in rows.windows(2).enumerate() {
        for face in 0..N {
            let j=(face+1)%N;
            draw(m,i,face,[pair[0][face],pair[0][j],pair[1][j],pair[1][face]]);
        }
    }
    cap_ring(m,&rows[rows.len()-1],end);
}

fn solid<const N:usize>(m:&mut Mesh,rows:&[[P;N]],end:[f32;3],mut colour:impl FnMut(usize,usize)->[f32;3]) {
    panels(m,rows,end,|m,i,face,[a,c,d,e]|quad(m,a,c,d,e,colour(i,face)));
}

fn ski(m:&mut Mesh,b:Basis,o:P,pal:&Palette) {
    let at=|x,y,z|b.map(o,x,y,z);
    // The indicator straddles the ridge. Measure across the full mould
    // so both halves meet in the middle as the housing narrows.
    let cover=|m:&mut Mesh,points:[P;4],fabric:Fabric| {
        let corners=points.map(|p| {
            let local=p.sub(o);
            let (x,z)=(local.dot(b.r),local.dot(b.f));
            let (w,v,n)=match fabric {
                Fabric::HeelLever=>(0.044,(-0.165-z)/0.089,b.vec(5.*x,1.,0.247)),
                Fabric::HeelTower=>(0.068,(-0.113-z)/0.047,b.vec(15.*x,1.,0.766)),
                _=>(0.082,(z-0.197)/0.074,b.vec(11.*x,1.,0.49)),
            };
            (p.v(),n.norm().v(),[(0.5+x/w).clamp(0.,1.) as f32,v.clamp(0.,1.) as f32])
        });
        for tri in [[0,1,2],[0,2,3]] {m.tailored(tri.map(|i|corners[i]),pal.ski_secondary,fabric);}
    };
    // Sloped toe housing and sprung heel tower. The narrow end of each
    // housing overlaps the boot lug, with a steel shelf under the jaw.
    let shell=|z,w:f64,h:f64|[
        at(w,0.015,z),at(w*0.87,h*0.83,z),at(0.,h,z),
        at(-w*0.87,h*0.83,z),at(-w,0.015,z),
    ];
    let toe=[shell(0.156,0.035,0.043),shell(0.197,0.046,0.065),shell(0.271,0.020,0.029)];
    let heel=[shell(-0.212,0.029,0.047),shell(-0.160,0.038,0.094),shell(-0.113,0.035,0.058)];
    for (part,fabric) in [(toe,Fabric::ToeHousing),(heel,Fabric::HeelTower)] {
        panels(m,&part,pal.dark_metal,|m,i,face,points| {
            if i==1 && matches!(face,1|2) {cover(m,points,fabric);}
            else {
                let [a,c,d,e]=points;
                quad(m,a,c,d,e,if matches!(face,0|3) {pal.dark_metal}else{pal.goggle_frame});
            }
        });
    }
    for side in [-1.,1.] {
        let jaw=|z,x:f64| {
            let mut ring=[at(side*(x-0.012),0.045,z),at(side*x,0.020,z),at(side*(x+0.005),0.052,z)];
            if side<0. {ring.reverse();}
            ring
        };
        solid(m,&[jaw(0.130,0.049),jaw(0.195,0.038)],pal.dark_metal,|_,i| {
            if i==2 {pal.metal}else{pal.dark_metal}
        });
        // Brake wires bend away from the pivot, then run parallel to
        // the steel edge. Their rubber ends stay lifted off the snow.
        let wire=|x:f64,y,z,r|make_ring::<3>(at(side*x,y,z),b.r,b.u,r,r,0.);
        let arm=[wire(0.055,0.051,-0.257,0.008),wire(0.054,0.030,-0.190,0.005),wire(0.024,0.030,-0.153,0.005)];
        solid(m,&arm,pal.goggle_frame,|i,_|if i==0 {pal.dark_metal}else{pal.metal});
    }
    let lever=|x|[at(x,0.057,-0.205),at(x,0.106,-0.254),at(x,0.084,-0.165)];
    panels(m,&[lever(-0.022),lever(0.022)],pal.dark_metal,|m,_,i,points| {
        if i==1 {cover(m,points,Fabric::HeelLever);}
        else {let [a,c,d,e]=points;quad(m,a,c,d,e,pal.goggle_frame);}
    });
}

fn platform(m:&mut Mesh,b:Basis,o:P,pal:&Palette) {
    let pad=|y,w:f64|[
        (-0.044,0.131),(0.044,0.131),(w,0.095),(w,-0.082),
        (0.050,-0.124),(-0.050,-0.124),(-w,-0.082),(-w,0.095),
    ].map(|(x,z)|b.map(o,x,y,z));
    solid(m,&[pad(0.012,0.065),pad(0.034,0.070)],pal.goggle_frame,|_,i| {
        if matches!(i,1|3|5|7) {pal.metal}else{pal.dark_metal}
    });

    highback(m,b,o,pal);
}

// A contoured heel cup, a waist behind the ankle and a padded lip.
// Keep both skins attached to the base even when the rear boot unclips.
// The two edges of the lip flare around the calf. The heel stays wide
// enough to take both square lugs of the outsole.
fn highback(m:&mut Mesh,b:Basis,o:P,pal:&Palette) {
    let face=[
        (-56,31,-109),(0,31,-111),(56,31,-109),
        (-70,113,-87),(0,114,-104),(70,113,-87),
        (-72,194,-66),(-34,262,-84),(34,262,-84),(72,194,-66),
    ];
    let mould=[
        (-52,31,-121),(0,31,-124),(52,31,-121),
        (-74,113,-99),(0,114,-120),(74,113,-99),
        (-76,195,-77),(-35,264,-97),(35,264,-97),(76,195,-77),
    ];
    let placed=|(x,y,z):(i32,i32,i32)|b.map(o,f64::from(x)*0.001,f64::from(y)*0.001,f64::from(z)*0.001);
    let pad=face.map(placed);
    let back=mould.map(placed);
    // Run both diagonals to the centre of the cup. The other split
    // slices across the heel. Only the rim gets a sharp lighting break.
    let panels=[[0,1,4],[0,4,3],[1,2,4],[2,5,4],[3,4,7],[3,7,6],[4,8,7],[4,5,8],[5,9,8]];
    for (skin,sign) in [(&pad,1.),(&back,-1.)] {
        let mut normals=[P(0.,0.,0.);10];
        for panel in panels {
            let [a,c,d]=panel.map(|i|skin[i]);
            let n=c.sub(a).cross(d.sub(a)).mul(sign);
            for i in panel {normals[i]=normals[i].add(n);}
        }
        let normals=normals.map(|n|n.norm().v());
        for (i,mut panel) in panels.into_iter().enumerate() {
            if sign<0. {panel.swap(1,2);}
            let dye=if sign>0. {pal.goggle_frame}
                else if i==6 {tint(pal.ski_secondary,0.72)}
                else if i==5 || i==8 {pal.dark_metal}
                else {tint(pal.boot_shell,0.66)};
            m.outerwear(panel.map(|j|(skin[j].v(),normals[j])),dye,true);
        }
    }
    let rim=[0,1,2,5,9,8,7,6,3];
    loft_band(m,&rim.map(|i|back[i]),&rim.map(|i|pad[i]),|i|{
        if (4..=6).contains(&i) {pal.ski_secondary}else{pal.dark_metal}
    });
}

// Let each band widen over the boot and turn down to the two mounting
// ears. Its section is a four-sided loop with a distinct underside.
fn strap(m:&mut Mesh,b:Basis,o:P,pal:&Palette,toe:bool,outside:f64) {
    let (z,top,width)=if toe {(0.139,0.111,0.016)}else{(0.073,0.151,0.024)};
    let anchor=if toe {0.092}else{-0.011};
    let rise=|x:f64,y,z,nx:f64,ny:f64,w| {
        let c=b.map(o,x,y,z);
        let pad=b.vec(nx*0.005,ny*0.005,0.);
        let span=b.f.mul(w);
        [c.sub(pad).sub(span),c.add(pad).sub(span),c.add(pad).add(span),c.sub(pad).add(span)]
    };
    let shoulder=top*0.82;
    let turn=z-0.009;
    let rows=[
        rise(-0.067,0.026,anchor,-1.,0.,0.012),
        rise(-0.064,shoulder,turn,-0.8,0.6,width*0.82),
        rise(-0.025,top,z,-0.18,0.98,width),
        rise(0.025,top,z,0.18,0.98,width),
        rise(0.064,shoulder,turn,0.8,0.6,width*0.82),
        rise(0.067,0.026,anchor,1.,0.,0.012),
    ];
    solid(m,&rows,pal.dark_metal,|band,face|match (band,face) {
        (2,1) if toe=>pal.ski_secondary,
        (_,1|3)=>pal.goggle_frame,
        _=>pal.dark_metal,
    });
    // The raised release paddle sits outboard on the regular and goofy boot.
    let buckle=|d| {
        let at=|x:f64,y|b.map(o,outside*x,shoulder+y,turn+d);
        let mut rim=[at(0.062,-0.006),at(0.082,0.016),at(0.049,0.017)];
        if outside<0. {rim.swap(1,2);}
        rim
    };
    solid(m,&[buckle(-0.012),buckle(0.012)],pal.metal,|_,i|if i==1 {pal.ski_secondary}else{pal.metal});
}

fn catches(m:&mut Mesh,b:Basis,o:P,pal:&Palette) {
    for side in [-1.,1.] {
        let jaw=|z| {
            let at=|x:f64,y|b.map(o,side*x,y,z);
            let mut ring=[at(0.062,0.026),at(0.072,0.026),at(0.077,0.066),at(0.053,0.058)];
            if side<0. {ring.swap(0,1);ring.swap(2,3);}
            ring
        };
        for centre in [-0.052,0.088] {
            solid(m,&[jaw(centre-0.019),jaw(centre+0.019)],pal.dark_metal,|_,face| {
                if face==2 {pal.metal}else{pal.ski_secondary}
            });
        }
    }
}

pub(super) fn draw(m:&mut Mesh,p:&Pose,pal:&Palette,board:bool) {
    if !board {
        for i in 0..2 {ski(m,p.ski_b[i],p.ski_origin[i],pal);}
        return
    }
    for front in [true,false] {
        let angle=if front {-0.26}else{0.15};
        let b=p.board_b.rot_u(p.stance_sign*(PI*0.5+angle));
        let o=p.board_b.map(p.board_origin,0.,0.,if front {0.265}else{-0.265});
        platform(m,b,o,pal);
        if front {
            for toe in [false,true] {strap(m,b,o,pal,toe,-p.stance_sign);}
        }else{
            catches(m,b,o,pal);
        }
    }
}

#[test]
fn the_boot_platform_and_rear_catches_stay_on_the_board_during_a_push() {
    use super::super::super::traverse::Skate;
    let r=Rider::new(Sport::Board,0.,0.,0.);
    let feet=[0.35,-0.35].map(|x|(v3(x,0.,0.04),V3::UP));
    let skate=Some(Skate{feet,yaw:0.,weight:1.});
    for second in [false,true] {
        let p=compute_pose(&r,second,[0.;2],0.,Motion{skate,..Default::default()});
        let mut m=Mesh::default();
        draw(&mut m,&p,&palette(second),true);
        let present=|q:P|m.streams()[0].iter().any(|v|v[0]==q.v().to_f32());
        let front=usize::from(second);
        let heel=p.ankle[front].sub(p.foot_b[front].u.mul(BOARD_ANKLE));
        let plate=p.board_b.map(p.board_origin,0.,0.034,0.265);
        assert!(heel.sub(plate).len()<1e-7);
        let rear=p.board_b.map(p.board_origin,0.,0.,-0.265);
        let axis=p.board_b.rot_u(p.stance_sign*(PI*0.5+0.15));
        assert!(p.ankle[1-front].sub(rear).len()>0.30);
        for side in [-1.,1.] {
            assert!(present(axis.map(rear,side*0.044,0.034,0.131)));
            for z in [-0.052,0.088] {
                assert!(present(axis.map(rear,side*0.053,0.058,z+0.019)));
            }
        }
    }
}

#[test]
fn toe_window_and_heel_tread_stay_registered_on_a_banked_ski() {
    let flat=Basis{r:P(1.,0.,0.),u:P(0.,1.,0.),f:P(0.,0.,1.)};
    let o=P(-1.74,0.89,3.17);
    for b in [flat,flat.rot_f(0.79).rot_r(-0.44),flat.rot_u(2.88).rot_f(-0.73)] {
        let mut m=Mesh::default();
        ski(&mut m,b,o,&palette(false));
        let mut count=[0,0,0];
        for &[pos,normal,[_,tag,v]] in m.streams()[0] {
            let kind=tag as u8;
            let (panel,width,start,length)=if kind==Fabric::ToeHousing as u8 {(0,0.082,0.197,0.074)}
                else if kind==Fabric::HeelLever as u8 {(1,0.044,-0.165,-0.089)}
                else if kind==Fabric::HeelTower as u8 {(2,0.068,-0.113,-0.047)}
                else {continue};
            let point=|[x,y,z]:[f32;3]|P(x.into(),y.into(),z.into());
            let local=point(pos).sub(o);
            let u=f64::from(tag.fract())*2.-0.5;
            assert!((local.dot(b.r)-u*width).abs()<1e-6);
            assert!((local.dot(b.f)-start-f64::from(v)*length).abs()<1e-6);
            assert!(point(normal).dot(b.u)>if panel==2 {0.72}else{0.8});
            count[panel]+=1;
        }
        assert_eq!(count,[12,6,12]);
    }
}

#[test]
fn binding_shells_close_on_both_sides_and_clear_the_snow() {
    for sport in [Sport::Ski,Sport::Board] {
        let board=sport==Sport::Board;
        for second in [false,true] {
            for roll in [-1.,0.,1.] {
                let mut r=Rider::new(sport,0.,0.,0.);
                r.edge=roll;
                r.vz=28.;
                let p=compute_pose(&r,second,[0.42,-0.24],0.,Motion::default());
                let mut m=Mesh::default();
                draw(&mut m,&p,&palette(second),board);
                let mesh=m.streams()[0];
                assert!(mesh.len()<=3*if board {290}else{210});
                if !board {
                    for i in 0..2 {
                        let b=p.ski_b[i];
                        let o=p.ski_origin[i];
                        for (y,z) in [(0.094,-0.160),(0.065,0.197)] {
                            assert!(mesh.iter().any(|v|v[0]==b.map(o,0.,y,z).v().to_f32()));
                        }
                    }
                }
                let mut forward=Vec::new();
                let mut back=Vec::new();
                for &[a,b,c] in mesh.as_chunks::<3>().0 {
                    let vertex=|[x,y,z]:[f32;3]|P(x.into(),y.into(),z.into());
                    let [l,q,t]=[a,b,c].map(|v|vertex(v[0]));
                    assert!(q.sub(l).cross(t.sub(l)).len()>1e-7);
                    for (u,v) in [(a,b),(b,c),(c,a)] {
                        assert!(vertex(u[0]).dot(p.slope_b.u)>0.);
                        let pair=(u[0].map(f32::to_bits),v[0].map(f32::to_bits));
                        forward.push(pair);
                        back.push((pair.1,pair.0));
                    }
                }
                forward.sort_unstable();
                back.sort_unstable();
                assert_eq!(forward,back);
            }
        }
    }
}

#[test]
fn ankle_and_toe_straps_have_outward_faces_on_both_sides_of_the_padding() {
    let b=Basis{r:P(1.,0.,0.),u:P(0.,1.,0.),f:P(0.,0.,1.)};
    for toe in [false,true] {
        let mut m=Mesh::default();
        strap(&mut m,b,P(0.,0.,0.),&palette(false),toe,-1.);
        let top=if toe {0.111}else{0.151};
        for sign in [-1_f32,1.] {
            let height=top+sign*0.005*0.98;
            assert!(m.streams()[0].iter().any(|&[[x,y,_],n,_]| {
                x.abs()<0.03 && (y-height).abs()<1e-6 && n[1]*sign>0.99
            }));
        }
    }
}
