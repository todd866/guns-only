//! Foot-local shell. The outsole rolls up under the two lugs. The toe
//! box narrows into the tongue and the upper follows the shin forwards.
use super::*;

type Row=[P;8];

fn shell(b:Basis,sole:P,knee:P,board:bool)->[Row;7] {
    let s=if board {1.12}else{1.};
    let toe=if board {BOARD_TOE}else{0.185};
    let ankle=sole.add(b.u.mul(if board {BOARD_ANKLE}else{0.095}));
    let up=knee.sub(ankle).norm();
    let axis=tailor::collar(b,up.mul(-1.)).mul(-1.);
    // Turn the liner about the ankle, not the centre of the outsole.
    // The top sits inside the two folds of the trouser. The ski shell
    // holds its pitch longer than the padded snowboard tongue.
    let upper=|h:f64,follow:f64,shape:[(f64,f64);4]|->Row {
        let dir=up.lerp(axis,follow).norm();
        let flex=smooth01(dir.dot(b.u),-0.32,0.20);
        let centre=ankle.add(b.u.lerp(dir,flex).mul(h));
        let lean=b.u.lerp(dir,flex*if board {0.82}else{0.65}).norm();
        let (right,back)=tailor::transport(b.u,lean,b.r);
        std::array::from_fn(|i:usize|{
            let (x,z)=shape[i.min(7-i)];
            centre.add(right.mul(if i<4 {x}else{-x})).sub(back.mul(z))
        })
    };
    // Each row wraps from the right heel round the front to the left
    // heel. Keep the four sole stations, even on the free skating foot.
    let row=|side:[(f64,f64,f64);4]|std::array::from_fn(|i:usize|{
        let (x,y,z)=side[i.min(7-i)];
        b.map(sole,if i<4 {x}else{-x},y,z)
    });
    [
        row([(0.048*s,0.004,-0.105),(0.056*s,0.,-0.015),(0.058*s,0.,0.105),(0.040*s,0.006,toe)]),
        row([(0.048*s,0.021,-0.105),(0.054*s,0.014,-0.015),(0.058*s,0.016,0.105),(0.040*s,0.022,toe)]),
        row([(0.037*s,0.052,-0.094),(0.057*s,0.050,-0.012),(0.054*s,0.045,0.105),(0.030*s,0.051,toe-0.014)]),
        row([(0.031*s,0.085,-0.087),(0.059*s,0.084,-0.013),(0.046*s,0.075,0.060),(0.027*s,0.076,0.105)]),
        row([(0.026,0.106,-0.070),(0.058,0.109,-0.022),(0.052,0.108,0.038),(0.026,0.103,0.070)]),
        upper(0.074,if board {0.70}else{0.86},[(0.024,-0.060),(0.061,-0.017),(0.055,0.032),(0.024,0.062)]),
        upper(0.125,0.52,[(0.024,-0.060),(0.062,-0.019),(0.055,0.031),(0.025,0.063)]),
    ]
}

// The two ends meet the side panels. Across the arch the ladder strap
// follows the tongue. On a soft boot the same path carries crossed laces.
fn closure(m:&mut Mesh,b:Basis,rows:&[Row;7],pal:&Palette,side:f64,board:bool) {
    let out=b.r.mul(side);
    let strap=|k:usize,t:f64,skew:f64,half:f64|->[[P;2];4] {
        std::array::from_fn(|j|{
            let i=2+j;
            let start=rows[k][i];
            let end=rows[k+1][i];
            let delta=end.sub(start);
            let across=(1.5-j as f64)/1.5;
            let normal=b.r.mul(across).add(b.f).add(b.u.mul(if k==2 {1.4}else{0.38})).norm();
            let offset=if board && skew>0. {0.0045}else{0.003};
            let root=start.lerp(end,t+skew*across*side).add(normal.mul(offset));
            let width=delta.norm().mul(half);
            [root.sub(width),root.add(width)]
        })
    };
    if board {
        for k in [2,3] {
            for sign in [-1.,1.] {
                let line=strap(k,0.5,0.29*sign,0.0024);
                for ab in line.windows(2) {quad(m,ab[0][0],ab[0][1],ab[1][1],ab[1][0],pal.boot_cuff);}
            }
        }
        // Low-profile lace reel on the outside of the ankle.
        let (i,j)=if side>0. {(2,1)}else{(5,6)};
        let anchor=rows[4][i].lerp(rows[4][j],0.28);
        let axis=b.f.mul(side);
        let rim=make_ring::<6>(anchor.sub(out.mul(0.003)),b.u,axis,0.021,0.021,0.);
        let face=make_ring::<6>(anchor.add(out.mul(0.011)),b.u,axis,0.017,0.017,0.);
        loft_band(m,&rim,&face,|i|if i==1 {pal.boot_cuff}else{pal.dark_metal});
        cap_ring(m,&face,pal.metal);
    }else{
        for k in [2,3,4] {
            let bands=strap(k,0.53,0.08,if k==4 {0.010}else{0.006});
            for ab in bands.windows(2) {quad(m,ab[0][0],ab[0][1],ab[1][1],ab[1][0],pal.dark_metal);}
            // Turn down the end of the lever over the outside of the
            // shell. The catch mirrors with the foot, even riding switch.
            let [a,d]=if side>0. {bands[0]}else{[bands[3][1],bands[3][0]]};
            let raised=out.mul(0.011).sub(b.f.mul(0.008));
            let end=out.mul(0.008).sub(b.f.mul(0.039));
            let (lip,catch)=(a.add(raised),d.add(raised));
            let (e,f)=(a.add(end),d.add(end));
            quad(m,a,lip,catch,d,pal.metal);
            quad(m,lip,e,f,catch,pal.metal);
            tri(m,a,e,lip,pal.dark_metal);
            tri(m,d,catch,f,pal.dark_metal);
        }
    }
}

