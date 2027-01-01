//! The C interface between the Swift apps and the game. See `include/guns.h`, which is the authority.

pub mod abi;
pub mod glass;
mod logging;
mod sound;
mod surface;

use glass::Phone;
use guns_app::guns_audio::{Bank, Board};
use guns_app::{App, Assets, Outcome, Screen, Traveller};
use guns_render::Quality;
use std::sync::Arc;

pub struct Engine {
    marines_trial: Option<u32>,
    drive_trial: Option<guns_app::wheels::guest::DriveTrial>,
    rally_trial: Option<Box<guns_app::rally::guest::Trial>>,
    app: App,
    screen: Screen,
    traveller: Traveller,
    /// The phone it is on, if it is on one.
    phone: Phone,
    /// Settings to keep, from the last change until the app asks for them.
    saved: String,
    /// A photograph on its way to wherever the app keeps them.
    picture: Option<Vec<u8>>,
    /// What there is to hear, for the audio thread.
    board: Arc<Board>,
    bank: Arc<Bank>,
}

/// # Safety
/// `config` must point to a valid `Config` whose `layer` is a live `CAMetalLayer` and whose `saved` is
/// null or holds `saved_len` bytes, and whose `assets` is null or ends in a zero.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn guns_create(config: *const abi::Config) -> *mut Engine {
    // SAFETY: promised by the caller.
    let Some(config) = (unsafe { config.as_ref() }) else { return std::ptr::null_mut() };
    logging::install(config.log);
    if config.version != abi::VERSION {
        log::error!("the app speaks version {}, the game speaks {}", config.version, abi::VERSION);
        return std::ptr::null_mut();
    }
    // SAFETY: promised by the caller.
    match unsafe { create(config) } {
        Ok(engine) => Box::into_raw(Box::new(engine)),
        Err(why) => {
            log::error!("could not start: {why}");
            std::ptr::null_mut()
        }
    }
}

