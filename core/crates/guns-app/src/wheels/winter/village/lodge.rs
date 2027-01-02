pub(super) use guns_render::models::lodge::draw;
#[cfg(test)]
use super::*;
#[cfg(test)]
use guns_render::models::lodge::C_SNOW_TOP;

#[test]
fn the_eaves_cover_both_walls_and_the_towers_join_the_ridge() {
    let frame=Frame::yaw(V3::UP*0.,0.);
    for (w,h,hotel) in [(10.,5.,false),(11.,7.,false),(12.,9.,true),(13.,5.,false),
        (20.,7.,false),(27.,20.,true),(38.,22.,true)] {
        for detail in [false,true] {
            let mut m=Mesh::default();
            draw(&mut m,&frame,w,h,hotel,detail);
            let [mesh,overlay]=m.streams();
            assert!(overlay.is_empty());
            let triangles=mesh.len()/3;
            println!("Lodge {w} x {h} detailed {detail}: {triangles} triangles");
            assert!(triangles<if hotel {1400}else{820});
            let mut base=false;
            let mut ridge=[false;2];
            let mut eaves=[false;2];
            for tri in mesh.as_chunks::<3>().0 {
                let [a,b,c]=std::array::from_fn(|i|{
                    let [p,n,col]=tri[i];
                    assert!(p.into_iter().chain(n).chain(col).all(f32::is_finite));
                    let [x,y,z]=p.map(f64::from);
                    base|=y<= -5.99;
                    if col==C_SNOW_TOP {
                        if (y-h-4.).abs()<0.001 && z.abs()<0.001 && x.abs()>=w-0.01 {
                            ridge[usize::from(x>0.)]=true;
                        }
                        if z.abs()>6. && y>h-1. {eaves[usize::from(z>0.)]=true;}
                    }
                    v3(x,y,z)
                });
                assert!((b-a).cross(c-a).length()>1e-6,"zero-area triangle {tri:?}");
            }
            assert!(base && ridge==[true;2] && eaves==[true;2]);
        }
    }
}
