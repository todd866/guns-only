//! Retain survey-scale light on the long triangles beyond the trails.
//! The contact solver and the skiable mesh never read this texture.
use super::Land;

const SIZE:usize=1024;
const STEP:f64=30.;

// March each row west, then advance north so the previous row lies
// up-sun. Shift the centre west to cover both shores from the upper bowl.
fn site(i:usize,j:usize)->(f64,f64) {
    let x=(j as f64-512.)*STEP;
    let z=(i as f64-320.)*STEP;
    (4410.-z,-39000.+x)
}

pub(super) fn survey(land:&dyn Land)->Vec<u8> {
    let mut heights=Vec::with_capacity(SIZE*SIZE);
    for j in 0..SIZE {
        for i in 0..SIZE {
            let (east,north)=site(i,j);
            heights.push(land.height(east,north) as f32);
        }
    }
    shade(&heights,SIZE)
}

fn shade(y:&[f32],width:usize)->Vec<u8> {
    // A running horizon in metres above sea level. Advance the higher of
    // the previous ground and its shadow along the sun ray. The read at
    // i+1 always comes from the previous row, even at the far boundary.
    let mut horizon=vec![0_f32;width];
    let mut rgba=Vec::with_capacity(y.len()*4);
    let byte=|v:f32|(v*255.+0.5) as u8;
    for (j,row) in y.chunks_exact(width).enumerate() {
        let prev=j.saturating_sub(1)*width;
        let next=(j+1).min(width-1)*width;
        let step=((next-prev)/width) as f32;
        for (i,&h) in row.iter().enumerate() {
            let a=i.saturating_sub(1);
            let b=(i+1).min(width-1);
            let dx=(y[prev+i]-y[next+i])/step;
            let dz=(row[a]-row[b])/(b-a) as f32;
            let scale=0.5/(dx*dx+dz*dz+(STEP*STEP) as f32).sqrt();
            let cast=horizon[i]+(horizon[b]-horizon[i])*(0.314/0.844)-(STEP as f32)*(0.435/0.844);
            horizon[i]=cast.max(h);
            let t=((cast-h)/15.).clamp(0.,1.);
            let light=1.-t*t*(3.-2.*t);
            // Square-root coding gives more levels to the delta and shoreline.
            rgba.extend([byte(0.5+dx*scale),byte(0.5+dz*scale),byte(light),byte((h.max(0.)/2700.).sqrt())]);
        }
    }
    rgba
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_origin_and_both_axes_follow_the_world_grid() {
        assert_eq!(site(320,512),(4410.,-39000.));
        assert_eq!(site(321,512),(4380.,-39000.));
        assert_eq!(site(320,513),(4410.,-38970.));
        assert_eq!(site(0,0),(14010.,-54360.));
        assert_eq!(site(1023,1023),(-16680.,-23670.));
    }

    #[test]
    fn contours_face_downhill_and_preserve_the_inlet() {
        let plane:Vec<_>=(0..81).map(|p|30.*(p%9) as f32+15.*(p/9) as f32).collect();
        let pixels=shade(&plane,9);
        assert_eq!(pixels.len(),81*4);
        for &[x,z,light,_] in pixels.as_chunks::<4>().0 {
            assert_eq!([x,light],[85,255]);
            // The normal's z component is -2/3, exactly between two codes.
            assert_eq!((f32::from(z)-42.5).abs(),0.5);
        }
        assert_eq!(pixels[3],0);
        assert!(pixels[7]>0 && pixels[7]<pixels[11]);
    }

    #[test]
    fn a_ridge_shelters_the_valley_until_the_sun_clears_it() {
        let mut heights=[0_f32;16*16];
        heights[32..48].fill(93.);
        let pixels=shade(&heights,16);
        for i in 0..16 {
            let sun=|row:usize|pixels[(row*16+i)*4+2];
            assert_eq!([sun(1),sun(2),sun(3),sun(6),sun(10)],[255,255,0,0,255]);
        }
        heights[32..40].fill(0.);
        let pixels=shade(&heights,16);
        let light=|i:usize|pixels[(6*16+i)*4+2];
        assert_eq!(light(1),255);
        assert_eq!(light(12),0);
        // The shadow fans toward lower z beyond the end of the ridge.
        assert_eq!((light(6),light(7)),(255,0));
    }
}
