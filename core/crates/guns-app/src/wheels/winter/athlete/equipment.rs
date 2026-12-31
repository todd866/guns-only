//! A laminated deck. The running surface shares its support stations
//! with edge physics. Only the raised shovel and tail turn in at the ends.
use super::*;

mod bindings;
mod boot;
pub(super) mod contact;

pub(super) fn boots(m:&mut Mesh,p:&Pose,pal:&Palette,board:bool) {
    boot::draw(m,p,pal,board);
}

pub(super) fn draw(m:&mut Mesh,p:&Pose,pal:&Palette,board:bool) {
    if board {
        let grip=(p.stance_sign*p.indy.pressure) as f32;
        deck(m,p.board_b,p.board_origin,pal,Print::Board(grip));
    }else{
        for i in 0..2 {deck(m,p.ski_b[i],p.ski_origin[i],pal,Print::Ski(i));}
    }
    bindings::draw(m,p,pal,board);
}

type Station=(f64,f64,f64,f64);

struct Section {
    station:Station,
    v:f32,
    slope:f64,
    flare:f64,
}

// Inset from the extreme end and half span. Sample the tightest bend
// most densely. The snowboard's tail runs through the rear glove seat.
fn sections(board:bool)->&'static [Section] {
    use std::sync::OnceLock;
    static SKIS:OnceLock<Vec<Section>>=OnceLock::new();
    static BOARD:OnceLock<Vec<Section>>=OnceLock::new();
    let cache=if board {&BOARD}else{&SKIS};
    cache.get_or_init(|| {
        let profile=if board {&edge::BOARD[..]}else{&edge::SKI[..]};
        let mut points=Vec::with_capacity(28);
        let end=|i:usize,inside:usize| {
            let (z,_,y,t)=profile[i];
            let (next,_,h,d)=profile[inside];
            let curve:&[(f64,f64)]=match (board,i==0) {
                (true,true)=>&[(0.,0.004),(0.001,0.021),(0.003,0.036),(0.007,0.055),
                    (0.015,0.07925),(0.025,0.095),(0.040,0.110)],
                (true,false)=>&[(0.,0.004),(0.001,0.019),(0.003,0.032),(0.007,0.049),
                    (0.012,0.063),(0.020,0.080),(0.032,0.097),(0.049,0.113)],
                (false,true)=>&[(0.,0.003),(0.001,0.013),(0.004,0.024),(0.010,0.034),
                    (0.021,0.043),(0.038,0.050),(0.066,0.054)],
                (false,false)=>&[(0.,0.003),(0.001,0.011),(0.005,0.021),(0.013,0.030),
                    (0.026,0.038),(0.046,0.046),(0.076,0.052)],
            };
            curve.iter().map(move |&(inset,width)|{
                let u=inset/(next-z).abs();
                (z+u*(next-z),width,y+u*(h-y),t+u*(d-t))
            })
        };
        let last=profile.len()-1;
        points.extend(end(0,1));
        points.extend_from_slice(&profile[1..last]);
        points.extend(end(last,last-1).rev());

        let length=|a:Station,b:Station|(b.0-a.0).hypot(b.2-a.2);
        let total:f64=points.windows(2).map(|pair|length(pair[0],pair[1])).sum();
        let mut arc=0.;
        points.iter().enumerate().map(|(i,&station)|{
            let a=points[i.saturating_sub(1)];
            let b=points[(i+1).min(points.len()-1)];
            arc+=length(a,station);
            Section{station,v:(arc/total) as f32,slope:(b.2-a.2)/(b.0-a.0),flare:(b.1-a.1)/(b.0-a.0)}
        }).collect()
    })
}

type Corner=(V3,V3,[f32;2]);
struct Ring {
    faces:[(Corner,Corner,Fabric);7],
    centre:V3,
}

