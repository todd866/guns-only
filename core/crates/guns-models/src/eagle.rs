//! Advanced Eagle front display. One physical pane, fitted to the existing tub.
//! Millimetres from the design eye. See docs/game/facts.md for the limits of the fit.
use super::{Affine, Corner, Part, SCREEN, V3, v3};

const WIDTH: f64 = 19.0 * 25.4;
const HEIGHT: f64 = 10.0 * 25.4;
// Centres of the first four material patches made by tools/viper-panel.py.
const BLACK: f32 = 1592.;
const RUBBER: f32 = 1656.;
const EDGE: f32 = 1720.;
const SLATE: f32 = 1784.;

struct Panel<'a> {
    id: u8,
    vertices: &'a mut Vec<Corner>,
    triangles: &'a mut Vec<u32>,
}

impl Panel<'_> {
    // Screen right, down and into the box. An orthonormal basis keeps the
    // circles round and the physical dimensions independent of the tilt.
    fn position(x: f64, y: f64, z: f64) -> V3 {
        v3(x, -397. - 0.8*y - 0.6*z, 478. - 0.6*y + 0.8*z) * 0.001
    }

    fn face(&mut self, points: [V3;4], surface: [u8;2], [l,t,r,b]: [f32;4]) {
        let first = self.vertices.len() as u32;
        let normal = (points[1]-points[0]).cross(points[2]-points[0]).unit();
        for (pos,uv) in points.into_iter().zip([[l,t],[r,t],[r,b],[l,b]]) {
            self.vertices.push(Corner { pos, normal, uv, owner: [self.id,surface[0],surface[1],0] });
        }
        self.triangles.extend([0,1,2,0,2,3].map(|i| first+i));
    }

    fn rect([x,y,w,h]: [f64;4], z: f64) -> [V3;4] {
        [(-1.,-1.),(1.,-1.),(1.,1.),(-1.,1.)].map(|(a,b)| Self::position(x+a*w*0.5,y+b*h*0.5,z))
    }

    fn block(&mut self, rect: [f64;4], z: f64, depth: f64, finish: f32) {
        let uv = |p: f32| [20.,p-24.,68.,p+24.].map(|v| v/2048.);
        let front = Self::rect(rect,z);
        let back = Self::rect(rect,z+depth);
        self.face(front,[0,0],uv(finish));
        for i in 0..4 {
            let j = (i+1)%4;
            self.face([front[j],front[i],back[i],back[j]],[0,0],uv(BLACK));
        }
    }

    fn page(&mut self, rect: [f64;4], screen: u8, uv: [f32;4]) {
        self.face(Self::rect(rect,0.),[SCREEN,screen],uv);
    }

    fn build(&mut self) {
        // A continuous filter behind the tiles and a raised lip around its perimeter.
        self.block([0.,0.,552.,284.],4.,105.,SLATE);
        self.block([0.,0.,WIDTH+8.,HEIGHT+8.],0.6,4.,RUBBER);
        for s in [-1.,1.] {
            self.block([0.,s*134.,486.,12.],-6.,11.,BLACK);
            self.block([0.,s*128.5,484.,1.],-5.,5.,EDGE);
            self.block([s*258.,0.,30.,280.],-7.,12.,BLACK);
            self.block([s*242.,0.,2.,256.],-4.,6.,EDGE);
            for i in -5..=5 {
                let y = i as f64*22.;
                self.block([s*256.,y,20.,18.],-9.,3.,RUBBER);
                self.block([s*256.,y,16.,14.],-12.,4.,SLATE);
                self.block([s*252.,y,6.,1.5],-12.5,1.,EDGE);
            }
            for y in [-129.,129.] {
                self.block([s*259.,y,7.,7.],-9.,3.,EDGE);
                self.block([s*259.,y,5.,1.5],-10.,2.,RUBBER);
            }
        }
        // Three large windows: attitude, heading-up navigation and flight controls.
        // Preserve each live page's own texture subregion, including the indexer split.
        self.page([-161.,-47.,156.,156.],0,[0.,0.14,1.,1.]);
        self.page([0.,-47.,156.,156.],2,[0.,0.33,1.,1.]);
        self.page([161.,-47.,156.,156.],1,[0.,0.26,1.,1.]);
        // Lower row: air data, heading, altitude, approach course and vertical trend.
        self.page([-132.,80.,210.,76.],1,[0.,0.,1.,0.24]);
        self.page([105.,80.,88.,88.],3,[0.,0.,1.,1.]);
        for (i,x) in [12.,204.].into_iter().enumerate() {
            let u = i as f32/3. + 0.233;
            self.page([x,80.,42.,88.],0,[0.;4]);
            let first = self.vertices.len()-4;
            let strip = [[u-0.093,0.022],[u-0.093,0.108],[u+0.093,0.108],[u+0.093,0.022]];
            for (corner,uv) in self.vertices[first..].iter_mut().zip(strip) { corner.uv = uv; }
        }
        // Lower return of the instrument bay between the pilot's knees.
        self.block([0.,209.,218.,134.],16.,112.,RUBBER);
        self.block([0.,154.,212.,20.],6.,15.,BLACK);
        for i in -7..=7 {
            self.block([i as f64*12.,154.,5.,13.],5.,2.,SLATE);
        }
        // Separate standby attitude display above the gear handle.
        self.block([-321.,27.,86.,88.],2.,100.,BLACK);
        self.page([-321.,27.,74.,74.],0,[0.,0.14,1.,1.]);
        // Engine repeats in their own housing to the right of the central display.
        self.block([321.,30.,81.,209.],2.,96.,BLACK);
        for i in 0..3 {
            let u = i as f32/3.;
            self.page([321.,-35.+i as f64*65.,62.,62.],2,[u,0.,u+0.32,0.32]);
        }
    }
}

