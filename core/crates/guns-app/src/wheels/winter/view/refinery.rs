//! Keep the park landing, hands and ski tips visible. Only the instruments
//! move between cameras. Scoring and recovery use one forecast on every run.
use super::*;
use guns_render::overlay::Ink;

pub(super) struct Flight {
    pub cue:&'static str,
    pub color:Ink,
    pub turn:&'static str,
    pub angle:f64,
    pub target:i32,
    pub time:f64,
    pub error:f64,
    pub rescue:bool,
    pub double:bool,
}

impl Flight {
    pub fn read(s:&Seat)->Self {
        let (projection,miss)=s.release();
        let error=park::error(s.line.alignment(projection));
        let target=park::halves(projection).abs()*180;
        let stable=miss==park::Miss::None;
        let color=if stable {[0.45,1.,0.74,1.]}else{[1.,0.64,0.27,1.]};
        let rescue=miss==park::Miss::Flip && s.tuck_lands(s.flip_phase);
        let double=stable && target==0 && s.can_double() && s.tuck_lands(0.);
        let cue=match miss {
            park::Miss::Impact=>"HARD LANDING",
            park::Miss::Flip if rescue && s.grab=>"HOLD TUCK",
            park::Miss::Flip if rescue=>"TUCK NOW",
            park::Miss::Flip=>"SHORT FLIP",
            park::Miss::Spin if target>0 && s.rate.abs()>0.1 && error*s.rate>0.=>"CHECK SPIN",
            park::Miss::Spin=>"KEEP TURNING",
            _ if s.input.turn.abs()>0.1 && target>0=>"RELEASE",
            _ if double=>"DOUBLE READY",
            _ if s.flip!=0=>"FLIP SET",
            _ if target>0=>"LINED UP",
            _=>"LEFT / RIGHT  SPIN",
        };
        let turn=if s.flip>0 {"FRONT"}else if s.flip<0 {"BACK"}else{"SPIN"};
        let angle=if s.flip==0 {s.spin}else{s.flip_angle()};
        let time=f64::from(s.line.remaining)*DT;

        Self{cue,color,turn,angle,target,time,error,rescue,double}
    }
}

pub(super) struct Keys<'a> {
    pub action:&'a str,
    pub select:&'a str,
    pub back:&'a str,
    pub player:&'a str,
}

const WHITE:Ink=[1.;4];
const FROST:Ink=[0.75,0.86,0.92,1.];
const INK:Ink=[0.004,0.014,0.027,0.93];
const GREEN:Ink=[0.32,0.96,0.69,1.];

struct Instruments<'a> {
    o:&'a mut Overlay,
    origin:[f32;2],
    scale:f32,
    accent:Ink,
    area:f32,
}