/// # Safety
/// As [`guns_create`].
unsafe fn create(config: &abi::Config) -> Result<Engine, String> {
    // SAFETY: promised by the caller.
    let (instance, surface) = unsafe { surface::for_layer(config.layer) }?;
    let phone = config.flags & abi::start::PHONE != 0;
    let mac = config.flags & abi::start::MAC != 0;
    let ultra = cfg!(target_os = "macos") && mac && !phone && std::env::args_os().any(|a| a == "--ultra");
    let quality = if phone { Quality::PHONE } else if ultra { Quality::ULTRA } else if mac { Quality::MAC } else { Quality::TV };
    let metalfx = !ultra && config.flags & abi::start::METALFX != 0;
    let size = (config.width, config.height);
    if !phone {
        // Overlap the first lattice build with Metal setup. A failed spawn falls back to normal lazy creation.
        static WARM: std::sync::Once = std::sync::Once::new();
        WARM.call_once(|| {
            let _ = std::thread::Builder::new().name("mine-terrain".into()).spawn(|| {
                drop(guns_app::mine::rock::Rock::new(1));
            });
        });
    }
    let mut screen = pollster::block_on(Screen::open(&instance, surface, size, quality, metalfx)).map_err(|e| e.to_string())?;
    if mac && !phone {
        log::info!("Mac rendering: {} scene {:?}", if ultra { "Ultra" } else { "standard" }, screen.renderer().scene_size());
    }
    let saved = if config.saved.is_null() {
        &[]
    } else {
        // SAFETY: promised by the caller.
        unsafe { std::slice::from_raw_parts(config.saved, config.saved_len as usize) }
    };
    if config.assets.is_null() {
        return Err("the app did not say where its files are".into());
    }
    // SAFETY: promised by the caller.
    let folder = unsafe { std::ffi::CStr::from_ptr(config.assets) }.to_str().map_err(|e| e.to_string())?;
    let bank = open_sounds(folder);
    let demo = config.flags & abi::start::DEMO != 0;
    let tv = config.flags & (abi::start::MAC | abi::start::PHONE) == 0;
    let pictures = (config.flags / abi::start::HANGAR) & 7;
    let pacific = config.flags & abi::start::PACIFIC != 0;
    if pacific && (phone || demo || pictures != 0 || config.flags & abi::start::SPACE != 0) {
        return Err("Pacific Free Drive requires an ordinary Mac or TV launch".into());
    }
    let base = !pacific && tv && saved.is_empty() && !demo && pictures == 0 && config.flags & abi::start::SPACE == 0;
    // Load Alaska once. A new TV has no saved map and would otherwise load the canyon first.
    let assets = if pacific {
        let folder = std::path::Path::new(folder);
        let resources = folder.parent().ok_or("missing game resources")?;
        Assets::pacific(folder, &resources.join("Pacific"))?
    } else if base {
        Assets::read_with(folder.as_ref(), &guns_render::guns_world::maps::ALASKA)?
    } else {
        Assets::read_for(folder.as_ref(), if demo { &[] } else { saved })?
    };
    let ground = screen.load(&assets)?;
    screen.read_later(folder.as_ref());
    let mut app = App::new(Box::new(ground), saved, demo);
    app.set_machine(&screen.machine());
    // A phone is looked at from near, like the page, and not from across a room.
    app.set_far(tv);
    if config.flags & abi::start::PICTURES != 0 {
        app.offer_saving();
    }
    if let Some(days) = guns_app::inbox::mail::folder(&std::path::Path::new(folder).join("inbox")) {
        app.give_mail(&days);
    }
    if base && config.flags & abi::start::CHECKS != 0 {
        app.open_base();
    } else if !pacific {
        app.open_front();
    }
    app.bring_to_life(&screen.renderer().land);
    screen.rehearse(&mut app);
    if pictures > 0 {
        app.time_shootout(pictures as usize);
    } else if config.flags & abi::start::SPACE != 0 {
        let panes = std::env::var("GUNS_SPACE_PANES").ok().and_then(|v| v.parse::<usize>().ok()).unwrap_or(1);
        if panes >= 2 {
            app.time_space_coop();
        } else {
            app.time_space();
        }
    }
    let mut hands = Phone::default();
    if phone {
        hands.is_a_phone();
    }
    let rally_trial = (base && config.flags & abi::start::RALLY != 0).then(Box::default);
    use guns_app::wheels::guest::DriveTrial;
    let drive_trial = if !base || rally_trial.is_some() { None }
        else if config.flags & abi::start::PASS != 0 { Some(DriveTrial::new(true)) }
        else if config.flags & abi::start::CITY != 0 { Some(DriveTrial::city()) }
        else if config.flags & abi::start::WOODS != 0 { Some(DriveTrial::new(false)) }
        else { None };
    let marines_trial = (base && config.flags & abi::start::MARINES != 0).then_some(0);
    Ok(Engine { marines_trial, drive_trial, rally_trial, app, screen, traveller: Traveller::new(folder.as_ref()), phone: hands, saved: String::new(), picture: None, board: Arc::default(), bank })
}

/// The real recordings, opened behind the first pictures. Without them there is still what is made on the spot.
fn open_sounds(folder: &str) -> Arc<Bank> {
    let bank = Arc::<Bank>::default();
    let (filling, folder) = (bank.clone(), std::path::Path::new(folder).join("sound"));
    std::thread::spawn(move || {
        for pack in ["flight.gsn", "helo.gsn", "ground.gsn", "anthem.gsn"] {
            let opened = std::fs::read(folder.join(pack)).map_err(|e| e.to_string()).and_then(|bytes| filling.open(&bytes));
            match opened {
                Ok(()) => log::info!("sound: {pack} is open"),
                Err(why) => log::error!("sound: {pack}: {why}"),
            }
        }
    });
    bank
}

/// # Safety
/// `engine` must come from [`guns_create`] and not be used again.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn guns_destroy(engine: *mut Engine) {
    if !engine.is_null() {
        // SAFETY: it was made by `Box::into_raw`, and the caller gives it up.
        drop(unsafe { Box::from_raw(engine) });
    }
}

/// # Safety
/// `engine` must be live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn guns_display_period(engine: *mut Engine, seconds: f64) {
    // SAFETY: promised by the caller.
    if let Some(engine) = unsafe { engine.as_mut() } {
        engine.screen.display_period(seconds);
    }
}

/// # Safety
/// `engine` must be live and exclusively accessible.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn guns_thermal_pressure(engine: *mut Engine, hot: u32) {
    // SAFETY: promised by the caller.
    if let Some(engine) = unsafe { engine.as_mut() } {
        engine.screen.thermal_pressure(hot != 0);
    }
}

