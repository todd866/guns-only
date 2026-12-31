//! Compare the same 120 Hz steps through both cameras. Use `indy` for
//! the 540 or `nose` for a straight jump. Append `film` for both replays.
use super::{App,DeviceInput,Stage,Wheels};
use guns_core::{DT,key};

type Jump=(u32,u32);

pub(super) fn capture(dir:&str,app:&mut App,stage:&mut Stage,[first,next]:[Jump;2],args:&[String],
    approach:impl Fn(&str,bool,u32)->Wheels,input:impl Fn(&str,Jump,u32)->DeviceInput) {
    let nose=args[0]=="nose";
    let film=args.get(1).is_some_and(|s|s=="film");
    let mut clock=0_u32;
    let mut landed=None;
    for (run,arc) in [("first",first),("switch",next),("miss",first)] {
        let (lip,landing)=arc;
        let switch=run=="switch";
        let grip=if nose {"b-nose"}else if switch {"b-switch"}else{"b-indy"};
        let short=if nose {35}else{20};
        let release=if run=="miss" {lip+short}else{landing-24};
        // From switch the first touch coincides with the scoring step.
        // Delay the close view three steps, then sample the opposite half turn.
        let (touch,holds)=if nose {(if switch {21}else{18},[36,56,136])}
            else if switch {(21,[74,86,110])}else{(18,[28,50,136])};
        let shots:&[(u32,&str)]=if run=="miss" {
            &[(release,"short"),(release+2,"open"),(release+14,"clear"),(landing,"land")]
        }else{
            &[(lip,"before"),(lip+touch/2,"reach"),(lip+touch,"touch"),(lip+touch+3,"secure"),
              (lip+holds[0],"hold-a"),(lip+holds[1],"hold-b"),(lip+holds[2],"hold-c"),
              (release,"held"),(release+2,"open"),(release+14,"clear"),(landing,"land")]
        };
        let rolling=film && run=="first";
        let start=lip-if rolling {240}else{55};
        let runout=if rolling {120}else{30};
        let mut trace=Vec::new();
        for view in ["chase","helmet"] {
            app.drive(approach(grip,view=="helmet",start));
            let mut frame=0;
            for tick in start..=landing+runout {
                let mut controls=input(grip,arc,tick);
                if nose {
                    // Keep the 180 on the approach to jump two. From
                    // here on only the hand moves, with no spin input.
                    controls.keys&=key::SPACE;
                    controls.keys_pressed&=key::SPACE;
                }
                if tick>=release {controls.keys&=!key::SPACE;}
                clock+=1;
                app.advance(f64::from(clock)*DT,&controls);
                let done=tick+1;
                let h=app.heard();
                let contact=[h.snow_board,h.board_skid,h.snow_powder,h.snow_landing];
                if view=="chase" {trace.push(contact);}
                else {assert_eq!(contact,trace[(tick-start) as usize],"{run} changed with camera at {done}");}
                assert_eq!(h.snow_board>0.,!(lip..landing).contains(&done),"{run} {view} snow contact at {done}");
                if done==landing {
                    assert!(h.snow_landing>0.,"{run} {view} missed impact");
                    // Same spin and clock. Only the scored grab changes the landing HUD.
                    if view=="chase" && !switch {
                        let hud=app.overlay((960,540));
                        if run=="first" {landed=Some(hud);}
                        else {assert!(landed.as_ref()!=Some(&hud),"{short}-tick grab scored like a hold");}
                    }
                }
                // An optional continuous pass lets a reviewer watch
                // the transition into and out of the hold at 30 fps.
                if rolling && (tick-start).is_multiple_of(4) {
                    let index=(tick-start)/4;
                    stage.picture_of(app).save(&format!("{dir}/{view}-{index:04}.png"));
                }
                if let Some(&(at,phase))=shots.get(frame) && done==at {
                    assert!(app.in_resort());
                    let name=format!("{run}-{view}-{frame:02}-{phase}");
                    println!("{name} tick={done} after_lip={}",done-lip);
                    stage.picture_of(app).save(&format!("{dir}/{name}.png"));
                    frame+=1;
                }
            }
            assert_eq!(frame,shots.len());
        }
    }
}