fn section(b:Basis,o:P,s:&Section,board:bool)->Ring {
    let (z,w,y,t)=s.station;
    let at=|x,h|b.map(o,x,y+h,z).v();
    let scale=if board {0.296}else{0.124};
    let point=|x,h,n:P|(at(x,h),n.v(),[(0.5+x/scale) as f32,s.v]);
    let up=b.vec(0.,1.,-s.slope).norm();
    let base=|x|point(x,0.,up.mul(-1.));
    let top=|x|point(x,t,up);
    let skirt=|sign:f64,h:f64|{
        let n=b.vec(sign,0.,-s.flare).norm();
        (at(sign*w,h),n.v(),[(h/t) as f32,s.v])
    };
    // The edge wraps around the last few millimetres of the tip. Keep
    // the very outside vertex on the actual snow contact line.
    let inner=w-(0.0021*(1.+s.flare*s.flare).sqrt()).min(w*0.84);
    let crown=point(0.,t+0.003*(w/0.072).min(1.),up);
    let lam=if board {Fabric::BoardTop}else{Fabric::SkiTop};
    Ring{centre:at(0.,t*0.5),faces:[
        (base(-w),base(-inner),Fabric::Steel),
        (base(-inner),base(inner),if board {Fabric::BoardBase}else{Fabric::SkiBase}),
        (base(inner),base(w),Fabric::Steel),
        (skirt(1.,0.),skirt(1.,t),Fabric::Sidewall),
        (top(w),if board {crown}else{top(-w)},lam),
        (if board {crown}else{top(-w)},top(-w),lam),
        (skirt(-1.,t),skirt(-1.,0.),Fabric::Sidewall),
    ]}
}

#[derive(Clone,Copy)]
enum Print { Board(f32), Ski(usize) }

