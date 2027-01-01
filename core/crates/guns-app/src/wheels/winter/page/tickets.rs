use super::*;

fn kit(s:&Seat)->String {
    if s.drone.active {"Drone wing".into()}else{shown(NAMES[s.gear])}
}

fn route(s:&Seat)->String {
    if s.drone.active {"Summit Dive".into()}else if s.event.active {"Skyline".into()}
    else if s.boxes.active {"Box line".into()}else{shown(RUNS[s.run].0)}
}

fn brief(s:&Seat)->String {
    if s.drone.active {return "Eleven rings".into()}
    if s.event.active {return "Nine gates, long air".into()}
    if s.boxes.active {return "Four boxes".into()}
    if s.freestyle() {return "Four jumps".into()}
    match s.gear {
        2 if s.run==PARK=>"Land in the ring".into(),
        2=>"Fly and land on skis".into(),
        SLED=>"Ride to the summit".into(),
        GROOM=>"Groom the trail".into(),
        CAT=>"Take the guests uphill".into(),
        HELI=>"Fly up and ski down".into(),
        PILOT=>"Land on the pad".into(),
        GUIDE=>shown(s.client().request.label()),
        _=>{
            let count=(0..).take_while(|&i|gate(s.run,i)[1]<ENDS[s.run]).count();
            format!("{count} gates")
        }
    }
}

fn browse(s:&Seat)->String {
    if s.gear==GUIDE {format!("{}   {}",shown(s.client().name),shown(s.client().tag))}
    else if s.event.active {"Drone wing".into()}
    else if s.drone.active {"Speed wing".into()}
    else if s.boxes.active || s.machine() {String::new()}
    else if s.stake()>0 {format!("{}   {} cr",shown(park::LOCALS[s.job.rival]),s.stake())}
    else{"Solo".into()}
}

pub(super) struct Ticket {
    area:Area,
    step:f32,
    k:f32,
}

impl Ticket {
    pub(super) fn row(&self,i:usize)->Area {
        let [l,t,r,_]=self.area;
        let y=t+self.step*i as f32;
        [l+8.*self.k,y+3.*self.k,r-8.*self.k,y+self.step-3.*self.k]
    }

    fn arrows(&self,o:&mut Overlay,i:usize,name:&str,keys:[&str;2],touch:bool) {
        let a=self.row(i);
        let [l,t,r,b]=a;
        let k=self.k;
        if touch {sheet::touch(o,a);}
        sheet::cap(o,[l+9.*k,(t+b)*0.5-20.*k],k,keys[0],true);
        sheet::cap(o,[r-49.*k,(t+b)*0.5-20.*k],k,keys[1],true);
        label(o,[l+51.*k,t,r-51.*k,b],name,30.*k,WHITE);
    }
}

impl Room {
    fn above(self,s:&Seat)->bool {
        let [l,t,r,b]=self.edges;
        r-l<(b-t)*1.15 && (s.gear==2 && !s.drone.active && !s.event.active ||
            s.phase==Phase::Ready && matches!(s.gear,SLED|GROOM|CAT))
    }

    pub(super) fn ticket(self,s:&Seat,finish:bool,count:usize)->Ticket {
        let [l,t,r,b]=self.edges;
        let narrow=r-l<(b-t)*1.15;
        let width=if narrow {(r-l).min(535.*self.k)}else{(r-l).min(1220.*self.k)*0.37};
        let k=self.k.min(width/387.);
        let share=if self.above(s) {0.225}else{0.31};
        let k=if narrow && self.finger==0. {k.min((b-t)*share/(62.*count as f32))}else{k};
        let step=(62.*k).max(self.finger+6.*k).min((b-t)/count as f32);
        let h=step*count as f32;
        let x=if narrow {(l+r-width)*0.5}else if finish {r-width}else{l};
        let y=if self.above(s) {t}else if narrow {b-h}else{(t+b-h)*0.5};
        Ticket{area:[x,y,x+width,y+h],step,k}
    }

    pub(super) fn start(self,o:&mut Overlay,s:&Seat) {
        let other=browse(s);
        let last=if other.is_empty() {3}else{4};
        let ticket=self.ticket(s,false,last+1);
        let k=ticket.k;
        let touch=s.device==Device::Touch;
        card(o,ticket.area);
        ticket.arrows(o,0,&self.name(&kit(s)),["LEFT","RIGHT"],touch);
        ticket.arrows(o,1,&route(s),["UP","DOWN"],touch);
        if !other.is_empty() {keyed(o,ticket.row(2),select(s.device),&other,k,false);}
        let info=if s.job.receipt.is_empty() {brief(s)}else{"Take a paid job".into()};
        let [l,t,r,b]=ticket.row(last-1);
        // What there is to do, then what is in the pocket. The price stands on the button that spends it.
        let purse=r-104.*k;
        label(o,[l,t,purse,b],&info,25.*k,WHITE);
        label(o,[purse,t,r,b],&format!("{} cr",s.job.wallet.cash),25.*k,GOLD);
        let go=if s.fare()==0 {"Start".into()}else{format!("Start    {} cr",s.fare())};
        keyed(o,ticket.row(last),action(s.device),&go,k,true);
        if touch {self.touch_keys(o,s);}
    }