pub(super) fn fit(parts: &mut Vec<Part>, corners: &mut Vec<Corner>, solid: &mut Vec<u32>) {
    let Some(panel) = parts.iter().position(|p| p.name == "panel") else { return };
    if parts.len() > 254 || !parts.iter().any(|p| p.name=="undercarriage_handle") { return; }
    let id = parts.len() as u8;
    // In the source panel the separate gear console follows the right-hand
    // controls. Keep it and the illuminated gear and approach lenses in both fits.
    let Some(last_right) = corners.iter().rposition(|c| c.owner[0] as usize==panel && c.pos.x>0.) else { return };
    for (i,c) in corners.iter_mut().enumerate() {
        let separate = match parts[c.owner[0] as usize].name.as_str() {
            "panel" => i <= last_right,
            "pedestal" => true,
            "screen_main" => c.uv[1] >= 0.14 || (c.pos.y < -0.15 && c.pos.x.abs() < 0.15),
            name => name.starts_with("screen_"),
        };
        if separate {
            c.owner[0] = id;
            // The upper air-data strip stays common. Only the lower FCS window
            // needs the Viper outline, on the same atlas rectangle as page 1.
            if c.owner[1]==SCREEN && c.owner[2]==1 && c.uv[1]>0.25 { c.owner[2] = 6; }
        }
    }
    for name in ["viper_stack","eagle_stack"] {
        parts.push(Part { name:name.into(), parent:None, rest:Affine::IDENTITY, hinge:None,
                          second_hinge:None, middle:Panel::position(0.,0.,0.) });
    }
    Panel { id:id+1, vertices:corners, triangles:solid }.build();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn display_is_nineteen_by_ten_inches_and_faces_the_pilot() {
        let [a,b,c,d] = Panel::rect([0.,0.,WIDTH,HEIGHT],0.);
        assert!(((b-a).length()-0.4826).abs()<1e-8);
        assert!(((c-b).length()-0.254).abs()<1e-8);
        assert!((b-a).dot(d-a).abs()<1e-9);
        assert!((b-a).cross(d-a).unit().dot(-Panel::position(0.,0.,0.).unit())>0.99);
    }

    #[test]
    fn both_panels_have_whole_triangles_and_share_the_lamps() {
        let model = super::super::Model::read(include_bytes!("../../../assets/models/cockpit.glb")).unwrap();
        let part = |name| model.parts.iter().position(|p| p.name==name).unwrap() as u8;
        let (viper,eagle) = (part("viper_stack"),part("eagle_stack"));
        let mut pages = [0;2];
        let shared = [viper,eagle,part("screen_main"),part("panel")];
        for tri in model.indices.as_chunks::<3>().0 {
            let a = model.places[tri[0] as usize];
            if shared.contains(&a.owner[0]) {
                assert!(tri.iter().all(|&i| model.places[i as usize].owner[0]==a.owner[0]));
            }
            for (index,id) in [viper,eagle].into_iter().enumerate() {
                if a.owner[0]==id && a.owner[1]==SCREEN { pages[index] |= 1 << a.owner[2]; }
            }
        }
        assert_eq!(pages,[0b1111111,0b1111]);
        let lamps = part("screen_main");
        for y in [-0.095,-0.506] {
            assert!(model.places.iter().any(|p| p.owner[0]==lamps && (p.pos[1]-y).abs()<0.025));
        }
    }
}
