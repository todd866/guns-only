//! Close model for the rear seat of the Swift. Measurements are in millimetres in body axes.
//! The seat, lower body, rails and partition stay with the airframe.
use super::{Affine,Corner,Part,V3,math,v3};

const RUBBER: u16 = 2140;
const EDGING: u16 = 2236;
const ALLOY: u16 = 2284;
const CLOTH: u16 = 2812;
const STRAP: u16 = 3100;
const SHELL: u16 = 2908;
const LENS: u16 = 2956;
const MASK: u16 = 2668;
const NYLON: u16 = 2860;

struct Mesh<'a> {
    corners: &'a mut Vec<Corner>,
    indices: &'a mut Vec<u32>,
    part: u8,
}

impl Mesh<'_> {
    // Share normals around the seam, but split at the rims of the shell and lens.
    fn bands(&mut self, n: usize, rows: usize, closed: bool, ink: u16, at: impl Fn(usize,usize)->V3) {
        let base = self.corners.len() as u32;
        let stride = if closed { n } else { n+1 };
        let index = |i:usize,j:usize| base+(j*stride+i%stride) as u32;
        for j in 0..=rows {
            for i in 0..stride {
                let before = if closed { (i+n-1)%n } else { i.saturating_sub(1) };
                let after = if closed { (i+1)%n } else { (i+1).min(n) };
                let across = at(after,j)-at(before,j);
                let along = at(i,(j+1).min(rows))-at(i,j.saturating_sub(1));
                let normal = across.cross(along).unit();
                let uv = [ink as f32/4096.,972./4096.];
                self.corners.push(Corner { pos:at(i,j)*0.001, normal, uv, owner:[self.part,0,0,0], seen:[0;4], second:[0;4] });
                if i<n && j<rows {
                    let (a,b,c,d) = (index(i,j),index(i+1,j),index(i+1,j+1),index(i,j+1));
                    self.indices.extend([a,b,c,a,c,d]);
                }
            }
        }
    }

    // Horizontal rings, each with its own centre and elliptical cross-section.
    fn form(&mut self, n: usize, ink: u16, rows: &[(f64,f64,f64,f64,f64)]) {
        self.bands(n,rows.len()-1,true,ink,|i,j| {
            let (x,y,z,w,d) = rows[j];
            let (s,c) = math::sin_cos(math::TAU*i as f64/n as f64);
            v3(x+w*s,y,z+d*c)
        });
    }

    fn piping(&mut self, ink: u16, r: f64, path: &[V3]) {
        let axis = (path[path.len()-1]-path[0]).unit();
        let across = if axis.x.abs()<0.85 { V3::RIGHT } else { V3::UP };
        self.bands(8,path.len()-1,true,ink,|i,j| {
            let t = (path[(j+1).min(path.len()-1)]-path[j.saturating_sub(1)]).unit();
            let u = across.reject(t).unit();
            let (s,c) = math::sin_cos(math::TAU*i as f64/8.);
            path[j]+(u*c+t.cross(u)*s)*r
        });
    }

    fn helmet(&mut self) {
        self.form(48,SHELL,&[(0.,1010.,1880.,80.,81.),(0.,1040.,1880.,118.,119.),
            (0.,1100.,1893.,134.,145.),(0.,1170.,1896.,133.,151.)]);
        let dome = |longitude:f64,j:usize,lift:f64| {
            let (s,c) = math::sin_cos(longitude);
            let (h,r) = math::sin_cos(1.568*j as f64/15.);
            v3((133.+lift)*s*r,1170.+(114.+lift)*h,1896.-15.*h*h+(151.+lift)*c*r)
        };
        self.bands(48,15,true,SHELL,|i,j| dome(math::TAU*i as f64/48.,j,0.));
        // Paired strips of dull tape over the crown. Follow the shell at each seam.
        for sign in [-1.,1.] {
            self.bands(2,14,false,2092,|i,j| dome(sign*0.52+(i as f64-1.)*0.13,j+1,1.));
        }
        // Curved sun visor, with a raised nose bridge and a lip casting a shadow at the brow.
        let lens = |i:usize,t:f64| {
            let a = (i as f64/16.-1.)*1.23;
            let (s,c) = math::sin_cos(a);
            let bottom = 1062.+22.*s*s+20.*math::exp(-26.*s*s);
            v3(140.*s,math::lerp(bottom,1192.-20.*s*s,t),1894.+(177.+12.*t*(1.-t))*c)
        };
        // Inner liner behind the oxygen straps. Turn down around the jaw.
        self.bands(32,3,false,RUBBER,|i,j| {
            let (s,c) = math::sin_cos((i as f64/16.-1.)*1.38);
            let (y,x,z) = [(997.,98.,113.),(1029.,132.,153.),(1057.,140.,163.),(1100.,138.,157.)][j];
            v3(x*s,y,1894.+z*c)
        });
        self.bands(32,8,false,LENS,|i,j| lens(i,j as f64/8.));
        for (t,r) in [(0.,4.),(1.,7.)] {
            let path:Vec<_> = (0..=32).map(|i| lens(i,t)).collect();
            self.piping(EDGING,r,&path);
        }
        // Flexible face seal, moulded mask and the valve housing.
        self.form(20,RUBBER,&[(0.,969.,2008.,43.,36.),(0.,1020.,2020.,78.,56.),
            (0.,1051.,2027.,68.,45.),(0.,1098.,2041.,24.,26.),(0.,1100.,2041.,9.,9.)]);
        self.form(16,MASK,&[(0.,967.,2032.,38.,42.),(0.,988.,2043.,59.,61.),
            (0.,1020.,2049.,64.,61.),(0.,1041.,2046.,55.,54.),(0.,1093.,2047.,16.,25.)]);
        self.form(16,EDGING,&[(0.,947.,2065.,24.,24.),(0.,966.,2065.,27.,27.),(0.,990.,2065.,30.,29.)]);
        self.form(16,ALLOY,&[(0.,951.,2065.,26.,26.),(0.,957.,2065.,26.,26.)]);
        // Corrugated exhalation valve with a recessed centre.
        self.bands(20,5,true,EDGING,|i,j| {
            let (s,c) = math::sin_cos(math::TAU*i as f64/20.);
            let (r,z) = [(24.,2092.),(24.,2112.),(21.,2117.),(17.,2117.),(15.,2113.),(0.5,2113.)][j];
            v3(r*c,1011.+r*s,z)
        });
        for y in [-8.,0.,8.] {
            self.piping(RUBBER,2.5,&[v3(-12.,1011.+y,2114.),v3(12.,1011.+y,2114.)]);
        }
        for s in [-1.,1.] {
            let side = |x,y,z| v3(x*s,y,z);
            self.form(16,EDGING,&[(128.*s,1052.,1909.,7.,13.),(128.*s,1072.,1909.,19.,43.),
                (128.*s,1126.,1909.,24.,52.),(128.*s,1166.,1909.,17.,40.),(128.*s,1178.,1909.,6.,14.)]);
            for dy in [0.,22.] {
                self.piping(EDGING,8.,&[side(38.,1008.+dy,2070.),side(61.,1012.+dy,2064.),side(76.,1017.+dy,2043.),
                    side(111.,1033.+dy,1993.),side(132.,1069.+dy,1928.)]);
            }
            self.piping(ALLOY,8.,&[side(89.,1020.,2024.),side(94.,1049.,2022.)]);
            self.piping(EDGING,6.,&[side(129.,1165.,1955.),side(132.,1143.,1970.),side(131.,1087.,1960.)]);
            // Pivot and retaining washer on the visor arm.
            for (r,x,ink) in [(13.,145.,EDGING),(8.,148.,ALLOY),(4.,149.,RUBBER)] {
                self.bands(12,2,true,ink,|i,j| {
                    let (sin,cos) = math::sin_cos(s*math::TAU*i as f64/12.);
                    let radius = if j==2 { 0.2 } else { r };
                    side(if j==0 { x-12. } else { x },1141.+cos*radius,1950.+sin*radius)
                });
            }
        }
    }

    fn suit(&mut self) {
        self.form(24,CLOTH,&[(0.,404.,1850.,152.,124.),(0.,653.,1866.,175.,143.),
            (0.,794.,1865.,202.,158.),(0.,867.,1853.,218.,151.),(0.,913.,1851.,204.,136.),
            (0.,942.,1850.,164.,123.),(0.,962.,1860.,108.,98.),(0.,996.,1863.,86.,83.)]);
        self.form(20,NYLON,&[(0.,914.,1860.,130.,129.),(0.,948.,1860.,143.,134.),
            (0.,975.,1865.,124.,116.),(0.,987.,1868.,91.,95.),(0.,1058.,1870.,72.,70.)]);
        self.piping(NYLON,6.,&[v3(0.,679.,2014.),v3(0.,802.,2024.),v3(0.,864.,2007.),v3(0.,939.,1992.)]);
        for s in [-1.,1.] {
            let side = |x,y,z| v3(x*s,y,z);
            self.piping(NYLON,4.,&[side(4.,838.,2019.),side(67.,878.,1999.),side(111.,935.,1956.),
                                  side(132.,947.,1915.),side(116.,961.,1860.)]);
            self.form(16,CLOTH,&[(183.*s,455.,2102.,74.,77.),(216.*s,551.,2006.,77.,100.),
                (226.*s,675.,1918.,74.,93.),(221.*s,698.,1903.,81.,97.),(218.*s,723.,1894.,74.,86.),
                (218.*s,811.,1862.,83.,104.),(204.*s,862.,1856.,83.,106.),(193.*s,909.,1853.,63.,88.),
                (176.*s,938.,1851.,33.,53.),(160.*s,941.,1850.,4.,10.)]);
            self.piping(NYLON,3.,&[side(172.,916.,1935.),side(203.,892.,1959.),
                side(236.,851.,1956.),side(255.,812.,1956.),side(265.,752.,1952.)]);
            // Shoulder harness over the suit, with a folded edge and a metal adjuster.
            let path = [side(67.,530.,2016.),side(88.,703.,2020.),side(106.,805.,2023.),
                        side(131.,892.,1994.),side(139.,953.,1936.),side(137.,963.,1844.),side(122.,903.,1713.)];
            self.bands(4,path.len()-1,false,STRAP,|i,j| path[j]+v3((i as f64-2.)*12.,0.,0.));
            for x in [-24.,24.] {
                self.piping(NYLON,4.,&path.map(|p| p+v3(x,0.,0.)));
                self.piping(ALLOY,5.,&[side(109.,793.,2031.)+V3::RIGHT*x,side(118.,833.,2024.)+V3::RIGHT*x]);
            }
            for (x,y,z) in [(109.,793.,2031.),(118.,833.,2024.)] {
                self.piping(ALLOY,5.,&[side(x-29.,y,z),side(x+29.,y,z)]);
            }
        }
    }

    fn hose(&mut self) {
        // Corrugations follow a continuous centreline from the harness to the mask.
        self.bands(12,112,true,EDGING,|i,j| {
            let t = j as f64/112.;
            let centre = v3(-131.*(1.-t*t),600.+355.*t,2065.+83.*math::sin(math::PI*t));
            let axis = v3(262.*t,355.,83.*math::PI*math::cos(math::PI*t)).unit();
            let u = V3::RIGHT.reject(axis).unit();
            let (s,c) = math::sin_cos(math::TAU*i as f64/12.);
            centre+(u*c+axis.cross(u)*s)*[16.,18.,20.,18.][j%4]
        });
    }
}

