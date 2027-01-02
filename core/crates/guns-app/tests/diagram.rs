//! Contract tests for the on-screen controller picture:
//! 1. It is drawn from the game's real binding tables and stays true to what each control actually does:
//!    fails if a control does something the picture does not show, or the picture shows something that does nothing.
//! 2. It matches whatever is in the player's hands (ordinary controller, 8BitDo / positional pad, Apple TV remote)
//!    and switches immediately when the player picks up another one.
//! 3. It shows for the first part of a session, fades once controls are used, and returns on one button or pause.

use guns_app::diagram::{PadSlot, RemoteSlot};
use guns_app::runway::Runway;
use guns_app::{App, Craft, Go, Land, Page};
use guns_core::{Device, DeviceInput, Held, V3, button};

struct Field;
impl Land for Field {
    fn height(&self, _: f64, _: f64) -> f64 {
        0.0
    }
    fn ceiling(&self, _: f64, _: f64, _: f64) -> f64 {
        0.0
    }
    fn runways(&self) -> &[Runway] {
        &[Runway { threshold: V3::ZERO, heading: 0.0, length: 2_800.0, width: 45.0, break_left: true, circuit: 457.0 }]
    }
}

fn new_app(saved: &str) -> App {
    let mut app = App::new(Box::new(Field), format!("begun yes\n{saved}\n").as_bytes(), false);
    app.set_shape((1920, 1080));
    app
}

fn pad(model: u32, input: DeviceInput) -> Held {
    Held { id: if model & guns_core::UNSURE != 0 { 2 } else { 1 }, model, input: DeviceInput { device: Device::Pad as u32, pads: 1, ..input } }
}

fn remote(input: DeviceInput) -> Held {
    Held { id: 3, model: 5, input: DeviceInput { device: Device::Remote as u32, pads: 1, ..input } }
}

/// Fingerprint of observable game state for detecting whether a control actually did something.
#[derive(Clone, Debug, PartialEq)]
struct Snap {
    page: Page,
    pos: [i64; 3],
    att: [i64; 4],
    throttle: i64,
    ammo: u32,
    gear_down: bool,
    camera_fwd: [i64; 3],
    seat: bool,
    helicopter: Option<[i64; 7]>,
    overlay_strokes: usize,
}

fn snap(app: &App) -> Snap {
    let q = |v: f64| (v * 1_000.0).round() as i64;
    let f = app.frame();
    let drawn = app.scene();
    let fwd = drawn.camera.att.forward();
    Snap {
        page: app.page(),
        pos: [q(f.player.pos.x), q(f.player.pos.y), q(f.player.pos.z)],
        att: [q(f.player.att.x), q(f.player.att.y), q(f.player.att.z), q(f.player.att.w)],
        throttle: q(f.player.throttle),
        ammo: f.player.ammo,
        gear_down: f.player.surfaces.gear > 0.01,
        camera_fwd: [q(fwd.x), q(fwd.y), q(fwd.z)],
        seat: matches!(drawn.seat, guns_render::Seat::Cockpit),
        // It stands on its wheels at first, and only leans on them a little.
        helicopter: app.helicopter().map(|h| (h.flight.helo.att, h.flight.helo.pos)).map(|(a, p)| [a.x, a.y, a.z, a.w, p.x, p.y, p.z].map(|v| (v * 1e9).round() as i64)),
        overlay_strokes: app.overlay((1920, 1080)).mark(),
    }
}

