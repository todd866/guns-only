//! Race furniture. Poles mark the measured opening, cloth stays outside it.
//! Only the snow shader draws the finish across the path of the camera.
use super::*;
use guns_core::math::sin;

pub(super) const HALF_GATE:f64=6.;
const FINISH:f64=20.;
type Colour=[f32;3];
const INK:Colour=[0.012,0.031,0.065];
const WHITE:Colour=[0.96,0.98,1.];
const ORANGE:Colour=[1.,0.215,0.012];
const BLUE:Colour=[0.012,0.19,0.76];
const RED:Colour=[0.92,0.025,0.01];

fn quad(m:&mut Mesh,[a,b,c,d]:[V3;4],colour:Colour) {
    m.tri(a,b,c,colour);
    m.tri(c,d,a,colour);
}

fn pole(m:&mut Mesh,p:V3,h:f64,w:f64,colour:Colour) {
    let ring=[v3(w,0.,0.),v3(0.,0.,w),v3(-w,0.,0.),v3(0.,0.,-w)];
    for i in 0..4 {
        let a=p+ring[i];
        let b=p+ring[(i+1)%4];
        let up=V3::UP*h;
        quad(m,[a,b,b+up,a+up],colour);
    }
}

#[derive(Clone,Copy)]
enum Cloth { Gate(Colour), Jump(usize), Landing, Finish }

impl Cloth {
    // Each row is a five-bit stencil, read from the uphill side.
    fn colour(self,x:usize,y:usize)->Colour {
        match self {
            Self::Jump(n)=>{
                const NUMBERS:[[u8;7];4]=[
                    [4,12,4,4,4,4,14],[14,17,1,6,8,16,31],
                    [30,1,1,14,1,1,30],[2,6,10,18,31,2,2],
                ];
                if (1..=5).contains(&x) && (1..=7).contains(&y) && NUMBERS[n][y-1]&(32>>x)!=0 {INK}
                else if y==8 {WHITE}else{ORANGE}
            }
            Self::Gate(c)=>if y==1 || y==7 {WHITE}else{c},
            Self::Landing=>if (x as i32-3).unsigned_abs() as usize+y==6 {WHITE}else{BLUE},
            Self::Finish=>if y==0 || y==8 {ORANGE}else if (x+y).is_multiple_of(2) {INK}else{WHITE},
        }
    }
}

struct Panel {
    base:V3,side:f64,width:f64,bottom:f64,top:f64,phase:f64,wind:f64,
}

impl Panel {
    fn at(&self,u:f64,v:f64)->V3 {
        let bow=4.*u*(1.-u);
        let wave=sin(self.phase+5.*u+1.2*v);
        self.base+v3(self.side*self.width*u,self.top+(self.bottom-self.top)*v-0.044*bow,
            bow*self.wind*(0.43*wave-0.65))
    }
    fn draw(&self,m:&mut Mesh,cloth:Cloth) {
        for u in [0.,1.] {
            let a=self.at(u,0.);
            let p=v3(a.x,height(a.x,a.z)-0.19,a.z);
            pole(m,p,a.y-p.y+0.09,0.043,INK);
            pole(m,a-V3::UP*0.045,0.15,0.056,ORANGE);
        }
        // Stitch strips at shared vertices. Reverse only the artwork on
        // the left, keeping the attachment edge on the scoring boundary.
        let row=|y:usize|std::array::from_fn::<_,8,_>(|x|self.at(x as f64/7.,y as f64/9.));
        let mut a=row(0);
        for y in 0..9 {
            let b=row(y+1);
            for x in 0..7 {
                let col=cloth.colour(if self.side<0. {6-x}else{x},y);
                quad(m,[a[x],a[x+1],b[x+1],b[x]],col);
            }
            a=b;
        }
    }
}

fn finish(s:&Seat)->[f32;4] {
    if matches!(s.gear,HELI|PILOT) {return [0.;4]}
    let z=if s.machine() {RUNS[s.run].2}else{ENDS[s.run]};
    [line(s.run,z) as f32,z as f32,FINISH as f32,1.]
}

pub(super) fn draw(m:&mut Mesh,s:&Seat,eye:V3,time:f64,storm:bool)->[f32;4] {
    let mut pair=|x:f64,z:f64,gap:f64,cloth:Cloth| {
        if (z-eye.z).abs()>310. || (x-eye.x).abs()>310. {return}
        let (width,bottom,top)=match cloth {
            Cloth::Gate(_)=>(1.38,0.84,1.72),
            Cloth::Jump(_)=>(1.65,0.61,2.81),
            Cloth::Landing=>(1.05,0.38,1.18),
            Cloth::Finish=>(2.65,0.7,4.65),
        };
        for side in [-1.,1.] {
            let inner=x+side*gap;
            let a=height(inner,z);
            let b=height(inner+side*width,z);
            let ground=a.max(b);
            // One pole can reach farther down a cross slope than the other.
            let span=ground-a.min(b)+top+0.4;
            let centre=v3(inner+side*width*0.5,ground+top+0.2-span*0.5,z);
            if !m.in_view_or_shadow(centre,0.5*(span+width)+0.3) {continue}
            let base=v3(inner,ground,z);
            Panel{base,side,width,bottom,top,phase:time*if storm {7.}else{3.8}+z*0.6+inner,
                wind:if storm {0.20}else{0.082}}.draw(m,cloth);
        }
    };
    if s.run==PARK && !s.machine() {
        for (n,z) in hill::JUMPS.into_iter().enumerate() {
            pair(line(PARK,z),z,hill::FACE,Cloth::Jump(n));
            pair(line(PARK,z),z+38.,hill::FACE,Cloth::Landing);
        }
    }else{
        for j in 0..32 {
            let [x,z]=gate(s.run,j);
            if z>=ENDS[s.run] {break}
            pair(x,z,HALF_GATE,Cloth::Gate(if j%2==0 {RED}else{BLUE}));
        }
    }
    let stripe=finish(s);
    if stripe[2]>0. {pair(stripe[0].into(),stripe[1].into(),FINISH,Cloth::Finish);}
    stripe
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cloth_stays_outside_the_scored_line_in_a_storm() {
        for side in [-1.,1.] {
            for phase in 0..16 {
                let panel=Panel{base:v3(side*HALF_GATE,0.,0.),side,width:1.38,bottom:0.84,top:1.72,
                    phase:phase as f64,wind:0.2};
                for x in 0..=7 {
                    for y in 0..=9 {
                        let q=panel.at(x as f64/7.,y as f64/9.);
                        assert!(side*q.x>=HALF_GATE && q.y>0.7);
                        if x==0 || x==7 {assert_eq!(q.z,0.);}
                    }
                }
            }
        }
    }
    #[test]
    fn each_pane_marks_its_own_direction_of_travel() {
        let mut a=Seat::new(1,0.);
        let mut b=Seat::new(0,0.);
        for (run,start) in RUNS.iter().enumerate() {
            a.run=run;b.run=run;b.gear=GROOM;
            assert_eq!(f64::from(finish(&a)[1]),ENDS[run]);
            assert_eq!(f64::from(finish(&b)[1]),start.2);
            b.gear=PILOT;
            assert_eq!(finish(&b)[2],0.);
        }
    }
}
