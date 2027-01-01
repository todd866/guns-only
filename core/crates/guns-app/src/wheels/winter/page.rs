//! One view of the hill in each pane, independent of the camera.
use super::*;
use super::super::atlas::clock;
use crate::{glass::{self,Glass},sheet,sheet::{GOLD,WHITE},words};
use guns_render::overlay::{Align,Ink,Overlay,HEIGHT};
mod next;
use next::Next;
mod tickets;

type Area=[f32;4];
/// The same miles an hour as on the road up here.
const MPH:f64=2.236_936;

fn shown(text:&str)->String {words::shown(text).into_owned()}

fn card(o:&mut Overlay,area:Area) {
    let [l,t,r,b]=area;
    o.keep(area);
    sheet::card(o,[l,t],[r-l,b-t]);
}

fn label(o:&mut Overlay,a:Area,text:&str,size:f32,ink:Ink) {
    let [l,_,r,_]=a;
    let size=size.min(0.92*(r-l)/Overlay::text_width(text,1.).max(1.));
    o.text(text,[(l+r)*0.5,sheet::middle(a,size)],Align::Middle,size,ink);
}

fn action(d:Device)->&'static str {
    match d {Device::Pad=>"A",Device::Touch=>"TAP",Device::Remote=>"RING",_=>"SPACE"}
}

fn select(d:Device)->&'static str {
    match d {Device::Pad=>"LB",Device::Touch=>"TAP",Device::Remote=>"TOP",_=>"J"}
}

#[derive(Clone,Copy)]
struct Room {
    edges:Area,
    k:f32,
    finger:f32,
    player:usize,
}

impl Room {
    fn new([x,y,w,h]:Area,g:Option<Glass>,player:usize)->Self {
        let inset=0.034*w.min(h);
        let edges=if let Some(glass)=g {
            glass.clear(w)
        }else{[x+inset,y+inset,x+w-inset,y+h-inset]};
        let k=glass::marks(g.as_ref()).min(w/660.).min(h/730.)
            *if player==0 {1.}else{0.84};
        Self{edges,k,finger:g.map_or(0.,|g|g.unit()*sheet::FINGER),player}
    }

    fn name(self,name:&str)->String {
        if self.player==0 {name.into()}else{format!("P{}  {name}",self.player)}
    }

    fn target(self)->Area {
        let [l,t,r,_]=self.edges;
        let width=(334.*self.k).min((r-l)*0.48);
        [l,t,l+width,t+self.finger.max(53.*self.k)]
    }

    fn destination(self,o:&mut Overlay,s:&Seat,n:&Next) {
        let [l,t,r,b]=self.target();
        let k=self.k;
        let choice=!n.choice.is_empty();
        let meter=n.needle.is_some() || n.boost.is_some();
        let extra=if choice {self.finger.max(48.*k)}else if meter {32.*k}else{0.};
        card(o,[l,t,r,b+extra]);
        let name=if s.job.offer==0 {format!("{}   {:.0} m",n.name,n.metres.max(0.))}else{n.name.clone()};
        label(o,[l,t,r,b],&self.name(&name),30.*k,WHITE);
        if choice {
            let a=[l,b,r,b+extra];
            if s.freestyle() && !s.boxes.active && (s.ticks<720 || s.device==Device::Touch) {
                let key=if s.device==Device::Remote {"DOWN"}else{select(s.device)};
                keyed(o,a,key,&n.choice,k*0.98,false);
            }else{label(o,a,&n.choice,24.*k,GOLD);}
        }else if let Some(angle)=n.needle {
            meter_line(o,[l,b,r,b+extra],k,0.14,angle);
        }else if let Some(boost)=n.boost {
            let y=b+12.*k;
            let x=l+20.*k;
            let end=r-20.*k;
            o.line([x,y],[end,y],5.*k,WHITE);
            if boost>0. {o.line([x,y],[x+(end-x)*boost,y],7.*k,GOLD);}
        }
    }

