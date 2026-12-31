//! Icon-first visual HUD and Alaskan Fish Book for the homestead, tackle shop, drive, and lake.
//!
//! Designed so a child playing on a television, Mac, or phone understands every object at a glance
//! from crisp vector pictures and colour cues rather than walls of text.

use crate::home::fish::{SPECIES, Season, Species};
use crate::home::fishing::Phase as FishPhase;
use crate::home::house::Fixture;
use crate::home::shop::ShopSpot;
use crate::home::{Home, Nearby, Notice};
use guns_core::Device;
use guns_core::math::{PI, cos, sin};
use guns_render::overlay::{Align, HEIGHT, Ink, Overlay};

const CARD: Ink = [0.015, 0.025, 0.042, 0.82];
const CARD_SOFT: Ink = [0.015, 0.025, 0.042, 0.62];
const BOOK_BG: Ink = [0.07, 0.06, 0.045, 0.94];
const PAGE_BG: Ink = [0.14, 0.125, 0.10, 0.95];
const WHITE: Ink = [0.94, 0.96, 0.98, 1.0];
const MUTED: Ink = [0.58, 0.64, 0.72, 0.95];
const GOLD: Ink = [0.98, 0.78, 0.18, 1.0];
const GREEN: Ink = [0.22, 0.86, 0.42, 1.0];
const SKY: Ink = [0.30, 0.76, 0.98, 1.0];
const CORAL: Ink = [0.96, 0.40, 0.30, 1.0];
const AMBER: Ink = [0.98, 0.58, 0.14, 1.0];
const SILHOUETTE: Ink = [0.24, 0.28, 0.34, 0.85];

/// Draw the complete homestead HUD / fishing UI / Fish Book onto `o`.
pub fn draw(o: &mut Overlay, home: &Home) {
    let w = o.width;
    draw_top_bar(o, home, w);

    if home.book_open {
        draw_fish_book(o, home, w);
        return;
    }

    if !home.house_place.inside_house(home.here()) && !home.shop_place.inside_shop(home.here()) && !home.fishing.is_active() {
        draw_compass(o, home, w);
    }

    if let Some((notice, left)) = home.notice {
        draw_notice(o, notice, left, w);
    }

    if home.fishing.is_active() {
        draw_fishing_hud(o, home, w);
    } else if let Some(nearby) = home.nearby() {
        draw_nearby_pill(o, home, nearby, w);
    }
}

fn draw_top_bar(o: &mut Overlay, home: &Home, w: f32) {
    // Top-left: Pretend Coins + Catch Bucket + Season badge
    o.panel([28.0, 24.0], [320.0, 68.0], 18.0, CARD);
    icon_coin(o, [64.0, 58.0], 18.0);
    o.text(&format!("{}", home.tackle.coins), [92.0, 70.0], Align::Left, 30.0, GOLD);

    // Bucket fish icons (6 slots)
    for i in 0..6 {
        let cx = 176.0 + i as f32 * 22.0;
        if let Some(fish) = home.tackle.bucket.get(i) {
            let t = fish.species.info().tint;
            let a = fish.species.info().accent;
            icon_fish(o, [cx, 58.0], 9.5, [t[0].sqrt(), t[1].sqrt(), t[2].sqrt(), 1.0], [a[0], a[1], a[2], 1.0]);
        } else {
            o.ring([cx, 58.0], 6.0, 2.0, [0.45, 0.50, 0.58, 0.45]);
        }
    }

    // Season icon on right side of top-left pill
    icon_season(o, [322.0, 58.0], 16.0, home.fishing.season);

    // Top-right: Equipped Rod/Lure + Fish Book discovery counter
    o.panel([w - 252.0, 24.0], [224.0, 68.0], 18.0, CARD);
    let rt = home.tackle.equipped_rod.spec().tint;
    icon_rod(o, [w - 210.0, 58.0], 18.0, [rt[0].sqrt(), rt[1].sqrt(), rt[2].sqrt(), 1.0]);
    icon_book(o, [w - 142.0, 58.0], 17.0, GOLD);
    o.text(
        &format!("{}/{}", home.book.discovered(), Species::COUNT),
        [w - 114.0, 69.0],
        Align::Left,
        28.0,
        WHITE,
    );
}

