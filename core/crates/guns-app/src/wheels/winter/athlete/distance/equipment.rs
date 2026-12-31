//! Keep both running edges at every rocker station. A single coloured
//! ridge takes the place of the topsheet, sidewalls and metal trim.
use super::*;

fn deck(m:&mut Mesh,b:Basis,o:P,pal:&Palette,board:bool) {
    let profile=if board {&edge::BOARD[..]}else{&edge::SKI[..]};
    let section=|(z,w,y,t):(f64,f64,f64,f64)| [
        b.map(o,-w,y,z),b.map(o,0.,y+t,z),b.map(o,w,y,z)
    ];
    let mut a=section(profile[0]);
    cap_ring(m,&a,pal.metal);
    for (k,&station) in profile[1..].iter().enumerate() {
        let next=section(station);
        let left=if board {
            match k {0|1|8|9=>pal.ski_secondary,4|5=>pal.jacket_yoke,_=>pal.ski_primary}
        }else{
            match k {0|6|7=>pal.ski_secondary,3|4=>pal.dark_metal,_=>pal.ski_primary}
        };
        let right=if board && matches!(k,2|3|7) {pal.ski_secondary}else{left};
        loft_band(m,&a,&next,|face|[left,right,pal.ski_base][face]);
        a=next;
    }
    cap_ring(m,&a,pal.metal);
}

fn boot(m:&mut Mesh,p:&Pose,pal:&Palette,i:usize,board:bool) {
    let b=p.foot_b[i];
    let (ankle,toe,scale)=if board {(BOARD_ANKLE,BOARD_TOE,1.12)}else{(0.095,0.185,1.)};
    let sole=p.ankle[i].sub(b.u.mul(ankle));
    // A flat contact under the heel, an upturned toe and the broken
    // outline from the instep to the top of the forward-leaning cuff.
    let side=|s:f64| [
        b.map(sole,s*0.048*scale,0.004,-0.105),
        b.map(sole,s*0.056*scale,0.,-0.015),
        b.map(sole,s*0.040*scale,0.006,toe),
        b.map(sole,s*0.035*scale,0.054,toe-0.012),
        b.map(sole,s*0.056*scale,0.091,0.066),
        b.map(sole,s*0.057,0.201,0.090),
        b.map(sole,s*0.061,0.217,-0.056),
    ];
    let (a,b)=(side(-1.),side(1.));
    loft_band(m,&a,&b,|k|match k {0|1=>pal.ski_base,2|4|5=>pal.boot_cuff,_=>pal.boot_shell});
    for s in [a,b] {
        // Fan from the instep so neither face bridges the ankle bend.
        for k in [5,6,0,1,2] {tri(m,s[4],s[k],s[(k+1)%7],pal.boot_shell);}
    }
}

fn pole(m:&mut Mesh,p:&Pose,pal:&Palette,i:usize) {
    let hand=p.hand[i];
    let tip=poles::rigid(hand,p.pole_tip[i]);
    let axis=tip.sub(hand).norm();
    let (x,y)=ortho_frame(axis,p.torso_b.r);
    let top=make_ring::<3>(hand,x,y,0.011,0.011,0.);
    let end=make_ring::<3>(tip.sub(axis.mul(0.04)),x,y,0.008,0.008,0.);
    loft_band(m,&top,&end,|_|pal.metal);
    for k in 0..3 {tri(m,end[k],end[(k+1)%3],tip,pal.dark_metal);}
    let basket=make_ring::<4>(tip.sub(axis.mul(0.075)),x,y,0.044,0.044,0.);
    cap_ring(m,&basket,pal.ski_secondary);
}

