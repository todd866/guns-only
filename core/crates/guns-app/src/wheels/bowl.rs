//! West of the bend below the pass. Parked machines use fleet slots, so a
//! second driver sees the first driver's waiting vehicle immediately.
use super::*;
mod slab;

pub(super) const ROAD:[f64;2]=[-9489.,51660.];
const TRAILER:[f64;2]=[-9505.,51668.];
const BOARD:[f64;2]=[-9495.,51653.];
const FLAGS:[[f64;2];3]=[[-9640.,51668.],[-9840.,51748.],[-10070.,51835.]];
pub(super) const PARK:[[f64;2];2]=[[-9510.,51658.],[-9510.,51663.]];

#[derive(Default)]
pub(super) struct Bowl {
    slab:slab::Slab,
    waiting:[Option<usize>;2],
    flags:[u8;2],
}

impl Bowl {
    pub(super) fn resume(stars:[bool;2])->Self {
        Self{flags:stars.map(|won|if won {7}else{0}),..Default::default()}
    }
}

pub(super) fn furniture()->[Solid;2] {
    [(TRAILER,[1.39,3.83]),(BOARD,[1.15,0.2])].map(|(at,half)|Solid {
        at,half,heading:0.,top:f64::MAX,vel:V3::ZERO,who:0,
    })
}

fn distance(p:V3,[x,z]:[f64;2])->f64 {sq(p.x-x)+sq(p.z-z)}

impl Wheels {
    pub(super) fn sled_swap(&self,seat:usize)->Option<(usize,&'static str)> {
        let w=self.world.as_ref()?;
        if self.jet_for(seat).is_some() || self.craft().is_some() || self.walker_at(seat) {return None}
        let (which,car)=if seat==0 {(self.which,&self.car)}else{
            let c=self.companion()?;
            (c.which,&c.car)
        };
        if car.vel.length()>=0.6 || distance(car.pos,[-9504.,51660.])>sq(11.) {return None}
        if which==Which::Snowmobile {
            let i=w.bowl.waiting[seat]?;
            let old=w.fleet.get(i)?;
            return (old.which!=Which::Snowmobile).then_some((i,old.which.drive_prompt()))
        }
        w.fleet.iter().enumerate().filter(|(_,p)| p.which==Which::Snowmobile && distance(p.car.pos,TRAILER)<sq(22.))
            .min_by(|(_,a),(_,b)| (car.pos-a.car.pos).length_sq().total_cmp(&(car.pos-b.car.pos).length_sq()))
            .map(|(i,_)|(i,crate::words::RIDE_SLED))
    }

    pub(super) fn swap_sled(&mut self,seat:usize,land:&dyn Land,input:&DeviceInput)->bool {
        let Some((i,_))=self.sled_swap(seat) else {return false};
        let w=self.world.as_mut().unwrap();
        w.bowl.waiting[seat]=(w.fleet[i].which==Which::Snowmobile).then_some(i);
        self.board(seat,Target::Fleet(i),land,input);
        true
    }

    pub fn sled_star(&self,seat:usize)->bool {
        self.world.as_ref().is_some_and(|w|w.bowl.flags.get(seat)==Some(&7))
    }

    pub(super) fn visit_bowl(&mut self) {
        let Some(w)=&mut self.world else {return};
        let near=|p:V3|distance(p,[-10100.,51800.])<sq(510.);
        w.bowl.slab.tick(self.sky.snowy() && (near(self.car.pos) || w.companion.as_ref().is_some_and(|c|near(c.car.pos))));
        if self.sky.snowy() {
            w.bowl.slab.step(0,&mut self.car,self.which==Which::Snowmobile && w.walk.person.is_none() && w.air[0].is_none());
            if let Some(c)=&mut w.companion {
                let rides=c.which==Which::Snowmobile && c.person().is_none() && w.air[1].is_none();
                w.bowl.slab.step(1,&mut c.car,rides);
            }
        }
        for (seat,rider) in [Some((self.which,&self.car,w.walk.person.is_none())),
            w.companion.as_ref().map(|c|(c.which,&c.car,c.person().is_none()))].into_iter().enumerate() {
            let Some((Which::Snowmobile,car,true))=rider else {continue};
            if w.air[seat].is_some() || w.bowl.flags[seat]==7 {continue}
            for (i,at) in FLAGS.iter().enumerate() {
                if distance(car.pos,*at)<sq(14.) { w.bowl.flags[seat]|=1<<i; }
            }
            if w.bowl.flags[seat]==7 {w.save_dirty=true; self.stages.heard.push(stages::Heard::Finish{best:true});}
        }
    }