    pub(super) fn finish(self,o:&mut Overlay,s:&Seat) {
        let failed=s.job.failed || matches!(s.phase,Phase::Down(_));
        let next=if s.awaiting_result() {"Waiting"}else if failed || s.drone.active {"Again"}
            else if s.machine() {if s.drop_gear==1 {"Get board"}else{"Get skis"}}else{"Lift"};
        let score=if s.freestyle() || s.event.active || s.drone.active {format!("{} pts",s.points)}
            else{clock(if s.stake()>0 {s.race_time()}else{s.ticks})};
        let mut lines=Vec::new();
        if s.freestyle() {
            for (i,entry) in s.line.card.iter().enumerate() {
                let (name,points)=if s.boxes.active {
                    s.boxes.card[i].map(|c|(c.label(s.gear==1),c.points))
                }else{entry.map(|e|{
                    let name=if e.miss==park::Miss::None {e.trick.name(s.gear==1)}else{"Fall".into()};
                    let name=if e.bonus>0 {format!("{name}  (+{} BONUS)",e.bonus)}else{name};
                    (name,e.points)
                })}.unwrap_or(("Missed".into(),0));
                lines.push(format!("{}    {}    {points}",i+1,shown(&name).replace(" M "," m ")));
            }
        }else if s.gear==GUIDE {
            lines.push(shown(if failed {s.client().bad}else{s.client().good}));
            lines.push(format!("{}   {} of 5",shown(s.client().name),s.job.wallet.ratings[s.job.client]));
        }else if s.gear==2 {
            if s.drone.active || s.event.active {lines.push(format!("{} gates",if s.drone.active {s.gates}else{s.event.hits}));}
            if let Some(d)=s.flight.touchdown {lines.push(format!("{d:.1} m from centre"));}
        }else if s.gear<2 {
            lines.push(format!("{} of {} gates",s.gates,s.next));
            if s.stake()>0 && s.penalty()>0 {lines.push(format!("Penalty  +{} s",s.penalty()));}
        }
        let title=if s.job.receipt.starts_with("WON") {"Won".into()}
            else if s.job.receipt.starts_with("LOST") {"Lost".into()}
            else if s.job.receipt.starts_with("DRAW") {"Draw".into()}
            else if failed && s.drone.active {shown(s.drone.reason)}
            else if failed && s.gear==GROOM {"Trail unfinished".into()}
            else if failed {"Run ended".into()}else if s.gear==PILOT {"Landed".into()}
            else if s.machine() {kit(s)}else if s.gear==GUIDE {"Party home".into()}else{route(s)};
        let end=lines.len()+1;
        let ticket=self.ticket(s,true,end+1);
        let k=ticket.k;
        card(o,ticket.area);
        label(o,ticket.row(0),&self.name(&format!("{title}   {score}")),29.*k,GOLD);
        for (i,line) in lines.iter().enumerate() {label(o,ticket.row(i+1),line,25.*k,WHITE);}
        let receipt=s.job.receipt.split_whitespace().find(|word|word.starts_with(['+','-']));
        let text=receipt.map_or_else(||next.into(),|amount|format!("{next}    {amount} cr"));
        if s.awaiting_result() {label(o,ticket.row(end),next,26.*k,WHITE);}
        else{keyed(o,ticket.row(end),action(s.device),&text,k,true);}
        if s.device==Device::Touch {self.touch_keys(o,s);}
    }

    pub(super) fn lift(self,o:&mut Overlay,s:&Seat) {
        let [l,t,r,_]=self.edges;
        let k=self.k;
        let i=LIFT[s.run];
        let seconds=((1.-s.lift)*lift::rope(i).seconds).ceil() as u32;
        let name=self.name(&format!("{}    {}:{:02}",shown(LIFTS[i].0),seconds/60,seconds%60));
        let right=(l+470.*k).min(r);
        let mid=t+58.*k;
        let bottom=mid+(58.*k).max(self.finger);
        card(o,[l,t,right,bottom]);
        label(o,[l,t,right,mid],&name,28.*k,WHITE);
        let view=match s.device {Device::Pad=>"Y",Device::Touch=>"TAP",Device::Remote=>"UP",_=>"C"};
        keyed(o,[l,mid,(l+right)*0.5,bottom],action(s.device),"Skip",k,false);
        keyed(o,[(l+right)*0.5,mid,right,bottom],view,"View",k,false);
    }

    pub(super) fn away(self,o:&mut Overlay,s:&Seat) {
        let [l,t,r,_]=self.edges;
        let y=t+66.*self.k;
        let pad=if s.releasing {crate::couch::LocalPad::Held}else{crate::couch::LocalPad::Missing};
        let state=if s.phase==Phase::Lift {"Still on lift"}else{"Paused"};
        let line=format!("{}   {}",self.name(state),shown(pad.hint().unwrap()));
        o.keep([l,t,r,y+16.]);
        crate::wheels::page::prompt_strip(o,&line,[(l+r)*0.5,y],r-l,25.*self.k,GOLD);
    }

