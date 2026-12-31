//! Compacted lines on the gravel road sheet. Keep texture noise cosmetic.
use guns_core::math::smoothstep;

include!("gravel_limits.rs");

const TWO_LANES: f64 = 3.;
const FRACTION: f64 = 0.44;

fn width(half: f64) -> f64 {
    // Match Point::new's packed half width, including at the lane-count transition.
    (half * 4.).round().min(255.) * 0.25
}

fn miss(half: f64, x: f64) -> f64 {
    let w = width(half);
    let centre = if w >= TWO_LANES { w * FRACTION } else { 0. };
    ((x.abs() - centre).abs() - GAUGE_HALF).abs()
}

pub fn packed(half: f64, x: f64) -> f64 {
    1. - smoothstep(miss(half, x), CORE, FADE)
}

/// A loaded pass can clear a little loose stone. Preserve the full
/// advantage of an established line and never change the road profile.
pub fn compact(grip: f64, drag: f64, packed: f64) -> (f64,f64) {
    let share = packed.clamp(0.,1.);
    (grip + (0.76-grip).clamp(0.,0.032)*share, drag - (drag-0.022).clamp(0.,0.004)*share)
}

fn spare_width(w: f64) -> f64 {
    if w >= TWO_LANES { FRINGE } else { (w - GAUGE_HALF - FADE).clamp(0.,FRINGE) }
}

/// Loose aggregate pushed out by the grader. Narrow single tracks
/// may have no spare shoulder beyond the outer tyre.
pub fn fringe(half: f64, x: f64) -> f64 {
    let w = width(half);
    let spare = spare_width(w);
    if spare == 0. { return 0.; }
    1. - smoothstep(w - x.abs(), 0., spare)
}

const BED: f64 = 0.012;
const DEPTH: f64 = 0.006;

/// Amplitude of each washboard wave in metres, before tyre filtering.
pub fn roughness(worn: f64, fringe: f64) -> f64 {
    BED - DEPTH*worn + DEPTH*fringe
}

// Generate the shader from the same widths the tyres use.
pub fn wgsl() -> String {
    let [[ax,az],[bx,bz]] = guns_core::WASHBOARD;
    format!("
    // Opposite of the static height gradient, before tyre speed filtering.
    fn gravel_wave(p: vec2f, line: f32, edge: f32, dx: vec2f, dy: vec2f) -> vec2f {{
        let a = vec2f({ax:.3},{az:.3});
        let b = vec2f({bx:.3},{bz:.3});
        let span = max(abs(vec2f(dot(a,dx),dot(b,dx))),abs(vec2f(dot(a,dy),dot(b,dy))));
        let weight = 1.-smoothstep(vec2f(0.65),vec2f(2.65),span);
        let slope = cos(vec2f(dot(a,p),dot(b,p))) * weight;
        return -(a*slope.x+b*slope.y)*({BED:.3}-{DEPTH:.3}*line+{DEPTH:.3}*edge);
    }}
    fn gravel_line(w: f32, x: f32) -> f32 {{
        let centre = select(0.,w*{FRACTION:.3},w >= {TWO_LANES:.3});
        return 1.-smoothstep({CORE:.3},{FADE:.3},abs(abs(x-centre)-{GAUGE_HALF:.3}));
    }}
    // Signed area from a tyre centre to each edge of a pixel.
    // Integrate 1 - smoothstep exactly over the shoulder of the rut.
    fn gravel_area(x: vec4f) -> vec4f {{
        let t = saturate((abs(x)-{CORE:.3})/({FADE:.3}-{CORE:.3}));
        return sign(x)*(min(abs(x),vec4f({CORE:.3}))+({FADE:.3}-{CORE:.3})*t*(1.-t*t*(1.-0.5*t)));
    }}
    fn gravel_coverage(w: f32, x: f32, span: f32) -> f32 {{
        let two = w >= {TWO_LANES:.3};
        let lane = select(0.,w*{FRACTION:.3},two);
        let offset = vec4f(x-lane,x-lane,x+lane,x+lane)+vec4f(-1.,1.,-1.,1.)*{GAUGE_HALF:.3};
        let area = gravel_area(offset+0.5*span)-gravel_area(offset-0.5*span);
        return saturate((area.x+area.y+select(0.,area.z+area.w,two))/span);
    }}
    // Use the same absorption through the windscreen and in the mirrors.
    fn gravel_absorption(rain: f32, tracks: f32, variation: f32) -> vec3f {{
        return 1.-rain*(vec3f(0.44,0.46,0.48)+0.10*tracks+0.13*variation);
    }}
    fn gravel_fringe(w: f32, x: f32) -> f32 {{
        let spare = select(clamp(w-{GAUGE_HALF:.3}-{FADE:.3},0.,{FRINGE:.3}),{FRINGE:.3},w >= {TWO_LANES:.3});
        return select(0.,1.-smoothstep(0.,max(0.001,spare),w-x),spare > 0.);
    }}")
}

#[test]
fn the_loose_edge_stays_outside_the_packed_tracks() {
    for q in 0..=255 {
        let w = width(f64::from(q) / 4.);
        let spare = spare_width(w);
        let centre = if w >= TWO_LANES { w * FRACTION } else { 0. };
        assert!((0.0..=FRINGE).contains(&spare));
        if spare > 0. {
            assert!(w - spare >= centre + GAUGE_HALF + FADE - 1e-9);
            for side in [-1., 1.] {
                assert!(fringe(w,side * (w - spare)) < 1e-9);
                assert_eq!(fringe(w,side * w),1.);
            }
        } else {
            assert_eq!(fringe(w,w),0.);
        }
    }
}

#[test]
fn the_ripple_flattens_on_packed_tracks_and_rises_at_the_edge() {
    for w in [2.,3.,4.,5.] {
        let core = if w >= TWO_LANES { w * FRACTION + GAUGE_HALF } else { GAUGE_HALF };
        let amplitude = |x| roughness(packed(w,x),fringe(w,x));
        assert!((amplitude(core)-0.006).abs()<1e-12);
        assert!((amplitude(w)-0.018).abs()<1e-12);
        for i in 0..=100 {
            let x = w*f64::from(i)/100.;
            assert_eq!(amplitude(x),amplitude(-x));
            assert!((0.006..=0.0181).contains(&amplitude(x)));
        }
    }
}

#[test]
fn projected_tracks_integrate_the_tyre_survey() {
    // Reference the generated shader against the physics at grazing and
    // broadside angles, including pixels spanning multiple tyre paths.
    let area = |x:f64| {
        let t = ((x.abs()-CORE)/(FADE-CORE)).clamp(0.,1.);
        x.signum()*(x.abs().min(CORE)+(FADE-CORE)*t*(1.-t*t*(1.-0.5*t)))
    };
    for w in [1.75,2.75,3.,3.5,5.] {
        let lanes = if w < TWO_LANES { vec![0.] } else { vec![-w*FRACTION,w*FRACTION] };
        for span in [0.02,0.12,0.55,1.4,3.] {
            for i in -50..=50 {
                let x = f64::from(i)/10.;
                let mut integrated = 0.;
                for centre in &lanes {
                    for track in [centre-GAUGE_HALF,centre+GAUGE_HALF] {
                        integrated += area(x-track+span*0.5)-area(x-track-span*0.5);
                    }
                }
                let samples = (0..256).map(|j| packed(w,x+span*((f64::from(j)+0.5)/256.-0.5))).sum::<f64>()/256.;
                assert!((integrated/span-samples).abs()<0.0001,"{w} {x} {span}");
            }
        }
    }
}