fn draw_compass(o: &mut Overlay, home: &Home, w: f32) {
    let mid = w * 0.5;
    let span = 210.0;
    o.panel([mid - span - 24.0, 24.0], [2.0 * (span + 24.0), 58.0], 16.0, CARD_SOFT);
    o.line([mid - span, 53.0], [mid + span, 53.0], 2.5, [0.5, 0.58, 0.68, 0.4]);
    let bearings = home.landmark_bearings();
    for (i, (bear, dist)) in bearings.into_iter().enumerate() {
        let x = mid + ((bear / (0.65 * PI)).clamp(-1.0, 1.0) as f32) * span;
        let alpha = if dist < 18.0 { 0.45 } else { 1.0 };
        match i {
            0 => icon_house(o, [x, 52.0], 14.0, [0.96, 0.72, 0.34, alpha]),
            1 => icon_hook(o, [x, 52.0], 14.0, [0.35, 0.90, 0.52, alpha]),
            _ => icon_waves(o, [x, 52.0], 14.0, [0.34, 0.78, 0.98, alpha]),
        }
    }
}

fn draw_nearby_pill(o: &mut Overlay, home: &Home, nearby: Nearby, w: f32) {
    let mid = w * 0.5;
    let y = HEIGHT - 122.0;
    let pill_w = 400.0;
    o.panel([mid - pill_w * 0.5, y], [pill_w, 84.0], 24.0, CARD);

    let icon_at = [mid - pill_w * 0.5 + 48.0, y + 42.0];
    let label: String = match nearby {
        Nearby::Fixture(Fixture::Light(i)) => {
            icon_bulb(o, icon_at, 22.0, home.house.lights_on[i]);
            if home.house.lights_on[i] { "LIGHT OFF".into() } else { "LIGHT ON".into() }
        }
        Nearby::Fixture(Fixture::Tap(i)) => {
            icon_tap(o, icon_at, 22.0, home.house.taps_on[i]);
            if home.house.taps_on[i] { "TAP OFF".into() } else { "TAP ON".into() }
        }
        Nearby::Fixture(Fixture::Door(i)) => {
            icon_door(o, icon_at, 22.0, home.house.doors_open[i]);
            if home.house.doors_open[i] { "CLOSE".into() } else { "OPEN".into() }
        }
        Nearby::Fixture(Fixture::Drawer(i)) => {
            icon_drawer(o, icon_at, 22.0, home.house.drawers_open[i]);
            if home.house.drawers_open[i] { "SHUT".into() } else { "DRAWER".into() }
        }
        Nearby::Fixture(Fixture::Tv) => {
            icon_tv(o, icon_at, 22.0, home.house.tv_channel);
            if home.house.tv_channel == 0 { "TV ON".into() } else { format!("TV CH {}", home.house.tv_channel) }
        }
        Nearby::Fixture(Fixture::Plaque(i)) => {
            icon_plaque(o, icon_at, 22.0, home.house.mounts[i].is_some());
            if home.tackle.bucket.is_empty() { "WALL".into() } else { "MOUNT FISH".into() }
        }
        Nearby::PetDog => {
            icon_paw(o, icon_at, 22.0, home.dog.pet_joy > 0.0);
            "PET DOG".into()
        }
        Nearby::EnterTruck => {
            icon_truck(o, icon_at, 22.0, WHITE);
            "DRIVE".into()
        }
        Nearby::ExitTruck => {
            icon_truck(o, icon_at, 22.0, GOLD);
            "STEP OUT".into()
        }
        Nearby::Shop(ShopSpot::RodRack) => {
            let rt = home.tackle.next_rod_to_buy().map_or(home.tackle.equipped_rod.spec().tint, |r| r.tint);
            icon_rod(o, icon_at, 22.0, [rt[0].sqrt(), rt[1].sqrt(), rt[2].sqrt(), 1.0]);
            if let Some(next) = home.tackle.next_rod_to_buy() {
                format!("ROD {}", next.price)
            } else {
                "SWITCH ROD".into()
            }
        }
        Nearby::Shop(ShopSpot::LureBoard) => {
            icon_hook(o, icon_at, 22.0, GOLD);
            if let Some(next) = home.tackle.next_lure_to_buy() {
                format!("LURE {}", next.price)
            } else {
                "SWITCH LURE".into()
            }
        }
        Nearby::Shop(ShopSpot::SellCounter) => {
            icon_coin(o, icon_at, 20.0);
            let total: u32 = home.tackle.bucket.iter().map(|f| f.sell_value()).sum();
            if total > 0 { format!("SELL +{total}") } else { "SELL FISH".into() }
        }
        Nearby::StartFishing => {
            icon_waves(o, icon_at, 22.0, SKY);
            "FISH".into()
        }
        Nearby::CycleSeason => {
            icon_season(o, icon_at, 22.0, home.fishing.season);
            home.fishing.season.label().into()
        }
        Nearby::ToggleBook => {
            icon_book(o, icon_at, 22.0, GOLD);
            "FISH BOOK".into()
        }
    };

    // Single primary button glyph on the right side of the pill
    let btn = match home.device {
        Device::Pad => "A",
        Device::Remote => "OK",
        Device::Touch => "TAP",
        _ => "SPACE",
    };
    let bx = mid + pill_w * 0.5 - 48.0;
    o.ring([bx, y + 42.0], 22.0, 3.0, GOLD);
    o.text(btn, [bx, y + 49.0], Align::Middle, if btn.len() > 2 { 13.0 } else { 20.0 }, GOLD);

    o.text(&label, [mid - 14.0, y + 54.0], Align::Middle, 28.0, WHITE);
}

