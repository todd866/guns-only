//! Canopy reference. The nose is at the foot, the tail at the top, lift at the centre.
//! A solid cue follows the eye, a cross shows where the other aircraft actually is.
use super::*;
use guns_core::math::{asin, atan2, sin};

fn canopy(dir: V3) -> [f32; 2] {
    let radius = ((0.5 - asin(dir.y) / core::f64::consts::PI) as f32 * 2.0).min(1.42);
    let bearing = atan2(dir.x, dir.z);
    [radius * sin(bearing) as f32, radius * cos(bearing) as f32]
}

/// One range scale for the combiner, the off-axis cue and the canopy reference.
pub(crate) fn range(metres: f64, metric: bool) -> String {
    if metric {
        if metres < 100.0 {
            format!("{metres:.0} M")
        } else if metres < 995.0 {
            format!("{:.0} M", (metres / 10.0).round() * 10.0)
        } else {
            format!("{:.1} KM", metres / 1000.0)
        }
    } else if to_ft(metres) < 1_000.0 {
        // Rounding to hundreds would read zero while the aircraft are still apart.
        format!("{:.0} FT", (to_ft(metres) / 10.0).round() * 10.0)
    } else if to_ft(metres) < 9950.0 {
        format!("{:.0} FT", (to_ft(metres) / 100.0).round() * 100.0)
    } else {
        format!("{:.1} NM", metres / guns_core::units::NM)
    }
}

/// Orthographic horizon on a unit attitude sphere. Each vertical slice
/// has half-height sqrt(1-x²). Pitch rotates the equator through that slice.
fn equator(x: f32, pitch_sine: f32) -> f32 {
    (1.0 - x*x).max(0.0).sqrt() * pitch_sine
}

/// Landscape leaves the centre and the lower sight line free. On a tall
/// phone the throttle and gun controls leave no room for a side column.
struct Strip {
    centre: [f32; 2],
    half: [f32; 2],
    scale: f32,
    column: bool,
}

impl Strip {
    fn new(o: &Overlay, s: &Shown) -> Self {
        let [left,top,right,bottom] = s.glass.map_or([SAFE,60.0,o.width-SAFE,HEIGHT-60.0], |g| g.clear(o.width));
        let wanted = s.glass.map_or(1.0, |g| (0.50 * g.unit()).max(1.0));
        let edge = s.glass.filter(|_| s.fight.0.phase.combat_controls()).map_or(left, |g| g.combat_sides(o.width).0);
        if o.width > HEIGHT && edge + 252.0*wanted < o.width*0.5 {
            let scale = wanted.min((bottom-top)/628.0);
            let half = [116.0*scale, 310.0*scale];
            Self { centre:[edge+half[0],bottom-half[1]], half, scale, column:true }
        } else {
            let scale = wanted.min((right-left)/618.0).min((bottom-0.68*HEIGHT)/215.0);
            let half = [302.0*scale,107.0*scale];
            Self { centre:[left+half[0],bottom-half[1]], half, scale, column:false }
        }
    }

    fn clear(&self, [x,y]: [f32;2], margin: f32) -> bool {
        self.scale <= 0.0 || (x-self.centre[0]).abs() > self.half[0]+margin
            || (y-self.centre[1]).abs() > self.half[1]+margin
    }
}

pub(crate) fn clear_of_strip(o: &Overlay, s: &Shown, p: [f32;2], margin: f32) -> bool {
    Strip::new(o,s).clear(p,margin)
}

fn vertical_speed(mps: f64, metric: bool) -> (&'static str, String) {
    if metric {
        let rate = (mps * 10.0).round() / 10.0;
        ("M/S", if rate == 0.0 { "0.0".into() } else { format!("{rate:+.1}") })
    } else {
        let rate = (to_ft(mps) * 6.0).round() as i32 * 10;
        ("FPM", if rate == 0 { "0".into() } else { format!("{rate:+}") })
    }
}

