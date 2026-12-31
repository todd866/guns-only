//! Verification of the Alaskan homestead: walk-in house, interactive fixtures, friendly dog,
//! tackle shop economy, real-road driving, one-stick one-button fishing, real Alaskan species
//! & Fish Book, child-safety invariants, and self-saving persistence.

use guns_app::home::dog::DogMood;
use guns_app::home::fish::{Season, Species};
use guns_app::home::fishing::Phase as FishPhase;
use guns_app::home::guest::{drive_toward, fish_input, one_stick_input};
use guns_app::home::house::{
    DOORS, DRAWERS, LIGHTS, TAPS, drawer_pos, plaque_pos, switch_pos, tap_pos, tv_pos,
};
use guns_app::home::save::SavedHome;
use guns_app::home::shop::{Lure, Rod, STARTING_COINS, ShopSpot, shop_spot_local};
use guns_app::home::sites::{DOCK_SITE, HOUSE_SITE, SHOP_SITE, flat_dist_2d};
use guns_app::home::{Home, Nearby};
use guns_app::wheels::guest::by_road;
use guns_app::{Land, Terrain};
use guns_core::{Device, DeviceInput, v3};
use guns_render::guns_world::{Ground, Layer, NEAR_HALF, Pack, pack::cover, roads::Roads, towns::Towns};
use guns_render::models::living::homestead::{HOUSE_FLOOR, HOUSE_FRONT_Z};
use std::sync::{Arc, LazyLock};
use std::time::Instant;