fn draw_fishing_hud(o: &mut Overlay, home: &Home, w: f32) {
    let mid = w * 0.5;
    let f = &home.fishing;
    match f.phase {
        FishPhase::Idle => {}
        FishPhase::Aiming => {
            let y = HEIGHT - 122.0;
            o.panel([mid - 165.0, y], [330.0, 82.0], 22.0, CARD);
            icon_rod(o, [mid - 115.0, y + 41.0], 22.0, SKY);
            o.text("CAST", [mid, y + 53.0], Align::Middle, 30.0, WHITE);
            o.ring([mid + 112.0, y + 41.0], 20.0, 3.0, GOLD);
        }
        FishPhase::Charging => {
            let y = HEIGHT - 122.0;
            o.panel([mid - 190.0, y], [380.0, 82.0], 22.0, CARD);
            o.panel([mid - 155.0, y + 28.0], [310.0, 26.0], 13.0, [0.12, 0.16, 0.22, 0.9]);
            let fill = (310.0 * f.charge as f32).max(20.0);
            o.panel([mid - 155.0, y + 28.0], [fill, 26.0], 13.0, SKY);
        }
        FishPhase::Casting | FishPhase::Waiting => {
            let y = HEIGHT - 108.0;
            o.panel([mid - 110.0, y], [220.0, 68.0], 20.0, CARD_SOFT);
            let bob = (sin(f.time * 4.0) * 4.0) as f32;
            icon_waves(o, [mid, y + 42.0], 18.0, SKY);
            o.panel([mid - 8.0, y + 14.0 + bob], [16.0, 16.0], 8.0, CORAL);
        }
        FishPhase::Biting => {
            let pulse = (1.0 + 0.18 * sin(f.time * 18.0)) as f32;
            let y = HEIGHT - 140.0;
            o.panel([mid - 140.0, y], [280.0, 96.0], 26.0, [0.16, 0.10, 0.02, 0.90]);
            o.ring([mid - 80.0, y + 48.0], 28.0 * pulse, 4.5, GOLD);
            icon_fish(o, [mid - 80.0, y + 48.0], 16.0, GOLD, CORAL);
            o.text("HOOK!", [mid + 34.0, y + 62.0], Align::Middle, 36.0, GOLD);
        }
        FishPhase::Reeling => {
            let y = HEIGHT - 150.0;
            o.panel([mid - 220.0, y], [440.0, 108.0], 24.0, CARD);
            // Line tension bar (green sweet spot, warm amber when high)
            o.panel([mid - 185.0, y + 22.0], [370.0, 24.0], 12.0, [0.12, 0.16, 0.22, 0.95]);
            let t_ink = if f.tension < 0.72 { GREEN } else { AMBER };
            o.panel([mid - 185.0, y + 22.0], [(370.0 * f.tension as f32).max(16.0), 24.0], 12.0, t_ink);
            // Fish distance progress bar (right = far out, left = landed at dock!)
            let max_d = home.tackle.equipped_rod.spec().reach_m.max(12.0);
            let prog = (1.0 - f.fish_dist / max_d).clamp(0.0, 1.0) as f32;
            o.line([mid - 175.0, y + 76.0], [mid + 175.0, y + 76.0], 5.0, [0.28, 0.44, 0.56, 0.85]);
            let fx = mid + 165.0 - 330.0 * prog;
            icon_fish(o, [fx, y + 76.0], 15.0, SKY, GOLD);
            icon_house(o, [mid - 188.0, y + 76.0], 11.0, WHITE);
        }
        FishPhase::Landed => {
            if let Some(fish) = f.active_fish {
                let info = fish.species.info();
                let cw = 460.0;
                let ch = 260.0;
                let x0 = mid - cw * 0.5;
                let y0 = HEIGHT * 0.5 - ch * 0.5;
                o.panel([x0, y0], [cw, ch], 28.0, BOOK_BG);
                o.panel([x0 + 12.0, y0 + 12.0], [cw - 24.0, ch - 24.0], 22.0, PAGE_BG);
                // Large species illustration
                let t = info.tint;
                let a = info.accent;
                icon_fish(o, [mid, y0 + 96.0], 54.0, [t[0].sqrt(), t[1].sqrt(), t[2].sqrt(), 1.0], [a[0], a[1], a[2], 1.0]);
                o.text(info.name, [mid, y0 + 180.0], Align::Middle, 32.0, WHITE);
                o.text(&format!("{} CM   {} G", fish.length_cm, fish.weight_g), [mid, y0 + 216.0], Align::Middle, 22.0, GOLD);
                if f.last_new_species {
                    icon_star(o, [x0 + cw - 52.0, y0 + 52.0], 20.0, GOLD);
                }
            }
        }
    }
}