pub(super) fn draw(o: &mut Overlay, s: &Shown) {
    let Some(target) = s.padlock else { return };
    let jet = &s.frame.player;
    let dir = jet.att.unrotate(s.camera.att.forward());
    let other = jet.att.unrotate((target - s.camera.eye).unit_or(V3::FORWARD));
    let Strip { centre:[x,y], half:[w,h], scale:k, column } = Strip::new(o,s);
    if k <= 0.0 { return; }
    let section = |dx: f32, dy: f32| move |u: f32, v: f32| {
        if column { [x+(u+dx)*k,y+(v+dy)*k] } else { [x+u*k,y+v*k] }
    };
    let at = section(203.0,205.0);
    let line = [0.49, 0.72, 0.76, 0.88];
    let gold = [1.0, 0.76, 0.09, 1.0];
    o.panel([x-w,y-h], [2.0*w,2.0*h], 12.0 * k, [0.003, 0.012, 0.02, 0.78]);
    let metric = s.settings.comfort.metric;
    let (speed, alt, su, au) =
        if metric { (jet.cas * 3.6, jet.pos.y, "KM/H", "M") } else { (to_kt(jet.cas), to_ft(jet.pos.y), "KT", "FT") };
    let (heading, pitch, bank) = jet.att.heading_pitch_bank();
    let mag = (to_deg(heading) - s.land.map().variation).rem_euclid(360.0);
    let a = &s.frame.approach;
    let landing = !s.fight.0.phase.combat_view() && matches!(a.leg, Leg::Downwind | Leg::Base | Leg::Final)
        && s.mission.as_ref().is_none_or(|m| m.run.closed().is_some());
    let (unit, reading) = if landing { vertical_speed(jet.vel.y, metric) } else { ("G", format!("{:.1}", jet.g)) };
    for (label, value, v) in
        [(su, format!("{speed:.0}"), -61.0), (au, format!("{alt:.0}"), -12.0), (unit, reading, 37.0)]
    {
        o.figures(label, at(-294.0, v - 3.0), Align::Left, (58.0 / Overlay::figures_width(label, 1.0)).min(21.0) * k, line);
        o.figures(&value, at(-113.0, v), Align::Right, (106.0 / Overlay::figures_width(&value, 1.0)).min(30.0) * k, if label == "G" && (jet.g > 7.5 || jet.g < -0.5) { AMBER } else { WHITE });
    }
    // Keep the direction of the speed trend beside the speed even
    // when looking aft. No scale on the strip, so no projected length.
    let change = s.fight.0.speed_trend();
    if s.fight.0.phase.combat_controls() && combiner::visible_trend(change) {
        let sign = change.signum() as f32;
        combiner::trend_arrow(o,at(-98.0,-76.0+sign*14.0),-sign*28.0,k,line);
    }
    let distance = if crate::dogfight::page::terrain(s) {
        let height = if metric { jet.agl } else { to_ft(jet.agl) };
        format!("AGL {:.0}", height.max(0.0))
    } else {
        range((target - jet.pos).length(), metric)
    };
    o.line(at(-282.0, 51.0), at(-124.0, 51.0), 1.2 * k, line);
    o.figures(&distance, at(-124.0, 87.0), Align::Right, (162.0 / Overlay::figures_width(&distance, 1.0)).min(25.0) * k, gold);
    let at = section(-207.0, 3.0);
    // A small attitude indicator remains aircraft-relative, independent of head roll.
    let (sn, cs) = (sin(bank) as f32, cos(bank) as f32);
    let (cx, cy) = (207.0, -17.0);
    let ball = |u: f32, v: f32| at(cx + cs * u + sn * v, cy - sn * u + cs * v);
    let tilt = sin(pitch) as f32;
    const R: f32 = 62.0;
    let sky = [0.034, 0.22, 0.46, 1.0];
    let ground = [0.26, 0.09, 0.024, 1.0];
    // Fill the larger hemisphere, then draw the smaller cap up to the
    // curved horizon. Roll rotates the whole sphere under the fixed wings.
    let (base, cap, side) = if tilt >= 0.0 { (sky, ground, 1.0) } else { (ground, sky, -1.0) };
    o.panel(at(cx-R, cy-R), [2.0*R*k; 2], R*k, base);
    let mut last = ball(-R, 0.0);
    for i in -30..=30 {
        let x = i as f32 / 31.0;
        let rim = equator(x, side) * R;
        let v = equator(x, tilt) * R;
        if (rim-v).abs() > 2.0 {
            o.line(ball(x*R, rim-1.8*side), ball(x*R, v+side), 4.1*k, cap);
        }
    }
    for i in -30..=31 {
        let x = i as f32 / 31.0;
        let next = ball(x*R, equator(x, tilt)*R);
        o.line(last, next, 2.6*k, WHITE);
        last = next;
    }
    // The centreline of the sphere is a meridian. Its ten-degree marks
    // remain visible at steep pitch, including when the horizon is at the rim.
    for step in -8..=8 {
        if step == 0 { continue; }
        let relative = pitch - deg(f64::from(step)*10.0);
        if relative.abs() > deg(55.0) { continue; }
        let y = R * sin(relative) as f32;
        let half = if step % 3 == 0 { 17.0 } else { 9.0 };
        if y.abs() > 6.0 {
            o.line(ball(-half, y), ball(half, y), 1.8*k, line);
        }
    }
    o.ring(at(cx, cy), 63.0 * k, 2.0 * k, line);
    for side in [-1.0, 1.0] {
        o.line(at(cx + 10.0 * side, cy), at(cx + 42.0 * side, cy), 4.0 * k, gold);
        o.line(at(cx + 10.0 * side, cy), at(cx, cy + 8.0), 4.0 * k, gold);
    }
    if landing && a.leg == Leg::Final && let Some([course, glide]) = a.pointers() {
        for step in -2..=2 {
            let offset = step as f32 * 23.0;
            for p in [at(cx + offset, cy + 75.0), at(cx + 78.0, cy + offset)] {
                o.ring(p, 2.5*k, 2.0*k, line);
            }
        }
        for (u, v) in [(cx + 46.0*course, cy + 75.0), (cx + 78.0, cy + 46.0*glide)] {
            for side in [-1.0, 1.0] {
                for tip in [-1.0, 1.0] {
                    o.line(at(u + 7.0*side, v), at(u, v + 7.0*tip), 3.5*k, WHITE);
                }
            }
        }
    }
    o.figures(&format!("{:03}", mag.round() as i32 % 360), at(cx, 85.0), Align::Middle, 25.0 * k, WHITE);
    let at = section(0.0,-205.0);
    let point = |d| {
        let [u, v] = canopy(d);
        at(u * 49.0, v * 49.0)
    };
    o.ring(at(0.0, 0.0), 49.0 * k, 1.8 * k, line);
    o.line(at(0.0, -70.0), at(0.0, 70.0), 1.8 * k, line);
    o.line(at(-82.0, 0.0), at(82.0, 0.0), 1.7 * k, line);
    for (label, u, v) in [("6", 0.0, -80.0), ("9", -97.0, 10.0), ("3", 97.0, 10.0), ("12", 0.0, 101.0)] {
        o.figures(label, at(u, v), Align::Middle, 20.0 * k, WHITE);
    }
    // Trace the field of view on the canopy, even when it crosses six o'clock.
    let half = tan(s.camera.fov_y * 0.5);
    let aspect = f64::from(o.width / HEIGHT);
    let edge = |u: f64, v: f64| {
        let ray = guns_core::v3(u * half * aspect, v * half, 1.0).unit();
        point(jet.att.unrotate(s.camera.att.rotate(ray)))
    };
    for side in [-1.0, 1.0] {
        for i in 0..8 {
            let a = i as f64 * 0.25 - 1.0;
            for (p, q) in [(edge(a, side), edge(a + 0.25, side)), (edge(side, a), edge(side, a + 0.25))] {
                if (p[0] - q[0]).abs() + (p[1] - q[1]).abs() < 50.0 * k {
                    o.line(p, q, 1.7 * k, gold);
                }
            }
        }
    }
    o.line(at(0.0, 0.0), point(dir), 3.5 * k, gold);
    o.ring(point(dir), 4.0 * k, 7.0 * k, gold);
    let [u, v] = point(other);
    o.line([u - 11.0 * k, v], [u + 11.0 * k, v], 2.8 * k, WHITE);
    o.line([u, v - 11.0 * k], [u, v + 11.0 * k], 2.8 * k, WHITE);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn attitude_sphere_keeps_steep_climbs_and_dives_distinct() {
        for x in [-0.8, 0.0, 0.8] {
            let half = equator(x, 1.0);
            assert_eq!(equator(x, 0.0), 0.0);
            assert!((equator(x, sin(deg(30.0)) as f32) - half*0.5).abs() < 1e-6);
            let high = equator(x, sin(deg(70.0)) as f32);
            assert!(high > equator(x, sin(deg(45.0)) as f32) && high < half);
            assert_eq!(equator(x, sin(deg(-70.0)) as f32), -high);
        }
    }

    #[test]
    fn glide_and_course_show_the_direction_to_fly() {
        let deviation = |lateral,vertical,distance| guns_core::frame::ApproachFrame {
            active:true, lateral, vertical, distance, ..Default::default()
        }.pointers().unwrap();
        assert_eq!(deviation(0.0, 0.0, 100.0), [0.0, 0.0]);
        assert_eq!(deviation(30.0, 20.0, 800.0), [-0.5, 0.5]);
        assert_eq!(deviation(-60.0, -40.0, 3200.0), [0.5, -0.5]);
        assert_eq!(deviation(100.0, -90.0, 1599.0), [-1.0, -1.0]);
        assert_eq!(vertical_speed(-5.08, false), ("FPM", "-1000".into()));
        assert_eq!(vertical_speed(1.26, true), ("M/S", "+1.3".into()));
        assert_eq!(vertical_speed(-0.001, true).1, "0.0");
        assert_eq!(vertical_speed(-0.001, false).1, "0");
    }

    #[test]
    fn range_keeps_its_units_through_a_pass() {
        assert_eq!(range(12.0, true), "12 M");
        assert_eq!(range(12.0, false), "40 FT");
        assert_eq!(range(357.0, true), "360 M");
        assert_eq!(range(1200.0, true), "1.2 KM");
        assert_eq!(range(357.0, false), "1200 FT");
        assert_eq!(range(3704.0, false), "2.0 NM");
    }

    #[test]
    fn looking_over_either_shoulder_and_overhead() {
        assert_eq!(canopy(V3::FORWARD), [0.0, 1.0]);
        assert!(canopy(-V3::FORWARD)[1] < -0.99);
        assert!(canopy(V3::RIGHT)[0] > 0.99);
        assert!(canopy(-V3::RIGHT)[0] < -0.99);
        assert_eq!(canopy(V3::UP), [0.0, 0.0]);
        assert!(canopy((V3::FORWARD - V3::UP).unit())[1] > 1.4);
    }
}
