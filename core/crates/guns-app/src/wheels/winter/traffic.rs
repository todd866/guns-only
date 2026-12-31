//! Public runs share one group across both panes. Locals have their own
//! inputs, snow contact and tracks, but no ticket, checkpoint or race clock.
use super::*;
use guns_core::math::{atan2,sin,wrap_pi,smoothstep};

#[derive(Default)]
pub(super) struct Traffic {
    runs:[Vec<Local>;RUNS.len()],
}

struct Local {
    id:usize,
    run:usize,
    rider:Rider,
    stroke:traverse::Stroke,
    wake:spray::Wake,
    balance:athlete::Balance,
    compression:f64,
    stopped:bool,
}

impl Seat {
    pub(super) fn public_lap(&self)->bool {
        self.gear<=2 && !self.drone.active && !self.event.active && !self.boxes.active && self.stake()==0 && matches!(self.phase,Phase::Riding|Phase::Down(_)|Phase::Finish|Phase::Lift)
    }
}

impl Traffic {
    pub(super) fn tick(&mut self,seats:&[Seat],storm:bool) {
        for (run,locals) in self.runs.iter_mut().enumerate() {
            if !seats.iter().any(|s|s.public_lap() && s.run==run) {
                locals.clear();
                continue
            }
            if locals.is_empty() {
                let span=ENDS[run]-RUNS[run].2;
                let pairs=(span/140.).ceil() as usize;
                for i in 0..pairs {
                    let z=RUNS[run].2+span*i as f64/pairs as f64;
                    locals.push(Local::new(run,2*i,z+10.));
                    locals.push(Local::new(run,2*i+1,z+32.));
                }
            }
            // Each side keeps its downhill order. Read the preceding
            // rider before updating it, independent of the camera count.
            for i in 0..locals.len() {
                let leader=locals.get(i+2).map(|next|(next.rider.z,next.stopped));
                locals[i].step(seats,storm,leader);
            }
        }
    }

    pub(super) fn nearby(&self,seat:&Seat)->impl Iterator<Item=&Rider> {
        self.runs[seat.run].iter().filter(|l|!l.stopped).map(|l|&l.rider)
    }

    pub(super) fn draw(&self,m:&mut Mesh,cam:&guns_render::Camera,seat:&Seat,time:f64) {
        if !seat.public_lap() {return}
        // Half the pane height in world metres at each rider's depth.
        let scale=cam.att.forward()*guns_core::math::tan(0.5*cam.fov_y);
        for local in &self.runs[seat.run] {
            let r=&local.rider;
            let delta=v3(r.x,r.y,r.z)-cam.eye;
            let range=delta.length_sq();
            if range>175.*175. {continue}
            if range<90.*90. {local.wake.draw(m,cam,r.sport==Sport::Board);}
            if range<1. || !m.in_view_or_shadow(v3(r.x,r.y,r.z),5.) {continue}
            let snow=surface(r.x,r.z,false);
            let motion=athlete::Motion{skate:local.stroke.skate,plant:local.stroke.plant,press:local.stroke.press,tuck:local.stroke.tuck,
                balance:Some(local.balance.pose),speed:Some(local.balance.speed),..Default::default()};
            let half_height=(delta+V3::UP*0.9).dot(scale);
            athlete::passer(m,r,local.id,[snow.dx,snow.dz],time,motion,half_height);
        }
    }
}