    fn controls(self,s:&Seat)->[Area;2] {
        let [l,t,r,b]=self.edges;
        let h=self.finger.max(56.*self.k);
        let w=(125.*self.k).max(h);
        let y=if matches!(s.phase,Phase::Ready|Phase::Finish) {
            if self.above(s) {b-h}else{t}
        }else{t+h+58.*self.k};
        // The six-row finish can reach the upper edge on a wide phone.
        let x=if s.phase==Phase::Finish && r-l>=(b-t)*1.15 {l}else{r-w};
        [[l,b-h,l+w,b],[x,y,x+w,y+h]]
    }

    fn offer(self)->Area {
        let [l,_,r,b]=self.target();
        let top=b+self.finger.max(48.*self.k)+8.*self.k;
        [l,top,r,top+self.finger]
    }

    pub(super) fn touch_keys(self,o:&mut Overlay,s:&Seat) {
        let [view,reset]=self.controls(s);
        if s.job.offer>0 {
            let a=self.offer();
            card(o,a);
            sheet::row(o,a,true);
            label(o,a,"Accept",25.*self.k,sheet::DARK);
        }
        if s.can_look() && s.phase==Phase::Riding {
            card(o,view);
            label(o,view,"View",26.*self.k,WHITE);
        }
        card(o,reset);
        label(o,reset,if s.phase==Phase::Ready {"Exit"}else{"Reset"},26.*self.k,WHITE);
    }
}

pub(in super::super) fn offered(wide:f32,g:Glass,d:&DeviceInput)->bool {
    glass::under(&Room::new([0.,0.,wide,HEIGHT],Some(g),0).offer(),wide,d)
}

/// Resolve a tap in the very same room that drew the page. A tap on
/// ordinary snow still jumps, and second-thumb offers keep their latch.
pub(in super::super) fn tap(s:&Seat,wide:f32,g:Glass,mut d:DeviceInput)->DeviceInput {
    let room=Room::new([0.,0.,wide,HEIGHT],Some(g),0);
    if d.pressed&button::A==0 || d.touching!=0 {return d}
    let hit=|a|glass::under(&a,wide,&d);
    let [view,reset]=room.controls(s);
    let k=if s.phase==Phase::Lift {
        let [l,t,r,_]=room.edges;
        let right=(l+470.*room.k).min(r);
        let y=t+58.*room.k;
        if hit([(l+right)*0.5,y,right,y+(58.*room.k).max(room.finger)]) {key::C}else{key::SPACE}
    }else if hit(reset) {
        if s.phase==Phase::Ready {key::TAB}else{key::R}
    }else if s.phase==Phase::Ready {
        let last=if browse(s).is_empty() {3}else{4};
        let ticket=room.ticket(s,false,last+1);
        let left=d.touch[0]<(ticket.area[0]+ticket.area[2])/wide-1.;
        if hit(ticket.row(0)) {if left {key::LEFT}else{key::RIGHT}}
        else if hit(ticket.row(1)) {if left {key::UP}else{key::DOWN}}
        else if hit(ticket.row(2)) && last==4 {key::J}
        else if hit(ticket.row(last)) {key::SPACE}else{0}
    }else if s.phase==Phase::Finish {
        let rate=s.gear==GUIDE && hit(room.ticket(s,true,4).row(2));
        let wave=s.event.active && (0.47..=0.78).contains(&d.touch[1]) && d.touch[0]>0.;
        if rate || wave {key::J}else{key::SPACE}
    }else if s.phase==Phase::Riding && s.can_look() && hit(view) {key::C}
    else if s.phase==Phase::Riding && s.freestyle() && !s.boxes.active && s.rider.grounded {
        let [l,_,r,b]=room.target();
        if s.rider.z<hill::JUMPS[3] && hit([l,b,r,b+room.finger.max(48.*room.k)]) {key::J}else{key::SPACE}
    }else{return d};
    d.pressed&=!button::A;
    d.keys_pressed|=k;
    d
}

#[test]
fn reset_stays_off_the_four_jump_ticket_and_returns_to_the_start() {
    for (width,tall,edges) in [(390.,844.,[0.,47.,0.,34.]),(844.,390.,[47.,0.,47.,21.])] {
        let g=Glass{tall,edges};
        let wide=width*g.unit();
        let room=Room::new([0.,0.,wide,HEIGHT],Some(g),0);
        let mut s=Seat::new(1,0.);
        s.device=Device::Touch;
        s.run=PARK;
        s.phase=Phase::Finish;
        let [l,t,r,b]=room.controls(&s)[1];
        let [x,y,_,_]=room.ticket(&s,true,6).area;
        assert!(r<x || b<y);
        let d=DeviceInput{device:Device::Touch as u32,pressed:button::A,
            touch:[(l+r)/wide-1.,1.-(t+b)/HEIGHT],..Default::default()};
        s.read(tap(&s,wide,g,d));
        assert_eq!(s.phase,Phase::Ready);
    }
}