fn deck(m:&mut Mesh,b:Basis,o:P,pal:&Palette,print:Print) {
    let board=matches!(print,Print::Board(_));
    let profile=sections(board);
    let dye=pal.ski_primary;
    let mut row=section(b,o,&profile[0],board);
    let cap=|m:&mut Mesh,row:&Ring,sign:f64|{
        let corner=|v|(v,b.f.mul(sign).v(),[0.5,0.5]);
        for (j,&(a,c,_)) in row.faces.iter().enumerate() {
            if !board && j==5 {continue}
            let (left,right)=if sign>0. {(a,c)}else{(c,a)};
            m.tailored([corner(row.centre),corner(left.0),corner(right.0)],dye,Fabric::Steel);
        }
    };
    cap(m,&row,-1.);
    for s in &profile[1..] {
        let next=section(b,o,s,board);
        for (j,&(a,c,kind)) in row.faces.iter().enumerate() {
            if !board && j==5 {continue}
            let (d,e,_)=next.faces[j];
            for tri in [[a,c,e],[a,e,d]] {
                // Only the waist can be under the glove. Leave the fine
                // graphics at the two ends in their native coordinates.
                if let Print::Board(grip)=print && grip!=0. && s.station.0.abs()<=0.22
                    && matches!(kind,Fabric::BoardTop|Fabric::BoardBase) {
                    m.gripped(tri,dye,kind,grip);
                }else if matches!(print,Print::Ski(1)) && matches!(kind,Fabric::SkiTop|Fabric::SkiBase) {
                    // Rotate the second sheet end for end. The two-ended
                    // print still reads from the bindings, while chips,
                    // scratches and the base grind now fall in different places.
                    m.tailored(tri.map(|(p,n,[u,v])|(p,n,[1.-u,1.-v])),dye,kind);
                }else{m.tailored(tri,dye,kind);}
            }
        }
        row=next;
    }
    cap(m,&row,1.);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(board:bool)->Mesh {
        let mut m=Mesh::default();
        let b=Basis{r:P(1.,0.,0.),u:P(0.,1.,0.),f:P(0.,0.,1.)};
        deck(&mut m,b,P(0.,0.,0.),&palette(false),if board {Print::Board(0.)}else{Print::Ski(0)});
        m
    }

    #[test]
    fn printed_size_matches_the_ski_and_only_wear_changes_between_the_pair() {
        let ski=edge::SKI;
        let length=ski.last().unwrap().0-ski[0].0;
        let waist=ski.iter().find(|s|s.0==0.).unwrap().1*2.;
        assert!((length-1.80).abs()<1e-7 && (waist-0.092).abs()<1e-7);
        let left=sample(false);
        let mut right=Mesh::default();
        let b=Basis{r:P(1.,0.,0.),u:P(0.,1.,0.),f:P(0.,0.,1.)};
        deck(&mut right,b,P(0.,0.,0.),&palette(false),Print::Ski(1));
        let (l,r)=(left.streams()[0],right.streams()[0]);
        assert_eq!(l.len(),r.len());
        let mut printed=0;
        for (a,z) in l.iter().zip(r) {
            let [colour,tag,t]=a[2];
            let kind=tag.floor() as u8;
            if kind==Fabric::SkiTop as u8 || kind==Fabric::SkiBase as u8 {
                assert_eq!((&a[..2],colour),(&z[..2],z[2][0]));
                let [_,other,v]=z[2];
                assert_eq!(kind,other.floor() as u8);
                assert!((v+t-1.).abs()<1e-6 && (tag.fract()+other.fract()-0.5).abs()<3e-6);
                printed+=1;
            }else{assert_eq!(a,z);}
        }
        assert!(printed>0);
    }

    #[test]
    fn banked_steel_holds_the_same_line_as_the_running_edge() {
        for sport in [Sport::Board,Sport::Ski] {
            let board=sport==Sport::Board;
            let m=sample(board);
            for k in -48..=48 {
                let roll=edge::bank(sport,f64::from(k)/48.,1.);
                let sole=edge::sole(sport,roll);
                let (sn,cs)=roll.sin_cos();
                let mut bottom=f64::INFINITY;
                let mut steel=f64::INFINITY;
                for &[[x,y,_],_,[_,id,_]] in m.streams()[0] {
                    let h=sole.up+f64::from(y)*cs-f64::from(x)*sn;
                    bottom=bottom.min(h);
                    if id as u8==Fabric::Steel as u8 {steel=steel.min(h);}
                }
                assert!((bottom-0.004).abs()<1e-7 && (steel-bottom).abs()<1e-7,
                    "board {board}, roll {roll}, bottom {bottom}, steel {steel}");
            }
        }
    }

    #[test]
    fn both_decks_are_closed_and_the_print_tracks_the_rocker() {
        for board in [false,true] {
            let profile=sections(board);
            let original=if board {&edge::BOARD[..]}else{&edge::SKI[..]};
            let last=profile.len()-1;
            assert_eq!(profile[0].v,0.);
            assert_eq!(profile[last].v,1.);
            for row in &original[1..original.len()-1] {
                assert!(profile.iter().any(|s|s.station==*row));
            }
            for rev in [true,false] {
                let row=|i|&profile[if rev {last-i}else{i}];
                assert!(row(0).station.1<=0.004);
                for i in 0..7 {
                    assert!(row(i).station.1<row(i+1).station.1);
                }
            }
            let m=sample(board);
            let mesh=m.streams()[0];
            assert!(mesh.len()<=3*if board {340}else{260});
            let mut front=Vec::new();
            let mut back=Vec::new();
            let p=|[x,y,z]:[f32;3]|P(x.into(),y.into(),z.into());
            for &[a,b,c] in mesh.as_chunks::<3>().0 {
                let n=p(b[0]).sub(p(a[0])).cross(p(c[0]).sub(p(a[0])));
                assert!(n.len()>1e-9);
                for (u,v) in [(a,b),(b,c),(c,a)] {
                    assert!((p(u[1]).len()-1.).abs()<1e-6 && p(u[1]).dot(n)>0.,
                        "board {board}, {:?} {:?} {:?} normal {:?}",a[0],b[0],c[0],u[1]);
                    let [_,tag,t]=u[2];
                    assert!((0.0..=0.5).contains(&tag.fract()) && (0.0..=1.).contains(&t));
                    if tag.floor()<19. {
                        let s=profile.iter().find(|s|s.station.0 as f32==u[0][2]).unwrap();
                        assert_eq!(s.v,t);
                        let width=if board {0.296}else{0.124};
                        assert!((tag.fract()*2.-0.5-u[0][0]/width).abs()<3e-6);
                    }
                    let e=(u[0].map(f32::to_bits),v[0].map(f32::to_bits));
                    front.push(e);
                    back.push((e.1,e.0));
                }
            }
            front.sort_unstable();
            back.sort_unstable();
            assert_eq!(front,back);
        }
    }
}