impl Instruments<'_> {
    fn point(&self,x:f32,y:f32)->[f32;2] {
        [self.origin[0]+x*self.scale,self.origin[1]+y*self.scale]
    }
    fn plate(&mut self,x:f32,y:f32,w:f32,h:f32) {
        self.o.panel(self.point(x,y),[w*self.scale,h*self.scale],4.*self.scale,INK);
        self.area+=w*h;
    }
    fn line(&mut self,a:[f32;2],b:[f32;2],width:f32,color:Ink) {
        self.o.line(self.point(a[0],a[1]),self.point(b[0],b[1]),width*self.scale,color);
    }
    fn label(&mut self,text:&str,at:[f32;2],align:Align,span:f32,size:f32,color:Ink) {
        let size=size.min(span/Overlay::figures_width(text,1.).max(1.));
        self.o.figures(text,self.point(at[0],at[1]+size*0.48),align,size*self.scale,color);
    }
    // Tabular figures for a speed that changes every few frames. The forward
    // slope is part of the figure, so the unit and the baseline never move.
    fn speed(&mut self,kmh:f64,x:f32) {
        let value=format!("{kmh:.0}");
        let unit=if value.len()>2 {3.95}else{4.9};
        let start=12.+x+if value.len()==1 {unit*3.5}else{0.};
        for (n,digit) in value.bytes().enumerate() {
            let path:&[(i8,i8)]=match digit {
                b'0'=>&[(2,0),(4,0),(5,1),(5,7),(4,8),(1,8),(0,7),(0,1),(1,0),(2,0)],
                b'1'=>&[(1,2),(3,0),(3,8)],
                b'2'=>&[(0,1),(1,0),(4,0),(5,1),(5,3),(0,7),(0,8),(5,8)],
                b'3'=>&[(0,0),(5,0),(2,4),(4,4),(5,5),(5,7),(4,8),(0,8)],
                b'4'=>&[(4,8),(4,0),(0,5),(0,6),(5,6)],
                b'5'=>&[(5,0),(0,0),(0,4),(4,4),(5,5),(5,7),(4,8),(0,8)],
                b'6'=>&[(5,0),(2,0),(0,2),(0,7),(1,8),(4,8),(5,7),(5,5),(4,4),(0,4)],
                b'7'=>&[(0,0),(5,0),(5,1),(1,8)],
                b'8'=>&[(1,4),(0,3),(0,1),(1,0),(4,0),(5,1),(5,3),(4,4),(1,4),(0,5),(0,7),(1,8),(4,8),(5,7),(5,5),(4,4)],
                _=>&[(5,4),(1,4),(0,3),(0,1),(1,0),(4,0),(5,1),(5,6),(3,8),(0,8)],
            };
            let p=|(a,b):(i8,i8)|[start+unit*(7.8*n as f32+a as f32+0.16*(8-b) as f32),30.+unit*(b as f32-4.)];
            for pair in path.windows(2) {self.line(p(pair[0]),p(pair[1]),unit*1.54,WHITE);}
        }
    }

    fn stats(&mut self,s:&Seat,k:&Keys,w:f32) {
        let r=&s.rider;
        self.plate(0.,0.,202.,86.);
        let touch=s.device==Device::Touch;
        self.speed(r.speed()*3.6,if touch {92.}else{0.});
        if touch {
            // The leftmost 24% of the top edge changes the camera. Even in
            // portrait the entire VIEW label must sit inside that region.
            self.label("VIEW",[12.,18.],Align::Left,81.,18.,self.accent);
            self.label("KM/H",[12.,43.],Align::Left,81.,16.,FROST);
        }else if k.player.is_empty() {
            self.label("KM/H",[187.,32.],Align::Right,84.,19.,self.accent);
        }else{
            self.label(k.player,[187.,18.],Align::Right,84.,17.,self.accent);
            self.label("KM/H",[187.,43.],Align::Right,84.,16.,FROST);
        }
        let status=if !r.grounded {format!("{:.1} M AIR",r.y-height(r.x,r.z))}
            else if let Some((i,&z))=hill::JUMPS.iter().enumerate().find(|&(_,&z)|z>r.z) {
                format!("LIP {}  {:.0} M",i+1,z-r.z)
            }else{format!("{:.0} M LEFT",(ENDS[PARK]-r.z).max(0.))};
        self.label(&status,[101.,68.],Align::Middle,178.,17.,FROST);
        self.line([3.,85.],[199.,85.],3.,[0.24,0.37,0.46,1.]);
        self.line([3.,85.],[3.+196.*s.progress() as f32,85.],3.,self.accent);

        let x=w-272.;
        let rival=s.job.opponent.as_ref();
        self.plate(x,0.,272.,if rival.is_some() {109.}else{86.});
        let back=k.back.replace("  "," ");
        self.label(&back,[w-14.,20.],Align::Right,115.,16.,self.accent);
        self.label(&clock(s.ticks),[x+14.,20.],Align::Left,112.,17.,FROST);
        self.label(&format!("{} PTS",s.points),[w-14.,59.],Align::Right,244.,27.,WHITE);
        if let Some(peer)=rival {
            let row=format!("{}  {}",park::LOCALS[s.job.rival],peer.points);
            self.label(&row,[w-14.,90.],Align::Right,244.,17.,self.accent);
        }
    }

    fn flight(&mut self,s:&Seat,k:&Keys) {
        let f=Flight::read(s);
        let grip=s.line.grip;
        let name=grip.name(s.gear==1);
        let held=grip.ticks().saturating_sub(s.held);
        let tuck=if s.device==Device::Touch {"TAP".into()}else{format!("HOLD {}",k.action)};
        let detail=if f.rescue {tuck}
            else if f.double {format!("{} AGAIN",if s.flip>0 {"UP"}else{"DOWN"})}
            else if s.grab || s.held>0 {
                let state=if held==0 {"SET".into()}else if s.line.remaining<park::OPEN+held {"LATE".into()}
                    else {format!("{:.2}S",f64::from(held)*DT)};
                format!("{name} {state}")
            }else if f.target==0 && s.flip==0 && s.tuck_lands(0.) {
                if s.release_needs_tuck() {format!("{} TUCK",k.action)}else{"UP/DOWN FLIP".into()}
            }else{name.into()};
        let cue=if f.cue=="LEFT / RIGHT  SPIN" {"TURN TO SPIN"}else{f.cue};
        self.plate(-246.,-57.,492.,114.);
        self.label(cue,[-230.,-30.],Align::Left,310.,25.,f.color);
        self.label(&format!("{:.2} S",f.time),[230.,-30.],Align::Right,117.,21.,WHITE);
        let span=224.;
        let zone=span*(park::WINDOW/std::f64::consts::FRAC_PI_2) as f32;
        let needle=span*(f.error/std::f64::consts::FRAC_PI_2) as f32;
        self.line([-span,0.],[span,0.],5.,[0.31,0.43,0.51,1.]);
        self.line([-zone,0.],[zone,0.],8.,[0.05,0.49,0.34,1.]);
        self.line([0.,-6.],[0.,6.],2.,WHITE);
        self.line([needle,-9.],[needle,9.],6.,f.color);
        let turn=format!("{} {:.0}",f.turn,f.angle.to_degrees().abs());
        self.label(&turn,[-230.,31.],Align::Left,118.,17.,FROST);
        self.label(&detail,[0.,31.],Align::Middle,187.,17.,self.accent);
        self.label(&format!("LAND {}",f.target),[230.,31.],Align::Right,118.,17.,WHITE);
    }

    fn snow(&mut self,s:&Seat,k:&Keys) {
        let r=&s.rider;
        let grip=s.line.grip;
        let board=s.gear==1;
        let next=hill::JUMPS.iter().find(|&&z|z>r.z);
        let change=format!("{} CHANGE {}",k.select,grip.name(board));
        let edge_text=if s.device==Device::Touch {202.}else{221.};
        if s.landed>0 && s.trick>0 {
            let score=if s.chain>1 {format!("+{}  CHAIN {}",s.trick,s.chain)}else{format!("+{}",s.trick)};
            let trick=s.last.name(board);
            // A switch double with a grab gets a second line instead of
            // shrinking the whole call to the width of a single line.
            let (first,last)=if trick.len()>25 {
                trick.split_at(trick[..25].rfind(' ').unwrap_or(25))
            }else{(trick.as_str(),"")};
            let extra=if last.is_empty() {0.}else{27.};
            self.plate(-238.,-58.-extra,476.,82.+extra);
            self.label(first,[0.,-34.-extra],Align::Middle,444.,22.,WHITE);
            if !last.is_empty() {self.label(last.trim(),[0.,-34.],Align::Middle,444.,22.,WHITE);}
            self.label(&score,[-220.,2.],Align::Left,171.,19.,GREEN);
            if next.is_some() {self.label(&change,[edge_text,2.],Align::Right,244.,18.,self.accent);}
            return
        }
        let Some(&lip)=next else {return};
        let edge=(r.x+205.).abs();
        let off=lip-r.z<48. && edge>hill::FACE;
        let hint=if off {
            Some(if edge>=hill::BYPASS {"BYPASS".into()}else{"SHOULDER".into()})
        }else if let Some(wind)=s.line.wind.cue(r) {Some(wind)}
        else if s.switch {Some("SWITCH   /   SPIN OR FLIP +75".into())}
        else {None};
        let high=if hint.is_some() {59.}else{23.};
        self.plate(-238.,-high,476.,high+23.);
        if let Some(line)=hint {
            let color=if off {[1.,0.65,0.23,1.]}else{WHITE};
            self.label(&line,[0.,-35.],Align::Middle,444.,21.,color);
        }
        let points=format!("{} PTS {:.2}S",grip.value(),(f64::from(grip.ticks())*DT*100.).ceil()/100.);
        self.label(&change,[-edge_text,0.],Align::Left,edge_text+14.,18.,self.accent);
        self.label(&points,[221.,0.],Align::Right,182.,17.,FROST);
    }
}