impl Local {
    fn side(id:usize)->f64 {if id.is_multiple_of(2) {-1.}else{1.}}
    fn lane(run:usize,id:usize,z:f64)->f64 {
        let wave=sin(z*0.105+id as f64*1.7);
        let offset=if run==PARK {
            // Stay on the flat bypass from the take-off through the landing.
            let clear=hill::JUMPS.iter().map(|&lip|{
                smoothstep(z,lip-66.,lip-34.)*(1.-smoothstep(z,lip+57.,lip+78.))
            }).fold(0.,f64::max);
            let free=10.+wave*2.7;
            free+(18.+wave*0.9-free)*clear
        }else{14.+wave*2.4};
        line(run,z)+Self::side(id)*offset
    }
    fn new(run:usize,id:usize,z:f64)->Self {
        let x=Self::lane(run,id,z);
        let sport=if matches!(id%4,0|3) {Sport::Ski}else{Sport::Board};
        let mut rider=Rider::new(sport,x,height(x,z),z);
        rider.yaw=atan2(Self::lane(run,id,z+8.)-x,8.);
        let snow=surface(x,z,false);
        let dir=V3::from_heading(rider.yaw,0.);
        let v=v3(dir.x,dir.x*snow.dx+dir.z*snow.dz,dir.z).unit()*3.2;
        (rider.vx,rider.vy,rider.vz)=(v.x,v.y,v.z);
        Self {id,run,rider,balance:Default::default(),compression:0.,
            stroke:Default::default(),wake:Default::default(),stopped:false}
    }
    fn step(&mut self,seats:&[Seat],storm:bool,leader:Option<(f64,bool)>) {
        let r=&mut self.rider;
        self.wake.advance();
        self.balance.step(r,self.compression);
        self.compression*=0.943;
        if self.stopped {return}
        let end=ENDS[self.run];
        let look=(r.speed()*0.92).clamp(7.,13.);
        let target=Self::lane(self.run,self.id,r.z+look);
        let angle=wrap_pi(atan2(target-r.x,look)-r.yaw-r.edge*0.14);
        let pace=if self.run==4 {9.}else{[9.,11.5,10.,8.5][self.id%4]};
        let (stop,terminal)=leader.map_or((end+9.,true),|(z,parked)|(z-5.,parked));
        let mut speed=(pace-4.*angle.abs().min(1.)).min((stop-r.z).max(0.)*0.55);
        for s in seats.iter().filter(|s|s.public_lap() && s.run==self.run) {
            let p=&s.rider;
            let gap=p.z-r.z;
            if (0.0..15.).contains(&gap) && (p.x-r.x).abs()<4. && p.grounded {
                speed=speed.min((gap-4.).max(0.)*0.65);
            }
        }
        // Keep the brake set at rest. A proportional controller alone
        // releases it as speed falls and gravity pushes the queue downhill.
        let lean=if speed<0.35 {-1.}else{((speed-r.speed())*0.48).clamp(-1.,1.)};
        let input=Input{turn:(angle*2.8).clamp(-1.,1.),lean,jump:false};
        self.stroke.step(r,input,|x,z|surface(x,z,storm));
        r.step(input,|x,z|surface(x,z,storm));
        let hit=athlete::landing(r);
        if hit>0. {self.compression=hit;}
        self.wake.contact(r,input.lean,hill::depth(r.x,r.z,storm),hit,storm);
        if r.grounded && (r.fallen || terminal && r.z>stop-1. && r.speed()<0.7) {
            self.stroke=Default::default();
            r.vx=0.;r.vy=0.;r.vz=0.;r.edge=0.;r.support_delta=0.;
            self.stopped=true;
        }
    }
}

#[test]
fn public_lines_reach_the_runout_in_both_weathers() {
    let mut faults=vec![];
    for storm in [false,true] {
        for run in 0..RUNS.len() {
            let span=ENDS[run]-RUNS[run].2;
            let pairs=(span/140.).ceil() as usize;
            for id in 0..pairs*2 {
                let z=RUNS[run].2+span*(id/2) as f64/pairs as f64+if id%2==0 {10.}else{32.};
                let mut person=Local::new(run,id,z);
                let mut closest=100.;
                for _ in 0..120*420 {
                    if person.stopped {break}
                    person.step(&[],storm,None);
                    let r=&person.rider;
                    if run==PARK && hill::JUMPS.iter().any(|lip|(-21.0..54.).contains(&(r.z-lip))) {
                        closest=f64::min(closest,(r.x+205.).abs());
                    }
                }
                let r=person.rider;
                if !person.stopped || r.fallen || r.z<ENDS[run] || closest<hill::BYPASS {
                    faults.push((run,id,storm,r.z as i32,r.x as i32,r.fallen,closest));
                }
            }
        }
    }
    assert!(faults.is_empty(),"{faults:?}");
}

#[test]
fn locals_yield_to_a_stopped_player_then_resume() {
    let mut leader=Seat::new(1,0.);
    leader.run=PARK;leader.ready();leader.begin();
    let mut local=Local::new(PARK,0,1630.);
    leader.rider.z=1650.;
    leader.rider.x=Local::lane(PARK,0,leader.rider.z);
    leader.rider.y=height(leader.rider.x,leader.rider.z);
    for _ in 0..800 {local.step(std::slice::from_ref(&leader),false,None);}
    assert!(local.rider.z<1649. && local.rider.speed()<1.,"{} {}",local.rider.z,local.rider.speed());
    for _ in 0..500 {local.step(&[],false,None);}
    assert!(local.rider.z>1655.);
}