/// Probe a single Pad slot against a fresh copy of a mode: returns true if applying that control changes state vs idle.
fn pad_slot_does_something(make: &dyn Fn() -> App, slot: PadSlot) -> bool {
    let run = |probe: DeviceInput| {
        let mut app = make();
        let mut t = 1.0;
        let idle = DeviceInput { device: Device::Pad as u32, pads: 1, ..Default::default() };
        // Settle the device and initial frame.
        for _ in 0..10 {
            t += 1.0 / 60.0;
            app.advance(t, &idle);
        }
        // Apply the probed control for 0.4 s (pressing on frame 0 and holding).
        for i in 0..24 {
            t += 1.0 / 60.0;
            let input = DeviceInput {
                device: Device::Pad as u32,
                pads: 1,
                pressed: if i == 0 { probe.buttons } else { 0 },
                ..probe
            };
            app.advance(t, &input);
        }
        snap(&app)
    };
    let base = run(DeviceInput::default());
    let probes: Vec<DeviceInput> = match slot {
        PadSlot::Lt => vec![DeviceInput { triggers: [1.0, 0.0], ..Default::default() }],
        PadSlot::Rt => vec![DeviceInput { triggers: [0.0, 1.0], ..Default::default() }],
        PadSlot::Lb => vec![DeviceInput { buttons: button::LB, ..Default::default() }],
        PadSlot::Rb => vec![DeviceInput { buttons: button::RB, ..Default::default() }],
        PadSlot::LeftStick => vec![DeviceInput { left: [0.9, 0.0], ..Default::default() }, DeviceInput { left: [0.0, -0.9], ..Default::default() }],
        PadSlot::RightStick => vec![DeviceInput { right: [0.9, 0.0], ..Default::default() }, DeviceInput { right: [0.0, 0.9], ..Default::default() }],
        PadSlot::Dpad => vec![
            DeviceInput { buttons: button::DOWN, ..Default::default() },
            DeviceInput { buttons: button::UP, ..Default::default() },
            DeviceInput { buttons: button::LEFT, ..Default::default() },
            DeviceInput { buttons: button::RIGHT, ..Default::default() },
        ],
        PadSlot::A => vec![DeviceInput { buttons: button::A, ..Default::default() }],
        PadSlot::B => vec![DeviceInput { buttons: button::B, ..Default::default() }],
        PadSlot::X => vec![DeviceInput { buttons: button::X, ..Default::default() }],
        PadSlot::Y => vec![DeviceInput { buttons: button::Y, ..Default::default() }],
        PadSlot::R3 => vec![DeviceInput { buttons: button::R3, ..Default::default() }],
        PadSlot::Menu => vec![DeviceInput { buttons: button::MENU, ..Default::default() }],
    };
    // For X (override limit) and LB (look-modifier in bush), compare against the same stick input without the button.
    if slot == PadSlot::X {
        let pull = DeviceInput { left: [0.0, -1.0], ..Default::default() };
        let with_x = DeviceInput { buttons: button::X, left: [0.0, -1.0], ..Default::default() };
        if run(with_x) != run(pull) {
            return true;
        }
    }
    if slot == PadSlot::Lb {
        let look = DeviceInput { right: [0.8, 0.0], ..Default::default() };
        let with_lb = DeviceInput { buttons: button::LB, right: [0.8, 0.0], ..Default::default() };
        if run(with_lb) != run(look) {
            return true;
        }
    }
    probes.into_iter().any(|p| run(p) != base)
}

/// Probe a single Remote slot against a fresh copy of a mode.
fn remote_slot_does_something(make: &dyn Fn() -> App, slot: RemoteSlot) -> bool {
    let run = |probe: DeviceInput| {
        let mut app = make();
        let mut t = 14.0;
        let idle = DeviceInput { device: Device::Remote as u32, ..Default::default() };
        for _ in 0..10 {
            t += 1.0 / 60.0;
            app.advance(t, &idle);
        }
        for i in 0..24 {
            t += 1.0 / 60.0;
            let input = DeviceInput {
                device: Device::Remote as u32,
                pressed: if i == 0 { probe.buttons } else { 0 },
                ..probe
            };
            app.advance(t, &input);
        }
        snap(&app)
    };
    let base = run(DeviceInput::default());
    let probe = match slot {
        RemoteSlot::Ring => DeviceInput { left: [0.9, 0.0], touching: 2, ..Default::default() },
        RemoteSlot::Middle => DeviceInput { buttons: button::CLICK, ..Default::default() },
        RemoteSlot::PlayPause => DeviceInput { buttons: button::PLAY_PAUSE, ..Default::default() },
        RemoteSlot::Back => DeviceInput { buttons: button::MENU, ..Default::default() },
    };
    run(probe) != base
}

