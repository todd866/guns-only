//! The C interface between the Swift apps and the game. See `include/guns.h`, which is the authority.

pub mod abi;
mod logging;
mod sound;
mod surface;

use guns_app::guns_audio::{Bank, Board};
use guns_app::{App, Assets, Outcome, Screen, Traveller};
use guns_render::Quality;
use std::sync::Arc;

pub struct Engine {
    app: App,
    screen: Screen,
    traveller: Traveller,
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
    let quality = if config.flags & abi::start::MAC != 0 { Quality::MAC } else { Quality::TV };
    let metalfx = config.flags & abi::start::METALFX != 0;
    let size = (config.width, config.height);
    let mut screen = pollster::block_on(Screen::open(&instance, surface, size, quality, metalfx)).map_err(|e| e.to_string())?;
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
    let ground = screen.load(&Assets::read_for(folder.as_ref(), if demo { &[] } else { saved })?)?;
    screen.read_later(folder.as_ref());
    let mut app = App::new(Box::new(ground), saved, demo);
    app.set_machine(&screen.machine());
    app.set_far(config.flags & abi::start::MAC == 0);
    if config.flags & abi::start::PICTURES != 0 {
        app.offer_saving();
    }
    if let Some(days) = guns_app::inbox::mail::folder(&std::path::Path::new(folder).join("inbox")) {
        app.give_mail(&days);
    }
    app.bring_to_life(&screen.renderer().land);
    screen.rehearse(&mut app);
    Ok(Engine { app, screen, traveller: Traveller::new(folder.as_ref()), saved: String::new(), picture: None, board: Arc::default(), bank })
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
/// `engine` must be live, and `frame` and `feedback` must point to valid structs.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn guns_frame(engine: *mut Engine, frame: *const abi::Frame, feedback: *mut abi::Feedback) -> i32 {
    // SAFETY: promised by the caller.
    let (Some(engine), Some(frame), Some(feedback)) = (unsafe { (engine.as_mut(), frame.as_ref(), feedback.as_mut()) }) else {
        return -1;
    };
    let held = &frame.held[..(frame.count as usize).min(frame.held.len())];
    engine.traveller.go_on(&mut engine.app, engine.screen.renderer());
    let (outcome, wanted) = engine.screen.show(&mut engine.app, frame.shown_at, (frame.width, frame.height), held);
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
    *feedback = abi::Feedback { flags, ..Default::default() };
    for (hand, held) in feedback.hands.iter_mut().zip(held) {
        let Some(place) = engine.app.place_of(held.id) else { continue };
        let [rumble_low, rumble_high] = if place == 0 { wanted.rumble } else { wanted.others[place - 1] };
        *hand = abi::Hand { player: place as u32 + 1, rumble_low, rumble_high };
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
        engine.app.suspend();
        engine.board.write(&engine.app.heard());
        engine.screen.redraw(&mut engine.app);
        engine.screen.finish();
        log::info!("suspended");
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
