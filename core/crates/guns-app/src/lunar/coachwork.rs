//! Pressure cabin and service deck. Rings give the glazing a rake and
//! keep the shoulders continuous around the nose and equipment bay.
use super::*;

const RUBBER:Paint=[0.039,0.044,0.053];
const LINER:Paint=[0.15,0.18,0.21];

fn surround(p:V3,y:f64,w:f64,back:f64,nose:f64,cut:f64)->[V3;8] {
    [(-w+cut,back),(w-cut,back),(w,back+cut),(w,nose-cut),
     (w-cut,nose),(-w+cut,nose),(-w,nose-cut),(-w,back+cut)].map(|(x,z)|p+v3(x,y,z))
}

fn skin(m:&mut Mesh,lo:[V3;8],hi:[V3;8],paint:Paint) {
    for i in 0..8 {
        let j=(i+1)%8;
        quad(m,[lo[i],hi[i],hi[j],lo[j]],paint);
    }
}

fn seal(m:&mut Mesh,ring:[V3;8],paint:Paint) {
    for i in 1..7 {m.tri(ring[0],ring[i+1],ring[i],paint);}
}

pub(super) fn cabin(m:&mut Mesh,p:V3,paint:Paint,seat:usize) {
    let at=|x,y,z|p+v3(x,y,z);
    let keel=surround(p,0.46,0.69,-1.61,1.51,0.21);
    let belt=surround(p,0.86,0.93,-1.84,1.89,0.25);
    let lip=surround(p,1.14,0.96,-1.86,1.85,0.24);
    let deck=surround(p,1.28,0.90,-1.76,1.66,0.24);
    seal(m,keel,DARK);
    skin(m,keel,belt,LINER);
    skin(m,belt,lip,WHITE);
    skin(m,lip,deck,paint);
    seal(m,deck,DARK);
    let sill=surround(p,1.28,0.9,-0.50,1.65,0.25);
    let glass=surround(p,1.39,0.89,-0.48,1.58,0.25);
    let rim=surround(p,1.97,0.76,-0.34,1.18,0.18);
    let roof=surround(p,2.06,0.73,-0.29,1.12,0.15);
    skin(m,sill,glass,WHITE);
    skin(m,glass,rim,GLASS);
    skin(m,rim,roof,paint);
    seal(m,roof,LINER);
    // Inset rear hatch. The pressure seal follows the slope of the window.
    let back=|x,y|at(x,y,-0.496+(y-1.39)*(0.14/0.58));
    for y in [1.59,1.93] {
        let w=if y<1.7 {0.614}else{0.58};
        quad(m,[back(-w,y),back(w,y),back(w,y+0.033),back(-w,y+0.033)],RUBBER);
    }
    for s in [-1.,1.] {
        quad(m,[back(s*0.61,1.59),back(s*0.57,1.963),back(s*0.517,1.963),back(s*0.557,1.59)],LINER);
        tube(m,back(s*0.11,1.59),back(s*0.11,1.96),0.016,0.016,5,RUBBER);
    }
    for i in 0..8 {tube(m,glass[i],rim[i],0.031,0.026,5,LINER);}
    for s in [-1.,1.] {
        tube(m,at(s*0.89,1.37,0.42),at(s*0.76,1.98,0.42),0.042,0.036,6,WHITE);
        tube(m,at(s*0.69,2.08,-0.17),at(s*0.69,2.08,1.),0.028,0.028,6,STEEL);
        for k in 0..6 {
            let z= -0.24+0.223*k as f64;
            let a=at(s*0.014,2.064,z);
            let b=at(s*0.62,2.064,z);
            quad(m,[a,b,b+Z*0.205,a+Z*0.205],[0.026,0.064,0.145]);
        }
        // The outer shells wrap the top of each wheel, leaving the
        // suspension visible between arches.
        for z in [-1.32,0.,1.32] {
            let edge=|i:i32| {
                let a=(i as f64-5.)*0.224;
                let radial=UP*cos(a)+Z*sin(a);
                let q=at(s*0.91,0.53,z);
                let side=X*s;
                ([q+radial*0.68,q+side*0.43+radial*0.66,q+side*0.556+radial*0.625,
                  q+side*0.59+radial*0.548],
                 [radial,(radial+side*0.1).unit(),(radial+side*0.7).unit(),side])
            };
            let (mut lo,mut ln)=edge(0);
            for k in 1..=10 {
                let (hi,hn)=edge(k);
                for (j,c) in [WHITE,paint,LINER].into_iter().enumerate() {
                    m.smooth_quad([lo[j],hi[j],hi[j+1],lo[j+1]],[ln[j],hn[j],hn[j+1],ln[j+1]],c);
                }
                lo=hi;
                ln=hn;
            }
        }
        block(m,at(s*0.54,1.02,1.9),v3(0.16,0.045,0.02),[1.4,1.52,1.6]);
    }
    // Isolated equipment rack with a louvred radiator and inset lights.
    let rack=surround(p,1.28,0.88,-1.8,-0.56,0.13);
    let top=surround(p,1.56,0.81,-1.68,-0.61,0.11);
    skin(m,rack,top,paint);
    seal(m,top,LINER);
    for k in -4..=4 {
        let a=at(k as f64*0.14-0.052,1.589,-1.58);
        quad(m,[a,a+Z*0.88,a+Z*0.88+X*0.104,a+X*0.104],DARK);
    }
    for s in [-1.,1.] {
        block(m,at(0.,1.604,-1.14+s*0.36),v3(0.49,0.028,0.027),STEEL);
        block(m,at(s*0.48,1.636,-1.14),v3(0.033,0.06,0.385),paint);
    }
    block(m,at(0.,1.413,-1.77),v3(0.48,0.132,0.056),RUBBER);
    // One or two diagonal recognition bars remain legible without colour.
    for i in 0..=seat {
        let x=(i as f64-seat as f64*0.5)*0.104;
        let a=at(x-0.054,1.078,-1.872);
        let b=at(x+0.004,1.244,-1.846);
        quad(m,[a,b,b+X*0.06,a+X*0.06],LINER);
    }
    for j in -2..=2 {
        block(m,at(0.,1.414+j as f64*0.05,-1.835),v3(0.45,0.009,0.018),STEEL);
    }
    for s in [-1.,1.] {
        block(m,at(s*0.63,1.409,-1.754),v3(0.137,0.118,0.071),DARK);
        for j in [-1.,1.] {
            block(m,at(s*0.63,1.41+j*0.045,-1.83),v3(0.115,0.025,0.013),[1.9,0.06,0.017]);
        }
        tube(m,at(s*0.74,1.61,-1.57),at(s*0.74,1.61,-0.68),0.032,0.032,6,STEEL);
        tube(m,at(s*0.57,0.47,-1.86),at(s*1.14,0.55,-1.32),0.061,0.061,6,STEEL);
        // Brace the tank saddles against the chassis. Leave an open tow eye.
        tube(m,at(s*0.36,0.6,-1.94),at(s*0.66,0.49,-1.99),0.035,0.035,5,LINER);
        let eye=at(s*0.7,0.38,-2.065);
        for side in [-1.,1.] {
            let end=eye+X*(side*0.07);
            tube(m,end,end+UP*0.13+Z*0.07,0.028,0.028,5,GOLD);
        }
        tube(m,eye-X*0.07,eye+X*0.07,0.028,0.028,5,GOLD);
    }
    tube(m,at(-0.84,0.48,-1.99),at(0.84,0.48,-1.99),0.065,0.065,8,STEEL);
}

