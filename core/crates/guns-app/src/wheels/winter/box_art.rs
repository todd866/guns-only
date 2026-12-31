//! The running surface and lip stations come from the same profile the rider follows.
use super::*;
use super::boxes;

type Colour=[f32;3];
const INK:Colour=[0.014,0.036,0.057];
const STEEL:Colour=[0.21,0.28,0.32];
// Alpine terrain material: packed trail, full exposure, no jump dye.
const PACKED:Colour=[0.,1.,-1.];

fn quad(m:&mut Mesh,[a,b,c,d]:[V3;4],colour:Colour) {
    m.tri(a,b,c,colour);
    m.tri(c,d,a,colour);
}

// Square tube. Both ends terminate inside the frame or below the snow.
fn tube(m:&mut Mesh,a:V3,b:V3,r:f64,colour:Colour) {
    let d=(b-a).unit_or(V3::UP);
    let x=d.cross(V3::UP).unit_or(V3::RIGHT)*r;
    let y=d.cross(x);
    let ring=[x+y,y-x,-x-y,x-y];
    for i in 0..4 {
        let (u,v)=(ring[i],ring[(i+1)%4]);
        quad(m,[a+u,b+u,b+v,a+v],colour);
    }
}

fn trestle(m:&mut Mesh,p:V3,close:bool) {
    let beam=p-V3::UP*0.31;
    let span=V3::RIGHT*(boxes::HALF-0.19);
    tube(m,beam-span,beam+span,0.054,INK);
    for side in [-1.,1.] {
        let head=beam+span*(side*0.88);
        let foot=v3(head.x,height(head.x,head.z),head.z);
        tube(m,foot-V3::UP*0.06,head,0.057,STEEL);
        if !close {continue}
        // Spread the load over a pair of short skids buried in the groom.
        let pad=|dz|v3(foot.x,height(foot.x,foot.z+dz),foot.z+dz);
        tube(m,pad(-0.23),pad(0.23),0.086,INK);
        let gusset=head.lerp(foot,0.56);
        tube(m,gusset,head-V3::RIGHT*(side*0.28),0.031,STEEL);
    }
}

struct Deck {
    x:f64,
    i:usize,
    paint:Colour,
}

impl Deck {
    fn at(&self,z:f64)->V3 {v3(self.x,boxes::top(self.i,z),z)}

    fn approach(&self,m:&mut Mesh,z:f64) {
        let row=|z|{
            let p=self.at(z);
            let edge=V3::RIGHT*boxes::HALF;
            let bank=|side|{
                let x=self.x+side*(boxes::HALF+0.94);
                v3(x,height(x,z)-0.045,z)
            };
            [bank(-1.),p-edge,p+edge,bank(1.)]
        };
        let mut a=row(z-8.);
        for k in 1..=8 {
            let b=row(z-8.+f64::from(k));
            // Terrain normals remain upward, including on the two shoulders.
            for j in 0..3 {quad(m,[a[j],b[j],b[j+1],a[j+1]],PACKED);}
            if k>=4 {
                for j in [1,2] {
                    let inset=V3::RIGHT*if j==1 {0.13}else{-0.13};
                    let lift=V3::UP*0.005;
                    quad(m,[a[j]+lift,b[j]+lift,b[j]+lift+inset,a[j]+lift+inset],self.paint);
                }
            }
            a=b;
        }
        // Downhill cut under the first sheet of plastic.
        quad(m,[a[0],a[3],a[2],a[1]],PACKED);
    }