    pub(super) fn bowl_scene(&self,eye:V3,land:&dyn Land,out:&mut Vec<Body>) {
        let Some(w)=self.world.as_ref() else {return};
        w.bowl.slab.draw(eye,land,out);
        if distance(eye,TRAILER)>sq(1150.) {return}
        let point=|[x,z]:[f64;2]|v3(x,land.height(x,z),z);
        let body=|shape,at,scale,tint|Body{shape,at,turn:Quat::default(),scale,tint,vel:V3::ZERO,pose:[0.;4]};
        for (i,p) in FLAGS.into_iter().enumerate() {
            let found=w.bowl.flags.iter().any(|bits|bits&(1<<i)!=0);
            let tint=if found {[0.98,0.66,0.02]}else{SUNSET};
            if distance(eye,p)<sq(470.) {out.push(body(Shape::StageFlag,point(p),0.66,tint));}
        }
        if distance(eye,TRAILER)>sq(240.) {return}
        let up=(point([-9505.,51671.])-point([-9505.,51665.])).unit();
        out.push(Body{turn:Quat::look(up,V3::UP),..body(Shape::SledTrailer,point(TRAILER),1.,SUNSET)});
        out.push(body(Shape::SledBoard,point(BOARD),1.,SUNSET));
        if !self.sky.snowy() || distance(eye,TRAILER)>sq(145.) {return}
        // Parallel passes pack a low crescent from the road to the ramp.
        for i in 0..10 {
            let shift=i as f64-4.5;
            let path=|t:f64|point([-9489.-t*16.,51657.+shift+6.*t*t+0.2*guns_core::math::sin(15.*t+shift)]);
            for j in 0..9 {
                let (a,b)=(path(j as f64/9.),path((j+1) as f64/9.));
                let at=(a+b)*0.5+V3::UP*0.016;
                out.push(Body{turn:Quat::look((b-a).unit(),V3::UP),
                    pose:[0.85,((b-a).length()*0.5+0.04) as f32,0.42,2.],
                    ..body(Shape::Skid,at,1.,[0.,0.,0.])});
            }
        }
        // A previous departure crosses the toe of the slope. Sample the
        // actual contour under every piece, including both ski lines.
        for (offset,width) in [(-0.46,0.08),(0.,0.31),(0.46,0.08)] {
            let path=|d:f64|point([-9511.-d,51658.+offset+2.7*guns_core::math::sin(d*0.078)+0.001*d*d]);
            for i in 0..55 {
                let d=i as f64*1.6;
                let (a,b)=(path(d),path(d+1.6));
                let at=(a+b)*0.5+V3::UP*0.014;
                if (at-eye).length_sq()>sq(55.) {continue}
                out.push(Body{turn:Quat::look((b-a).unit(),V3::UP),pose:[width,0.84,0.81,2.],
                    ..body(Shape::Skid,at,1.,[0.,8.,0.])});
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use guns_render::guns_world::{Ground,Pack,Layer,roads::Roads,towns::Towns};
    use std::sync::{Arc,LazyLock};

    fn read(file:&str)->Vec<u8> {
        std::fs::read(format!("{}/../../assets/world/{file}",env!("CARGO_MANIFEST_DIR"))).unwrap()
    }

    static LAND:LazyLock<crate::Terrain>=LazyLock::new(|| {
        let ground=Ground::read(&Pack::open(&read("alaska.gwp")).unwrap()).unwrap();
        crate::Terrain::new(Arc::new(ground),Some(Arc::new(Towns::read(&read("alaska.gwt")).unwrap())))
            .with_roads(Some(Arc::new(Roads::read(&read("alaska.gwr")).unwrap())))
    });

    fn press()->DeviceInput {
        DeviceInput{device:Device::Pad as u32,pads:1,buttons:button::A,pressed:button::A,..Default::default()}
    }

    #[test]
    fn road_gully_and_open_meadow_above_water() {
        let land=&*LAND;
        let roads=&land.built().unwrap().roads;
        let start=highway::departure_pose(land).0;
        assert!(navigation::Navigation::plan(roads,start,ROAD).is_some());
        assert!(roads.nearest_drivable(ROAD,0.,4.).is_some());
        let data=Pack::open(&read("alaska.gwp")).unwrap().plain(Layer::Cover,0,8192).unwrap();
        let grid=|x:i32,z:i32|data[((z+61440)/15*8192+(x+61440)/15) as usize];
        assert_eq!(grid(-9110,50880),guns_render::guns_world::pack::cover::WATER);
        for x in (-10070..-9510).step_by(15) {
            for z in (51660..51840).step_by(15) {assert_ne!(grid(x,z),guns_render::guns_world::pack::cover::FOREST);}
        }
        let floor=land.height(-9500.,51700.);
        for x in [-9800.,-9200.] {assert!(land.height(x,51700.)>floor+30.);}
        assert!(land.height(-10070.,51835.)>floor+150.);
    }

    #[test]
    fn from_the_road_to_all_three_flags_and_back() {
        let land=&*LAND;
        let mut w=Wheels::free_drive(land,None);
        w.sky.day=60.;
        w.stand(ROAD,deg(-90.),land);
        let mut elapsed=0;
        for (path,speed) in [(vec![ROAD,[-9502.,51658.]],4.),
            (vec![PARK[0],FLAGS[0],FLAGS[1],FLAGS[2],[-10090.,51855.],[-10080.,51886.],
                [-10050.,51890.],[-9850.,51790.],[-9660.,51690.],[-9530.,51655.],[-9504.,51654.]],14.)] {
            let mut guest=guest::Guest::new(Device::Pad,path,speed);
            for _ in 0..120*210 {
                w.read(&guest.input(&w),land);
                let before=w.car.pos;
                w.tick(land,None,&[]);
                elapsed+=1;
                assert!((w.car.pos-before).length()<1.,"unexpected recovery");
                if guest.is_there() && w.sled_swap(0).is_some() {break}
            }
            assert!(w.sled_swap(0).is_some(),"at {:?}, speed {}, flags {:?}",w.car.pos,w.car.speed(),w.world.as_ref().unwrap().bowl.flags);
            let before=w.which;
            w.read(&press(),land);
            assert_ne!(before,w.which);
        }
        assert_eq!(w.which,Which::Truck);
        assert!(w.sled_star(0));
        let save=DriveSave::read(w.snapshot().write().as_bytes());
        assert_eq!(save.sled_stars,[true,false]);
        println!("Road to three flags and back in {:.1} seconds",elapsed as f64*DT);
    }

    #[test]
    fn release_in_winter_only_then_power_out_of_the_drift() {
        let land=&*LAND;
        for day in [185.,60.] {
            let mut w=Wheels::free_drive(land,None);
            w.sky.day=day;
            w.pick_car(Which::Snowmobile,land);
            w.stand([-10220.,51860.],0.,land);
            w.car.vel=V3::FORWARD*8.;
            let mut quiet=0;
            let mut seated=0;
            for _ in 0..720 {
                w.tick(land,None,&[]);
                quiet+=usize::from(w.whiteout(0));
                seated+=usize::from(w.seated(0));
            }
            if day==185. {
                assert!(w.slab_front(land).is_none());
                assert_eq!((quiet,seated),(0,0));
                continue
            }
            assert_eq!((quiet,seated),(240,96));
            let start=w.car.pos;
            for _ in 0..360 {
                w.read(&DeviceInput{device:Device::Pad as u32,pads:1,triggers:[0.,1.],..Default::default()},land);
                w.tick(land,None,&[]);
            }
            assert!((w.car.pos-start).length()>5.);
            assert!(!w.stuck.line());
        }
    }

    #[test]
    fn independent_fleet_slots() {
        let land=&*LAND;
        let mut w=Wheels::free_drive(land,None);
        w.stand([-9501.,51657.],deg(-90.),land);
        w.add_second_player(land);
        w.stand_second([-9501.,51662.],deg(-90.),land);
        let first=w.car.pos;
        let second=w.companion().unwrap().car.pos;
        assert!(w.swap_sled(0,land,&press()));
        let remote=DeviceInput{device:Device::Remote as u32,pressed:button::UP,buttons:button::UP,..Default::default()};
        w.read_second(&remote,land,DT);
        assert_eq!(w.which,Which::Snowmobile);
        let c=w.companion().unwrap();
        assert_eq!(c.which,Which::Snowmobile);
        let other=c.car.pos;
        assert!((other-w.car.pos).length()>3.);
        assert!(w.swap_sled(0,land,&press()));
        assert_eq!(w.car.pos,first);
        assert_eq!(w.companion().unwrap().car.pos,other);
        w.read_second(&remote,land,DT);
        assert_eq!(w.companion().unwrap().car.pos,second);
    }
}