/// # Safety
/// `engine` must be live, and `frame` and `feedback` must point to valid structs.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn guns_frame(engine: *mut Engine, frame: *const abi::Frame, feedback: *mut abi::Feedback) -> i32 {
    // SAFETY: promised by the caller.
    let (Some(engine), Some(frame), Some(feedback)) = (unsafe { (engine.as_mut(), frame.as_ref(), feedback.as_mut()) }) else {
        return -1;
    };
    let controllers = &frame.held[..(frame.count as usize).min(frame.held.len())];
    engine.traveller.go_on(&mut engine.app, engine.screen.renderer());
    let pads;
    let controllers = if let Some(step) = &mut engine.marines_trial && let Some(w) = engine.app.driving() {
        pads = w.landing_pads(*step);
        *step = step.saturating_add(1);
        &pads[..]
    } else if let Some(trial) = &mut engine.rally_trial {
        pads = trial.pads(&mut engine.app);
        &pads[..]
    } else if let Some(trial) = &mut engine.drive_trial {
        pads = trial.pads(&mut engine.app,frame.shown_at);
        &pads[..]
    } else { controllers };
    let (held, ids) = engine.phone.held(&mut engine.app, controllers);
    // Phone input can reorder controllers and assign the glass's ID to a pad.
    if frame.reconnected != 0 {
        for (i, controller) in controllers.iter().enumerate() {
            if frame.reconnected & (1 << i) != 0
                && let Some(index) = ids[..held.len()].iter().position(|&id| id == controller.id)
            {
                engine.app.controller_returned(held[index].id);
            }
        }
    }
    let (outcome, wanted) = engine.screen.show(&mut engine.app, frame.shown_at, (frame.width, frame.height), &held);
    engine.board.write(&engine.app.heard());
    let mut flags = 0;
    if let Some(saved) = engine.app.unsaved() {
        engine.saved = saved;
        flags |= abi::feedback::SAVE;
    }
    if let Some(picture) = engine.screen.take_saved() {
        engine.picture = Some(picture);
        flags |= abi::feedback::PICTURE;
    }
    for (on, flag) in [
        (wanted.system_back, abi::feedback::SYSTEM_BACK),
        (wanted.keep_awake, abi::feedback::KEEP_AWAKE),
        (wanted.timing, abi::feedback::TIMING),
        (wanted.quiet, abi::feedback::QUIET),
    ] {
        flags |= if on { flag } else { 0 };
    }
    *feedback = abi::Feedback { flags, buttons: engine.app.buttons() as u32, ..Default::default() };
    for (i, held) in held.iter().enumerate() {
        feedback.ids[i] = ids[i];
        let Some(place) = engine.app.place_of(held.id) else { continue };
        let [rumble_low, rumble_high] = if place == 0 { wanted.rumble } else { wanted.others[place - 1] };
        feedback.hands[i] = abi::Hand { player: place as u32 + 1, rumble_low, rumble_high };
    }
    match outcome {
        Outcome::Shown => 1,
        Outcome::Skipped => 0,
        Outcome::Lost => -1,
    }
}

/// # Safety
/// `engine` must be live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn guns_suspend(engine: *mut Engine) {
    // SAFETY: promised by the caller.
    if let Some(engine) = unsafe { engine.as_mut() } {
        engine.phone.let_go();
        engine.app.suspend();
        engine.board.write(&engine.app.heard());
        engine.screen.redraw(&mut engine.app);
        engine.screen.finish();
        log::info!("suspended");
    }
}

/// # Safety
/// `engine` must be live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn guns_map_click(engine: *mut Engine, x: f32, y: f32) -> u32 {
    // SAFETY: promised by the caller.
    u32::from(unsafe { engine.as_mut() }.is_some_and(|e| e.app.map_click(x,y)))
}

/// # Safety
/// `engine` must be live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn guns_head_pose(engine: *mut Engine, right: f64, up: f64, reset: u32) {
    // SAFETY: promised by the caller.
    if let Some(engine) = unsafe { engine.as_mut() } {
        engine.app.head_pose(right, up, reset != 0);
    }
}