pub(super) fn draw(m:&mut Mesh,p:&Pose,pal:&Palette,board:bool) {
    if board {deck(m,p.board_b,p.board_origin,pal,true);}
    for i in 0..2 {
        boot(m,p,pal,i,board);
        if board {
            // The rear highback stays with the board as the boot steps out.
            let front=i==usize::from(p.stance_sign<0.);
            let b=p.board_b.rot_u(p.stance_sign*(PI*0.5+if front {-0.26}else{0.15}));
            let o=p.board_b.map(p.board_origin,0.,0.022,if front {0.265}else{-0.265});
            box_basis(m,b,o,0.068,0.012,0.132,pal.dark_metal);
            let back=b.rot_r(0.18);
            let base=|s|back.map(o,s,0.010,-0.112);
            let lip=|s|back.map(o,s,0.255,-0.116);
            quad(m,base(-0.068),base(0.068),lip(0.057),lip(-0.057),pal.dark_metal);
        }else{
            let (b,o)=(p.ski_b[i],p.ski_origin[i]);
            deck(m,b,o,pal,false);
            // Keep the binding towers on the ski when the heel comes up.
            for (z,top) in [(0.210,0.050),(-0.155,0.060)] {
                let base=|x,dz|b.map(o,x,0.016,z+dz);
                let corners=[base(-0.034,-0.048),base(0.034,-0.048),base(0.034,0.048),base(-0.034,0.048)];
                let peak=b.map(o,0.,top,z);
                for k in 0..4 {tri(m,corners[k],corners[(k+1)%4],peak,pal.dark_metal);}
            }
            pole(m,p,pal,i);
        }
    }
}

#[test]
fn distant_kit_keeps_the_running_edges_toes_and_pole_tips() {
    for sport in [Sport::Ski,Sport::Board] {
        let board=sport==Sport::Board;
        for second in [false,true] {
            let pal=palette(second);
            let mut rider=Rider::new(sport,0.,0.,0.);
            rider.yaw=if second {2.64}else{-0.43};
            rider.vz=24.;
            for roll in [-1.,-0.4,0.,0.4,1.] {
                rider.edge=roll;
                let p=compute_pose(&rider,second,[0.45,-0.31],0.,Motion::default());
                let mut mesh=Mesh::default();
                draw(&mut mesh,&p,&pal,board);
                let [verts,spray]=mesh.streams();
                assert!(verts.len()<=190*3 && spray.is_empty());
                let present=|q:P|verts.iter().any(|v|v[0]==q.v().to_f32());
                let check=|b:Basis,o:P,profile:&[(f64,f64,f64,f64)]| {
                    let mut low=f64::INFINITY;
                    for &(z,w,y,_) in profile {
                        for x in [-w,w] {
                            let q=b.map(o,x,y,z);
                            assert!(present(q));
                            low=low.min(q.dot(p.slope_b.u));
                        }
                    }
                    assert!((low-0.004).abs()<1e-8);
                };
                if board {check(p.board_b,p.board_origin,&edge::BOARD);}
                for i in 0..2 {
                    let (height,toe,width)=if board {(BOARD_ANKLE,BOARD_TOE,0.040*1.12)}else{(0.095,0.185,0.040)};
                    let b=p.foot_b[i];
                    let sole=p.ankle[i].sub(b.u.mul(height));
                    assert!(present(b.map(sole,width,0.006,toe)));
                    if !board {
                        check(p.ski_b[i],p.ski_origin[i],&edge::SKI);
                        assert!(present(p.ski_b[i].map(p.ski_origin[i],0.,0.060,-0.155)));
                        assert!(present(p.ski_b[i].map(p.ski_origin[i],0.,0.050,0.210)));
                        assert!(present(poles::rigid(p.hand[i],p.pole_tip[i])));
                    }
                }
            }
        }
    }
}

#[test]
fn back_binding_stays_on_the_deck_during_a_skate_push() {
    use super::super::super::traverse::Skate;
    let rider=Rider::new(Sport::Board,0.,0.,0.);
    let feet=[0.35,-0.35].map(|x|(v3(x,0.,0.04),V3::UP));
    let skate=Some(Skate{feet,yaw:0.,weight:1.});
    for second in [false,true] {
        let p=compute_pose(&rider,second,[0.;2],0.,Motion{skate,..Default::default()});
        let mut mesh=Mesh::default();
        draw(&mut mesh,&p,&palette(second),true);
        let present=|q:P|mesh.streams()[0].iter().any(|v|v[0]==q.v().to_f32());
        let rear=usize::from(!second);
        let b=p.board_b.rot_u(p.stance_sign*(PI*0.5+0.15));
        let base=p.board_b.map(p.board_origin,0.,0.022,-0.265);
        let sole=p.ankle[rear].sub(p.foot_b[rear].u.mul(BOARD_ANKLE));
        assert!(sole.sub(base).len()>0.30 && sole.1.abs()<1e-7);
        assert!(present(p.foot_b[rear].map(sole,0.056*1.12,0.,-0.015)));
        assert!(present(b.map(base,0.068,0.012,0.132)));
        assert!(present(b.rot_r(0.18).map(base,0.057,0.255,-0.116)));
    }
}