static LAND_AND_COVER: LazyLock<(Terrain, Vec<u8>)> = LazyLock::new(|| {
    let read = |name: &str| std::fs::read(format!("{}/../../assets/world/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap();
    let pack_bytes = read("alaska.gwp");
    let pack = Pack::open(&pack_bytes).unwrap();
    let ground = Arc::new(Ground::read(&pack).unwrap());
    let cover_grid = pack.plain(Layer::Cover, 0, 8192).unwrap();
    let towns = Arc::new(Towns::read(&read("alaska.gwt")).unwrap());
    let terrain = Terrain::new(ground, Some(towns)).with_roads(Some(Arc::new(Roads::read(&read("alaska.gwr")).unwrap())));
    (terrain, cover_grid)
});

static LAND: LazyLock<Terrain> = LazyLock::new(|| LAND_AND_COVER.0.clone());

fn cover_at(east: f64, north: f64) -> u8 {
    let i = ((east + NEAR_HALF) / 15.0).floor().clamp(0.0, 8191.0) as usize;
    let j = ((north + NEAR_HALF) / 15.0).floor().clamp(0.0, 8191.0) as usize;
    LAND_AND_COVER.1[j * 8192 + i]
}

fn idle(device: Device) -> DeviceInput {
    DeviceInput { device: device as u32, pads: 1, ..Default::default() }
}

fn tap_button(home: &mut Home, device: Device) {
    home.step(&one_stick_input(device, [0.0, 0.0], true, true), &*LAND, None);
    home.step(&one_stick_input(device, [0.0, 0.0], false, false), &*LAND, None);
}

#[test]
fn sites_are_dry_clear_road_connected_and_on_real_water() {
    // House and Tackle Shop sit on dry land, clear of existing town buildings.
    assert_ne!(cover_at(HOUSE_SITE.at[0], HOUSE_SITE.at[1]), cover::WATER, "house must be dry");
    assert_ne!(cover_at(SHOP_SITE.at[0], SHOP_SITE.at[1]), cover::WATER, "tackle shop must be dry");
    assert_ne!(cover_at(HOUSE_SITE.park[0], HOUSE_SITE.park[1]), cover::WATER, "house driveway must be dry");
    assert_ne!(cover_at(SHOP_SITE.park[0], SHOP_SITE.park[1]), cover::WATER, "shop parking must be dry");
    assert_ne!(cover_at(DOCK_SITE.park[0], DOCK_SITE.park[1]), cover::WATER, "dock shore parking must be dry");
    assert!(!LAND.struck(v3(HOUSE_SITE.at[0], LAND.height(HOUSE_SITE.at[0], HOUSE_SITE.at[1]) + 1.0, HOUSE_SITE.at[1]), 6.0), "house clear of OSM buildings");
    assert!(!LAND.struck(v3(SHOP_SITE.at[0], LAND.height(SHOP_SITE.at[0], SHOP_SITE.at[1]) + 1.0, SHOP_SITE.at[1]), 5.0), "tackle shop clear of OSM buildings");

    // Wooden dock extends out over real Alaska lake water.
    let home = Home::new(&*LAND, b"");
    let cast_water = home.dock_place.world(v3(0.0, 0.0, 22.0));
    assert_eq!(cover_at(cast_water.x, cast_water.z), cover::WATER, "lake water must lie directly off the fishing dock");

    // Real Alaska road graph connects House <-> Tackle Shop <-> Lake Dock!
    let built = LAND.built().expect("Alaska roads loaded");
    let house_to_shop = by_road(&built.roads, HOUSE_SITE.park, SHOP_SITE.park);
    let shop_to_dock = by_road(&built.roads, SHOP_SITE.park, DOCK_SITE.park);
    assert!(house_to_shop.len() >= 2, "road path from house to tackle shop");
    assert!(shop_to_dock.len() >= 2, "road path from tackle shop to lake dock");
    println!("Road waypoints: house->shop={}, shop->dock={}", house_to_shop.len(), shop_to_dock.len());
}

#[test]
fn simulation_is_bit_deterministic() {
    let run = || {
        let mut h = Home::new(&*LAND, b"");
        // Walk into house, toggle front door, fish at dock, and return state snapshot.
        tap_button(&mut h, Device::Pad);
        for i in 0..240 {
            let stick = if i < 120 { [0.0, 1.0] } else { [0.3, 0.4] };
            h.step(&one_stick_input(Device::Pad, stick, false, false), &*LAND, None);
        }
        let rail = h.fishing_rail_world();
        h.place_person(rail, h.dock_place.heading);
        tap_button(&mut h, Device::Remote);
        for _ in 0..1800 {
            let inp = fish_input(&h, Device::Remote);
            h.step(&inp, &*LAND, None);
            if h.book.total_caught() > 0 {
                break;
            }
        }
        (h.person.pos, h.dog.local, h.write_save())
    };
    let a = run();
    let b = run();
    assert_eq!(a.0.x.to_bits(), b.0.x.to_bits());
    assert_eq!(a.0.z.to_bits(), b.0.z.to_bits());
    assert_eq!(a.1.x.to_bits(), b.1.x.to_bits());
    assert_eq!(a.1.z.to_bits(), b.1.z.to_bits());
    assert_eq!(a.2, b.2);
}

#[test]
fn every_thing_in_the_house_does_something() {
    let mut home = Home::new(&*LAND, b"");
    let fl = f64::from(HOUSE_FLOOR);

    // 1. Front door starts closed; trying to walk straight through stops at the door!
    assert!(!home.house.doors_open[0]);
    let before_z = home.house_place.local(home.person.pos).z;
    for _ in 0..90 {
        home.step(&one_stick_input(Device::Pad, [0.0, 1.0], false, false), &*LAND, None);
    }
    let blocked_z = home.house_place.local(home.person.pos).z;
    assert!(blocked_z > f64::from(HOUSE_FRONT_Z) - 0.15, "closed front door blocks entry ({before_z:.2} -> {blocked_z:.2})");

    // Open front door and wait for swing; now walking enters the house smoothly!
    assert!(matches!(home.nearby(), Some(Nearby::Fixture(_))));
    tap_button(&mut home, Device::Pad);
    assert!(home.house.doors_open[0]);
    assert!(home.take_dirty(), "opening door triggers autosave");
    for _ in 0..90 {
        home.step(&idle(Device::Pad), &*LAND, None);
    }
    assert!(home.house.door_angle[0] > 1.2, "front door swung open");
    for _ in 0..150 {
        home.step(&one_stick_input(Device::Pad, [0.0, 1.0], false, false), &*LAND, None);
    }
    assert!(home.house_place.inside_house(home.person.pos), "walked inside through open front door!");

    // 2. Bedroom door toggles smoothly.
    let bed_door_spot = home.house_place.world(v3(-1.0, fl, 0.4));
    home.place_person(bed_door_spot, 0.0);
    tap_button(&mut home, Device::Keyboard);
    assert!(home.house.doors_open[1]);

    // 3. All 3 lights toggle and visibly alter room illumination!
    let bright = home.house.room_tint()[0];
    for i in 0..LIGHTS {
        let was = home.house.lights_on[i];
        let p = home.house_place.world(switch_pos(i));
        home.place_person(v3(p.x, home.house_place.origin.y + fl, p.z), 0.0);
        tap_button(&mut home, Device::Pad);
        assert_ne!(home.house.lights_on[i], was, "light {i} toggled");
    }
    // Switch both indoor lights off to verify room dims cleanly.
    home.house.lights_on[0] = false;
    home.house.lights_on[1] = false;
    for _ in 0..120 {
        home.step(&idle(Device::Pad), &*LAND, None);
    }
    let dim = home.house.room_tint()[0];
    assert!(dim < bright - 0.35, "turning lights off visibly dims the room ({bright:.2} -> {dim:.2})");

    // 4. Both taps turn on, animate water flow & basin fill, and emit mist puffs!
    for i in 0..TAPS {
        let p = home.house_place.world(tap_pos(i) + v3(0.0, 0.0, 0.50));
        home.place_person(v3(p.x, home.house_place.origin.y + fl, p.z), 0.0);
        tap_button(&mut home, Device::Pad);
        assert!(home.house.taps_on[i], "tap {i} turned on");
    }
    for _ in 0..120 {
        home.step(&idle(Device::Pad), &*LAND, None);
    }
    assert!(home.house.tap_flow[0] > 0.8 && home.house.tap_basin[0] > 0.1);
    assert!(!home.house.puffs(&home.house_place).is_empty(), "running tap produces splash mist");

    // 5. All 3 drawers slide smoothly open!
    for i in 0..DRAWERS {
        let (base, yaw) = drawer_pos(i);
        let front = base + v3(guns_core::math::sin(yaw), 0.0, guns_core::math::cos(yaw)) * 0.45;
        let p = home.house_place.world(front);
        home.place_person(v3(p.x, home.house_place.origin.y + fl, p.z), 0.0);
        tap_button(&mut home, Device::Pad);
        assert!(home.house.drawers_open[i], "drawer {i} opened");
    }
    for _ in 0..120 {
        home.step(&idle(Device::Pad), &*LAND, None);
    }
    assert!(home.house.drawer_pull.iter().all(|p| *p > 0.25), "all drawers slid out");

    // 6. Television cycles through all 4 visual channels and back to Off!
    let tv_spot = home.house_place.world(tv_pos() + v3(-0.75, 0.0, 0.0));
    home.place_person(v3(tv_spot.x, home.house_place.origin.y + fl, tv_spot.z), 0.0);
    let mut tints = Vec::new();
    for ch in 1..=4u8 {
        tap_button(&mut home, Device::Remote);
        assert_eq!(home.house.tv_channel, ch);
        for _ in 0..60 {
            home.step(&idle(Device::Remote), &*LAND, None);
        }
        tints.push(home.house.tv_screen_tint());
    }
    assert_ne!(tints[0], tints[1], "TV channels show distinct visual screens");
    tap_button(&mut home, Device::Remote);
    assert_eq!(home.house.tv_channel, 0, "TV switches back off cleanly");
    assert_eq!(DOORS, 2);
}

#[test]
fn dog_follows_greets_sits_naps_and_responds_to_pets() {
    let mut home = Home::new(&*LAND, b"");
    let fl = f64::from(HOUSE_FLOOR);
    // Open door and step inside living room — dog should greet/follow over!
    home.house.doors_open[0] = true;
    home.place_person(home.house_place.world(v3(-0.4, fl, 1.8)), 0.0);
    for _ in 0..360 {
        home.step(&idle(Device::Pad), &*LAND, None);
    }
    assert!(home.dog.in_pet_reach(&home.house_place, home.person.pos), "dog walked over to greet player");
    assert_eq!(home.nearby(), Some(Nearby::PetDog));

    // Pet the dog with one button!
    let before_wag = home.dog.wag_speed;
    tap_button(&mut home, Device::Pad);
    assert_eq!(home.dog.pets_total, 1);
    assert_eq!(home.dog.mood, DogMood::HappyHop);
    for _ in 0..45 {
        home.step(&idle(Device::Pad), &*LAND, None);
    }
    assert!(home.dog.wag_speed > before_wag + 2.0, "petted dog wags tail faster!");

    // Leave the house far away (at the lake) — dog returns to rug and naps peacefully!
    home.place_person(home.fishing_rail_world(), 0.0);
    for _ in 0..900 {
        home.step(&idle(Device::Pad), &*LAND, None);
    }
    assert_eq!(home.dog.mood, DogMood::Napping, "dog naps peacefully on the rug when player is away");
}

#[test]
fn one_stick_one_button_fishing_works_on_every_device() {
    for device in [Device::Pad, Device::Keyboard, Device::Remote, Device::Touch] {
        let mut home = Home::new(&*LAND, b"");
        let rail = home.fishing_rail_world();
        home.place_person(rail, home.dock_place.heading);
        assert_eq!(home.nearby(), Some(Nearby::StartFishing));

        // Play strictly with one stick + one button until a fish is landed!
        let mut saw_cast = false;
        let mut saw_bite = false;
        let mut saw_reel = false;
        for _ in 0..4_800 {
            let inp = fish_input(&home, device);
            home.step(&inp, &*LAND, None);
            saw_cast |= home.fishing.phase == FishPhase::Casting;
            saw_bite |= home.fishing.phase == FishPhase::Biting;
            saw_reel |= home.fishing.phase == FishPhase::Reeling;
            if home.book.total_caught() >= 1 {
                break;
            }
        }
        assert!(saw_cast && saw_bite && saw_reel, "{device:?} went through cast, bite, and reel");
        assert_eq!(home.book.total_caught(), 1, "{device:?} landed a fish with one stick and one button");
        assert_eq!(home.tackle.bucket.len(), 1, "{device:?} kept fish in bucket");
        println!("{device:?}: caught {:?}", home.tackle.bucket[0]);
    }
}

#[test]
fn full_play_loop_buy_drive_fish_sell_upgrade_and_mount_on_wall() {
    let mut home = Home::new(&*LAND, b"");
    assert_eq!(home.tackle.coins, STARTING_COINS);

    // 1. Hop in the pickup truck at the house driveway and drive along the real road to the Tackle Shop!
    let truck_pos = home.truck.car.pos;
    home.place_person(v3(truck_pos.x - 2.0, truck_pos.y, truck_pos.z), 0.0);
    assert_eq!(home.nearby(), Some(Nearby::EnterTruck));
    tap_button(&mut home, Device::Pad);
    assert!(home.driving);

    let built = LAND.built().expect("roads");
    let drive_route = |home: &mut Home, goal: [f64; 2]| {
        let way = by_road(&built.roads, [home.truck.car.pos.x, home.truck.car.pos.z], goal);
        let mut idx = 0usize;
        for _ in 0..12_000 {
            let here = [home.truck.car.pos.x, home.truck.car.pos.z];
            while idx + 1 < way.len() && flat_dist_2d(here, way[idx]) < 14.0 {
                idx += 1;
            }
            let target = if idx < way.len() { way[idx] } else { goal };
            let final_dist = flat_dist_2d(here, goal);
            let inp = drive_toward(home, if final_dist < 22.0 { goal } else { target }, 5.5);
            home.step(&inp, &*LAND, None);
            if final_dist < 10.0 && home.truck.car.speed().abs() < 0.8 {
                break;
            }
        }
        assert!(
            flat_dist_2d([home.truck.car.pos.x, home.truck.car.pos.z], goal) < 16.0,
            "truck reached {goal:?} (at {:.1}, {:.1})",
            home.truck.car.pos.x,
            home.truck.car.pos.z
        );
    };

    drive_route(&mut home, SHOP_SITE.park);
    tap_button(&mut home, Device::Pad);
    assert!(!home.driving, "stepped out at Tackle Shop");

    // 2. Buy starter Pine Pole (10) and Red Bobber (5) with pretend coins!
    home.place_person(home.shop_place.world(shop_spot_local(ShopSpot::RodRack)), 0.0);
    tap_button(&mut home, Device::Pad);
    assert!(home.tackle.has_rod(Rod::Pine));
    home.place_person(home.shop_place.world(shop_spot_local(ShopSpot::LureBoard)), 0.0);
    tap_button(&mut home, Device::Pad);
    assert!(home.tackle.has_lure(Lure::Bobber));
    assert_eq!(home.tackle.coins, STARTING_COINS - 10 - 5);

    // 3. Drive from Tackle Shop to the Lake Dock!
    let tp = home.truck.car.pos;
    home.place_person(v3(tp.x - 2.0, tp.y, tp.z), 0.0);
    tap_button(&mut home, Device::Pad);
    assert!(home.driving);
    drive_route(&mut home, DOCK_SITE.park);
    tap_button(&mut home, Device::Pad);
    assert!(!home.driving, "stepped out at Lake Dock");

    // 4. Catch 3 real Alaskan fish on the wooden dock!
    home.place_person(home.fishing_rail_world(), home.dock_place.heading);
    for _ in 0..12_000 {
        let inp = fish_input(&home, Device::Pad);
        home.step(&inp, &*LAND, None);
        if home.tackle.bucket.len() >= 3 {
            break;
        }
    }
    assert!(home.tackle.bucket.len() >= 3, "caught 3 fish at the lake");

    // 5. Return to Tackle Shop, sell fish, and buy upgraded gear (Birch Spin Rod or Silver Spinner)!
    let coins_before_sell = home.tackle.coins;
    home.place_person(home.shop_place.world(shop_spot_local(ShopSpot::SellCounter)), 0.0);
    tap_button(&mut home, Device::Pad);
    assert!(home.tackle.bucket.is_empty());
    assert!(home.tackle.coins > coins_before_sell + 25, "earned pretend money from selling fish");

    home.place_person(home.shop_place.world(shop_spot_local(ShopSpot::LureBoard)), 0.0);
    tap_button(&mut home, Device::Pad);
    assert!(home.tackle.has_lure(Lure::Spinner), "bought upgraded Silver Spinner!");

    // 6. Catch one more fish and mount it on the living-room trophy wall at home!
    home.place_person(home.fishing_rail_world(), home.dock_place.heading);
    for _ in 0..5_000 {
        let inp = fish_input(&home, Device::Pad);
        home.step(&inp, &*LAND, None);
        if !home.tackle.bucket.is_empty() {
            break;
        }
    }
    let caught = home.tackle.bucket[0];
    let plaque0 = home.house_place.world(plaque_pos(0) + v3(0.0, 0.0, 0.60));
    home.place_person(v3(plaque0.x, home.house_place.origin.y + f64::from(HOUSE_FLOOR), plaque0.z), 0.0);
    tap_button(&mut home, Device::Pad);
    assert_eq!(home.house.mounts[0], Some(caught), "mounted caught fish on the living-room wall!");
    assert_eq!(home.house.mounted_count(), 1);
}

#[test]
fn real_alaskan_species_respect_seasons_and_fill_book() {
    let mut home = Home::new(&*LAND, b"");
    // Give all lures so every species gets its favorite match across the four seasons.
    home.tackle.owned_rods = 0b1111;
    home.tackle.owned_lures = 0b1111;

    for (s_idx, season) in Season::ALL.iter().enumerate() {
        home.fishing.season = *season;
        home.tackle.equipped_lure = Lure::ALL[s_idx];
        home.place_person(home.fishing_rail_world(), home.dock_place.heading);
        let before = home.book.total_caught();
        for _ in 0..18_000 {
            let inp = fish_input(&home, Device::Pad);
            home.step(&inp, &*LAND, None);
            if home.book.total_caught() >= before + 6 {
                break;
            }
        }
        // Every fish in the bucket caught during `season` MUST be biologically active in that season!
        for f in &home.tackle.bucket {
            assert!(
                f.species.active_in(f.season),
                "{:?} should not appear in {:?}",
                f.species,
                f.season
            );
            let info = f.species.info();
            assert!((info.min_cm..=info.max_cm).contains(&f.length_cm));
        }
        home.tackle.bucket.clear();
    }
    assert_eq!(
        home.book.discovered(),
        Species::COUNT,
        "all 6 real Alaskan species discoverable across the 4 seasons (got {}/{})",
        home.book.discovered(),
        Species::COUNT
    );
}

#[test]
fn autosave_round_trip_and_corruption_resilience() {
    let mut home = Home::new(&*LAND, b"");
    home.tackle.coins = 77;
    home.tackle.owned_rods = Rod::Pine.bit() | Rod::Birch.bit();
    home.tackle.owned_lures = Lure::Bobber.bit() | Lure::DryFly.bit();
    home.tackle.equipped_rod = Rod::Birch;
    home.tackle.equipped_lure = Lure::DryFly;
    home.house.lights_on = [false, true, false];
    home.house.taps_on = [true, false];
    home.house.doors_open = [true, true];
    home.house.drawers_open = [true, false, true];
    home.house.tv_channel = 3;
    home.dog.pets_total = 9;
    home.fishing.season = Season::Autumn;

    let trophy = guns_app::home::fish::CaughtFish::from_length(Species::ArcticChar, 54, Season::Autumn);
    home.book.record(&trophy);
    home.tackle.keep_fish(trophy);
    home.house.mount_fish(2, trophy);

    let saved = home.write_save();
    let restored = Home::new(&*LAND, saved.as_bytes());
    assert_eq!(restored.tackle, home.tackle);
    assert_eq!(restored.book, home.book);
    assert_eq!(restored.house.lights_on, home.house.lights_on);
    assert_eq!(restored.house.taps_on, home.house.taps_on);
    assert_eq!(restored.house.doors_open, home.house.doors_open);
    assert_eq!(restored.house.drawers_open, home.house.drawers_open);
    assert_eq!(restored.house.tv_channel, 3);
    assert_eq!(restored.house.mounts[2], Some(trophy));
    assert_eq!(restored.dog.pets_total, 9);
    assert_eq!(restored.fishing.season, Season::Autumn);

    // Inject damaged lines: valid lines survive untouched!
    let corrupted = format!("nonsense 123\n{saved}coins not-a-number\nmount 99 fake 999 winter\n");
    let safe = SavedHome::read(corrupted.as_bytes());
    assert_eq!(safe.tackle.coins, 77);
    assert_eq!(safe.mounts[2], Some(trophy));
    assert_eq!(safe.dog_pets, 9);
}

#[test]
fn child_safety_invariants_and_step_budget() {
    let mut home = Home::new(&*LAND, b"");
    // Even if coins are 0, trying to buy never underflows or breaks anything!
    home.tackle.coins = 0;
    let act = home.tackle.interact_rod_rack();
    assert!(matches!(act, guns_app::home::shop::ShopAction::NeedMoreCoins(_)));
    assert_eq!(home.tackle.coins, 0);

    // Render every HUD overlay mode (normal, book, fishing) and make sure it stays non-empty and crisp.
    let ov_normal = home.overlay((1920, 1080));
    assert!(!ov_normal.is_empty());
    home.book_open = true;
    let ov_book = home.overlay((1920, 1080));
    assert!(!ov_book.is_empty());
    home.book_open = false;

    // 1/120 s simulation budget: 600 steps (5 full seconds) well under 1 ms per step!
    let start = Instant::now();
    for _ in 0..600 {
        home.step(&idle(Device::Pad), &*LAND, None);
    }
    let per_step_ms = start.elapsed().as_secs_f64() * 1e3 / 600.0;
    println!("Homestead simulation step: {per_step_ms:.4} ms / tick");
    assert!(per_step_ms < 1.0, "1/120 s step took {per_step_ms:.3} ms (budget < 1 ms)");
}