// Keep the rear cockpit and seat. The original suit, helmet, straps, mask and hose
// occupy separate colour patches in the trainer atlas.
pub(super) fn fit(parts: &mut Vec<Part>, corners: &mut Vec<Corner>, indices: &mut Vec<u32>) {
    let Some(id) = parts.iter().position(|p| p.name=="instructor") else { return };
    if parts.len()>254 { return; }
    let remove = |c:&Corner| {
        if c.owner[0] as usize!=id { return false; }
        let swatch = (c.uv[0]*4096.).round() as u16;
        matches!(swatch,2860|2908|2956|3004|3100) || (swatch==CLOTH && c.pos.y>0.50) ||
            (swatch==2236 && c.pos.y>0.94 && (1.8..2.2).contains(&c.pos.z))
    };
    let mut keep = 0;
    for i in (0..indices.len()).step_by(3) {
        if indices[i..i+3].iter().any(|&k| remove(&corners[k as usize])) { continue; }
        indices.copy_within(i..i+3,keep);
        keep+=3;
    }
    indices.truncate(keep);
    let mut mesh = Mesh { corners,indices,part:id as u8 };
    mesh.suit();
    for name in ["instructor_head","instructor_hose"] {
        mesh.part = parts.len() as u8;
        parts.push(Part { name:name.into(),parent:Some(id),rest:Affine::IDENTITY,hinge:None,second_hinge:None,middle:V3::ZERO });
        if name=="instructor_head" { mesh.helmet(); } else { mesh.hose(); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rear_crew_has_outward_faces_and_stays_behind_the_partition() {
        let mut parts = vec![Part { name:"instructor".into(),parent:None,rest:Affine::IDENTITY,
            hinge:None,second_hinge:None,middle:V3::ZERO }];
        let (mut corners,mut indices) = (Vec::new(),Vec::new());
        fit(&mut parts,&mut corners,&mut indices);
        assert_eq!(parts.len(),3);
        assert!(!indices.is_empty() && indices.len()<30_000);
        for tri in indices.as_chunks::<3>().0 {
            let [a,b,c] = tri.map(|i| corners[i as usize]);
            assert!((b.pos-a.pos).cross(c.pos-a.pos).dot(a.normal)>0.);
            assert_eq!(a.owner,b.owner);
            assert_eq!(b.owner,c.owner);
        }
        for v in corners {
            assert!((v.normal.length()-1.).abs()<1e-6);
            assert!(v.pos.z<2.6 && v.pos.y<1.31 && v.pos.x.abs()<0.32);
        }
    }
}
