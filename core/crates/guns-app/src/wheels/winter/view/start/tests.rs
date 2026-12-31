use super::*;

// Record the two parts separately. Overlay::bounds includes the full width
// of every stroke, even when a glyph or its shadow extends beyond a panel.
fn check(s:&Seat,size:(u32,u32),rect:[u32;4],player:usize,rival:&str) {
    assert_eq!(s.phase,Phase::Ready);
    let [x,y,w,h]=rect.map(|n|n as f32);
    let area=rect.map(|n|n as f32*(1080./size.1 as f32));
    let measure=|o:&Overlay,above:bool| {
        let [l,t,r,b]=o.bounds();
        let context=(size,rect,player,s.device,s.gear,s.run,s.job.client,s.job.rival,above);
        assert!(!o.is_empty() && o.smallest_text()>0.,"missing start text {context:?}");
        assert!(l>=x && t>=y && r<=x+w && b<=y+h,"{context:?} {:?}",o.bounds());
        // The camera fits the entire rider between these same two limits.
        // Allow only round-off in the trip through 1080 units and back.
        let clear=if above {b<=y+h*0.259+0.001}else{t>=y+h*0.657-0.001};
        assert!(clear,"start row covers rider {context:?} {:?}",o.bounds());
    };
    for storm in [false,true] {
        let mut o=Overlay::new(size);
        upper(&mut o,s,area,player,storm);
        measure(&o,true);
    }
    let mut o=Overlay::new(size);
    lower(&mut o,s,area,player,rival);
    measure(&o,false);
}

#[test]
fn start_rows_leave_the_rider_clear_in_each_pane() {
    for (size,device) in [((390,844),Device::Touch),((844,390),Device::Touch),
        ((1366,768),Device::Keyboard),((1920,1080),Device::Remote),((3840,2160),Device::Pad)] {
        for players in 1..=2 {
            for (i,rect) in guns_render::panes::cut(size,players).into_iter().enumerate() {
                let player=if players==1 {0}else{i+1};
                let draw=|s:&Seat,rival:&str|check(s,size,rect,player,rival);
                for gear in 0..NAMES.len() {
                    let mut s=Seat::new(gear,if i==0 {-1.6}else{1.6});
                    s.device=if i==0 {device}else{Device::Pad};
                    for run in 0..RUNS.len() {
                        s.run=run;s.ready();
                        draw(&s,"");
                    }
                    s.run=PARK;s.ready();
                    if gear==GUIDE {
                        for client in 0..clients::CLIENTS.len() {
                            s.job.client=client;
                            s.job.wallet.ratings[client]=5;
                            draw(&s,"");
                        }
                    }else if gear<SLED {
                        s.job.rival=2;
                        let name=park::LOCALS[s.job.rival];
                        let rival=if gear==2 {format!("{name}   {} CR   /   FLY 2 S AND LAND",s.stake())}
                            else{format!("{name}    {} CR    BEAT {} PTS",s.stake(),park::preview(s.job.rival))};
                        draw(&s,&rival);
                        s.job.wallet.cash=0;s.begin();
                        assert!(!s.job.receipt.is_empty());
                        draw(&s,&rival);
                        s.job.wallet.cash=u32::MAX;
                        s.job.wallet.passes=12;
                        s.boxes.active=gear<2;
                        s.event.active=gear==2;
                        s.ready();
                        draw(&s,"");
                    }
                }
            }
        }
    }
}