    fn time(self,o:&mut Overlay,s:&Seat,n:&Next) {
        let [l,t,r,_]=self.edges;
        let k=self.k;
        let width=if n.gap.is_some() {356.}else if n.points.is_some() {300.}else{184.};
        let x=r-(width*k).min((r-l)*0.48);
        let b=t+self.finger.max(53.*k);
        let bottom=b+if n.gap.is_some() {44.*k}else{0.};
        card(o,[x,t,r,bottom]);
        let mut line=clock(s.ticks);
        if let Some(p)=n.points {line.push_str(&format!("   {p} pts"));}
        label(o,[x,t,r,b],&line,29.*k,WHITE);
        if let Some((gap,ahead))=&n.gap {label(o,[x,b,r,bottom],gap,25.*k,if *ahead {GOLD}else{WHITE});}
    }

    fn speed(self,o:&mut Overlay,s:&Seat,n:&Next) {
        let [_,_,r,b]=self.edges;
        let k=self.k;
        let speed=s.rider.speed()*MPH;
        let (x,y)=(r-105.*k,b-162.*k);
        o.keep([x-103.*k,y-103.*k,x+103.*k,y+103.*k]);
        sheet::dial(o,[x,y],k,&sheet::Dial{number:&format!("{speed:.0}"),unit:"MPH",small:(18.*k).max(16.),above:None,share:speed/75.});
        let word=match n.height {Some(h)=>format!("{h:.0} m high"),None=>format!("{:.0} m left",n.left)};
        sheet::reading(o,[x,b-26.*k],0.92*k,&word,false);
    }

    fn cue(self,o:&mut Overlay,n:&Next) {
        let [l,t,r,b]=self.edges;
        let k=self.k;
        let narrow=r-l<(b-t)*0.75;
        let half=if narrow {(r-l)*0.45}else{((r-l)*0.5-216.*k).min(350.*k)};
        let mid=(r+l)*0.5;
        // Below the tips on the powered approach. On a tall phone the
        // centre line is above the dial, with room for a long trick.
        let y=b-if narrow {300.*k}else if self.finger>0. {34.*k}else{85.*k};
        if let Some((name,error))=&n.flight {
            let w=half.min(154.*k);
            let area=[mid-w,y-120.*k,mid+w,y-39.*k];
            card(o,area);
            label(o,[mid-w,area[1],mid+w,y-78.*k],name,25.*k,WHITE);
            meter_line(o,[mid-w,y-78.*k,mid+w,area[3]],k,(park::WINDOW/std::f64::consts::FRAC_PI_2) as f32,*error);
        }
        if n.cue.is_empty() {return}
        let size=(32.*k).min(1.8*half/Overlay::text_width(&n.cue,1.).max(1.));
        let w=(Overlay::text_width(&n.cue,size)*0.5+20.*k).min(half);
        let h=if n.landed {27.*k}else{23.*k};
        let area=[mid-w,y-h,mid+w,y+h];
        if n.landed {
            card(o,area);
            if size<22.*k && let Some((at,_))=n.cue.match_indices(' ').min_by_key(|(i,_)|i.abs_diff(n.cue.len()/2)) {
                let (first,last)=n.cue.split_at(at);
                label(o,[area[0],area[1],area[2],y],first,22.*k,GOLD);
                label(o,[area[0],y,area[2],area[3]],last.trim(),22.*k,GOLD);
            }else{label(o,area,&n.cue,size,GOLD);}
        }else{
            o.keep(area);
            sheet::cue_at(o,area,&n.cue,size,false);
        }
    }

