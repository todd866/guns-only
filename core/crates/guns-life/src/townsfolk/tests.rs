use super::*;
use crate::{Cover, Sight};
use guns_world::{Ground, Pack};
use std::sync::LazyLock;

struct City(Ground);

impl Country for City {
    fn height(&self,x:f64,z:f64) -> f64 { self.0.height(x,z) }
    fn cover(&self,_:f64,_:f64) -> Cover { Cover::default() }
}

static MAP: LazyLock<(City,Roads,Arc<Towns>)> = LazyLock::new(|| {
    let read = |name| std::fs::read(format!("{}/../../assets/world/alaska.{name}",env!("CARGO_MANIFEST_DIR"))).unwrap();
    let ground = Ground::read(&Pack::open(&read("gwp")).unwrap()).unwrap();
    (City(ground),Roads::read(&read("gwr")).unwrap(),Arc::new(Towns::read(&read("gwt")).unwrap()))
});

fn city() -> Street {
    let mut street = Street { winter: true, ..Default::default() };
    street.plan(MAP.2.clone(),&MAP.1);
    street
}

const STOPS: [[f64;2];5] = [
    [-39_445.,-9_970.],[-38_900.,-10_050.],[-37_045.,-11_212.],[-38_900.,-12_900.],[-36_100.,-22_300.],
];

fn view(p: [f64;2], heading: f64) -> Sight {
    Sight::new(flat(p)+V3::UP*(MAP.0.height(p[0],p[1])+1.6),Quat::from_heading_pitch_bank(heading,0.,0.),1.,1.78)
}

fn people(street: &mut Street, sight: &Sight, time: f64) -> Vec<Body> {
    let mut out = Picture::default();
    let now = Moment { land: &MAP.0, sight, time, lamps: 0. };
    street.show(&now,&MAP.1,hash(1,0,1),&mut out);
    out.bodies
}

#[test]
fn an_hour_in_town() {
    let mut street = city();
    let mut replay = city();
    let mut seen = 0;
    for (index,p) in STOPS.into_iter().enumerate() {
        let sight = view(p, [TAU*0.25,-TAU*0.25,0.,0.,TAU*0.5][index]);
        let count = people(&mut street,&sight,1.8).len();
        println!("{p:?}: {count} in view");
    }
    for tick in 0..=3600 {
        let sight = view(STOPS[tick%STOPS.len()],tick as f64*0.11);
        let at = tick as f64;
        let a = people(&mut street,&sight,at);
        let b = people(&mut replay,&sight,at);
        assert!(a.len()<=LIMIT);
        assert_eq!(a.len(),b.len());
        for (one,two) in a.iter().zip(b) {
            assert_eq!((one.at,one.turn,one.pose,one.tint),(two.at,two.turn,two.pose,two.tint));
            let p = point(one.at);
            assert!((one.at-sight.eye).length()<=220.);
            assert!(MAP.2.over(p,0.25).next().is_none());
            assert!(!street.parked_near(one.at));
            for w in MAP.1.near(p,24.) {
                assert!(MAP.1.away(w,p) > MAP.1.ways[w].width*0.5, "{p:?} in way {w}");
            }
            seen+=1;
        }
    }
    assert!(seen>3600);
    for errand in [Errand::Walk,Errand::Talk,Errand::Clear,Errand::Wait] {
        let count = street.blocks.values().flatten().filter(|g| g.errand==errand).count();
        println!("{errand:?}: {count} groups");
    }
    street.late = true;
    assert!(people(&mut street,&view(STOPS[0],0.),1.).len()<=3);
}

