//! Shade cast by the equipment into the skylight just above the snow.
//! No history here. A groove belongs to the snow, this belongs to a rider.
use super::*;
use super::super::super::hill;
use guns_render::alpine::ShadeRow as Row;

const SKIRT:f64=0.060;
const REACH:f32=0.057;
const LIFT:f64=0.0018;

// A chord across a sharp lip can disappear into the hill or stand above
// the steel. Bisect only the affected spans, never the whole running base.
fn segment(m:&mut Mesh,ends:[(Station,Row);2],sample:&mut impl FnMut(Station)->Row,depth:u8) {
    let [(a,left),(b,right)]=ends;
    if depth<6 && b.0-a.0>0.005 {
        let s=((a.0+b.0)*0.5,(a.1+b.1)*0.5,(a.2+b.2)*0.5,0.);
        let mid=sample(s);
        if (0..2).any(|i|((left.ends[i].y+right.ends[i].y)*0.5-mid.ends[i].y).abs()>0.0007) {
            segment(m,[ends[0],(s,mid)],sample,depth+1);
            segment(m,[(s,mid),ends[1]],sample,depth+1);
            return
        }
    }
    if left.gaps.into_iter().chain(right.gaps).any(|h|h<REACH) {
        m.base_shade([left,right],SKIRT as f32);
    }
}

fn base(m:&mut Mesh,b:Basis,o:P,board:bool,mut sheet:impl FnMut(f64,f64)->(f64,f64)) {
    // Project the final stance, including lead, counter-rotation and
    // rocker. The tail may be the leading end, even with no speed.
    let side=v3(b.r.0,0.,b.r.2);
    let span=side.length();
    if span<0.2 || b.u.1<0.2 {return}
    let outward=side*(SKIRT/span);
    let profile=if board {&edge::BOARD[..]}else{&edge::SKI[..]};
    let mut sample=|(z,w,y,_):Station| {
        let steel=[-w,w].map(|x|b.map(o,x,y,z).v());
        let gaps=steel.map(|p|{
            let (h,ny)=sheet(p.x,p.z);
            ((p.y-h)*ny) as f32
        });
        let ends=[steel[0]-outward,steel[1]+outward].map(|p|v3(p.x,sheet(p.x,p.z).0+LIFT,p.z));
        let fade=smooth01(z,profile[0].0,profile[1].0)
            *(1.-smooth01(z,profile[profile.len()-2].0,profile[profile.len()-1].0));
        Row{ends,width:(w*span) as f32,gaps,fade:fade as f32}
    };
    let mut rows=sections(board).iter().map(|s|s.station);
    let first=rows.next().unwrap();
    let mut prev=(first,sample(first));
    for s in rows {
        let next=(s,sample(s));
        segment(m,[prev,next],&mut sample,0);
        prev=next;
    }
}

pub(in super::super) fn shade(m:&mut Mesh,p:&Pose,r:&Rider,motion:Motion) {
    if r.fallen || motion.jib[0]>0. || motion.wire>0. {return}
    if !r.grounded && r.y-hill::height(r.x,r.z)>1.2 {return}
    let mut patch=hill::Patch::default();
    let mut sheet=|x,z|patch.sample(x,z);
    if r.sport==Sport::Board {
        base(m,p.board_b,p.board_origin,true,sheet);
    }else{
        for i in 0..2 {base(m,p.ski_b[i],p.ski_origin[i],false,&mut sheet);}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn supported_rails_change_sides_in_switch_and_fade_before_flight() {
        for sport in [Sport::Board,Sport::Ski,Sport::Wing] {
            for yaw in [0.,PI] {
                for edge in [-0.92,0.,0.92] {
                    let mut r=Rider::new(sport,-205.,hill::height(-205.,1600.),1600.);
                    r.vz=if edge==0. {0.}else{19.};
                    r.yaw=yaw;
                    r.edge=edge;
                    let motion=Motion{reverse:reverse(yaw),..Default::default()};
                    let grade=[0.,-0.342];
                    let mut m=Mesh::default();
                    let p=compute_pose(&r,false,grade,0.,motion);
                    shade(&mut m,&p,&r,motion);
                    let stream=m.streams()[1];
                    assert!(!stream.is_empty() && stream.len()<=288);
                    if yaw==0. && edge>=0. {
                        println!("{sport:?} roll input {edge}, {} vertices, {} bytes",stream.len(),std::mem::size_of_val(stream));
                    }
                    let mut low=[1_f32;2];
                    for &[point,[x,l,h],[w,tag,fade]] in stream {
                        assert!(x.abs()>w && tag == -1. && (0.0..=1.0).contains(&fade));
                        let gap=f64::from(point[1])-hill::sheet(point[0].into(),point[2].into());
                        assert!((gap-LIFT).abs()<0.0001);
                        low=[low[0].min(l),low[1].min(h)];
                    }
                    let down=usize::from(edge*yaw.cos()>0.);
                    assert!((low[down]-0.004).abs()<0.00001,"{sport:?} {edge} {yaw} {low:?}");
                    if edge==0. {assert_eq!(low[0],low[1]);}
                    else {assert!(low[1-down]>0.045);}
                    // Hold the pose flat as the deck leaves the ground.
                    // The cut-off is geometric, independent of a state bit.
                    r.y+=0.08;
                    let p=compute_pose(&r,false,grade,0.,motion);
                    let mut sky=Mesh::default();
                    shade(&mut sky,&p,&r,motion);
                    assert!(sky.streams()[1].is_empty());
                }
            }
        }
    }

    #[test]
    fn rails_and_box_slides_do_not_receive_snow_shade() {
        let r=Rider::new(Sport::Ski,-205.,hill::height(-205.,1600.),1600.);
        let p=compute_pose(&r,false,[0.,-0.342],0.,Motion::default());
        let mut m=Mesh::default();
        for motion in [Motion{jib:[1.,0.,0.],..Default::default()},Motion{wire:1.,..Default::default()}] {
            shade(&mut m,&p,&r,motion);
        }
        assert!(m.streams()[1].is_empty());
    }

    #[test]
    fn a_crossing_span_clears_the_park_crest() {
        // The largest cut can be near one end of a chord. Inspect the
        // exact crest, including the join between the two triangles.
        for lip in hill::JUMPS {
            let mut patch=hill::Patch::default();
            let b=Basis{r:P(1.,0.,0.),u:P(0.,1.,0.),f:P(0.,0.,1.)};
            let top=hill::sheet(-205.,lip);
            for k in 1..=68 {
                let z=lip-0.005*f64::from(k);
                let mut m=Mesh::default();
                base(&mut m,b,P(-205.,hill::sheet(-205.,z)+0.004,z),false,|x,z|patch.sample(x,z));
                let mut crossed=false;
                for tri in m.streams()[1].as_chunks::<3>().0 {
                    for i in 0..3 {
                        let [_,y,a]=tri[i][0].map(f64::from);
                        let [_,h,c]=tri[(i+1)%3][0].map(f64::from);
                        if a.min(c)>=lip || a.max(c)<lip {continue}
                        let gap=y+(h-y)*(lip-a)/(c-a)-top;
                        assert!(gap>0. && gap<0.004,"{lip} z={z} [{a},{c}] gap={gap}");
                        crossed=true;
                    }
                }
                assert!(crossed,"{lip} {z}");
            }
        }
    }
}
