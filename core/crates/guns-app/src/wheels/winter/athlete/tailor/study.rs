//! Test-only export of the sections emitted in the chase camera.
//! Set ALYESKA_STUDY to an output directory for tools/winter/chase.py.
use super::*;
use std::{io::Write,path::PathBuf};

pub(super) fn pigment([r,g,b]:[f32;3])->[f32;3] {
    if g>=8. {
        return [0,8,16].map(|n|((((r as u32)>>n)&255u32) as f32/255.).powi(2))
    }
    let red=if r<=-2. {-2.-r}else{r};
    let green=if g>=6. {g-6.}else if g>=4. {g-4.}else{g};
    [red,green,b]
}

fn write_obj(file:PathBuf,parts:&[(&str,Mesh)])->std::io::Result<()> {
    let mut out=std::io::BufWriter::new(std::fs::File::create(file)?);
    let mut i=1;
    for (name,mesh) in parts {
        writeln!(out,"o {name}")?;
        for tri in mesh.streams()[0].as_chunks::<3>().0 {
            let mut xyz=[P(0.,0.,0.);3];
            let mut normal=P(0.,0.,0.);
            for (j,&[[x,y,z],[nx,ny,nz],colour]) in tri.iter().enumerate() {
                let [r,g,b]=pigment(colour);
                xyz[j]=P(x.into(),y.into(),z.into());
                normal=normal.add(P(nx.into(),ny.into(),nz.into()));
                writeln!(out,"v {x} {y} {z} {r} {g} {b}")?;
            }
            let [a,b,c]=xyz;
            let flip=b.sub(a).cross(c.sub(a)).dot(normal)<0.;
            let (j,k)=if flip {(i+2,i+1)}else{(i+1,i+2)};
            writeln!(out,"f {i} {j} {k}")?;
            i+=3;
        }
    }
    out.flush()
}

#[test]
fn chase_fitting_poses()->std::io::Result<()> {
    let output=std::env::var_os("ALYESKA_STUDY").map(PathBuf::from);
    if let Some(dir)=&output {std::fs::create_dir_all(dir)?}
    for (name,sport,edge,second) in [
        ("neutral",Sport::Board,0.,false),("heel",Sport::Board,-0.90,false),
        ("ski",Sport::Ski,0.92,true),("wing",Sport::Wing,-0.42,false),
        ("indy",Sport::Board,0.,false),("indy-right",Sport::Board,0.,true),
        ("compress",Sport::Board,-0.24,false),("compress-right",Sport::Board,0.24,true),
    ] {
        let mut r=Rider::new(sport,0.,0.,0.);
        r.vz=21.;
        r.edge=edge;
        r.lateral_g=edge*1.18;
        let wing=sport==Sport::Wing;
        if wing {r.wing=1.;r.grounded=false;}
        let mut balance=Balance::default();
        for _ in 0..100 {balance.step(&r,0.);}
        let mut motion=Motion{balance:Some(balance.pose),compression:0.48*edge.abs(),..Default::default()};
        // Keep these isolated fitting poses separate from the timed replay.
        // Use both foot positions with the same load in the rider's frame.
        if name.starts_with("indy") {
            r.grounded=false;
            motion.posture=Some((1.,0.));
            motion.grip=Grip::Standard;
            motion.reach=1.;
        }else if name.starts_with("compress") {
            motion.posture=Some((0.,0.94));
            motion.kit=load::Load::displaced(-V3::UP*0.082,V3::FORWARD);
        }
        let p=compute_pose(&r,second,[0.,0.],0.7,motion);
        let pal=palette(second);
        let fit=motion.kit.fit(&p);
        let mut parts=Vec::new();
        let mut section=|label,draw:&dyn Fn(&mut Mesh)|{
            let mut m=Mesh::default();
            draw(&mut m);
            let v=m.streams()[0];
            assert!(!v.is_empty() && v.len().is_multiple_of(3));
            for &[pos,n,c] in v {
                assert!(pos.into_iter().chain(n).chain(pigment(c)).all(f32::is_finite));
            }
            parts.push((label,m));
        };
        section("Shell",&|m|draw_torso_and_hood(m,&p,&pal,Some(&fit)));
        section("Harness",&|m|draw_backpack_and_harness(m,&p,&pal,wing,&fit));
        section("Trousers",&|m|draw_pelvis_and_legs(m,&p,&pal));
        section("Helmet",&|m|draw_head_helmet_goggles(m,&p,&pal));
        section("Arms",&|m|draw_arms_and_gloves(m,&p,&pal,Some((&r,motion))));
        section("Boots",&|m|draw_boots(m,&p,&pal,sport==Sport::Board));
        if sport==Sport::Board {
            section("Board",&|m|draw_snowboard_and_bindings(m,&p,&pal));
        }else{
            section("Skis",&|m|draw_skis_and_bindings(m,&p,&pal));
            if wing {
                section("Toggles",&|m|for si in 0..2 {
                    let (c,_)=toggle_handle(&p,si,false);
                    box_basis(m,p.hand_b[si],c,0.052,0.014,0.014,pal.toggle_col);
                });
            }else{
                section("Poles",&|m|draw_ski_poles(m,&p,&pal,p.hand));
            }
        }
        let count:usize=parts.iter().map(|(_,m)|m.streams()[0].len()).sum();
        assert!(count*36<384*1024,"{name} has {count} vertices");
        if let Some(dir)=&output {write_obj(dir.join(format!("{name}.obj")),&parts)?}
    }
    Ok(())
}