/// # Safety
/// `engine` must be live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn guns_glass(engine: *mut Engine, wide: f32, tall: f32, left: f32, top: f32, right: f32, bottom: f32) {
    // SAFETY: promised by the caller.
    let Some(engine) = (unsafe { engine.as_mut() }) else { return };
    let edges = [left, top, right, bottom];
    if [wide, tall].iter().chain(edges.iter()).all(|v| v.is_finite()) && wide > 0.0 && tall > 0.0 {
        engine.phone.lay(glass::Sheet { wide, tall, edges });
    } else {
        log::error!("the glass of the phone makes no sense: {wide} by {tall}, edges {edges:?}");
    }
}

/// # Safety
/// `engine` must be live, and `touches` must hold `count` of them.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn guns_touch(engine: *mut Engine, touches: *const abi::Touch, count: u32) {
    // SAFETY: promised by the caller.
    let (Some(engine), Some(said)) = (unsafe { (engine.as_mut(), touches.as_ref()) }) else { return };
    // SAFETY: promised by the caller.
    for said in unsafe { std::slice::from_raw_parts(said, count as usize) }.iter().filter_map(glass::Touch::read) {
        engine.phone.touch(&mut engine.app, said);
    }
}

/// # Safety
/// `engine` must be live, and `controls` must point to a struct.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn guns_controls(engine: *const Engine, controls: *mut abi::Controls) -> u32 {
    // SAFETY: promised by the caller.
    let (Some(engine), Some(out)) = (unsafe { (engine.as_ref(), controls.as_mut()) }) else { return abi::buttons::NONE };
    let said = engine.phone.layout(&engine.app);
    *out = said.said();
    said.buttons as u32
}

/// # Safety
/// `engine` must be live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn guns_can_tilt(engine: *mut Engine) {
    // SAFETY: promised by the caller.
    if let Some(engine) = unsafe { engine.as_mut() } {
        engine.app.can_tilt();
    }
}

/// # Safety
/// `engine` must be live, and `axes` must point to a struct.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn guns_feel(engine: *mut Engine, time: f64, axes: *const abi::Axes, turned: f64) {
    // SAFETY: promised by the caller.
    let (Some(engine), Some(axes)) = (unsafe { (engine.as_mut(), axes.as_ref()) }) else { return };
    let finite = axes.right.iter().chain(axes.top.iter()).chain(axes.out.iter()).all(|v| v.is_finite());
    if finite && time.is_finite() && turned.is_finite() {
        engine.phone.feel(&mut engine.app, time, axes, turned);
    }
}

/// # Safety
/// `engine` must be live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn guns_stop_feeling(engine: *mut Engine) {
    // SAFETY: promised by the caller.
    if let Some(engine) = unsafe { engine.as_mut() } {
        engine.app.stop_feeling();
    }
}

/// # Safety
/// `engine` must be live and `bytes` must have room for `capacity`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn guns_saved(engine: *const Engine, bytes: *mut u8, capacity: u32) -> u32 {
    // SAFETY: promised by the caller.
    let Some(engine) = (unsafe { engine.as_ref() }) else { return 0 };
    let saved = engine.saved.as_bytes();
    if bytes.is_null() || saved.len() > capacity as usize {
        return 0;
    }
    // SAFETY: there is room, checked above, and a fresh buffer cannot overlap our own.
    unsafe { std::ptr::copy_nonoverlapping(saved.as_ptr(), bytes, saved.len()) };
    saved.len() as u32
}

/// # Safety
/// `engine` must be live and `bytes` must point to a pointer. What it is given is good until the next call
/// about this engine.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn guns_picture(engine: *const Engine, bytes: *mut *const u8) -> u32 {
    // SAFETY: promised by the caller.
    let (Some(engine), Some(bytes)) = (unsafe { (engine.as_ref(), bytes.as_mut()) }) else { return 0 };
    let Some(picture) = &engine.picture else { return 0 };
    *bytes = picture.as_ptr();
    picture.len() as u32
}

/// # Safety
/// `engine` must be live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn guns_picture_kept(engine: *mut Engine, kept: u32) {
    // SAFETY: promised by the caller.
    if let Some(engine) = unsafe { engine.as_mut() } {
        engine.picture = None;
        engine.app.picture_saved(kept != 0);
    }
}

#[cfg(all(target_os = "tvos", target_abi = "sim"))]
mod couch_check {
    use super::Engine;
    use guns_app::{Go, Page};

