//! `guns winter OUT 1280x720 tips [film|holds]` follows each ski grab in both
//! directions. Add film for 30 fps replays of the left and double grabs.
use super::{App,DeviceInput,Stage,Wheels};
use guns_core::{DT,key};

type Jump=(u32,u32);

pub(super) fn capture(dir:&str,app:&mut App,stage:&mut Stage,[first,next]:[Jump;2],mode:Option<&str>,
    approach:impl Fn(&str,bool,u32)->Wheels,input:impl Fn(&str,Jump,u32)->DeviceInput) {
    let mut clock=0_u32;
    for (run,arc) in [("first",first),("switch",next)] {
        let (lip,landing)=arc;
        let release=landing-24;
        let shots=[(lip,"lip"),(lip+16,"reach"),(lip+56,"hold"),(release+4,"open"),
            (landing,"land"),(landing+18,"out")];
        let holds=mode==Some("holds");
        let mut cards=Vec::new();
        for (grip,name) in [("left","s-left"),("right","s-right"),("double","s-double")] {
            let rolling=mode==Some("film") && run=="first" && grip!="right";
            let start=lip-if rolling {240}else{55};
            let end=landing+if rolling {120}else{30};
            let mut trace=Vec::new();
            for view in ["chase","helmet"] {
                app.drive(approach(name,view=="helmet",start));
                let mut frame=if holds {2}else{0};
                for tick in start..end {
                    // Reuse the park timing, removing the turn on this jump.
                    let mut controls=input(name,arc,tick);
                    controls.keys&=key::SPACE;
                    controls.keys_pressed&=key::SPACE;
                    assert_eq!(controls.keys!=0,(lip..release).contains(&tick));
                    clock+=1;
                    app.advance(f64::from(clock)*DT,&controls);
                    let done=tick+1;
                    let h=app.heard();
                    let contact=[h.snow_skis,h.ski_skid,h.snow_powder,h.snow_landing];
                    if view=="chase" {trace.push(contact);}
                    else {assert_eq!(contact,trace[(tick-start) as usize],"{run} {grip} changed with camera at {done}");}
                    assert_eq!(h.snow_skis>0.,!(lip..landing).contains(&done),"{run} {grip} {view} contact at {done}");
                    if done==landing {
                        assert!(h.snow_landing>0.,"{run} {grip} {view} missed impact");
                        if view=="chase" {
                            // Identical trajectory and run clock. Each grab
                            // must yield a different trick on the landing card.
                            let card=app.overlay((960,540));
                            assert!(!cards.contains(&card),"{run} {grip} repeated a landing card");
                            cards.push(card);
                        }
                    }
                    if rolling && (tick-start).is_multiple_of(4) {
                        let index=(tick-start)/4;
                        stage.picture_of(app).save(&format!("{dir}/{grip}-{view}-{index:04}.png"));
                    }
                    if let Some(&(at,phase))=shots.get(frame) && done==at && (!holds || frame==2) {
                        assert!(app.in_resort());
                        let file=format!("{run}-{grip}-{view}-{frame:02}-{phase}");
                        println!("{file} tick={done} after_lip={}",done-lip);
                        stage.picture_of(app).save(&format!("{dir}/{file}.png"));
                        frame+=1;
                    }
                }
                assert_eq!(frame,if holds {3}else{shots.len()});
            }
        }
    }
}
