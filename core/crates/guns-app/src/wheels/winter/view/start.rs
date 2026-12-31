//! The two trail signs and the lift ticket frame the starting shot.
//! Keep them outside the clear interval in start_camera.
use super::*;
mod sign;
#[cfg(test)] mod tests;

type Ink=[f32;4];
const NIGHT:Ink=[0.005,0.018,0.032,0.97];
const SNOW:Ink=[0.95,0.975,1.,1.];
const OCHRE:Ink=[1.,0.62,0.115,1.];

fn tint(player:usize)->Ink {
    if player==2 {OCHRE}else{[0.28,0.78,0.985,1.]}
}

fn label(o:&mut Overlay,text:&str,[left,cy,span]:[f32;3],height:f32,ink:Ink) {
    let cap=height.min(span/Overlay::figures_width(text,1.).max(1.));
    o.figures(text,[left,cy+cap*0.5],Align::Left,cap,ink);
}

fn end(o:&mut Overlay,text:&str,[right,cy,span]:[f32;3],height:f32,ink:Ink) {
    let cap=height.min(span/Overlay::figures_width(text,1.).max(1.));
    o.figures(text,[right,cy+cap*0.5],Align::Right,cap,ink);
}

fn title(o:&mut Overlay,text:&str,[left,cy,span]:[f32;3],height:f32,ink:Ink) {
    let cap=height.min(span/sign::width(text,1.).max(1.));
    sign::draw(o,text,left,cy,cap,ink);
}

pub(super) fn upper(o:&mut Overlay,s:&Seat,[x,y,w,h]:[f32;4],player:usize,storm:bool) {
    let accent=tint(player);
    let touch=s.device==Device::Touch;
    let exit=match s.device {
        Device::Touch=>"TAP TO EXIT",Device::Remote=>"PLAY  EXIT",Device::Pad=>"B  EXIT",_=>"TAB  EXIT"
    };
    let name=if player==0 {"ALYESKA".into()}else{format!("P{player}  ALYESKA")};
    let sky=if storm {"SNOW"}else{"CLEAR"};
    let cash=format!("{} CR",s.job.wallet.cash);
    let route=if s.drone.active {"SUMMIT DIVE"}else if s.event.active {"SKYLINE"}else if s.boxes.active {"BOX LINE"}else{RUNS[s.run].0};
    let number=if s.drone.active || s.event.active || s.boxes.active {5}else if s.gear<=2 && s.run==4 {6}else{s.run+1};
    let count=if s.gear<=2 {6}else{5};
    let top=y+h*0.034;
    let span=(w*0.464).min(h*0.508);
    let pad=(span*0.053).min(h*0.024);
    let inner=span-pad*2.;
    let left=x+w*0.028;
    let right=x+w*0.972-span;
    let cap=h*0.022;
    // The mastheads lie entirely within the exit strip on a touch screen.
    for (start,activity,text,index,axis) in [
        (left,true,if s.drone.active {"DRONE WING"}else{NAMES[s.gear]},format!("{}/9",s.gear+1),if touch {"TAP LEFT"}else{"LEFT / RIGHT"}),
        (right,false,route,format!("{number}/{count}"),if touch {"TAP RIGHT"}else{"UP / DOWN"}),
    ] {
        let l=start+pad;
        o.panel([start,top],[span,0.184*h],h*0.005,NIGHT);
        let mid=top+h*0.029;
        if activity {
            let m=(inner*0.135).min(h*0.051);
            let peak=|a:f32,b:f32|[l+m*a,mid+m*(b-0.5)];
            for (a,b,c,d) in [(0.,0.74,0.36,0.22),(0.36,0.22,0.73,0.74),
                (0.49,0.57,0.66,0.35),(0.66,0.35,0.96,0.74)] {
                o.line(peak(a,b),peak(c,d),m*0.085,accent);
            }
            title(o,&name,[l+m*1.23,mid,inner*0.665-m*1.23],cap,SNOW);
            end(o,sky,[l+inner,mid,inner*0.295],cap*0.9,accent);
        }else{
            label(o,&cash,[l,mid,inner*0.475],cap,OCHRE);
            end(o,exit,[l+inner,mid,inner*0.48],cap*0.9,SNOW);
        }
        o.panel([l,top+h*0.058],[inner,h*0.0019],0.,[0.16,0.24,0.28,1.]);
        title(o,text,[l,top+h*0.102,inner],h*0.043,SNOW);
        let kind=if activity {"ACTIVITY"}else{"RUN"};
        let hint=if inner<h*0.33 {axis.into()}else{format!("{axis}   {kind}")};
        label(o,&hint,[l,top+h*0.153,inner*0.76],cap*0.89,accent);
        end(o,&index,[l+inner,top+h*0.153,inner*0.195],cap*0.95,SNOW);
    }
}