    #[repr(C)]
    #[derive(Default)]
    pub struct State {
        panes: u32,
        walking: u32,
        invitation: u32,
        race: u32,
        tow: u32,
        end_selected: u32,
        positions: [f64; 6],
        planner_open: u32,
        snow_gear: [u32; 2],
        helmet_seats: u32,
        downhill: [f64; 2],
        canopy: [f64; 2],
        local_mine: u32,
        jet: u32,
        second_cabin: u32,
        kart_seats: u32,
        first_cabin: u32,
        rally_seats: u32,
        tourer_seats: u32,
        pod_controls: u32,
        kart_times: [u32; 2],
        route_metres: [f64; 2],
        truck_seats: u32,
        ramp_crew: u32,
        ramp_cleared: u32,
        ramp_moving: u32,
        gold_run: u32,
        gold_holds: [u32; 2],
        gold_bank: u32,
        gold_range: f64,
        kart_stars: u32,
        lunar_phase: u32,
        lunar_cores: [u32;2],
        lunar_altitude: f64,
        tank_wave: u32,
        gunner_recoil: u32,
    }

    /// # Safety
    /// The simulator reads a live engine on its game thread into writable storage.
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn guns_couch_state(engine: *const Engine, state: *mut State) {
        // SAFETY: both pointers are supplied by the main-thread simulator adapter.
        let (Some(engine), Some(state)) = (unsafe { (engine.as_ref(), state.as_mut()) }) else { return };
        let app = &engine.app;
        *state = State {
            route_metres: [-1.; 2],
            panes: app.panes() as u32,
            race: app.race().is_some() as u32,
            tow: app.towing().is_some() as u32,
            ramp_cleared: app.backing().is_some_and(|b| b.cleared) as u32,
            ramp_moving: app.backing().is_some_and(|b| !b.body.stopped()) as u32,
            ramp_crew: match app.backing() {
                Some(b) if b.many() == 2 && b.stage == guns_app::back::Stage::Choosing => 1,
                Some(b) if b.stage == guns_app::back::Stage::Backing && b.pilot == Some(0) && b.master == Some(1) => 2,
                _ => 0,
            },
            end_selected: (app.page() == Page::Paused && app.told().iter().any(|t| t.lit && t.name == "end")) as u32,
            ..Default::default()
        };
        if let Some(moon) = app.moon() {
            state.lunar_phase=if moon.on_surface() {2} else {1};
            state.lunar_cores=moon.cargo().map(|v|v.map_or(0,|id|id as u32+1));
            state.lunar_altitude=moon.altitude();
            for (xyz,p) in state.positions.chunks_exact_mut(3).zip(moon.positions()) {
                xyz.copy_from_slice(&[p.x,p.y,p.z]);
            }
        }
        if let Some(space) = app.space() {
            if space.is_gold_run() {
                state.gold_run = 1;
                state.gold_holds = [0,1].map(|i| space.pods[i].cargo_ore);
                state.gold_bank = space.banked_ore;
                state.gold_range = (space.pods[0].ship.pos - space.objective_for(0).0).length();
            }
            state.local_mine = (space.is_coop() && app.link_id() == 0 && space.pods.iter().all(|p| p.human)) as u32;
            for (i, pod) in space.pods.iter().take(2).enumerate() {
                if pod.fire_held || pod.hands.wish.right.abs() > 0.5 {
                    state.pod_controls |= 1 << i;
                }
            }
            for (xyz, pod) in state.positions.chunks_exact_mut(3).zip(&space.pods) {
                let p = pod.ship.pos;
                xyz.copy_from_slice(&[p.x, p.y, p.z]);
            }
        }
        if let Some(w) = app.driving() {
            use guns_app::wheels::Which;
            let seats = |which| u32::from(w.which == which && !w.is_walking())
                | (u32::from(w.companion().is_some_and(|c| c.which == which && c.person().is_none())) << 1);
            if let Some(wave) = w.landing_stage() {
                state.tank_wave = wave as u32 + 1;
                // Hull hits alone cannot reach the gunner's high-frequency shot pulse.
                state.gunner_recoil = u32::from(w.rumble_for(1)[1] > 0.25);
            }
            state.kart_seats = seats(Which::Kart);
            state.tourer_seats = seats(Which::Tourer);
            state.route_metres = w.road_distances().map(|d| d.unwrap_or(-1.));
            state.kart_times = w.sprint_times().map(Option::unwrap_or_default);
            state.kart_stars = w.kart_stars();
            state.rally_seats = seats(Which::Rally);
            state.truck_seats = seats(Which::Truck);
            state.first_cabin = u32::from(!w.is_walking() && w.inside);
            state.second_cabin = w.companion().is_some_and(|c| c.person().is_none() && c.inside) as u32;
            state.planner_open = (w.explore.map_view == guns_app::wheels::explore::MapView::Full) as u32;
            if let Some(progress) = w.resort_progress() {
                state.snow_gear = progress.map(|p| p.0);
                state.downhill = progress.map(|p| p.1);
                state.canopy = progress.map(|p| p.3);
                state.helmet_seats = u32::from(progress[0].2) | (u32::from(progress[1].2) << 1);
            }
            state.walking = u32::from(w.is_walking()) | (u32::from(w.companion().is_some_and(|c| c.person().is_some())) << 1);
            state.invitation = match w.invitation() {
                Some((1, Go::AirRace)) => 1,
                Some((0, Go::Tow)) => 2,
                Some((1, Go::Drive)) => 3,
                Some((1, Go::SpaceCoop)) => 4,
                Some((1, Go::Alyeska)) => 5,
                Some((0, Go::KartSprint)) => 6,
                Some((1, Go::Back)) => 7,
                Some((1, Go::GoldRun)) => 8,
                Some((0, Go::Alyeska)) => 9,
                Some((1, Go::Tow)) => 10,
                Some((0, Go::AirRace)) => 11,
                Some((0, Go::Drive)) => 12,
                Some((0, Go::SpaceCoop)) => 13,
                Some((1, Go::KartSprint)) => 14,
                Some((0, Go::Back)) => 15,
                Some((0, Go::GoldRun)) => 16,
                Some((1, Go::Lunar)) => 17,
                Some((1, Go::Mars)) => 18,
                Some((1, Go::Venus)) => 19,
                Some((1, Go::Astronaut)) => 20,
                Some((0, Go::Marines)) => 21,
                Some((1, Go::Marines)) => 22,
                // Never let an unrecognised offer pass a "no invitation" check.
                Some(_) => u32::MAX,
                None => 0,
            };
            for (xyz, p) in state.positions.chunks_exact_mut(3).zip(w.positions()) {
                xyz.copy_from_slice(&[p.x, p.y, p.z]);
            }
            for seat in 0..2 {
                if let Some(plane) = w.jet_for(seat) {
                    state.jet |= 2 >> seat;
                    let p = plane.pos;
                    state.positions[3*seat..3*seat+3].copy_from_slice(&[p.x, p.y, p.z]);
                }
            }
        }
    }
}