    fn ride(self,o:&mut Overlay,s:&Seat) {
        let n=Next::read(s);
        self.destination(o,s,&n);
        self.time(o,s,&n);
        self.speed(o,s,&n);
        self.cue(o,&n);
        let [l,_,r,b]=self.edges;
        let k=self.k;
        let key=action(s.device);
        if s.device==Device::Touch {
            self.touch_keys(o,s);
            if s.ticks<720 && s.job.offer==0 {
                let verb=match s.gear {
                    GROOM=>"Blade",CAT|SLED=>"Reverse",HELI=>"Skip",PILOT=>"Climb",
                    2 if s.drone.active=>"Boost",2=>"Wing",_=>"Jump",
                };
                let key=if s.gear==PILOT {"UP"}else{"TAP"};
                let h=self.finger.max(56.*k);
                let narrow=r-l<(b-self.edges[1])*0.75;
                let x=if narrow {(l+r)*0.5}else{l+260.*k};
                let max=if narrow {r-l-440.*k}else{240.*k};
                sheet::keys(o,x,b-h*0.5,max,h/56.,&[(key,verb)]);
            }
        }else if s.job.offer>0 && s.ticks<720 {
            sheet::keys(o,(l+r)*0.5,b-30.*k,r-l-440.*k,k,&[(key,"Accept")]);
        }else if s.ticks<720 {
            let (stick,brake,view)=match s.device {
                Device::Pad=>("STICK","LT","Y"),Device::Remote=>("RING","DOWN","UP"),_=>("SLIDE","DOWN","C"),
            };
            let verb=match s.gear {
                GROOM=>"Blade",CAT|SLED=>"Reverse",HELI=>"Skip",PILOT=>"Climb",
                2 if s.drone.active=>"Boost",2=>"Wing",_=>"Jump",
            };
            let mut keys=vec![];
            if s.gear!=HELI {keys.push((stick,"Steer"));}
            if !matches!(s.gear,HELI|PILOT) {keys.push((brake,if s.gear==2 {"Flare"}else{"Brake"}));}
            keys.push((if s.gear==PILOT {"UP"}else{key},verb));
            if s.can_look() && !s.freestyle() && (s.device!=Device::Remote || s.rider.grounded) {
                keys.push((view,"View"));
            }
            sheet::keys(o,(l+r)*0.5-105.*k,b-30.*k,r-l-230.*k,k,&keys);
        }
    }
}

fn meter_line(o:&mut Overlay,[l,t,r,b]:Area,k:f32,window:f32,angle:f32) {
    let (x,y)=((l+r)*0.5,(t+b)*0.5);
    let half=(r-l)*0.42;
    o.line([x-half,y],[x+half,y],2.*k,WHITE);
    o.line([x-half*window,y],[x+half*window,y],6.*k,GOLD);
    let needle=x+half*angle.clamp(-1.,1.);
    o.line([needle,y-11.*k],[needle,y+11.*k],4.*k,WHITE);
}

fn keyed(o:&mut Overlay,a:Area,key:&str,text:&str,k:f32,lit:bool) {
    let [l,t,r,b]=a;
    let ink=sheet::row(o,a,lit);
    if key=="TAP" {
        if !lit {sheet::touch(o,a);}
        label(o,a,text,29.*k,ink);
    }else{
        let k=k.min((r-l)*0.9/(sheet::cap_width(key,1.)+14.+Overlay::text_width(text,27.)));
        let x=l+((r-l)-sheet::cap_width(key,k)-14.*k-Overlay::text_width(text,27.*k))*0.5;
        let width=sheet::cap(o,[x,(t+b)*0.5-20.*k],k,key,true);
        o.text(text,[x+width+14.*k,sheet::middle(a,27.*k)],Align::Left,27.*k,ink);
    }
}

impl Resort {
    #[cfg(test)]
    pub(crate) fn overlay(&self,display:(u32,u32),seats:usize)->Overlay {self.page(display,seats,None)}

    pub(crate) fn page(&self,display:(u32,u32),seats:usize,g:Option<Glass>)->Overlay {
        let mut o=Overlay::new(display);
        for (i,pane) in guns_render::panes::cut(display,seats).into_iter().enumerate() {
            let area=pane.map(|n|n as f32*HEIGHT/display.1.max(1) as f32);
            let room=if seats==1 {Room::new(area,g,0)}else{Room::new(area,None,i+1)};
            let s=&self.seats[i];
            if s.away {room.away(&mut o,s);continue}
            match s.phase {
                Phase::Ready=>room.start(&mut o,s),
                Phase::Lift=>room.lift(&mut o,s),
                Phase::Finish=>room.finish(&mut o,s),
                Phase::Down(_) if s.drone.active=>room.finish(&mut o,s),
                _=>room.ride(&mut o,s),
            }
        }
        o
    }
}

pub(super) use tickets::{offered,tap};
#[cfg(test)] mod tests;