#[test]
fn both_drivers_on_the_pavement() {
    let mut street = city();
    let sight = view(STOPS[0],0.);
    let _ = people(&mut street,&sight,0.);
    let blocks = std::mem::take(&mut street.blocks);
    for wall in 0..3 {
        let walk = blocks.values().flatten().filter(|g| g.errand==Errand::Walk && !g.top.is_empty()
            && match wall {
                0 => g.room==STEP_BACK,
                1 => g.room<STEP_BACK && g.refuge.is_none(),
                _ => g.refuge.is_some(),
            })
            .max_by(|a,b| a.length.total_cmp(&b.length)).unwrap();
        let mut nearest = f64::MAX;
        for speed in [5.,15.,25.] {
            street.drivers(&[],0.);
            for k in 0..=((walk.length+180.)/speed*120.) as i32 {
                let time = k as f64/120.;
                let d = time*speed-90.;
                let cars = [d,walk.length-d].map(|x| {
                    let p = walk.start+walk.along*x;
                    p+V3::UP*(MAP.0.height(p.x,p.z)+1.)
                });
                street.drivers(&cars,1./120.);
                let now = Moment { land: &MAP.0, sight: &sight, time, lamps: 0. };
                for i in 0..walk.count {
                    let person = walk.person(i,&now,&street).expect("still visible");
                    assert!(MAP.2.over(point(person.at),0.25).next().is_none());
                    for car in cars {
                        let delta = (person.at-car).flat();
                        if delta.dot(walk.along).abs()<3. {
                            nearest = nearest.min(delta.dot(walk.back).abs()-1.25);
                            assert!(nearest>=0.6);
                        }
                    }
                }
            }
        }
        assert!(nearest<4.);
        println!("nearest side clearance {nearest:.2} m");
    }
}

#[test]
fn queues_are_at_real_shelters_and_winter_work_stops_in_summer() {
    let mut street = city();
    let mut found = [false;3];
    for w in MAP.1.near([-38_500.,-10_000.],3200.) {
        let groups = street.survey(&MAP.1,&MAP.2,&MAP.0,w,hash(1,0,1));
        for g in groups {
            let at = point(g.start);
            let sight = Sight::all_round(g.start+V3::UP*MAP.0.height(at[0],at[1]));
            let now = Moment { land: &MAP.0, sight: &sight, time: 1., lamps: 0. };
            match g.errand {
                Errand::Wait => {
                    let (p,_) = streets::shelter(&MAP.1,&MAP.2,w).unwrap();
                    assert!((1..=3).contains(&g.count));
                    for i in 0..g.count {
                        let b = g.person(i,&now,&street).unwrap();
                        assert!((b.at.flat()-flat(p)).length()<5.5);
                        assert!(b.turn.forward().dot(g.back)< -0.5);
                    }
                    found[0] = true;
                }
                Errand::Clear => {
                    street.winter = true;
                    assert!(people(&mut street,&sight,1.).iter().any(|b| b.pose[1]<=-12.));
                    street.winter = false;
                    assert!(people(&mut street,&sight,1.).iter().all(|b| b.pose[1]> -12.));
                    found[1] = true;
                }
                Errand::Talk => {
                    let a = g.person(0,&now,&street).unwrap();
                    let b = g.person(1,&now,&street).unwrap();
                    assert!(a.turn.forward().dot(b.turn.forward())< -0.99);
                    found[2] = true;
                }
                _ => {}
            }
        }
        if found.iter().all(|v| *v) { return; }
    }
    panic!("wait, clear, talk {found:?}");
}

#[test]
fn wait_when_the_way_round_is_blocked() {
    let mut street = city();
    let sight = view(STOPS[0],0.);
    let _ = people(&mut street,&sight,0.);
    let blocks = std::mem::take(&mut street.blocks);
    let walk = blocks.values().flatten().find(|g| g.errand==Errand::Walk && g.length>18.).unwrap();
    let p = walk.start+walk.along*(walk.length*0.6)+walk.back;
    let car = p+V3::UP*(MAP.0.height(p.x,p.z)+1.);
    street.drivers(&[car],1./120.);
    let mut waited = false;
    for tick in 0..(walk.length*120.) as i32 {
        let now = Moment { land: &MAP.0, sight: &sight, time: tick as f64/120., lamps: 0. };
        let b = walk.person(0,&now,&street).expect("wait in sight");
        assert!((car-b.at).dot(walk.along)>3.5);
        waited |= b.vel==V3::ZERO;
    }
    assert!(waited);
}

#[test]
fn do_not_step_into_a_car_already_behind_the_walk() {
    let group = Group { seed: 1, start: V3::ZERO, along: V3::FORWARD, back: V3::RIGHT,
        length: 0., count: 1, errand: Errand::Wait, edge: 0., room: STEP_BACK, refuge: None, top: Vec::new() };
    let sight = Sight::all_round(V3::ZERO);
    let mut street = Street::default();
    let mut last = V3::ZERO;
    // The truck drifts outward by one metre for every eight along the road.
    for k in -240..240 {
        let t = f64::from(k)/120.;
        let car = v3(3.4+t,1.,8.*t);
        street.drivers(&[car],1./120.);
        let now = Moment { land: &crate::country::Prairie, time: t, sight: &sight, lamps: 0. };
        let b = group.person(0,&now,&street).expect("still at the stop");
        assert!((b.at-last).length()<0.1);
        assert!((b.at-car).flat().length()>=2.);
        last = b.at;
    }
}