/// # Safety
/// A live, exclusive engine on the game thread, using a disposable profile.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn guns_link_trial(engine: *mut Engine, host: u32) -> u32 {
    unsafe { (*engine).app.link_trial(host != 0) }
}

/// # Safety
/// The caller owns the live engine on the game thread. Zero means no LAN session.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn guns_link_id(engine: *const Engine) -> u32 {
    unsafe { (*engine).app.link_id() }
}

/// # Safety
/// Same game-thread requirement as guns_frame. A null payload resets the shift, otherwise len bytes must be readable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn guns_link_receive(engine: *mut Engine, host: u32, data: *const u8, len: u32) -> u32 {
    let app = unsafe { &mut (*engine).app };
    if data.is_null() {
        app.reset_link();
        return 1;
    }
    if len > 512 { return 0; }
    u32::from(app.link_receive(host != 0, unsafe { std::slice::from_raw_parts(data, len as usize) }))
}

/// # Safety
/// The engine must be live and exclusive, and out writable for 512 bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn guns_link_packet(engine: *mut Engine, host: u32, time: f64, out: *mut u8) -> u32 {
    let packet = unsafe { (*engine).app.link_packet(host != 0, time) };
    if packet.len() > 512 { return 0; }
    unsafe { std::ptr::copy_nonoverlapping(packet.as_ptr(), out, packet.len()) };
    packet.len() as u32
}

/// Start the same helicopter outing offered from the web apron.
///
/// # Safety
/// The engine must be live and called on the game thread.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn guns_storm_wings(engine: *mut Engine) {
    if let Some(engine) = unsafe { engine.as_mut() } {
        engine.app.fly_to(guns_app::Go::Storm, &guns_core::DeviceInput::default());
    }
}