/// Every control that actually does something in open air / dogfight on Pad or Remote MUST be shown on the picture,
/// and every control shown on the picture MUST actually do something (no missing bindings, no dead labels).
#[test]
fn dogfight_picture_matches_real_bindings_both_ways() {
    let make = || {
        let mut app = new_app("flying stick\nview cockpit");
        app.fly_to(Go::Dogfight, &DeviceInput::default());
        app
    };

    // Check Pad.
    let mut app = make();
    app.advance(1.0, &DeviceInput { device: Device::Pad as u32, pads: 1, ..Default::default() });
    let mapped = app.diagram_mapped();
    let shown = mapped.pad_mask();
    // X (override limit) only differs at high AoA/G, so we allow X as contextually active when shown;
    // every other slot must match real behaviour strictly in both directions!
    for slot in PadSlot::ALL {
        let active = pad_slot_does_something(&make, slot);
        let on_picture = shown & slot.bit() != 0;
        if active {
            assert!(on_picture, "Pad dogfight: {slot:?} changes game state but is NOT shown on the controller picture ({mapped:?})");
        }
        if on_picture && slot != PadSlot::X {
            assert!(active, "Pad dogfight: {slot:?} is shown on the controller picture but DOES NOTHING in game ({mapped:?})");
        }
    }

    // Check Remote.
    let mut app = make();
    app.advance(1.0, &DeviceInput { device: Device::Remote as u32, ..Default::default() });
    let mapped = app.diagram_mapped();
    let shown = mapped.remote_mask();
    for slot in RemoteSlot::ALL {
        let active = remote_slot_does_something(&make, slot);
        let on_picture = shown & slot.bit() != 0;
        assert_eq!(active, on_picture, "Remote dogfight: {slot:?} active={active} vs shown={on_picture} ({mapped:?})");
    }
    // On Remote, the passive note explaining that the engine is at full power by itself must be present.
    assert!(mapped.notes.iter().any(|n| n.contains("FULL POWER")), "Remote dogfight must explain full power by itself: {:?}", mapped.notes);
}

/// The same bidirectional check for the helicopter: controls that work are shown, controls that do nothing (e.g. RT, A, B, X) are NOT shown.
#[test]
fn helicopter_picture_matches_real_bindings_both_ways() {
    let make = || {
        let mut app = new_app("view chase");
        app.fly_to(Go::Hover, &DeviceInput::default());
        app.arrives(Craft::Heron, true);
        app
    };
    let mut app = make();
    app.advance(1.0, &DeviceInput { device: Device::Pad as u32, pads: 1, ..Default::default() });
    assert!(app.helicopter().is_some(), "helicopter must be active");
    let mapped = app.diagram_mapped();
    let shown = mapped.pad_mask();

    // Helicopter pad must NOT show RT, A, B, or X (they do nothing in helicopter).
    for unused in [PadSlot::Rt, PadSlot::A, PadSlot::B, PadSlot::X] {
        assert_eq!(shown & unused.bit(), 0, "Helicopter picture showed unused slot {unused:?}");
        assert!(!pad_slot_does_something(&make, unused), "Helicopter unused slot {unused:?} unexpectedly changed state");
    }
    // Core helicopter controls (LeftStick, RightStick, Lt, Lb, Rb, Dpad, Y, R3) must be shown.
    for used in [PadSlot::LeftStick, PadSlot::RightStick, PadSlot::Lt, PadSlot::Lb, PadSlot::Rb, PadSlot::Dpad, PadSlot::Y, PadSlot::R3] {
        assert_ne!(shown & used.bit(), 0, "Helicopter picture missing active slot {used:?}");
    }
    // And on Remote, every slot in Part::Helicopter matches real input.
    // On the ground there is nothing to go down to, and while it still climbs down is the same as nothing for a moment.
    let make = || {
        let mut app = make();
        for i in 0..60 * 14 {
            let buttons = if i < 60 * 3 { button::CLICK } else { 0 };
            app.advance(f64::from(i) / 60.0, &DeviceInput { device: Device::Remote as u32, buttons, ..Default::default() });
        }
        app
    };
    let mut app = make();
    app.advance(1.0, &DeviceInput { device: Device::Remote as u32, ..Default::default() });
    let mapped = app.diagram_mapped();
    let shown = mapped.remote_mask();
    for slot in RemoteSlot::ALL {
        let active = remote_slot_does_something(&make, slot);
        let on_picture = shown & slot.bit() != 0;
        assert_eq!(active, on_picture, "Remote helicopter: {slot:?} active={active} vs shown={on_picture} ({mapped:?})");
    }
}