fn draw_fish_book(o: &mut Overlay, home: &Home, w: f32) {
    let bw = 960.0f32.min(w - 80.0);
    let bh = 660.0;
    let x0 = (w - bw) * 0.5;
    let y0 = (HEIGHT - bh) * 0.5;
    o.panel([x0, y0], [bw, bh], 28.0, BOOK_BG);
    // Book header with icon and discovered count
    icon_book(o, [x0 + 56.0, y0 + 52.0], 22.0, GOLD);
    o.text("ALASKA FISH BOOK", [x0 + 94.0, y0 + 64.0], Align::Left, 34.0, WHITE);
    o.text(
        &format!("{}/{}", home.book.discovered(), Species::COUNT),
        [x0 + bw - 42.0, y0 + 64.0],
        Align::Right,
        34.0,
        GOLD,
    );

    // 2 rows x 3 columns of real Alaskan species cards
    let pad = 22.0;
    let cw = (bw - 4.0 * pad) / 3.0;
    let ch = (bh - 116.0 - 2.0 * pad) / 2.0;
    for (i, info) in SPECIES.iter().enumerate() {
        let col = (i % 3) as f32;
        let row = (i / 3) as f32;
        let cx = x0 + pad + col * (cw + pad);
        let cy = y0 + 96.0 + row * (ch + pad);
        o.panel([cx, cy], [cw, ch], 20.0, PAGE_BG);

        let entry = home.book.entries[i];
        let caught = entry.count > 0;
        let mid_x = cx + cw * 0.5;
        if caught {
            let t = info.tint;
            let a = info.accent;
            icon_fish(o, [mid_x, cy + 84.0], 42.0, [t[0].sqrt(), t[1].sqrt(), t[2].sqrt(), 1.0], [a[0], a[1], a[2], 1.0]);
            o.text(info.name, [mid_x, cy + 162.0], Align::Middle, 20.0, WHITE);
            o.text(&format!("BEST {} CM  X{}", entry.best_cm, entry.count), [mid_x, cy + 194.0], Align::Middle, 17.0, GOLD);
        } else {
            icon_fish(o, [mid_x, cy + 84.0], 42.0, SILHOUETTE, SILHOUETTE);
            o.text("?", [mid_x, cy + 162.0], Align::Middle, 26.0, MUTED);
        }

        // Four season icons at the bottom of each card showing when this real species is active!
        for (s_idx, s) in Season::ALL.iter().enumerate() {
            let active = (info.seasons & s.bit()) != 0;
            let sx = mid_x - 54.0 + s_idx as f32 * 36.0;
            let sy = cy + ch - 28.0;
            if active {
                icon_season(o, [sx, sy], 11.0, *s);
            } else {
                o.ring([sx, sy], 5.0, 1.5, [0.35, 0.38, 0.42, 0.35]);
            }
        }
    }
}