pub(super) fn wheel(m:&mut Mesh,hub:V3,axis:V3,spin:f64,paint:Paint) {
    // One closed lathed section per wheel. Only the two exposed ends
    // need caps. Shared ring positions prevent seams through the sidewall.
    let section=[(-0.22,0.499),(0.22,0.499),(0.256,0.435),(0.276,0.30),(0.29,0.247),(0.33,0.115)];
    let ring=|d:V3|section.map(|(x,r)|hub+axis*x+d*r);
    let mut d=UP;
    let mut lo=ring(d);
    for i in 1..=16 {
        let (s,c)=sin_cos(TAU*i as f64/16.);
        let e=UP*c+Z*s;
        let hi=ring(e);
        for (j,col) in [RUBBER,DARK,LINER,STEEL,LINER].into_iter().enumerate() {
            let dx=section[j+1].0-section[j].0;
            let dr=section[j].1-section[j+1].1;
            let a=(d*dx+axis*dr).unit();
            let b=(e*dx+axis*dr).unit();
            m.smooth_quad([lo[j],hi[j],hi[j+1],lo[j+1]],[a,b,b,a],col);
        }
        m.tri(hub-axis*0.22,lo[0],hi[0],RUBBER);
        m.tri(hub+axis*0.33,hi[5],lo[5],paint);
        d=e;
        lo=hi;
    }
    // V-shaped grousers follow the axle, not the world-space travel direction.
    for k in 0..20 {
        let t=spin+TAU*k as f64/20.;
        let radial=UP*cos(t)+Z*sin(t);
        let along=UP*sin(t)-Z*cos(t);
        let q=hub+radial*0.518;
        for s in [-1.,1.] {
            let b=q+axis*(s*0.22)+along*0.065;
            let w=along*0.022;
            quad(m,[q-w,b-w,b+w,q+w],[0.145,0.15,0.155]);
            quad(m,[q-w,b-w,b-w-radial*0.025,q-w-radial*0.025],DARK);
        }
    }
}

