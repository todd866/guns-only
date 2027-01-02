//! Replay ring buffer (last 8 s of all 6 cars at 15 Hz), post-finish 5 s handheld crowd-phone
//! highlight clip of the worst knock, and wordless race HUD (carried drone icon, blinking edge
//! warning, and running windscreen splatter blobs that leave the middle third clear).
use super::cast::{DriverAnim, rival_bodies, rival_bodies_with_driver, rival_driver_shape};
use super::course::Course;
use super::drones::{DroneKind, MAX_RACERS};
use super::knocks::KnockScore;
use super::{Derby, LAPS, RivalKind};
use crate::sheet::{self, DARK, GOLD, Icon, WHITE};
use crate::wheels::strip::GREEN;
use crate::wheels::{Which, parked_vehicle_bodies, vehicle_bodies};
use guns_core::math::{TAU, atan2, cos, sin};
use guns_core::{DT, Quat, V3, v3};
use guns_render::Camera;
use guns_render::guns_life::{Body, Shape};
use guns_render::overlay::{Align, Ink, Overlay};

/// Recording cadence: every 8 physics ticks = 15 Hz.
pub const SAMPLE_EVERY: u32 = 8;
/// 8 seconds of history at 15 Hz = 120 samples.
pub const RING_FRAMES: usize = 120;
/// Highlight clip duration: 5.0 seconds (600 ticks at 120 Hz = 75 recorded frames).
pub const CLIP_TICKS: u32 = 5 * 120;
pub const CLIP_FRAMES: usize = 75;
/// Post-clip hay-bale podium duration: 4.0 seconds (480 ticks at 120 Hz).
pub const PODIUM_TICKS: u32 = 4 * 120;
/// Pre-knock lead-in kept before the worst knock impact (~1.2 s = 18 samples).
const LEAD_IN_FRAMES: usize = 18;

#[derive(Clone, Copy, Debug)]
pub struct CarSnap {
    pub active: bool,
    pub which: Which,
    pub rival_kind: Option<RivalKind>,
    pub pos: V3,
    pub att: Quat,
    pub paint: [f32; 3],
    pub tiny: bool,
    pub steer: f64,
    pub spin: f64,
}