fn draw_notice(o: &mut Overlay, notice: Notice, left: f64, w: f32) {
    let alpha = (left.min(0.6) / 0.6).clamp(0.0, 1.0) as f32;
    let mid = w * 0.5;
    let y = 104.0;
    o.panel([mid - 160.0, y], [320.0, 62.0], 18.0, [0.02, 0.04, 0.06, 0.80 * alpha]);
    let icon_at = [mid - 116.0, y + 31.0];
    let text = match notice {
        Notice::PettedDog => {
            icon_paw(o, icon_at, 16.0, true);
            "GOOD DOG!".into()
        }
        Notice::BoughtRod(r) => {
            icon_rod(o, icon_at, 16.0, GOLD);
            r.spec().name.into()
        }
        Notice::BoughtLure(l) => {
            icon_hook(o, icon_at, 16.0, GOLD);
            l.spec().name.into()
        }
        Notice::EquippedGear => {
            icon_rod(o, icon_at, 16.0, SKY);
            "READY".into()
        }
        Notice::NeedCoins(n) => {
            icon_coin(o, icon_at, 14.0);
            format!("NEED {n}")
        }
        Notice::SoldFish { coins, .. } => {
            icon_coin(o, icon_at, 14.0);
            format!("+{coins}")
        }
        Notice::MountedFish(sp) => {
            icon_plaque(o, icon_at, 16.0, true);
            sp.info().name.into()
        }
        Notice::NeedBucketFish => {
            icon_fish(o, icon_at, 14.0, MUTED, MUTED);
            "CATCH ONE".into()
        }
        Notice::SeasonChanged(s) => {
            icon_season(o, icon_at, 16.0, s);
            s.label().into()
        }
        Notice::FishCaught { species, length_cm, new_species } => {
            let t = species.info().tint;
            icon_fish(o, icon_at, 15.0, [t[0].sqrt(), t[1].sqrt(), t[2].sqrt(), alpha], GOLD);
            if new_species {
                format!("NEW! {length_cm} CM")
            } else {
                format!("{length_cm} CM")
            }
        }
    };
    o.text(&text, [mid + 14.0, y + 40.0], Align::Middle, 23.0, [1.0, 1.0, 1.0, alpha]);
}

// ---- Crisp pictorial vector icons ----

fn icon_coin(o: &mut Overlay, c: [f32; 2], r: f32) {
    o.panel([c[0] - r, c[1] - r], [2.0 * r, 2.0 * r], r, [0.88, 0.64, 0.08, 1.0]);
    o.ring(c, r * 0.72, 2.4, [1.0, 0.90, 0.45, 1.0]);
    o.line([c[0], c[1] - r * 0.42], [c[0], c[1] + r * 0.42], 2.5, [0.45, 0.28, 0.04, 1.0]);
}