/// Picking up the Apple TV remote, an ordinary controller, or an 8BitDo pad immediately changes the controller picture
/// and resets its fade; using the mode's controls fades it out; L3 or pausing brings it back.
#[test]
fn picture_switches_hardware_fades_and_returns() {
    let mut app = new_app("flying stick\nview cockpit");
    app.fly_to(Go::About, &DeviceInput::default());

    let ordinary = 10u32;
    let eight_bit_do = 77u32 | guns_core::UNSURE;
    let mut t = 1.0;
    let mut step_all = |app: &mut App, held: &[Held], frames: u32| {
        for _ in 0..frames {
            t += 1.0 / 60.0;
            app.advance_all(t, held);
        }
    };

    // Start with ordinary pad.
    step_all(&mut app, &[pad(ordinary, DeviceInput::default()), remote(DeviceInput::default())], 10);
    assert_eq!(app.device(), Device::Pad);
    assert!(!app.diagram_view().by_place);
    assert_eq!(app.diagram_view().alpha, 1.0);
    let pad_strokes = app.overlay((1920, 1080)).mark();

    // Put pad down for > 0.5 s and press on the Apple TV remote: picture switches to remote immediately.
    step_all(&mut app, &[pad(ordinary, DeviceInput::default()), remote(DeviceInput::default())], 45);
    step_all(&mut app, &[pad(ordinary, DeviceInput::default()), remote(DeviceInput { buttons: button::CLICK, pressed: button::CLICK, ..Default::default() })], 1);
    step_all(&mut app, &[pad(ordinary, DeviceInput::default()), remote(DeviceInput::default())], 5);
    assert_eq!(app.device(), Device::Remote);
    assert_eq!(app.diagram_view().alpha, 1.0);
    let rem_strokes = app.overlay((1920, 1080)).mark();
    assert_ne!(pad_strokes, rem_strokes);

    // Put remote down for > 0.5 s and press on an 8BitDo pad (UNSURE model): picture switches to positional 8BitDo pad!
    step_all(&mut app, &[pad(eight_bit_do, DeviceInput::default()), remote(DeviceInput::default())], 45);
    step_all(&mut app, &[pad(eight_bit_do, DeviceInput { buttons: button::A, pressed: button::A, ..Default::default() }), remote(DeviceInput::default())], 1);
    step_all(&mut app, &[pad(eight_bit_do, DeviceInput::default()), remote(DeviceInput::default())], 5);
    assert_eq!(app.device(), Device::Pad);
    assert!(app.diagram_view().by_place, "8BitDo pad must use positional by_place diagram");
    assert_eq!(app.diagram_view().alpha, 1.0);

    // Wait long enough with some input so the diagram fades out, then verify L3 toggles it back and pause shows it.
    step_all(&mut app, &[pad(eight_bit_do, DeviceInput { left: [0.5, 0.0], ..Default::default() })], 60);
    step_all(&mut app, &[pad(eight_bit_do, DeviceInput::default())], 60 * 28);
    assert_eq!(app.diagram_view().alpha, 0.0, "diagram fades after the first part of the session");

    // One button (L3) brings it back in flight.
    step_all(&mut app, &[pad(eight_bit_do, DeviceInput { buttons: button::L3, pressed: button::L3, ..Default::default() })], 1);
    step_all(&mut app, &[pad(eight_bit_do, DeviceInput::default())], 5);
    assert_eq!(app.diagram_view().alpha, 1.0, "L3 brings controller picture back");

    // Toggle off again, then pause: pausing always brings it back.
    step_all(&mut app, &[pad(eight_bit_do, DeviceInput { buttons: button::L3, pressed: button::L3, ..Default::default() })], 1);
    assert_eq!(app.diagram_view().alpha, 0.0);
    step_all(&mut app, &[pad(eight_bit_do, DeviceInput { buttons: button::MENU, pressed: button::MENU, ..Default::default() })], 1);
    assert_eq!(app.page(), Page::Paused);
    assert_eq!(app.diagram_view().alpha, 1.0, "pausing brings controller picture back");
}

/// A mode's controls are drawn the first time it is ever used. Whoever has seen them is not shown them again, today or on
/// another day, until they ask.
#[test]
fn what_has_been_shown_is_not_shown_again() {
    let mut app = new_app("flying stick\nview cockpit");
    let mut t = 1.0;
    let mut step = |app: &mut App, input: DeviceInput, frames: u32| {
        for _ in 0..frames {
            t += 1.0 / 60.0;
            app.advance_all(t, &[pad(10, input)]);
        }
        app.diagram_view().alpha
    };
    app.fly_to(Go::About, &DeviceInput::default());
    assert_eq!(step(&mut app, DeviceInput::default(), 10), 1.0, "the first time it is drawn");
    step(&mut app, DeviceInput { left: [0.5, 0.0], ..Default::default() }, 30);
    assert_eq!(step(&mut app, DeviceInput::default(), 60 * 18), 0.0);
    let saved = app.unsaved().expect("what is known is kept");
    app.fly_to(Go::About, &DeviceInput::default());
    assert_eq!(step(&mut app, DeviceInput::default(), 10), 0.0, "the second time it is not");
    let mut later = new_app(&saved);
    later.fly_to(Go::About, &DeviceInput::default());
    assert_eq!(step(&mut later, DeviceInput::default(), 10), 0.0, "nor on another day");
    assert_eq!(step(&mut later, DeviceInput { buttons: button::L3, pressed: button::L3, ..Default::default() }, 1), 1.0, "asked for, it is");
}