pub(super) fn draw(m:&mut Mesh,p:&Pose,pal:&Palette,board:bool) {
    for i in 0..2 {
        let b=p.foot_b[i];
        let sole=p.ankle[i].sub(b.u.mul(if board {BOARD_ANKLE}else{0.095}));
        let rows=shell(b,sole,p.knee[i],board);
        let [base,welt,cap,arch,ankle,shin,top]=&rows;
        for j in 0..3 {quad(m,base[j],base[j+1],base[6-j],base[7-j],pal.ski_base);}
        loft_band(m,welt,base,|j|if j==3 || j==7 {pal.dark_metal}else{pal.ski_base});
        surface::sew(m,&[welt,cap,arch,ankle,shin,top],!board,|k,j|match (k,j) {
            (0,3)|(1,0|6|7)|(2,7)=>pal.boot_cuff,
            (3,_)=>tint(pal.boot_shell,0.76),
            (4,_)=>pal.gaiter,
            (0,_)=>tint(pal.boot_shell,0.65),
            (1|2,3)=>tint(pal.boot_shell,1.65),
            _=>pal.boot_shell,
        });
        let mut liner=*top;
        liner.reverse();
        cap_ring(m,&liner,pal.gaiter);
        closure(m,b,&rows,pal,if i==0 {-1.}else{1.},board);
    }
}

#[test]
fn sole_stations_and_rockered_toes_clear_the_snow_on_both_edges() {
    for sport in [Sport::Ski,Sport::Board] {
        let board=sport==Sport::Board;
        let (height,toe,s)=if board {(BOARD_ANKLE,BOARD_TOE,1.12)}else{(0.095,0.185,1.)};
        for second in [false,true] {
            let mut r=Rider::new(sport,0.,0.,0.);
            r.vz=26.;
            r.yaw=if second {PI}else{0.};
            for edge in [-1.,-0.5,0.,0.5,1.] {
                r.edge=edge;
                let motion=Motion{reverse:reverse(r.yaw),..Default::default()};
                let p=compute_pose(&r,second,[0.37,-0.43],0.,motion);
                let mut mesh=Mesh::default();
                draw(&mut mesh,&p,&palette(second),board);
                let [verts,spray]=mesh.streams();
                assert!(spray.is_empty() && verts.len()<=300*3);
                let stride=verts.len()/2;
                for i in 0..2 {
                    let b=p.foot_b[i];
                    let sole=p.ankle[i].sub(b.u.mul(height));
                    let foot=&verts[i*stride..(i+1)*stride];
                    let present=|q:P|foot.iter().any(|v|v[0]==q.v().to_f32());
                    for side in [-s,s] {
                        assert!(present(b.map(sole,side*0.048,0.004,-0.105)));
                        assert!(present(b.map(sole,side*0.056,0.,-0.015)));
                        assert!(present(b.map(sole,side*0.058,0.,0.105)));
                        assert!(present(b.map(sole,side*0.040,0.006,toe)));
                    }
                    for &[[x,y,z],normal,_] in foot {
                        let q=P(x.into(),y.into(),z.into());
                        assert!(q.sub(sole).dot(b.u)>= -1e-6);
                        assert!(q.dot(p.slope_b.u)>0.);
                        assert!(normal.iter().all(|n|n.is_finite()));
                    }
                }
            }
        }
    }
}

#[test]
fn a_skating_boot_plants_on_snow_while_the_other_stays_on_the_pad() {
    use super::super::super::traverse::Skate;
    let r=Rider::new(Sport::Board,0.,0.,0.);
    let feet=[0.35,-0.35].map(|x|(v3(x,0.,0.04),V3::UP));
    let skate=Some(Skate{feet,yaw:0.,weight:1.});
    for second in [false,true] {
        let p=compute_pose(&r,second,[0.;2],0.,Motion{skate,..Default::default()});
        let mut mesh=Mesh::default();
        draw(&mut mesh,&p,&palette(second),true);
        let verts=mesh.streams()[0];
        for (i,boot) in verts.chunks_exact(verts.len()/2).enumerate() {
            let low=boot.iter().map(|v|v[0][1]).fold(f32::INFINITY,f32::min);
            let expected=if i==usize::from(second) {p.board_origin.1+0.034}else{0.};
            assert!((f64::from(low)-expected).abs()<1e-6);
        }
    }
}
