//! One Refinery Park line, through the same two lenses a player can select.
//! Keep every fifth step from push through recovery, including the straight glide.
use super::{App,Device,DeviceInput,Stage,Wheels};
use guns_core::{DT,key};

pub(super) fn capture(dir:&str,app:&mut App,stage:&mut Stage,begin:impl Fn(bool)->Wheels,carve:impl Fn(u32)->u32) {
    let mut clock=0_u32;
    let mut advance=|app:&mut App,tick:u32,lip:u32| {
        // Read input after `tick` completed steps. Move the usual S turn
        // earlier to allow for the extra speed from a full skating stroke.
        let keys=if tick<92 {key::UP}
            else if (lip..lip+59).contains(&tick) {key::RIGHT|key::SPACE}
            else {carve(tick+150)};
        clock+=1;
        app.advance(f64::from(clock)*DT,&DeviceInput{
            device:Device::Keyboard as u32,keys,keys_pressed:if tick==lip {keys}else{0},..Default::default()
        });
        app.heard()
    };

    // Measure the real jump first. The turn and grab start at the first
    // airborne step, never on the snow where Space would be a jump.
    app.drive(begin(false));
    let mut air=None;
    let (lip,landing)=(1..1800).find_map(|done| {
        let h=advance(app,done-1,1800);
        if done>945 && h.snow_board==0. {
            air.get_or_insert(done);
            None
        }else{air.map(|start|(start,done))}
    }).expect("missing first Refinery Park jump");
    assert!(landing>lip+120,"short flight at {lip}..{landing}");
    println!("nose 180, take-off {lip}, release {}, landing {landing}",lip+59);

    let mut trace=Vec::new();
    for view in ["chase","helmet"] {
        app.drive(begin(view=="helmet"));
        let mut frame=0;
        for done in 1..=landing+240 {
            let h=advance(app,done-1,lip);
            let sample=[h.snow_board,h.board_skid,h.snow_powder,h.snow_landing];
            if view=="chase" {trace.push(sample);}
            else {assert_eq!(sample,trace[done as usize-1],"contact changed with camera at {done}");}
            if done>=600 {
                assert_eq!(h.snow_board>0.,!(lip..landing).contains(&done),"{view} lost the line at {done}");
            }
            if done==landing {assert!(h.snow_landing>0.,"{view} missed the landing impulse");}
            // Align the film to the exact contact tick. Keep the score
            // and the next switch cue visible through two seconds of riding.
            if done%5==landing%5 {
                assert!(app.in_resort());
                println!("{view} frame={frame:04} tick={done} board={:.3} skid={:.3} powder={:.3} landing={:.3}",
                    sample[0],sample[1],sample[2],sample[3]);
                stage.picture_of(app).save(&format!("{dir}/{view}-{frame:04}.png"));
                frame+=1;
            }
        }
    }
}