#[test]
fn kerb_parking() {
    let street = city();
    let mut count = 0;
    let mut centres = Vec::<V3>::new();
    streets::kerb_cars(&MAP.1,&MAP.2,|w,d,offset,at,heading| {
        assert!(street.parked_near(flat(at)));
        let p = flat(at);
        for &q in &centres { assert!((p-q).length_sq()>26.); }
        centres.push(p);
        let (pt,axis) = MAP.1.along(w,d);
        let forward = V3::from_heading(heading,0.);
        assert!((flat(at)-flat(pt)-V3::UP.cross(forward)*offset.abs()).length()<0.001);
        assert!(forward.dot(V3::from_heading(axis,0.)).abs()>0.999);

        count+=1;
    });
    println!("{count} kerb cars");
    assert_eq!(count,1717);
}
// The chase camera after the tour's 90 advances at 50 Hz, including
// snap-to-road, suspension and camera lag. Store it here to avoid an app dependency.
#[test]
fn people_in_the_driving_tour() {
    let mut street = city();
    let stops = [
        ("town-dusk",3,v3(-38521.9170, 39.2514, -10316.0207),
            [0.99512122, 0.09771534, 0.01355358, -0.00133089],0.94651443,v3(-38521.6752, 36.3013, -10307.1199)),
        ("home",2,v3(-36085.0209, 106.7547, -22295.1228),
            [-0.00813616, -0.00081082, 0.99503774, -0.09916166],0.94492141,v3(-36085.1759, 103.8021, -22304.0165)),
        ("city-downtown",7,v3(-39449.6978, 39.0660, -9971.9133),
            [0.69942598, 0.06961457, 0.70780933, -0.07044897],0.94831857,v3(-39440.7842, 36.0475, -9972.0134)),
        ("city-downtown-west",7,v3(-38895.8228, 40.6910, -10044.7386),
            [-0.00483660, -0.00048653, 0.99496691, -0.10008609],0.94260474,v3(-38895.9119, 37.6954, -10053.6221)),
        ("city-downtown-dusk",6,v3(-39439.9408, 39.0454, -9968.3847),
            [0.70822798, 0.06999014, -0.69910038, 0.06908812],0.94543899,v3(-39448.8381, 36.1051, -9968.2631)),
        ("city-fairview",3,v3(-37050.5157, 36.3964, -11213.5255),
            [0.69758206, 0.06938132, 0.70963648, -0.07058024],0.94247780,v3(-37041.6355, 33.4833, -11213.6896)),
        ("city-midtown",4,v3(-38894.4352, 38.2370, -12924.2719),
            [0.70684690, 0.07133230, -0.70020430, 0.07066196],0.94247780,v3(-38903.3137, 35.2238, -12924.1913)),
    ];
    let mut bays = Vec::new();
    streets::kerb_cars(&MAP.1,&MAP.2,|_,_,_,[x,z],_| bays.push(v3(x,MAP.0.height(x,z)+1.,z)));
    let mut short = Vec::new();
    for (name,minimum,eye,[w,x,y,z],fov,car) in stops {
        let sight = Sight::new(eye,Quat { w,x,y,z },fov,16./9.);
        let visible = bays.iter().filter(|&&p| (p-eye).length()<=80. && sight.holds(p,0.) &&
            (1..180).all(|k| MAP.2.over(point(eye.lerp(p,k as f64/180.)),0.).next().is_none())).count();
        println!("{name} kerb cars {visible}");
        if matches!(name,"city-downtown-dusk" | "city-midtown") { assert!(visible>=3,"{name}"); }
        street.drivers(&[],0.);
        street.drivers(&[car],1./120.);
        let bodies = people(&mut street,&sight,215./120.);
        let seen = bodies.iter().filter(|b| {
            (b.at-eye).length()<=90. && sight.holds(b.at+V3::UP,0.) &&
                (1..180).all(|k| MAP.2.over(point(eye.lerp(b.at,k as f64/180.)),0.).next().is_none())
        }).count();
        println!("{name} {seen}");
        if seen<minimum { short.push((name,seen,minimum)); }
    }
    assert!(short.is_empty(),"{short:?}");
}