// Return the total rectangular backing area as a fraction of this pane.
// The main sightline is clear in chase view, and in helmet view the gauge
// docks in the top gap when it fits. Touch targets stay under the labels.
pub(super) fn draw(o:&mut Overlay,s:&Seat,[x,y,w,h]:[f32;4],accent:Ink,k:Keys)->f32 {
    let limit=if s.device==Device::Touch {1.74}else{1.32};
    let scale=(w/530.).min(h/650.).min(limit);
    let margin=w*0.028;
    let top=y+h*0.028;
    let mut hud=Instruments{o,origin:[x+margin,top],scale,accent,area:0.};
    let span=(w-2.*margin)/scale;
    hud.stats(s,&k,span);
    let air=s.air>6;
    let cy=if s.device==Device::Touch && !air {
        // These are the centres used in Seat::read for selecting a grab.
        y+h*if !s.helmet() {0.815}else if s.stake()>0 {0.285}else{0.215}
    }else if !s.helmet() {y+h-80.*scale}
    else {
        // Leave room above the centre line for a wrapped trick name.
        let above=if air {57.}else{85.};
        let row=if span>=1064. {3.}else if s.stake()>0 {118.}else{95.};
        top+(row+above)*scale
    };
    hud.origin=[x+w*0.5,cy];
    if air {hud.flight(s,&k);}else{hud.snow(s,&k);}
    hud.area*scale*scale/(w*h)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn park_instruments_leave_the_landing_open_in_each_pane() {
        for gear in [0,1] {
            let mut s=Seat::new(gear,-1.6);
            s.run=PARK;
            s.ready();
            s.job.rival=if gear==0 {2}else{0};
            s.begin();
            for _ in 0..2400 {
                s.tick(false);
                if s.air>45 {break}
            }
            assert!(s.air>45);
            s.grab=true;
            s.held=37;
            s.line.grip=Grip::Back;
            s.points=8295;
            for air in [true,false] {
                if !air {
                    s.air=0;
                    s.rider.grounded=true;
                    s.last=Trick{spin:-4,flips:-2,switch:true,grab:true,grip:Grip::Back};
                    s.trick=2095;
                    s.chain=4;
                    s.landed=120;
                }
                for size in [(390,844),(844,390),(1366,768),(1920,1080),(2200,1200)] {
                    let scale=1080./size.1 as f32;
                    for players in 1..=2 {
                        for rect in guns_render::panes::cut(size,players) {
                            let [x,y,w,h]=rect.map(|n|n as f32);
                            for first in [false,true] {
                                s.first_person=first;
                                s.device=if players==2 {Device::Pad}else if size.0<=844 {Device::Touch}else{Device::Keyboard};
                                let mut o=Overlay::new(size);
                                let k=Keys{action:"SPACE",select:"TAP",back:"TAB  EXIT",player:"P2"};
                                let cover=draw(&mut o,&s,[x,y,w,h].map(|v|v*scale),WHITE,k);
                                let [l,t,r,b]=o.bounds();
                                assert!(l>=x && t>=y && r<=x+w && b<=y+h,"{size:?} {rect:?} {:?}",o.bounds());
                                if first {
                                    assert!(b<y+h*0.39,"{size:?} {rect:?} {b}");
                                }
                                if size==(1920,1080) {
                                    assert!(o.smallest_text()>=16.,"smallest {}",o.smallest_text());
                                    if players==1 && air {
                                        eprintln!("park {gear} helmet {first} backing {:.2}% min {:.1}px",100.*cover,o.smallest_text());
                                        assert!(cover<0.10);
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
