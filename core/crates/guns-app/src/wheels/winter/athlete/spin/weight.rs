//! Test the movement between the scoring frames, in metres relative
//! to the bindings. The same pose supplies the chase mesh.
use super::*;

fn rider(second:bool,switch:bool)->Seat {
    let mut s=Seat::new(1,if second {1.6}else{-1.6});
    s.run=PARK;
    s.ready();
    s.begin();
    s.switch=switch;
    s
}

#[test]
fn the_hand_opens_before_the_legs_and_the_snow_takes_the_load() {
    for second in [false,true] {
        for switch in [false,true] {
            let mut s=rider(second,switch);
            let mut samples=Vec::new();
            let front=usize::from(second);
            for tick in 0..1450 {
                s.input.turn=if (1162..1350).contains(&tick) {if second {-1.}else{1.}}else{0.};
                s.grab=(1186..1345).contains(&tick);
                s.tick(false);
                if tick<1185 {continue}
                let p=pose(&s,second);
                check_bindings(&p,true,second);
                let mid=p.ankle[0].lerp(p.ankle[1],0.5);
                samples.push([p.head_pos.sub(mid).1,p.neck_pos.sub(mid).1,
                    p.pelvis_pos.sub(mid).dot(p.board_b.u),
                    p.hand[front].sub(p.shoulder[front]).1,
                    p.hand[1-front].sub(p.board_origin).len()]);
                if s.ticks==1349 {
                    assert_eq!(p.indy.pressure,0.);
                    assert!(s.indy_fold().unwrap()>0.85);
                }
            }
            let height=|t:usize|samples[t-1186];
            let step=|start,end,k:usize,i:usize|(start+k..=end)
                .map(|t|(height(t)[i]-height(t-k)[i]).abs()).fold(0.,f64::max);
            let entry=step(1186,1207,1,0);
            let release=step(1345,1369,1,0);
            let wrist=step(1186,1369,1,4);
            let swing=step(1207,1345,55,3);
            let bottom=(1369..1410).min_by(|&a,&b|height(a)[2].total_cmp(&height(b)[2])).unwrap();
            let sink=height(1369)[2]-height(bottom)[2];
            let rebound=(height(1440)[2]-height(1369)[2]).abs();
            println!("Indy {second} {switch} entry {entry:.4} open {release:.4} wrist {wrist:.4} sweep {swing:.4} sink {sink:.4} at {bottom} return {rebound:.4}");
            assert!(entry<0.075 && release<0.06 && wrist<0.12);
            assert!(step(1345,1369,8,1)<0.43 && swing>0.09);
            assert!((0.12..0.22).contains(&sink) && (1377..1394).contains(&bottom));
            assert!(rebound<0.035 && s.falls==0 && s.switch!=switch);
        }
    }
}

#[test]
fn same_540_loses_only_the_grab_on_a_one_tick_miss() {
    let jump=|end,points| {
        let mut s=rider(false,false);
        for tick in 0..1369 {
            s.input.turn=if (1162..1350).contains(&tick) {1.}else{0.};
            s.grab=(1186..end).contains(&tick);
            s.tick(false);
            assert_eq!(s.rider.grounded,!(1186..1369).contains(&s.ticks));
        }
        assert_eq!((s.ticks,s.last.spin,s.last.grab,s.points,s.falls),(1369,3,points==640,points,0));
        s.rider
    };
    assert_eq!(jump(1345,640),jump(1206,540));
}

#[test]
fn both_riders_link_all_four_indys_with_either_foot_forward() {
    for second in [false,true] {
        for switch in [false,true] {
            let mut s=rider(second,switch);
            let mut landings=0;
            for _ in 0..9000 {
                let air=s.air;
                s.input.turn=if (1..60).contains(&air) {1.}else{0.};
                s.grab=air>0 && s.line.remaining>24;
                s.tick(false);
                if air==0 && s.landed<160 {continue}
                let p=pose(&s,second);
                check_bindings(&p,true,second);
                if s.air>0 && s.line.remaining>=24 && s.held>=21 {
                    assert_eq!(p.indy.pressure,1.);
                    let wrist=indy::wrist(p.board_b,p.board_origin,p.stance_sign);
                    assert!(wrist.sub(p.hand[usize::from(!second)]).len()<1e-6);
                }
                if air>25 && s.rider.grounded {
                    assert!(s.last.grab && s.last.spin==1 && s.last.switch==switch^(landings%2==1));
                    landings+=1;
                    if landings==4 {break}
                }
            }
            assert_eq!((landings,s.falls,s.switch,s.points),(4,0,switch,1870));
        }
    }
}