fn icon_fish(o: &mut Overlay, c: [f32; 2], r: f32, body: Ink, accent: Ink) {
    // Oval body
    o.panel([c[0] - r * 0.85, c[1] - r * 0.46], [r * 1.65, r * 0.92], r * 0.45, body);
    // Lateral accent stripe
    o.line([c[0] - r * 0.55, c[1]], [c[0] + r * 0.45, c[1]], (r * 0.18).max(2.0), accent);
    // Forked tail on left
    o.line([c[0] - r * 0.78, c[1]], [c[0] - r * 1.28, c[1] - r * 0.44], (r * 0.20).max(2.2), body);
    o.line([c[0] - r * 0.78, c[1]], [c[0] - r * 1.28, c[1] + r * 0.44], (r * 0.20).max(2.2), body);
    o.line([c[0] - r * 1.28, c[1] - r * 0.44], [c[0] - r * 1.10, c[1]], (r * 0.16).max(2.0), body);
    o.line([c[0] - r * 1.28, c[1] + r * 0.44], [c[0] - r * 1.10, c[1]], (r * 0.16).max(2.0), body);
    // Dorsal fin
    o.line([c[0] - r * 0.25, c[1] - r * 0.44], [c[0] + r * 0.08, c[1] - r * 0.72], (r * 0.16).max(2.0), accent);
    o.line([c[0] + r * 0.08, c[1] - r * 0.72], [c[0] + r * 0.28, c[1] - r * 0.44], (r * 0.16).max(2.0), accent);
    // Bright eye
    o.panel([c[0] + r * 0.36, c[1] - r * 0.18], [r * 0.20, r * 0.20], r * 0.10, WHITE);
}

fn icon_rod(o: &mut Overlay, c: [f32; 2], r: f32, ink: Ink) {
    o.line([c[0] - r * 0.85, c[1] + r * 0.75], [c[0] + r * 0.55, c[1] - r * 0.82], 3.8, ink);
    o.line([c[0] + r * 0.55, c[1] - r * 0.82], [c[0] + r * 0.72, c[1] + r * 0.32], 2.0, WHITE);
    o.panel([c[0] + r * 0.56, c[1] + r * 0.24], [r * 0.32, r * 0.32], r * 0.16, CORAL);
}

fn icon_bulb(o: &mut Overlay, c: [f32; 2], r: f32, on: bool) {
    let ink = if on { GOLD } else { MUTED };
    o.ring([c[0], c[1] - r * 0.15], r * 0.48, 3.2, ink);
    o.line([c[0] - r * 0.24, c[1] + r * 0.48], [c[0] + r * 0.24, c[1] + r * 0.48], 4.0, ink);
    if on {
        for k in 0..6 {
            let a = -0.25 * PI as f32 + k as f32 * 0.30 * PI as f32;
            let (s, cs) = (sin(f64::from(a)) as f32, cos(f64::from(a)) as f32);
            o.line([c[0] + cs * r * 0.68, c[1] - r * 0.15 - s * r * 0.68], [c[0] + cs * r * 0.96, c[1] - r * 0.15 - s * r * 0.96], 2.5, GOLD);
        }
    }
}

fn icon_tap(o: &mut Overlay, c: [f32; 2], r: f32, on: bool) {
    o.line([c[0] - r * 0.65, c[1] - r * 0.10], [c[0] + r * 0.35, c[1] - r * 0.10], 4.5, WHITE);
    o.line([c[0] + r * 0.35, c[1] - r * 0.10], [c[0] + r * 0.35, c[1] + r * 0.25], 4.0, WHITE);
    o.line([c[0] - r * 0.30, c[1] - r * 0.45], [c[0] + r * 0.05, c[1] - r * 0.45], 3.5, GOLD);
    if on {
        o.line([c[0] + r * 0.35, c[1] + r * 0.42], [c[0] + r * 0.35, c[1] + r * 0.92], 4.0, SKY);
    }
}