    // Longitudinally stretched stencils stay legible from the uphill camera.
    // Interpolate within a single sheet so the marks follow bends in the deck.
    fn marks(&self,m:&mut Mesh,a:V3,b:V3,k:usize,count:usize,near:bool) {
        let at=|x,t|a.lerp(b,t)+v3(x,0.003,0.);
        let rect=|m:&mut Mesh,l,r,t,u,c|quad(m,[at(l,t),at(l,u),at(r,u),at(r,t)],c);
        if k==0 || k+4==count || k+2==count {
            for side in [-1.,1.] {
                let x=side*(boxes::HALF-0.36);
                quad(m,[at(x,0.),at(0.,0.65),at(0.,1.),at(x,0.35)],INK);
            }
        }else if (2..7).contains(&k) {
            // Three columns, read from the bottom of the numeral up.
            let bits=[[7,2,2,6,2],[7,4,7,1,7],[7,1,7,1,7],[1,1,7,5,5]][self.i][k-2];
            for col in 0..3 {
                if bits&(4>>col)==0 {continue}
                let x=(f64::from(col)-1.)*0.28;
                rect(m,x-0.14,x+0.14,0.,1.,INK);
            }
        }else if k>=8 && k+4<count && k.is_multiple_of(2) {
            rect(m,-0.046,0.046,0.06,0.88,self.paint);
        }
        if !near || k<7 || k+4>=count {return}
        // Shallow, tapered scrape marks on the two most travelled strips.
        for side in [-1.,1.] {
            let r=((k*13+self.i*7+usize::from(side>0.)*11)%23) as f64/23.;
            let x=side*(0.15+0.27*r);
            let scuff=if r<0.5 {[0.53,0.63,0.69]}else{[0.92,0.95,0.96]};
            m.tri(at(x,r*0.31),at(x+0.018,0.99),at(x+0.024,0.12+r*0.31),scuff);
        }
    }

    fn draw(&self,m:&mut Mesh,eye:V3) {
        let (start,end)=(boxes::start(self.i),boxes::end(self.i));
        if eye.z<start-255. || eye.z>end+255. {return}
        let centre=self.at((start-8.+end)*0.5);
        let radius=(end-start+8.)*0.56+2.;
        let d=(centre-eye).length();
        if d>235.+radius || !m.in_view_or_shadow(centre,radius) {return}
        let close=d<55.+radius;
        let detail=d<105.+radius;
        self.approach(m,start);
        let h=boxes::HALF;
        let rim=h-0.18;
        let mut a=self.at(start);
        let count=(end-start).ceil() as usize;
        for k in 0..count {
            let b=self.at((a.z+1.).min(end));
            let mut strip=|u:V3,v:V3,c|quad(m,[a+u,b+u,b+v,a+v],c);
            let sheet=if (k/3).is_multiple_of(2) {[0.76,0.84,0.86]}else{[0.72,0.80,0.83]};
            strip(-V3::RIGHT*rim,V3::RIGHT*rim,sheet);
            for side in [-1.,1.] {
                let section=|x,y|v3(x*side,y,0.);
                let edge=section(h,0.);
                if detail {
                    // Polished cap folds over the coloured sidewall. The
                    // upper face stays exactly flush with the sliding sheet.
                    let lip=section(h-0.047,0.);
                    strip(section(rim,0.),lip,self.paint);
                    strip(lip,edge,[0.45,0.54,0.60]);
                    strip(edge,section(h,-0.049),STEEL);
                    strip(section(h,-0.049),section(h,-0.236),self.paint);
                    strip(section(h,-0.236),section(h,-0.30),INK);
                }else{
                    strip(section(rim,0.),edge,self.paint);
                    strip(edge,section(h,-0.30),self.paint);
                }
            }
            if close {strip(v3(-h,-0.30,0.),v3(h,-0.30,0.),INK);}
            if detail {self.marks(m,a,b,k,count,close);}
            a=b;
        }
        let w=V3::RIGHT*h;
        let bottom=a-V3::UP*0.30;
        quad(m,[a-w,a+w,bottom+w,bottom-w],self.paint);
        if detail {
            let bays=((end-start-1.4)/4.).ceil() as usize;
            for j in 0..=bays {
                trestle(m,self.at(start+0.7+(end-start-1.4)*j as f64/bays as f64),close);
            }
        }
    }
}

pub(super) fn draw(m:&mut Mesh,eye:V3) {
    for (offset,paint) in [(-1.6,[1.,0.19,0.012]),(1.6,[0.008,0.44,0.39])] {
        let x=boxes::lane(offset);
        for i in 0..4 {Deck{x,i,paint}.draw(m,eye);}
    }
}