#[test]
fn a_full_group_queues_without_passing_through_the_next_rider() {
    let mut hill=Traffic::default();
    let mut player=Seat::new(1,0.);
    player.run=PARK;player.ready();player.begin();
    for _ in 0..120*95 {
        hill.tick(std::slice::from_ref(&player),false);
        let group=&hill.runs[PARK];
        for pair in group.windows(3) {
            let (front,back)=(&pair[2].rider,&pair[0].rider);
            assert!(front.z-back.z>2.,"{} behind {} at {}",pair[0].id,pair[2].id,back.z);
        }
    }
    for local in &hill.runs[PARK] {
        assert!(local.stopped && !local.rider.fallen && local.rider.z>ENDS[PARK]-24.,"{} at {} speed {}",local.id,local.rider.z,local.rider.speed());
    }
}

#[test]
fn detail_follows_each_panes_lens_and_keeps_a_shadow_behind_the_eye() {
    use guns_core::Quat;
    let mut seat=Seat::new(1,-1.6);
    seat.run=PARK;seat.ready();seat.begin();
    let mut traffic=Traffic::default();
    let local=Local::new(PARK,0,RUNS[PARK].2+10.);
    let r=&local.rider;
    let centre=v3(r.x,r.y+0.9,r.z);
    traffic.runs[PARK].push(local);
    let render=|depth,fov_y| {
        let att=Quat::from_heading_pitch_bank(0.2,-0.17,0.08);
        let cam=guns_render::Camera{eye:centre-att.forward()*depth,att,fov_y,near:0.08};
        let mut m=Mesh::default();
        m.begin_view(&cam,8./9.);
        assert_eq!(m.in_view(centre,5.),depth>0.);
        assert!(m.in_view_or_shadow(centre,5.));
        traffic.draw(&mut m,&cam,&seat,0.);
        m
    };
    let close=render(10.,1.);
    let narrow=render(32.,0.74);
    let behind=render(-9.,1.);
    let far=render(75.,1.);
    assert_eq!(close.streams(),narrow.streams());
    assert_eq!(close.streams(),behind.streams());
    let count=|depth,fov|render(depth,fov).streams()[0].len()/3;
    let tiers=[count(32.,0.74),count(32.,0.95),count(32.,1.22),count(75.,1.)];
    assert!(tiers.windows(2).all(|a|a[0]>a[1]),"{tiers:?}");
    assert_eq!(far.streams(),render(75.,1.2).streams());
    assert_eq!(close.streams(),render(10.,1.).streams());
}

#[test]
fn public_pass_shows_the_same_skier_receding_and_returning() {
    let mut seat=Seat::new(1,-1.6);
    seat.run=PARK;seat.ready();seat.begin();
    let mut traffic=Traffic::default();
    let mut m=Mesh::default();
    let mut changes=vec![];
    let mut last=0;
    for tick in 1..=1690 {
        seat.input.lean=match tick {1..=410=>-1.,411..=1200=>1.,_=>0.};
        seat.tick(false);
        traffic.tick(std::slice::from_ref(&seat),false);
        if tick<75 || tick%5!=0 {continue}
        let cam=seat.camera(16./9.);
        let r=&traffic.runs[PARK][0].rider;
        let c=v3(r.x,r.y+0.9,r.z);
        let Some((x,y))=cam.project(16./9.,c) else {continue};
        if x.abs()>0.96 || y.abs()>0.96 {continue}
        let h=(c-cam.eye).dot(cam.att.forward())*guns_core::math::tan(0.5*cam.fov_y);
        m.begin_view(&cam,16./9.);
        athlete::passer(&mut m,r,0,[0.;2],0.,Default::default(),h);
        let n=m.streams()[0].len()/3;
        if n!=last {
            println!("pass frame={} tick={tick} x={x:.4} y={y:.4} size={:.4} tris={n}",(tick-75)/5,0.9/h);
            changes.push(n);
            last=n;
        }
    }
    assert!(changes.len()>=7 && changes[..4].windows(2).all(|a|a[0]>a[1]),"{changes:?}");
    assert_eq!(changes[..3].iter().rev().copied().collect::<Vec<_>>(),changes[4..7]);
}
