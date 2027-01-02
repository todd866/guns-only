//! Bake the foreground at each hill once, into the ordinary opaque scenery batch.
use super::{Ground, Kit, LandError, Places, kit::Corner};
use guns_core::V3;
use guns_models::{lodge,skibase::BASES};

struct Batch<'a>(&'a mut Kit,bool);

impl lodge::Mesh for Batch<'_> {
    fn tri(&mut self, a:V3, b:V3, c:V3, rgb:[f32;3]) {
        let normal = (b-a).cross(c-a).unit_or(V3::UP);
        let n = normal.to_f32().map(|x| (127.*x) as i8);
        let rgb = if rgb==lodge::FASCIA { lodge::TRIM } else { rgb };
        let [r,g,b_] = rgb.map(|x| (x.sqrt()*255.) as u8);
        // Material numbers travel in the fourth normal byte. See scenery.wgsl.
        let material = if self.1 { 18 }
            else if rgb==lodge::DRIFT { 23 }
            else if rgb==lodge::C_SNOW_TOP || rgb==lodge::C_SNOW_EDGE { 24 }
            else if rgb==lodge::DAY_GLASS { 19 }
            else if rgb==lodge::BOARDS { 20 }
            else if lodge::masonry(rgb) && n[1].abs()<100 { 21 }
            else if rgb[0]==1. && rgb[2]<0.4 { 17 } else { 22 };
        // Each window quad spans one opening. Send the distance from its
        // centre in the otherwise unused red channel so thin bars can fade.
        let across = V3::UP.cross(normal);
        let centre = if material==19 {
            let [u,v,w] = [a,b,c].map(|p| p.dot(across));
            (u.min(v).min(w)+u.max(v).max(w))*0.5
        } else { 0. };
        // The second channel identifies the room independently of the view ray.
        let g = if material==19 { (centre*4.).round() as i32 as u8 } else { g };
        for p in [a,b,c] {
            let r = if material==19 { (128.+32.*(p.dot(across)-centre)).round() as u8 } else { r };
            self.0.indices.push(self.0.corners.len() as u32);
            self.0.corners.push(Corner { at:p.to_f32(), normal:[n[0],n[1],n[2],material], color:[r,g,b_,235] });
        }
    }
}

pub(super) fn lay(kit:&mut Kit, places:&mut Places, ground:&Ground) -> Result<(),LandError> {
    for base in BASES {
        let mut f = base.frame(|x,z| ground.height(x,z));
        let origin = f.o;
        f.o = V3::ZERO;
        let first = kit.indices.len() as u32;
        lodge::day(&mut Batch(kit,false),&f,base.width,base.height);
        base.line(|x,z| ground.height(x,z)).draw(&mut Batch(kit,false),origin);
        base.entrance(&mut Batch(kit,false),origin,|x,z| ground.height(x,z));
        for gear in [false,true] { base.racks(&mut Batch(kit,gear),origin,|x,z| ground.height(x,z),gear); }
        base.fence(&mut Batch(kit,false),origin,|x,z| ground.height(x,z));
        base.finish(&mut Batch(kit,true),origin,|x,z| ground.height(x,z));
        kit.file(base.name,(first,kit.indices.len() as u32-first));
        places.stand_at(kit,base.name,origin,0.)?;
    }
    Ok(())
}

#[test]
fn the_two_stops_fit_the_television() {
    use guns_world::Pack;
    use guns_life::Shape;
    use guns_models::living::model;
    let read = |path:&str| std::fs::read(format!("{}/../../assets/{path}",env!("CARGO_MANIFEST_DIR"))).unwrap();
    let ground = Ground::read(&Pack::open(&read("world/alaska.gwp")).unwrap()).unwrap();
    let mut kit = Kit::read(&read("scenery/scenery.gws"),false).unwrap();
    let mut places = Places::new(&kit,&ground,None,None).unwrap();
    lay(&mut kit,&mut places,&ground).unwrap();
    for base in BASES {
        let item = &kit.items[kit.find(base.name).unwrap()];
        let fixed = item.spans[0].1 as usize/3;
        let line = base.line(|x,z| ground.height(x,z));
        let length = line.heads.windows(2).map(|p| (p[1]-p[0]).length()).sum::<f64>()+5.5;
        let chairs = (length/14.).ceil() as usize;
        let pair = model(Shape::SkiPair).near.indices.len()/3;
        let empty = model(Shape::SkiChair).near.indices.len()/3;
        let guests = [Shape::Skier,Shape::Boarder,Shape::SkiWalk,Shape::PowderTurn]
            .into_iter().zip([4,4,1,1]).map(|(shape,n)| n*model(shape).near.indices.len()/3).sum::<usize>();
        let near = fixed+guests+chairs*pair;
        // At 300 m only chairs on the uphill extension can still be in sight.
        let far = fixed+chairs.div_ceil(2)*(pair+empty);
        println!("{} static {fixed} near <= {near} distant <= {far}",base.name);
        assert!(near<=60_000 && far<=12_000);
    }
}