pub(super) fn pod(m:&mut Mesh,pod:V3,paint:Paint) {
    let base=surround(pod,0.75,0.24,-0.246,0.246,0.093);
    let edge=surround(pod,0.93,0.24,-0.246,0.246,0.093);
    let lid=surround(pod,1.01,0.16,-0.175,0.175,0.068);
    skin(m,base,edge,paint);
    skin(m,edge,lid,WHITE);
    seal(m,lid,LINER);
    seal(m,base,DARK);
}

// Rounded pressure vessel with retaining bands and a feed to each jet pod.
pub(super) fn bottle(m:&mut Mesh,p:V3) {
    let end=|s:f64|p+X*(s*0.584);
    for i in 0..16 {
        let radial=|j:i32| {
            let (s,c)=sin_cos(TAU*j as f64/16.);
            UP*c+Z*s
        };
        let (a,b)=(radial(i),radial(i+1));
        let jacket=|m:&mut Mesh,x:f64,y:f64,r:f64,col| {
            let l=p+X*x;
            let h=p+X*y;
            m.smooth_quad([l+a*r,l+b*r,h+b*r,h+a*r],[a,b,b,a],col);
        };
        jacket(m,-0.584,0.584,0.19,STEEL);
        for s in [-1.,1.] {
            jacket(m,s*0.35,s*0.43,0.198,RUBBER);
            jacket(m,s*0.38,s*0.4,0.2,LINER);
            let mut lo=[a,b];
            for t in [0.46,0.91,1.18] {
                let hi=[a,b].map(|n|n*cos(t)+X*(s*sin(t)));
                let ns=[lo[0],lo[1],hi[1],hi[0]];
                m.smooth_quad(ns.map(|n|end(s)+n*0.19),ns,WHITE);
                lo=hi;
            }
        }
    }
    for s in [-1.,1.] {
        let tip=p+X*(s*0.75);
        tube(m,tip,tip+X*(s*0.067),0.085,0.085,8,GOLD);
        tube(m,tip+X*(s*0.06),tip+X*(s*0.33)-Z*0.07,0.039,0.039,6,LINER);
    }
}

// Open parabolic reflector with a three-point feed support.
pub(super) fn dish(m:&mut Mesh,p:V3) {
    let axis=(UP-Z).unit();
    let tangent=(UP+Z).unit();
    let point=|i:i32,r:f64| {
        let a=TAU*i as f64/18.;
        p+(X*cos(a)+tangent*sin(a))*r+axis*(1.2*r*r)
    };
    for i in 0..18 {
        m.tri(p,point(i,0.12),point(i+1,0.12),STEEL);
        for (a,b,c) in [(0.12,0.23,STEEL),(0.23,0.315,STEEL),(0.315,0.34,WHITE)] {
            let points=[point(i,a),point(i+1,a),point(i+1,b),point(i,b)];
            let normals=points.map(|q| {
                let delta=q-p;
                (axis-(delta-axis*delta.dot(axis))*2.4).unit()
            });
            m.smooth_quad(points,normals,c);
        }
        if i%6==0 {tube(m,point(i,0.32),p+axis*0.485,0.011,0.011,4,DARK);}
    }
}