fn icon_door(o: &mut Overlay, c: [f32; 2], r: f32, open: bool) {
    let w = if open { r * 0.55 } else { r * 0.95 };
    o.panel([c[0] - r * 0.48, c[1] - r * 0.78], [w, r * 1.56], 3.0, [0.68, 0.36, 0.18, 1.0]);
    o.panel([c[0] - r * 0.48 + w * 0.72, c[1]], [5.0, 5.0], 2.5, GOLD);
}

fn icon_drawer(o: &mut Overlay, c: [f32; 2], r: f32, open: bool) {
    let dy = if open { r * 0.24 } else { 0.0 };
    o.panel([c[0] - r * 0.72, c[1] - r * 0.45 + dy], [r * 1.44, r * 0.85], 4.0, [0.64, 0.42, 0.22, 1.0]);
    o.line([c[0] - r * 0.28, c[1] + dy], [c[0] + r * 0.28, c[1] + dy], 3.8, WHITE);
}

fn icon_tv(o: &mut Overlay, c: [f32; 2], r: f32, ch: u8) {
    let screen = match ch {
        1 => AMBER,
        2 => SKY,
        3 => CORAL,
        4 => GREEN,
        _ => SILHOUETTE,
    };
    o.panel([c[0] - r * 0.82, c[1] - r * 0.48], [r * 1.64, r * 1.05], 6.0, WHITE);
    o.panel([c[0] - r * 0.70, c[1] - r * 0.36], [r * 1.40, r * 0.80], 4.0, screen);
    o.line([c[0] - r * 0.12, c[1] - r * 0.50], [c[0] - r * 0.42, c[1] - r * 0.88], 2.4, WHITE);
    o.line([c[0] + r * 0.12, c[1] - r * 0.50], [c[0] + r * 0.42, c[1] - r * 0.88], 2.4, WHITE);
}

fn icon_paw(o: &mut Overlay, c: [f32; 2], r: f32, happy: bool) {
    let ink = if happy { CORAL } else { GOLD };
    o.panel([c[0] - r * 0.38, c[1] - r * 0.05], [r * 0.76, r * 0.58], r * 0.28, ink);
    for (dx, dy) in [(-0.55f32, -0.35f32), (-0.20, -0.58), (0.20, -0.58), (0.55, -0.35)] {
        o.panel([c[0] + dx * r - r * 0.15, c[1] + dy * r - r * 0.15], [r * 0.30, r * 0.30], r * 0.15, ink);
    }
}

fn icon_truck(o: &mut Overlay, c: [f32; 2], r: f32, ink: Ink) {
    o.panel([c[0] - r * 0.85, c[1] - r * 0.18], [r * 1.70, r * 0.48], 4.0, ink);
    o.panel([c[0] - r * 0.12, c[1] - r * 0.58], [r * 0.72, r * 0.45], 4.0, ink);
    o.ring([c[0] - r * 0.48, c[1] + r * 0.38], r * 0.24, 3.0, WHITE);
    o.ring([c[0] + r * 0.48, c[1] + r * 0.38], r * 0.24, 3.0, WHITE);
}

fn icon_house(o: &mut Overlay, c: [f32; 2], r: f32, ink: Ink) {
    o.panel([c[0] - r * 0.62, c[1] - r * 0.05], [r * 1.24, r * 0.72], 2.0, ink);
    o.line([c[0] - r * 0.82, c[1]], [c[0], c[1] - r * 0.78], 4.0, ink);
    o.line([c[0], c[1] - r * 0.78], [c[0] + r * 0.82, c[1]], 4.0, ink);
}

fn icon_hook(o: &mut Overlay, c: [f32; 2], r: f32, ink: Ink) {
    o.line([c[0] + r * 0.18, c[1] - r * 0.78], [c[0] + r * 0.18, c[1] + r * 0.35], 3.4, ink);
    o.line([c[0] + r * 0.18, c[1] + r * 0.35], [c[0] - r * 0.18, c[1] + r * 0.68], 3.4, ink);
    o.line([c[0] - r * 0.18, c[1] + r * 0.68], [c[0] - r * 0.45, c[1] + r * 0.22], 3.4, ink);
}