impl Default for CarSnap {
    fn default() -> Self {
        Self {
            active: false,
            which: Which::Truck,
            rival_kind: None,
            pos: V3::ZERO,
            att: Quat::IDENTITY,
            paint: [0.5; 3],
            tiny: false,
            steer: 0.0,
            spin: 0.0,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct TapeFrame {
    pub race_tick: u32,
    pub cars: [CarSnap; MAX_RACERS],
}

impl Default for TapeFrame {
    fn default() -> Self {
        Self { race_tick: 0, cars: [CarSnap::default(); MAX_RACERS] }
    }
}

/// Rolling 8-second tape of all 6 cars + captured 5-second worst-knock highlight reel.
pub struct TapeBuffer {
    ring: Vec<TapeFrame>,
    tick_acc: u32,
    /// Pending capture for the worst knock so we keep recording 3.8 s after the impact.
    pending_knock: Option<(KnockScore, usize)>,
    /// Finalised 5 s clip of the worst knock seen so far in this race.
    pub best_clip: Option<(KnockScore, Vec<TapeFrame>)>,
}

impl Default for TapeBuffer {
    fn default() -> Self {
        Self {
            ring: Vec::with_capacity(RING_FRAMES),
            tick_acc: 0,
            pending_knock: None,
            best_clip: None,
        }
    }
}

impl TapeBuffer {
    pub fn reset(&mut self) {
        self.ring.clear();
        self.tick_acc = 0;
        self.pending_knock = None;
        self.best_clip = None;
    }

    pub fn len(&self) -> usize {
        self.ring.len()
    }

    pub fn is_empty(&self) -> bool {
        self.ring.is_empty()
    }

    /// Record one physics tick (stores a snapshot every `SAMPLE_EVERY` ticks = 15 Hz).
    pub fn record(&mut self, race_tick: u32, cars: [CarSnap; MAX_RACERS], worst: Option<KnockScore>) {
        self.tick_acc = self.tick_acc.saturating_add(1);
        if self.tick_acc < SAMPLE_EVERY && !self.ring.is_empty() {
            return;
        }
        self.tick_acc = 0;
        if self.ring.len() >= RING_FRAMES {
            self.ring.remove(0);
        }
        self.ring.push(TapeFrame { race_tick, cars });

        // If a new worst knock just happened, arm a capture window so we save 5 s around it.
        if let Some(score) = worst {
            let better_than_best = self.best_clip.as_ref().is_none_or(|(b, _)| score.worse_than(b));
            let better_than_pending = self.pending_knock.is_none_or(|(p, _)| score.worse_than(&p));
            if better_than_best && better_than_pending {
                self.pending_knock = Some((score, 0));
            }
        }

        // Advance pending capture until we have ~3.8 s of post-knock flight & landing.
        if let Some((score, after)) = self.pending_knock {
            let next_after = after + 1;
            let want_after = CLIP_FRAMES.saturating_sub(LEAD_IN_FRAMES);
            if next_after >= want_after {
                let start = self.ring.len().saturating_sub(CLIP_FRAMES);
                self.best_clip = Some((score, self.ring[start..].to_vec()));
                self.pending_knock = None;
            } else {
                self.pending_knock = Some((score, next_after));
            }
        }
    }

    /// Build the 5-second highlight playback for the finish (uses the worst knock clip if captured,
    /// otherwise the pending knock or the last 5 s of the 8 s ring buffer).
    pub fn make_clip(&self, fallback_worst: Option<KnockScore>) -> Option<ClipPlayer> {
        let (score, frames) = if let Some((s, ref f)) = self.best_clip {
            (s, f.clone())
        } else if let Some((s, _)) = self.pending_knock {
            let start = self.ring.len().saturating_sub(CLIP_FRAMES);
            (s, self.ring[start..].to_vec())
        } else if !self.ring.is_empty() {
            let start = self.ring.len().saturating_sub(CLIP_FRAMES);
            let s = fallback_worst.unwrap_or(KnockScore { racer: 0, turns: 1, peak_height: 2.0, race_tick: 0 });
            (s, self.ring[start..].to_vec())
        } else {
            return None;
        };
        if frames.is_empty() {
            return None;
        }
        // Silly viral crowd view count racing upward (scaled by knock turns + peak height).
        let target_views = 42_500 * u32::from(score.turns.max(1))
            + (score.peak_height * 14_800.0) as u32
            + (score.race_tick % 973) * 43;
        Some(ClipPlayer {
            score,
            frames,
            ticks: 0,
            target_views: target_views.max(32_400),
        })
    }
}

/// Active 5-second post-finish highlight clip shared by both split-screen panes.
#[derive(Clone, Debug)]
pub struct ClipPlayer {
    pub score: KnockScore,
    pub frames: Vec<TapeFrame>,
    pub ticks: u32,
    pub target_views: u32,
}

impl ClipPlayer {
    pub fn step(&mut self) -> bool {
        self.ticks = self.ticks.saturating_add(1);
        self.ticks < CLIP_TICKS
    }

    pub fn progress(&self) -> f64 {
        (f64::from(self.ticks) / f64::from(CLIP_TICKS)).clamp(0.0, 1.0)
    }

    /// Running view count under the small eye icon (races upward like a viral clip).
    pub fn views(&self) -> u32 {
        let p = self.progress();
        // Fast start + accelerating middle so digits are visibly racing upward every frame.
        let curve = 0.25 * p + 0.75 * p * p;
        ((f64::from(self.target_views) * curve).round() as u32).max(18)
    }

    /// Interpolated positions/attitudes of all 6 cars at the current playback tick.
    pub fn sample(&self) -> [CarSnap; MAX_RACERS] {
        let n = self.frames.len();
        if n == 1 {
            return self.frames[0].cars;
        }
        let fpos = self.progress() * (n - 1) as f64;
        let i0 = (fpos.floor() as usize).min(n - 1);
        let i1 = (i0 + 1).min(n - 1);
        let t = fpos - i0 as f64;
        let a = &self.frames[i0].cars;
        let b = &self.frames[i1].cars;
        std::array::from_fn(|k| {
            let ca = a[k];
            let cb = b[k];
            if !ca.active && !cb.active {
                return ca;
            }
            CarSnap {
                active: ca.active || cb.active,
                which: ca.which,
                rival_kind: ca.rival_kind.or(cb.rival_kind),
                pos: ca.pos.lerp(cb.pos, t),
                att: ca.att.nlerp(cb.att, t),
                paint: ca.paint,
                tiny: ca.tiny,
                steer: ca.steer + (cb.steer - ca.steer) * t,
                spin: ca.spin + (cb.spin - ca.spin) * t,
            }
        })
    }

    /// Handheld unsteady crowd-phone camera tracking the knocked car from trackside.
    pub fn camera(&self, base_y: f64) -> Camera {
        let cars = self.sample();
        let focus = if cars[self.score.racer].active {
            cars[self.score.racer]
        } else {
            cars.iter().copied().find(|c| c.active).unwrap_or_default()
        };
        // Anchor a crowd spectator ~13 m to the side of the first recorded frame of the focus car.
        let start_car = self.frames[0].cars[self.score.racer];
        let anchor = if start_car.active { start_car.pos } else { focus.pos };
        let side_dir = if start_car.active {
            start_car.att.right().flat().unit_or(V3::RIGHT)
        } else {
            V3::RIGHT
        };
        let t = f64::from(self.ticks) * DT;
        // Rhythmic laughing bursts shaking a spectator's upright phone camera!
        let laugh_env = 0.5 + 0.5 * sin(t * 2.3 + 0.6);
        let laugh = 0.45 + 1.15 * laugh_env * laugh_env;
        let shake_x = (0.12 * sin(t * 6.3) + 0.08 * cos(t * 13.7)) * laugh;
        let shake_y = (0.13 * cos(t * 5.8) + 0.09 * sin(t * 15.2)) * laugh;
        let eye = v3(
            anchor.x + side_dir.x * 13.5 + shake_x,
            base_y + 1.72 + shake_y,
            anchor.z + side_dir.z * 13.5,
        );
        let aim = focus.pos + V3::UP * 0.9;
        let to = aim - eye;
        let yaw = atan2(to.x, to.z) + (0.024 * sin(t * 4.7) + 0.014 * cos(t * 12.1)) * laugh;
        let pitch = atan2(to.y, to.flat().length().max(0.5))
            + (0.026 * cos(t * 6.9) + 0.018 * sin(t * 16.4)) * laugh;
        let roll = (0.042 * sin(t * 3.8) + 0.024 * cos(t * 11.3)) * laugh;
        Camera {
            eye,
            att: Quat::from_heading_pitch_bank(yaw, pitch, roll),
            fov_y: guns_core::units::deg(52.0),
            near: 0.25,
        }
    }

    /// Render the recorded racers as `Body` list for `derby::scene`.
    pub fn bodies(&self, eye: V3, lamps: f32) -> Vec<Body> {
        let mut out = Vec::new();
        for snap in self.sample() {
            if !snap.active {
                continue;
            }
            let make = snap.which.make();
            let mut car = guns_flight::car::Car::new(make, [snap.pos.x, snap.pos.z], 0.0, snap.pos.y - make.high);
            car.pos = snap.pos;
            car.att = snap.att;
            car.steer = snap.steer;
            let floor = car.floor();
            for (i, w) in car.wheels.iter_mut().enumerate() {
                let m = make.mount(i);
                w.at = floor + car.att.rotate(v3(m.x, 0.0, m.z));
                w.turned = if i < 2 { snap.steer } else { 0.0 };
                w.rolled = snap.spin;
            }
            if let Some(rk) = snap.rival_kind {
                let anim = DriverAnim { hold_hat: true, ..Default::default() };
                out.extend(rival_bodies(rk, &car, anim, lamps, eye));
            } else {
                let scale = if snap.tiny { 0.20 } else { 1.0 };
                out.extend(vehicle_bodies(snap.which, &car, snap.paint, scale));
            }
        }
        out
    }
}

/// One of the top three finishers standing on a hay-bale podium step with their machine behind them.
#[derive(Clone, Copy, Debug)]
pub struct PodiumEntry {
    pub place: usize,
    /// `Some(0)` or `Some(1)` for human players; `None` for cast rivals.
    pub seat: Option<usize>,
    pub rival_kind: Option<RivalKind>,
    pub which: Which,
    pub paint: [f32; 3],
    pub tiny: bool,
}

/// 4-second post-clip hay-bale podium showing the top three drivers and their machines behind them,
/// shared by both split-screen panes and skipped immediately on any button press.
#[derive(Clone, Debug)]
pub struct PodiumPlayer {
    pub entries: [PodiumEntry; 3],
    pub ticks: u32,
}

impl PodiumPlayer {
    pub fn step(&mut self) -> bool {
        self.ticks = self.ticks.saturating_add(1);
        self.ticks < PODIUM_TICKS
    }

    /// Hero camera framing the three winners on hay bales, their three machines behind them,
    /// and the hand-painted start arch and crowd in the background.
    pub fn camera(&self, course: &Course) -> Camera {
        let (stage_xz, h) = course.lane(5.5, 0.0);
        let base_y = course.bed_y_at(course.grid_s + 5.5);
        let origin = v3(stage_xz[0], base_y, stage_xz[1]);
        let face = V3::from_heading(h, 0.0);
        let right = v3(face.z, 0.0, -face.x);
        let t = f64::from(self.ticks) * DT;
        let sway = 0.75 * sin(t * 0.65);
        let eye = origin + face * 11.2 + right * sway + V3::UP * 2.85;
        let aim = origin - face * 1.2 + V3::UP * 1.65;
        let to = aim - eye;
        let yaw = atan2(to.x, to.z);
        let pitch = atan2(to.y, to.flat().length().max(0.5));
        Camera {
            eye,
            att: Quat::from_heading_pitch_bank(yaw, pitch, 0.0),
            fov_y: guns_core::units::deg(46.0),
            near: 0.25,
        }
    }

    /// Three stacked hay-bale steps, the three winning drivers cheering on top, and their
    /// three machines parked right behind them.
    pub fn bodies(&self, course: &Course, eye: V3, lamps: f32) -> Vec<Body> {
        let mut out = Vec::with_capacity(48);
        let (stage_xz, h) = course.lane(5.5, 0.0);
        let base_y = course.bed_y_at(course.grid_s + 5.5);
        let origin = v3(stage_xz[0], base_y, stage_xz[1]);
        let face = V3::from_heading(h, 0.0);
        let right = v3(face.z, 0.0, -face.x);
        let face_turn = Quat::from_heading_pitch_bank(h, 0.0, 0.0);
        let bale_scale = 1.35_f32;
        let bale_h = 0.56 * f64::from(bale_scale); // 0.756 m

        // Step layout in `(u_along_right, v_along_face, bale_scale, bale_ys, car_u, car_v, car_yaw_off)`:
        // camera looks back along `-face`, so `+u` is viewer's left (2nd) and `-u` is viewer's right (3rd).
        struct PodiumStep<'a> {
            u: f64,
            v: f64,
            b_scale: f32,
            bale_ys: &'a [f64],
            cu: f64,
            cv: f64,
            cyaw: f64,
        }
        let steps = [
            // 1st place (centre, 2 large bales high -> 1.50 m)
            PodiumStep { u: 0.0, v: 0.35, b_scale: bale_scale, bale_ys: &[0.0, bale_h - 0.02], cu: 0.85, cv: -5.2, cyaw: -0.22 },
            // 2nd place (viewer's left, 2 regular bales stacked cleanly on snow -> 1.10 m, zero ground clipping)
            PodiumStep { u: 1.62, v: 0.05, b_scale: 1.0, bale_ys: &[0.0, 0.54], cu: 3.3, cv: -4.1, cyaw: -0.32 },
            // 3rd place (viewer's right, 1 large bale -> 0.76 m)
            PodiumStep { u: -1.68, v: 0.0, b_scale: bale_scale, bale_ys: &[0.0], cu: -3.3, cv: -4.1, cyaw: 0.32 },
        ];

        for (rank, (entry, st)) in self.entries.iter().zip(steps.iter()).enumerate() {
            let (u, v, b_scale, bale_ys, cu, cv, cyaw) = (st.u, st.v, st.b_scale, st.bale_ys, st.cu, st.cv, st.cyaw);
            let spot = origin + right * u + face * v;
            for (bi, &by) in bale_ys.iter().enumerate() {
                let jitter = if bi == 1 { 0.05 } else { -0.03 };
                out.push(Body {
                    shape: Shape::DerbyLooseBale,
                    at: v3(spot.x, base_y + by, spot.z),
                    turn: Quat::from_heading_pitch_bank(h + jitter, 0.0, 0.0),
                    scale: b_scale,
                    tint: [1.0; 3],
                    pose: [0.0; 4],
                    vel: V3::ZERO,
                });
            }
            let top_y = base_y + bale_ys.last().copied().unwrap_or(0.0) + 0.56 * f64::from(b_scale);
            let look = match rank {
                0 => 0.0_f32,
                1 => -0.22,
                _ => 0.22,
            };
            let (driver_shape, driver_tint) = if let Some(seat) = entry.seat {
                let parka = if seat == 0 { [0.012, 0.19, 0.45] } else { [0.85, 0.22, 0.025] };
                (Shape::Explorer, parka)
            } else if let Some(rk) = entry.rival_kind {
                (rival_driver_shape(rk), [1.0; 3])
            } else {
                (Shape::Explorer, [0.012, 0.19, 0.45])
            };
            // Standing winner fist-pump pose (-9.5 in pose.wgsl) on top of the hay bale!
            out.push(Body {
                shape: driver_shape,
                at: v3(spot.x, top_y, spot.z),
                turn: face_turn,
                scale: 1.0,
                tint: driver_tint,
                pose: [0.0, -9.5, 0.0, look],
                vel: V3::ZERO,
            });

            // Winning machine parked right behind its driver (TinyRc perches on a side bale so it's clearly seen!).
            let (car_at, car_y) = if entry.tiny {
                let rc_spot = origin + right * (u + if u >= 0.0 { 1.15 } else { -1.15 }) + face * (v - 0.55);
                out.push(Body {
                    shape: Shape::DerbyLooseBale,
                    at: v3(rc_spot.x, base_y, rc_spot.z),
                    turn: Quat::from_heading_pitch_bank(h + 0.18, 0.0, 0.0),
                    scale: 0.95,
                    tint: [1.0; 3],
                    pose: [0.0; 4],
                    vel: V3::ZERO,
                });
                (v3(rc_spot.x, base_y + 0.56 * 0.95, rc_spot.z), base_y + 0.56 * 0.95)
            } else {
                let p = origin + right * cu + face * cv;
                let gy = course.bed_y_at(course.grid_s + 5.5 + cv);
                (v3(p.x, gy, p.z), gy)
            };
            let make = entry.which.make();
            let car_h = h + cyaw;
            let mut car = guns_flight::car::Car::new(make, [car_at.x, car_at.z], car_h, car_y);
            let floor = car.floor();
            for (i, w) in car.wheels.iter_mut().enumerate() {
                let m = make.mount(i);
                w.at = floor + car.att.rotate(v3(m.x, 0.0, m.z));
                w.turned = if i < 2 { -cyaw * 0.45 } else { 0.0 };
            }
            if let Some(rk) = entry.rival_kind {
                out.extend(rival_bodies_with_driver(rk, &car, DriverAnim::default(), lamps, eye, false));
            } else {
                let scale = if entry.tiny { 0.20 } else { 1.0 };
                out.extend(parked_vehicle_bodies(entry.which, &car, entry.paint, scale));
            }
        }
        out
    }
}

fn kind_ink(kind: DroneKind, snowy: bool) -> Ink {
    let [r, g, b] = kind.tint(snowy);
    [r, g, b, 1.0]
}

/// Draw the wordless derby HUD for one pane: place/lap card (reusing `sheet::kart_place`),
/// carried drone icon beside it, blinking edge incoming warning, running windscreen splatter
/// blobs (never blocking the middle third), and the 5 s handheld upright phone clip after finish.
#[allow(clippy::too_many_arguments)]
pub fn draw_pane(
    o: &mut Overlay,
    derby: &Derby,
    seat: usize,
    band: [f32; 4],
    k: f32,
    car_pos: V3,
    snowy: bool,
    time: f64,
) -> bool {
    let [left, top, right, bottom] = band;
    let wide = right - left;
    let tall = bottom - top;

    // 1. Post-finish 5 s highlight clip: upright phone frame in the middle of a dark picture.
    if let Some(clip) = &derby.clip {
        draw_clip_overlay(o, clip, band, k, time);
        if let Some(r) = &derby.race[seat] && let Some((_, best)) = r.result {
            sheet::kart_place(o, [left + 42.0 * k, top + 44.0 * k], k, r.place, None, best || r.place == 1);
        }
        return true;
    }

    // 1b. Post-clip 4 s hay-bale podium: keep the picture clean with just the seat's place card.
    if derby.podium.is_some() {
        if let Some(r) = &derby.race[seat] && let Some((_, best)) = r.result {
            sheet::kart_place(o, [left + 42.0 * k, top + 44.0 * k], k, r.place, None, best || r.place == 1);
        }
        return true;
    }

    let Some(r) = &derby.race[seat] else {
        return false;
    };

    // 2. Windscreen splatter blobs (for 3 s; runs down screen, NEVER covering the middle third completely).
    if let Some((rem, seed)) = derby.drones.splatter_for(seat) {
        draw_splatter(o, band, rem, seed, snowy);
    }

    // 3. Place & lap card at the top, reusing the exact same `sheet::kart_place` function as karts.
    let card_at = [left + 42.0 * k, top + 44.0 * k];
    if let Some((_, best)) = r.result {
        sheet::kart_place(o, card_at, k, r.place, None, best || r.place == 1);
    } else if r.ticks >= GREEN {
        let lap = ((r.distance / derby.course.circuit.length).max(0.0) as usize).min(LAPS - 1);
        sheet::kart_place(o, card_at, k, r.place, Some(lap), false);
    }

    // 4. Carried roof drone small picture right beside the place card (wordless; spins during 0.8 s roulette!).
    if r.result.is_none() && let Some(kind) = derby.carried_shown_kind(seat) {
        let box_x = card_at[0] + 132.0 * k;
        let box_y = card_at[1];
        let side = 92.0 * k;
        sheet::card(o, [box_x, box_y], [side, side]);
        let ink = kind_ink(kind, snowy);
        sheet::icon(o, Icon::Quad, [box_x + 16.0 * k, box_y + 10.0 * k], 60.0 * k, ink);
        draw_kind_badge(o, kind, [box_x + side * 0.5, box_y + side - 13.0 * k], k, ink);
    }

    // 5. Blinking edge drone icon + red rear warning light for an incoming Chaser (or Splatter).
    if r.result.is_none() && let Some((kind, urgency)) = derby.drones.incoming_for(seat, car_pos) {
        let freq = 2.2 + 9.0 * urgency;
        let pulse = sin(time * TAU * freq);
        if pulse > -0.15 {
            let side = 78.0 * k;
            let ex = (right - side - 34.0 * k).max(left + wide * 0.5);
            let ey = top + (tall * 0.24).clamp(110.0 * k, 220.0 * k);
            let ink = kind_ink(kind, snowy);
            o.panel([ex - 4.0 * k, ey - 4.0 * k], [side + 8.0 * k, side + 8.0 * k], 18.0 * k, ink);
            sheet::card(o, [ex, ey], [side, side]);
            sheet::icon(o, Icon::Quad, [ex + 13.0 * k, ey + 13.0 * k], 52.0 * k, ink);
        }
        // Red warning light pulsing behind the car along the bottom edge when a Chaser closes in!
        if kind == DroneKind::Chaser {
            let glow_a = ((0.22 + 0.55 * urgency) * (0.55 + 0.45 * pulse)).clamp(0.08, 0.78) as f32;
            let bar_w = wide * 0.42;
            let bar_h = 16.0 * k;
            o.panel(
                [(left + right - bar_w) * 0.5, bottom - bar_h - 14.0 * k],
                [bar_w, bar_h],
                bar_h * 0.5,
                [0.98, 0.12, 0.05, glow_a],
            );
        }
    }

    true
}

/// Tiny geometric mark under the carried quad icon (no words).
fn draw_kind_badge(o: &mut Overlay, kind: DroneKind, [cx, cy]: [f32; 2], k: f32, ink: Ink) {
    match kind {
        DroneKind::Chaser => {
            // Downward target dart.
            o.line([cx - 10.0 * k, cy - 4.0 * k], [cx, cy + 5.0 * k], 3.0 * k, ink);
            o.line([cx + 10.0 * k, cy - 4.0 * k], [cx, cy + 5.0 * k], 3.0 * k, ink);
        }
        DroneKind::Splatter => {
            // Three small droplets.
            for dx in [-10.0_f32, 0.0, 10.0] {
                o.panel([cx + dx * k - 3.5 * k, cy - 3.5 * k], [7.0 * k; 2], 3.5 * k, ink);
            }
        }
        DroneKind::Tow => {
            // Double forward chevrons.
            for dx in [-7.0_f32, 5.0] {
                o.line([cx + (dx - 4.0) * k, cy - 5.0 * k], [cx + (dx + 3.0) * k, cy], 3.0 * k, ink);
                o.line([cx + (dx - 4.0) * k, cy + 5.0 * k], [cx + (dx + 3.0) * k, cy], 3.0 * k, ink);
            }
        }
        DroneKind::Umbrella => {
            // Protective canopy bar.
            o.line([cx - 14.0 * k, cy + 2.0 * k], [cx, cy - 5.0 * k], 3.2 * k, ink);
            o.line([cx, cy - 5.0 * k], [cx + 14.0 * k, cy + 2.0 * k], 3.2 * k, ink);
        }
    }
}

/// Build an 18-vertex ragged, organic splatter outline around `(cx, cy)` with deterministic lobes.
#[allow(clippy::too_many_arguments)]
fn ragged_blob(
    cx: f32,
    cy: f32,
    rx: f32,
    ry: f32,
    stretch_down: f32,
    rot: f64,
    seed: u32,
    clamp_x: (f32, f32),
    clamp_y: (f32, f32),
) -> [[f32; 2]; 18] {
    let p1 = f64::from(seed & 0xFF) / 255.0 * TAU;
    let p2 = f64::from((seed >> 8) & 0xFF) / 255.0 * TAU;
    let p3 = f64::from((seed >> 16) & 0xFF) / 255.0 * TAU;
    let (sr, cr) = (sin(rot), cos(rot));
    std::array::from_fn(|k| {
        let a = (k as f64 / 18.0) * TAU;
        let lobe = 0.74
            + 0.22 * sin(3.0 * a + p1)
            + 0.16 * cos(5.0 * a + p2)
            + 0.11 * sin(7.0 * a + p3);
        let lx = cos(a) * lobe * f64::from(rx);
        let ly = sin(a) * lobe * f64::from(ry);
        let wx = lx * cr - ly * sr;
        let mut wy = lx * sr + ly * cr;
        if wy > 0.0 {
            wy += (wy / f64::from(ry).max(1.0)) * f64::from(stretch_down);
        }
        [
            (cx + wx as f32).clamp(clamp_x.0, clamp_x.1),
            (cy + wy as f32).clamp(clamp_y.0, clamp_y.1),
        ]
    })
}

/// Handful of wet slush (winter) or mud (summer) lumps of different sizes with ragged edges,
/// thick opaque middles, clear watery rims, and sliding drips that wind/wipers clear in 2 seconds
/// while ALWAYS leaving the central viewing third unobstructed.
fn draw_splatter(o: &mut Overlay, [left, top, right, bottom]: [f32; 4], remaining: f32, seed: u32, snowy: bool) {
    let wide = right - left;
    let tall = bottom - top;
    let elapsed = (1.0 - remaining).clamp(0.0, 1.0);
    // Smooth wind/wiper sweep-out over the final 0.7 s so lumps thin and clear cleanly by 2.0 s.
    let fade = (remaining * 2.8).clamp(0.0, 1.0);
    if fade <= 0.01 {
        return;
    }

    // Palette: thick wet dirty snow slush in winter, rich dark wet mud in summer.
    let (rim_rgb, mid_rgb, core_rgb, shade_rgb, glint_rgb) = if snowy {
        (
            [0.64, 0.78, 0.90], // clear watery rim
            [0.48, 0.58, 0.68], // wet grey-blue slush
            [0.84, 0.90, 0.95], // thick snow-slush clump middle
            [0.28, 0.36, 0.45], // wet depth shade
            [0.97, 0.99, 1.00], // wet surface sheen
        )
    } else {
        (
            [0.30, 0.21, 0.12], // watery muddy rim
            [0.21, 0.14, 0.08], // wet mud body
            [0.13, 0.085, 0.045], // thick opaque mud core
            [0.07, 0.045, 0.025], // dark mud shadow
            [0.44, 0.34, 0.22], // wet mud glint
        )
    };

    // 8 varied lumps (big globs, medium chunks, small flecks) placed outside the middle third.
    // `(u, v, radius_frac, aspect_x, aspect_y, drip_count)`
    const LUMPS: [(f32, f32, f32, f32, f32, u32); 8] = [
        (0.11, 0.22, 0.066, 1.18, 0.88, 2), // big heavy glob upper-left
        (0.21, 0.56, 0.048, 0.92, 1.14, 1), // medium lump lower-left
        (0.08, 0.72, 0.032, 1.24, 0.78, 1), // small fleck bottom-left
        (0.25, 0.15, 0.028, 0.85, 1.05, 1), // small splash near top-left
        (0.87, 0.26, 0.062, 1.12, 0.92, 2), // big heavy glob upper-right
        (0.79, 0.62, 0.052, 0.95, 1.18, 1), // medium lump mid-right
        (0.91, 0.68, 0.030, 1.20, 0.84, 1), // small fleck lower-right
        (0.76, 0.17, 0.036, 1.06, 0.90, 1), // medium-small splash top-right
    ];

    let min_dim = wide.min(tall);
    for (i, &(u0, v0, r_frac, ax, ay, drips)) in LUMPS.iter().enumerate() {
        let h = seed.wrapping_mul(2_654_435_761).wrapping_add(i as u32 * 374_761_393);
        let jitter_u = (f64::from(h & 0xFF) / 255.0 - 0.5) as f32 * 0.04;
        let jitter_v = (f64::from((h >> 8) & 0xFF) / 255.0 - 0.5) as f32 * 0.05;
        let left_side = u0 < 0.5;
        // Wind pushes lumps gently outward/downward as they clear away.
        let wind_u = elapsed * elapsed * if left_side { -0.055 } else { 0.055 };
        let u = if left_side {
            (u0 + jitter_u + wind_u).clamp(0.03, 0.29)
        } else {
            (u0 + jitter_u + wind_u).clamp(0.71, 0.97)
        };
        let slide = elapsed * (0.12 + 0.09 * f32::from(((h >> 16) % 4) as u8) / 3.0);
        let v = (v0 + jitter_v + slide).clamp(0.05, 0.90);

        // Staggered wiper/wind clearance across lumps so they don't all vanish in unison.
        let lump_fade = ((remaining * 2.6 - 0.12 * (i as f32 / 8.0)) / 0.88).clamp(0.0, 1.0) * fade;
        if lump_fade <= 0.01 {
            continue;
        }

        let r = (r_frac * min_dim).clamp(16.0, 82.0) * (0.88 + 0.12 * lump_fade);
        let rx = r * ax;
        let ry = r * ay;
        let cx = left + u * wide;
        let cy = top + v * tall;
        let rot = f64::from((h >> 20) & 0xFF) / 255.0 * TAU;
        // Hard clamp bounds keep every vertex strictly out of the middle third!
        let cx_bounds = if left_side { (left + 4.0, left + wide * 0.325) } else { (left + wide * 0.675, right - 4.0) };
        let cy_bounds = (top + 4.0, bottom - 4.0);

        // 1. Sliding wet drips running downward from the lump's underside (asymmetric & organic).
        for d in 0..drips {
            let dh = h.wrapping_mul(1_664_525).wrapping_add(d * 1_013_904_223);
            let jitter_x = (f32::from(((dh >> 12) & 0xFF) as u8) / 255.0 - 0.5) * rx * 0.55;
            let off_x = if drips == 1 {
                jitter_x
            } else {
                (if d == 0 { -0.32 } else { 0.36 }) * rx + jitter_x * 0.45
            };
            let dx = (cx + off_x).clamp(cx_bounds.0 + 4.0, cx_bounds.1 - 4.0);
            let scale_len = if d == 0 { 1.15 } else { 0.55 };
            let drip_len = (ry * 0.35 + (0.28 + 2.10 * elapsed) * r * scale_len * (0.65 + 0.60 * f32::from((dh & 0xFF) as u8) / 255.0))
                .min(bottom - cy - 10.0)
                .max(6.0);
            let drip_w = (r * (0.10 + 0.05 * f32::from(((dh >> 8) & 0xF) as u8) / 15.0)).clamp(3.0, 10.0);
            let y0 = cy + ry * 0.20;
            let y1 = (y0 + drip_len).min(bottom - 8.0);
            let drift_x = (dx + (if left_side { -1.0 } else { 1.0 }) * drip_len * 0.06 * elapsed)
                .clamp(cx_bounds.0 + 4.0, cx_bounds.1 - 4.0);
            // Clear watery trail + darker wet centre streak + rounded teardrop bead at bottom!
            o.line([dx, y0], [drift_x, y1], drip_w * 1.40, [rim_rgb[0], rim_rgb[1], rim_rgb[2], 0.24 * lump_fade]);
            o.line([dx, y0], [drift_x, y1], drip_w * 0.68, [mid_rgb[0], mid_rgb[1], mid_rgb[2], 0.58 * lump_fade]);
            let bead = ragged_blob(drift_x, y1, drip_w * 0.90, drip_w * 1.25, 2.0, rot + f64::from(d), dh, cx_bounds, cy_bounds);
            o.polygon(&bead, [core_rgb[0], core_rgb[1], core_rgb[2], 0.78 * lump_fade]);
        }

        // 2. Clear watery outer rim (ragged, low alpha).
        let outer = ragged_blob(cx, cy, rx * 1.24, ry * 1.24, r * 0.35 * elapsed, rot, h, cx_bounds, cy_bounds);
        o.polygon(&outer, [rim_rgb[0], rim_rgb[1], rim_rgb[2], 0.22 * lump_fade]);

        // 3. Wet translucent slush body (ragged, medium alpha).
        let mid = ragged_blob(cx, cy, rx * 0.95, ry * 0.95, r * 0.22 * elapsed, rot + 0.15, h ^ 0x55AA, cx_bounds, cy_bounds);
        o.polygon(&mid, [mid_rgb[0], mid_rgb[1], mid_rgb[2], 0.58 * lump_fade]);

        // 4. Wet underside shadow + thick opaque lumpy core in the middle.
        let sh = ragged_blob(cx + r * 0.10, cy + r * 0.12, rx * 0.62, ry * 0.60, 0.0, rot + 0.3, h ^ 0x33CC, cx_bounds, cy_bounds);
        o.polygon(&sh, [shade_rgb[0], shade_rgb[1], shade_rgb[2], 0.45 * lump_fade]);
        let core = ragged_blob(cx - r * 0.04, cy - r * 0.04, rx * 0.56, ry * 0.54, 0.0, rot + 0.45, h ^ 0x9966, cx_bounds, cy_bounds);
        o.polygon(&core, [core_rgb[0], core_rgb[1], core_rgb[2], 0.90 * lump_fade]);

        // 5. Crisp wet highlight flick near the upper-left of the thick lump.
        let gx = (cx - rx * 0.20).clamp(cx_bounds.0 + 4.0, cx_bounds.1 - 4.0);
        let gy = (cy - ry * 0.22).clamp(cy_bounds.0 + 4.0, cy_bounds.1 - 4.0);
        o.line(
            [gx - r * 0.10, gy + r * 0.04],
            [gx + r * 0.12, gy - r * 0.06],
            (r * 0.10).clamp(2.5, 6.5),
            [glint_rgb[0], glint_rgb[1], glint_rgb[2], 0.55 * lump_fade],
        );

        // 6. Small ragged flick droplets thrown off the main splash.
        for f_idx in 0..3u32 {
            let fh = h.wrapping_mul(374_761_393).wrapping_add(f_idx * 668_265_263);
            let fa = f64::from(fh & 0xFF) / 255.0 * TAU;
            let dist = r * (1.35 + 0.55 * f32::from(((fh >> 8) & 0xFF) as u8) / 255.0);
            let fx = (cx + (cos(fa) * f64::from(dist)) as f32).clamp(cx_bounds.0 + 4.0, cx_bounds.1 - 4.0);
            let fy = (cy + (sin(fa) * f64::from(dist)) as f32).clamp(cy_bounds.0 + 4.0, cy_bounds.1 - 4.0);
            let fr = (r * (0.14 + 0.08 * f32::from(((fh >> 16) & 0xF) as u8) / 15.0)).clamp(3.0, 12.0);
            let speck = ragged_blob(fx, fy, fr * 1.15, fr * 0.85, 0.0, fa, fh, cx_bounds, cy_bounds);
            o.polygon(&speck, [mid_rgb[0], mid_rgb[1], mid_rgb[2], 0.65 * lump_fade]);
        }
    }
}

/// Draw the upright handheld crowd-phone frame around the replay with a small eye icon and
/// running viral view count (pure figures, zero words).
fn draw_clip_overlay(o: &mut Overlay, clip: &ClipPlayer, [left, top, right, bottom]: [f32; 4], k: f32, time: f64) {
    let wide = right - left;
    let tall = bottom - top;
    // Upright 9:16 phone window centered inside a dark picture, shaking with rhythmic laughs!
    let phone_h = (tall * 0.84).min(900.0 * k);
    let phone_w = (phone_h * 9.0 / 16.0).min(wide * 0.76);
    let laugh_env = 0.5 + 0.5 * sin(time * 2.3 + 0.6);
    let laugh = 0.55 + 1.15 * laugh_env * laugh_env;
    let bob_x = ((7.0 * sin(time * 5.2) + 4.5 * cos(time * 12.6)) * laugh) as f32 * k;
    let bob_y = ((6.5 * cos(time * 4.8) + 5.0 * sin(time * 14.9)) * laugh) as f32 * k;
    let px = ((left + right - phone_w) * 0.5 + bob_x).round();
    let py = ((top + bottom - phone_h) * 0.5 + bob_y).round();
    let pr = (px + phone_w).round();
    let pb = (py + phone_h).round();
    let ph = pb - py;

    // Deep dark surround around the upright phone (full-width top/bottom + middle-band sides -> zero vertical seams!).
    let veil: Ink = [0.008, 0.012, 0.020, 0.97];
    if py > top { o.panel([left, top], [wide, py - top], 0.0, veil); }
    if pb < bottom { o.panel([left, pb], [wide, bottom - pb], 0.0, veil); }
    if px > left { o.panel([left, py], [px - left, ph], 0.0, veil); }
    if pr < right { o.panel([pr, py], [right - pr, ph], 0.0, veil); }

    // Phone bezel border (four crisp edges + top speaker pill).
    let bezel: Ink = [0.08, 0.10, 0.13, 0.96];
    let rim = 8.0 * k;
    o.line([px, py], [pr, py], rim, bezel);
    o.line([px, pb], [pr, pb], rim, bezel);
    o.line([px, py], [px, pb], rim, bezel);
    o.line([pr, py], [pr, pb], rim, bezel);
    o.panel([px + phone_w * 0.38, py + 12.0 * k], [phone_w * 0.24, 10.0 * k], 5.0 * k, DARK);

    // Small glowing red recording/live dot in top-right of the phone screen.
    if sin(time * 6.0) > -0.2 {
        o.panel([pr - 34.0 * k, py + 24.0 * k], [14.0 * k; 2], 7.0 * k, [0.95, 0.14, 0.10, 0.95]);
    }

    // Eye icon + silly running view count inside the bottom-left of the upright phone frame.
    let views = clip.views().to_string();
    let font = 30.0 * k;
    let num_w = Overlay::as_written_width(&views, font);
    let pill_w = (num_w + 96.0 * k).min(phone_w - 28.0 * k);
    let pill_h = 54.0 * k;
    let pill_x = px + 18.0 * k;
    let pill_y = pb - pill_h - 22.0 * k;
    sheet::card(o, [pill_x, pill_y], [pill_w, pill_h]);
    sheet::icon(o, Icon::Eye, [pill_x + 12.0 * k, pill_y + 11.0 * k], 32.0 * k, GOLD);
    o.figures(&views, [pill_x + 54.0 * k, pill_y + 37.0 * k], Align::Left, font, WHITE);
}
