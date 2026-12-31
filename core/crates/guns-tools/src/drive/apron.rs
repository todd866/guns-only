//! `guns winter OUT 960x540 apron` saves e.g. clear-board-chase-00.png through
//! 19. Compare the same image number across clear/storm, board/ski and
//! chase/helmet. The samples flank lift-off (04) and first contact (13).
use super::{App,Device,DeviceInput,Stage,Wheels};
use guns_core::{DT,key};

pub(super) fn capture(dir:&str,app:&mut App,stage:&mut Stage,begin:impl Fn(bool,bool,bool)->Wheels) {
    let mut clock=0_u32;
    let mut advance=|app:&mut App,keys,keys_pressed| {
        clock+=1;
        app.advance(f64::from(clock)*DT,&DeviceInput {
            device:Device::Keyboard as u32,keys,keys_pressed,..Default::default()
        });
        app.heard()
    };
    for (weather,storm) in [("clear",false),("storm",true)] {
        for (gear,ski) in [("board",false),("ski",true)] {
            // The same straight approach reaches the lip at four different
            // speeds. Measure the silent interval between loaded edges.
            app.drive(begin(ski,storm,false));
            let mut air=None;
            let (lip,hit)=(1_u32..2200).find_map(|done| {
                let h=advance(app,0,0);
                let edge=if ski {h.snow_skis}else{h.snow_board};
                if done>900 && edge==0. {
                    air.get_or_insert(done);
                    None
                }else{air.map(|start|(start,done))}
            }).expect("missing first Refinery Park jump");
            assert!(hit>lip+123,"{weather} {gear} short flight at {lip}..{hit}");
            let shots=[lip-190,lip-95,lip-10,lip-1,lip,lip+1,lip+14,lip+45,lip+59,lip+84,
                hit-38,hit-10,hit-1,hit,hit+1,hit+2,hit+11,hit+25,hit+52,hit+108];
            let mut trace=Vec::new();
            for view in ["chase","helmet"] {
                let name=format!("{weather}-{gear}-{view}");
                app.drive(begin(ski,storm,view=="helmet"));
                let mut frame=0;
                for done in 1..=shots[shots.len()-1] {
                    // Start the half turn and grab only after takeoff.
                    // Space on the preceding tick would jump from the snow.
                    let tick=done-1;
                    let keys=if (lip..lip+59).contains(&tick) {key::RIGHT|key::SPACE}else{0};
                    let h=advance(app,keys,if tick==lip {keys}else{0});
                    let edge=if ski {h.snow_skis}else{h.snow_board};
                    let sample=[edge,h.snow_powder,h.snow_landing];
                    if view=="chase" {trace.push(sample);}
                    else {assert_eq!(sample,trace[tick as usize],"{name} contact changed at {done}");}
                    if done<shots[0] {continue}
                    let grounded=!(lip..hit).contains(&done);
                    assert_eq!(edge>0.,grounded,"{name} edge at {done}");
                    assert_eq!(h.snow_powder>0.,grounded,"{name} powder at {done}");
                    if done==hit {assert!(h.snow_landing>0.,"{name} missing impact at {done}");}
                    if done==shots[frame] {
                        assert!(app.in_resort());
                        println!("{name}-{frame:02} tick={done} edge={edge:.5} powder={:.5} landing={:.5}",
                            h.snow_powder,h.snow_landing);
                        stage.picture_of(app).save(&format!("{dir}/{name}-{frame:02}.png"));
                        frame+=1;
                    }
                }
                assert_eq!(frame,shots.len());
            }
        }
    }
}