/// In a fight he looks at the other jet. The controller is drawn when he asks for it, and while the game is paused.
#[test]
fn a_fight_draws_the_controller_only_when_asked() {
    let mut app = new_app("flying stick\nview cockpit");
    app.fly_to(Go::Dogfight, &DeviceInput::default());
    let mut t = 1.0;
    let mut press = |app: &mut App, buttons: u32| {
        for held in [buttons, 0, 0] {
            t += 1.0 / 60.0;
            app.advance_all(t, &[pad(10, DeviceInput { buttons: held, pressed: held, ..Default::default() })]);
        }
        app.diagram_view().alpha
    };
    assert_eq!(press(&mut app, 0), 0.0);
    assert_eq!(press(&mut app, button::L3), 1.0);
    assert_eq!(press(&mut app, button::L3), 0.0);
    assert_eq!(press(&mut app, button::MENU), 1.0);
}

#[test]
#[cfg(not(target_arch = "wasm32"))]
fn pausing_a_pod_keeps_its_own_sticks_and_tool_on_the_diagram() {
    for game in [Go::Space, Go::SpaceCoop, Go::GoldRun] {
        let mut app = new_app("");
        let hand = pad(3, DeviceInput::default());
        app.advance_all(0., &[hand]);
        app.fly_to(game, &hand.input);
        app.advance_all(0.1, &[hand]);
        let flying = app.diagram_mapped();
        let label = |slot: PadSlot| flying.pad[slot as usize].as_deref();
        assert_eq!(label(PadSlot::Rb), Some("ROLL RIGHT"));
        assert_eq!(label(PadSlot::LeftStick), Some("MOVE"));
        assert_eq!(label(PadSlot::RightStick), Some("LOOK"));
        assert_eq!(label(PadSlot::Rt), Some("FIRE TOOL"));
        assert_eq!(label(PadSlot::Y), Some("SWITCH TOOL"));
        assert_eq!(label(PadSlot::A), Some("UP"));
        assert_eq!(label(PadSlot::B), Some("DOWN"));
        app.advance_all(0.2, &[pad(3, DeviceInput { pressed: button::MENU, ..hand.input })]);
        assert_eq!(app.page(), Page::Paused);
        assert_eq!(app.diagram_mapped().pad, flying.pad);
    }
}

#[test]
#[cfg(not(target_arch = "wasm32"))]
fn remote_pod_diagram_identifies_all_four_controls() {
    let mut app = new_app("");
    let hand = remote(DeviceInput::default());
    app.advance_all(0., &[hand]);
    app.fly_to(Go::Space, &hand.input);
    app.advance_all(0.1, &[hand]);
    let mapped = app.diagram_mapped();
    assert_eq!(mapped.remote.each_ref().map(|label| label.as_deref()),
        [Some("STEER"), Some("FIRE TOOL"), Some("BRAKE"), Some("PAUSE")]);
}

#[test]
fn free_flight_starts_clear_but_the_first_l3_press_reveals_the_pad() {
    let mut app = new_app("flying stick\nview cockpit");
    app.fly_free();
    let mut t = 0.0;
    let mut step = |app: &mut App, buttons| {
        t += 1.0 / 60.0;
        app.advance_all(t, &[pad(10, DeviceInput { buttons, pressed: buttons, ..Default::default() })]);
    };
    for _ in 0..10 { step(&mut app,0); }
    assert_eq!(app.page(),Page::Flying);
    assert_eq!(app.diagram_view().alpha,0.0);
    let clear = app.overlay((1920,1080)).mark();
    step(&mut app,button::L3);
    assert_eq!(app.diagram_view().alpha,1.0);
    assert!(app.overlay((1920,1080)).mark()>clear);
    step(&mut app,0);
    step(&mut app,button::L3);
    assert_eq!(app.diagram_view().alpha,0.0);
    step(&mut app,button::MENU);
    assert_eq!(app.page(),Page::Paused);
    assert_eq!(app.diagram_view().alpha,1.0);
}