fn icon_waves(o: &mut Overlay, c: [f32; 2], r: f32, ink: Ink) {
    for row in [-0.28f32, 0.28] {
        let y = c[1] + row * r;
        o.line([c[0] - r * 0.80, y], [c[0] - r * 0.25, y - r * 0.22], 3.2, ink);
        o.line([c[0] - r * 0.25, y - r * 0.22], [c[0] + r * 0.25, y + r * 0.22], 3.2, ink);
        o.line([c[0] + r * 0.25, y + r * 0.22], [c[0] + r * 0.80, y], 3.2, ink);
    }
}

fn icon_book(o: &mut Overlay, c: [f32; 2], r: f32, ink: Ink) {
    o.panel([c[0] - r * 0.85, c[1] - r * 0.56], [r * 0.80, r * 1.12], 3.0, ink);
    o.panel([c[0] + r * 0.05, c[1] - r * 0.56], [r * 0.80, r * 1.12], 3.0, ink);
    o.line([c[0], c[1] - r * 0.58], [c[0], c[1] + r * 0.58], 2.5, BOOK_BG);
}

fn icon_plaque(o: &mut Overlay, c: [f32; 2], r: f32, has_fish: bool) {
    o.panel([c[0] - r * 0.88, c[1] - r * 0.50], [r * 1.76, r * 1.00], 6.0, [0.46, 0.28, 0.14, 1.0]);
    if has_fish {
        icon_fish(o, c, r * 0.52, SKY, GOLD);
    } else {
        o.ring(c, r * 0.25, 2.2, MUTED);
    }
}

fn icon_season(o: &mut Overlay, c: [f32; 2], r: f32, season: Season) {
    match season {
        Season::Spring => {
            o.line([c[0], c[1] + r * 0.72], [c[0], c[1] - r * 0.45], 3.0, GREEN);
            o.panel([c[0] - r * 0.58, c[1] - r * 0.52], [r * 0.58, r * 0.36], r * 0.18, GREEN);
            o.panel([c[0], c[1] - r * 0.72], [r * 0.58, r * 0.36], r * 0.18, GREEN);
        }
        Season::Summer => {
            o.panel([c[0] - r * 0.42, c[1] - r * 0.42], [r * 0.84, r * 0.84], r * 0.42, GOLD);
            for k in 0..8 {
                let a = k as f32 * 0.25 * PI as f32;
                let (s, cs) = (sin(f64::from(a)) as f32, cos(f64::from(a)) as f32);
                o.line([c[0] + cs * r * 0.58, c[1] + s * r * 0.58], [c[0] + cs * r * 0.90, c[1] + s * r * 0.90], 2.4, GOLD);
            }
        }
        Season::Autumn => {
            o.panel([c[0] - r * 0.52, c[1] - r * 0.52], [r * 1.04, r * 0.78], r * 0.32, AMBER);
            o.line([c[0], c[1] + r * 0.18], [c[0], c[1] + r * 0.82], 3.0, CORAL);
        }
        Season::Winter => {
            for k in 0..3 {
                let a = k as f32 * (PI as f32 / 3.0);
                let (s, cs) = (sin(f64::from(a)) as f32, cos(f64::from(a)) as f32);
                o.line([c[0] - cs * r * 0.82, c[1] - s * r * 0.82], [c[0] + cs * r * 0.82, c[1] + s * r * 0.82], 2.6, SKY);
            }
        }
    }
}

fn icon_star(o: &mut Overlay, c: [f32; 2], r: f32, ink: Ink) {
    for k in 0..4 {
        let a = k as f32 * (PI as f32 / 4.0);
        let (s, cs) = (sin(f64::from(a)) as f32, cos(f64::from(a)) as f32);
        o.line([c[0] - cs * r, c[1] - s * r], [c[0] + cs * r, c[1] + s * r], 3.5, ink);
    }
}