pub(super) fn lower(o:&mut Overlay,s:&Seat,[x,y,w,h]:[f32;4],player:usize,rival:&str) {
    let j=&s.job;
    let wallet=&j.wallet;
    let accent=tint(player);
    let touch=s.device==Device::Touch;
    let remote=s.device==Device::Remote;
    let keys=matches!(s.device,Device::None|Device::Keyboard);
    let (action,select)=match s.device {
        Device::Touch=>("TAP","TAP"),Device::Pad=>("A","LB"),Device::Remote=>("CLICK","CLICK TOP"),_=>("SPACE","J")
    };
    let brief=match s.gear {
        SLED=>"DELIVER SUPPLIES TO THE SUMMIT",
        GROOM=>"CUT CORDUROY ON 60 PERCENT OF THE RUN",
        CAT=>"STOP FOR 3 SKIERS  /  DROP AT SUMMIT",
        HELI=>"FLY TO THE DROP  /  RIDE INCLUDED",
        PILOT=>"DELIVER THE VIPS  /  CRASH COSTS 75 CR",
        GUIDE=>"GUIDE THE VIPS  /  LAWSUIT COSTS 95 CR",
        _=>""
    };
    let mut detail=String::new();
    let heading=if s.drone.active {
        detail=format!("STEER THROUGH RINGS  /  {action}  BOOST");
        format!("{select}   SWITCH TO SKYLINE")
    }else if s.boxes.active {
        "FOUR BOXES  /  LAND TO SCORE".into()
    }else if s.event.active {
        detail="SUMMIT DROP  /  TOW CABLE  /  TOWN GREEN".into();
        format!("{select}   SWITCH TO DRONE WING")
    }else if s.gear==GUIDE {
        let c=s.client();
        let stars=wallet.ratings[j.client];
        let review=if stars==0 {"NEW".into()}else{format!("YOUR RATING {stars}/5")};
        detail=format!("{}   +{} CR   /   {review}",c.request.label(),c.request.tip());
        format!("{select}   {}   /   {}   /   SKILL {}/5",c.name,c.tag,c.skill)
    }else if s.gear>=SLED {brief.into()}else if !rival.is_empty() {
        format!("{select}   {rival}")
    }else{format!("{select}   RACE THE LOCALS    {} W   {} L",wallet.wins,wallet.losses)};
    if s.freestyle() && !s.boxes.active {
        detail=if touch {"DRAG TO SPIN  /  TAP IN AIR TO GRAB".into()}
            else{format!("TURN TO SPIN  /  HOLD {action} IN AIR TO GRAB")};
    }
    let hint=if s.gear==GUIDE {brief}else if !j.receipt.is_empty() {&j.receipt}
        else if s.boxes.active {
            if touch {"DRAG UP OR DOWN TO PRESS  /  TAP TO POP"}
            else if keys || remote {"UP OR DOWN TO PRESS  /  LEFT OR RIGHT TO BALANCE"}
            else {"RT NOSE  /  LT TAIL  /  STICK TO BALANCE"}
        }else if s.drone.active {"DOWN TO FLARE  /  LAND ON SKIS IN BLUE"}
        else if s.event.active {if keys {"HOLD UP TO DIVE  /  LAND ON GOLD"}else{"DIVE THROUGH RINGS  /  LAND ON GOLD"}}
        else if s.gear==2 && s.run==PARK {"NEXT RUN  /  SKYLINE PRECISION EVENT"}
        else if s.gear<2 && s.run==PARK && s.stake()==0 {"NEXT RUN  /  BOX LINE"}
        else if touch && s.gear==PILOT {"DRAG TO FLY  /  TAP OFFERS FOR TIPS"}
        else if touch && s.gear==HELI {"TAP TO SKIP THE FLIGHT"}
        else if keys {"T  WEATHER    R  RESET"}else if touch {"DRAG TO STEER"}else if remote {"PLAY  RESET"}
        else{"RB  WEATHER    X  RESET"};
    let price=if s.wage()>0 {format!("PAY  {} CR  +  FREE RIDE",s.wage())}
        else if s.fare()==0 {format!("USE PASS  /  {} LEFT",wallet.passes)}else{format!("TICKET  {} CR",s.fare())};

    // On a narrow or touch pane stack the ticket below the race picker.
    // Its top line remains in the original vertical tap zone (63.5–74.5%).
    let stacked=touch || w<h*1.28;
    let span=if stacked {(w*0.944).min(h*0.98)}else{(w*0.944).min(h*1.385)};
    let left=x+(w-span)*0.5;
    let gap=h*0.009;
    let width=if stacked {span}else{span*0.68};
    let pad=(width*0.04).min(h*0.029);
    let top=y+h*if stacked {0.669}else{0.79};
    let height=h*if stacked {0.128}else{0.16};
    o.panel([left,top],[width,height],h*0.005,NIGHT);
    let row=|o:&mut Overlay,text:&str,at:f32,size:f32,color| {
        label(o,text,[left+pad,top+height*at,width-2.*pad],h*size,color);
    };
    let centre=top+height*if detail.is_empty() {0.32}else{0.205};
    title(o,&heading,[left+pad,centre,width-2.*pad],h*0.027,accent);
    if detail.is_empty() {
        row(o,hint,0.70,0.021,SNOW);
    }else{
        row(o,&detail,0.51,0.0205,SNOW);
        row(o,hint,0.805,0.019,SNOW);
    }
    let [tx,ty,tw,th]=if stacked {[left,top+height+gap,span,h*0.117]}
        else{[left+width+gap,top,span-width-gap,height]};
    o.panel([tx,ty],[tw,th],h*0.005,accent);
    let dark=[0.004,0.015,0.026,1.];
    let text=format!("{action}  START");
    let size=(th*0.296).min(tw*0.89/sign::width(&text,1.));
    sign::draw(o,&text,tx+(tw-sign::width(&text,size))*0.5,ty+th*0.345,size,dark);
    let size=(th*0.163).min(tw*0.90/sign::width(&price,1.));
    sign::draw(o,&price,tx+(tw-sign::width(&price,size))*0.5,ty+th*0.731,size,dark);
}
