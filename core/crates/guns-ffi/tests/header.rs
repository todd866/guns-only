//! Compiles the C header, and checks that both sides lay out every struct, number every flag and declare every function alike.

use guns::abi::{Axes, Config, Controls, Feedback, Frame, Hand, Touch, VERSION, buttons, feedback, on, start, touch};
use guns_app::Buttons;
use guns_core::{Device, DeviceInput, HANDS, Held, button, key};
use std::fmt::Write;
use std::mem::{align_of, offset_of, size_of};
use std::process::Command;

macro_rules! layout {
    ($source:ident, $expected:ident, $name:literal = $type:ty { $($field:ident),* $(,)? }) => {
        let name = $name;
        writeln!($source, "P(\"{name}\", sizeof({name})); P(\"{name} align\", _Alignof({name}));").unwrap();
        writeln!($expected, "{name} {}\n{name} align {}", size_of::<$type>(), align_of::<$type>()).unwrap();
        $(
            let field = stringify!($field);
            writeln!($source, "P(\"{name}.{field}\", offsetof({name}, {field}));").unwrap();
            writeln!($expected, "{name}.{field} {}", offset_of!($type, $field)).unwrap();
        )*
    };
}

macro_rules! values {
    ($source:ident, $expected:ident, $($name:ident = $value:expr),* $(,)?) => {
        $(
            writeln!($source, "P(\"{0}\", {0});", stringify!($name)).unwrap();
            writeln!($expected, "{} {}", stringify!($name), $value).unwrap();
        )*
    };
}

/// Every function, as the type the app sees for it: the C program holds each one in a pointer of that type, which is a
/// mistake in the header if it will not compile.
macro_rules! functions {
    ($program:ident, $($name:literal as $returns:literal $parameters:literal),* $(,)?) => {
        $(
            let line = concat!($returns, " (*const f_", $name, ")(", $parameters, ") = ", $name, "; (void)f_", $name, ";");
            writeln!($program, "{line}").unwrap();
        )*
    };
}

#[test]
fn both_sides_agree() {
    let (mut source, mut expected, mut typed) = (String::new(), String::new(), String::new());
    layout!(
        source,
        expected,
        "GunsConfig" = Config { version, flags, layer, width, height, log, saved, assets, saved_len, reserved }
    );
    layout!(source, expected, "GunsFrame" = Frame { shown_at, width, height, held, count, reconnected });
    layout!(source, expected, "GunsFeedback" = Feedback { flags, buttons, hands, ids });
    layout!(source, expected, "GunsHand" = Hand { player, rumble_low, rumble_high });
    layout!(source, expected, "GunsHeld" = Held { id, model, input });
    layout!(source, expected, "GunsInput" = DeviceInput { device, buttons, pressed, keys, keys_pressed, touching, pads });
    layout!(source, expected, "GunsTouch" = Touch { finger, phase, on, x, y, time });
    layout!(source, expected, "GunsAxes" = Axes { right, top, out });
    layout!(source, expected, "GunsControls" = Controls { buttons, reserved, title, slower, faster, view, wheels, centre, lever, track, handle });
    // The header names each axis; Rust keeps them in pairs.
    for (name, at) in [
        ("left_x", offset_of!(DeviceInput, left)),
        ("right_x", offset_of!(DeviceInput, right)),
        ("left_trigger", offset_of!(DeviceInput, triggers)),
        ("touch_x", offset_of!(DeviceInput, touch)),
    ] {
        writeln!(source, "P(\"{name}\", offsetof(GunsInput, {name}));").unwrap();
        writeln!(expected, "{name} {at}").unwrap();
    }
    values!(
        source,
        expected,
        GUNS_VERSION = VERSION,
        GUNS_HANDS = HANDS,
        GUNS_DEVICE_NONE = Device::None as u32,
        GUNS_DEVICE_PAD = Device::Pad as u32,
        GUNS_DEVICE_REMOTE = Device::Remote as u32,
        GUNS_DEVICE_KEYBOARD = Device::Keyboard as u32,
        GUNS_DEVICE_TOUCH = Device::Touch as u32,
        GUNS_BUTTON_A = button::A,
        GUNS_BUTTON_B = button::B,
        GUNS_BUTTON_X = button::X,
        GUNS_BUTTON_Y = button::Y,
        GUNS_BUTTON_LB = button::LB,
        GUNS_BUTTON_RB = button::RB,
        GUNS_BUTTON_L3 = button::L3,
        GUNS_BUTTON_R3 = button::R3,
        GUNS_BUTTON_UP = button::UP,
        GUNS_BUTTON_DOWN = button::DOWN,
        GUNS_BUTTON_LEFT = button::LEFT,
        GUNS_BUTTON_RIGHT = button::RIGHT,
        GUNS_BUTTON_MENU = button::MENU,
        GUNS_BUTTON_OPTIONS = button::OPTIONS,
        GUNS_BUTTON_CLICK = button::CLICK,
        GUNS_BUTTON_PLAY_PAUSE = button::PLAY_PAUSE,
        GUNS_MODEL_UNSURE = guns_core::UNSURE,
        GUNS_KEY_UP = key::UP,
        GUNS_KEY_DOWN = key::DOWN,
        GUNS_KEY_LEFT = key::LEFT,
        GUNS_KEY_RIGHT = key::RIGHT,
        GUNS_KEY_A = key::A,
        GUNS_KEY_D = key::D,
        GUNS_KEY_W = key::W,
        GUNS_KEY_S = key::S,
        GUNS_KEY_SPACE = key::SPACE,
        GUNS_KEY_G = key::G,
        GUNS_KEY_H = key::H,
        GUNS_KEY_R = key::R,
        GUNS_KEY_T = key::T,
        GUNS_KEY_C = key::C,
        GUNS_KEY_P = key::P,
        GUNS_KEY_I = key::I,
        GUNS_KEY_J = key::J,
        GUNS_KEY_K = key::K,
        GUNS_KEY_L = key::L,
        GUNS_KEY_ENTER = key::ENTER,
        GUNS_KEY_ESCAPE = key::ESCAPE,
        GUNS_KEY_X = key::X,
        GUNS_KEY_TAB = key::TAB,
        GUNS_KEY_SHIFT = key::SHIFT,
        GUNS_KEY_ONE = key::ONE,
        GUNS_KEY_TWO = key::TWO,
        GUNS_KEY_THREE = key::THREE,
        GUNS_KEY_B = key::B,
        GUNS_KEY_DIM = key::DIM,
        GUNS_KEY_BRIGHTEN = key::BRIGHTEN,
        GUNS_KEY_V = key::V,
        GUNS_KEY_Z = key::Z,
        GUNS_START_DEMO = start::DEMO,
        GUNS_START_MAC = start::MAC,
        GUNS_START_METALFX = start::METALFX,
        GUNS_START_PICTURES = start::PICTURES,
        GUNS_START_PHONE = start::PHONE,
        GUNS_START_HANGAR = start::HANGAR,
        GUNS_START_SPACE = start::SPACE,
        GUNS_START_RALLY = start::RALLY,
        GUNS_START_MARINES = start::MARINES,
        GUNS_START_CITY = start::CITY,
        GUNS_START_BASE = start::BASE,
        GUNS_START_PASS = start::PASS,
        GUNS_START_WOODS = start::WOODS,
        GUNS_START_PACIFIC = start::PACIFIC,
        GUNS_FEEDBACK_SYSTEM_BACK = feedback::SYSTEM_BACK,
        GUNS_FEEDBACK_KEEP_AWAKE = feedback::KEEP_AWAKE,
        GUNS_FEEDBACK_TIMING = feedback::TIMING,
        GUNS_FEEDBACK_SAVE = feedback::SAVE,
        GUNS_FEEDBACK_PICTURE = feedback::PICTURE,
        GUNS_FEEDBACK_QUIET = feedback::QUIET,
        GUNS_BUTTONS_NONE = buttons::NONE,
        GUNS_BUTTONS_SPEED = buttons::SPEED,
        GUNS_BUTTONS_POWER = buttons::POWER,
        GUNS_BUTTONS_GO_AROUND = buttons::GO_AROUND,
        GUNS_BUTTONS_HEIGHT = buttons::HEIGHT,
        GUNS_BUTTONS_LEVER = buttons::LEVER,
        GUNS_BUTTONS_TILTED = buttons::TILTED,
        GUNS_BUTTONS_TILTED_HELICOPTER = buttons::TILTED_HELICOPTER,
        GUNS_BUTTONS_FIGHT = buttons::FIGHT,
        GUNS_TOUCH_DOWN = touch::DOWN,
        GUNS_TOUCH_MOVE = touch::MOVE,
        GUNS_TOUCH_UP = touch::UP,
        GUNS_TOUCH_LOST = touch::LOST,
        GUNS_ON_PICTURE = on::PICTURE,
        GUNS_ON_FASTER = on::FASTER,
        GUNS_ON_SLOWER = on::SLOWER,
        GUNS_ON_VIEW = on::VIEW,
        GUNS_ON_WHEELS = on::WHEELS,
        GUNS_ON_CENTRE = on::CENTRE,
        GUNS_ON_LEVER = on::LEVER,
        GUNS_ON_BRAKE = on::BRAKE,
    );
    // What the app is told a phone's page has under its thumbs is the game's own number for it.
    let every = [Buttons::None, Buttons::Speed, Buttons::Power, Buttons::GoAround, Buttons::Height, Buttons::Lever, Buttons::Tilted, Buttons::TiltedHelicopter, Buttons::Fight];
    assert_eq!(every.map(|b| b as u32), [buttons::NONE, buttons::SPEED, buttons::POWER, buttons::GO_AROUND, buttons::HEIGHT, buttons::LEVER, buttons::TILTED, buttons::TILTED_HELICOPTER, buttons::FIGHT]);

    functions!(
        typed,
        "guns_create" as "GunsEngine *" "const GunsConfig *",
        "guns_destroy" as "void" "GunsEngine *",
        "guns_link_trial" as "uint32_t" "GunsEngine *, uint32_t",
        "guns_link_id" as "uint32_t" "const GunsEngine *",
        "guns_link_receive" as "uint32_t" "GunsEngine *, uint32_t, const uint8_t *, uint32_t",
        "guns_link_packet" as "uint32_t" "GunsEngine *, uint32_t, double, uint8_t *",
        "guns_frame" as "int32_t" "GunsEngine *, const GunsFrame *, GunsFeedback *",
        "guns_couch_state" as "void" "const GunsEngine *, GunsCouchState *",
        "guns_thermal_pressure" as "void" "GunsEngine *, uint32_t",
        "guns_display_period" as "void" "GunsEngine *, double",
        "guns_suspend" as "void" "GunsEngine *",
        "guns_map_click" as "uint32_t" "GunsEngine *, float, float",
        "guns_head_pose" as "void" "GunsEngine *, double, double, uint32_t",
        "guns_storm_wings" as "void" "GunsEngine *",
        "guns_saved" as "uint32_t" "const GunsEngine *, uint8_t *, uint32_t",
        "guns_picture" as "uint32_t" "const GunsEngine *, const uint8_t **",
        "guns_picture_kept" as "void" "GunsEngine *, uint32_t",
        "guns_glass" as "void" "GunsEngine *, float, float, float, float, float, float",
        "guns_touch" as "void" "GunsEngine *, const GunsTouch *, uint32_t",
        "guns_controls" as "uint32_t" "const GunsEngine *, GunsControls *",
        "guns_can_tilt" as "void" "GunsEngine *",
        "guns_feel" as "void" "GunsEngine *, double, const GunsAxes *, double",
        "guns_stop_feeling" as "void" "GunsEngine *",
        "guns_sound_create" as "GunsSound *" "const GunsEngine *, double",
        "guns_sound_render" as "void" "GunsSound *, float *, float *, uint32_t",
        "guns_sound_destroy" as "void" "GunsSound *",
    );

    // A flag or a function added to the header and not here would slip through, so count them.
    let header = include_str!("../include/guns.h");
    let defined = header.lines().filter(|l| l.starts_with("#define GUNS_") && l.split(' ').count() > 2).count();
    assert_eq!(defined, expected.lines().filter(|l| l.starts_with("GUNS_")).count());
    let declared = header
        .lines()
        .filter(|l| ["GunsEngine *", "GunsSound *", "void ", "int32_t ", "uint32_t "].iter().any(|t| l.strip_prefix(t).is_some_and(|r| r.starts_with("guns_"))))
        .count();
    assert_eq!(declared, typed.lines().filter(|l| l.contains("const f_guns_")).count());

    let program = format!(
        "#include <stddef.h>\n#include <stdio.h>\n#include \"guns.h\"\n\
         #define P(name, value) printf(\"%s %lu\\n\", name, (unsigned long)(value))\n\
         int main(void) {{\n{source}return 0;\n}}\n"
    );
    let folder = std::env::temp_dir().join(format!("guns-header-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let (file, binary) = (folder.join("layout.c"), folder.join("layout"));
    std::fs::write(&file, program).unwrap();
    let built = Command::new(std::env::var("CC").unwrap_or_else(|_| "cc".into()))
        .args(["-std=c11", "-Wall", "-Werror", "-I", concat!(env!("CARGO_MANIFEST_DIR"), "/include")])
        .arg(&file)
        .arg("-o")
        .arg(&binary)
        .status()
        .expect("a C compiler");
    assert!(built.success(), "the header does not compile");
    // The functions are only declared, so a program that names them is compiled and never linked.
    let (file, object) = (folder.join("functions.c"), folder.join("functions.o"));
    // Host compilers cannot see the tvOS simulator declarations. Type-check the
    // exact guarded block too, keeping it out of the device and host interfaces.
    let simulator = header.split_once("#if TARGET_OS_TV && TARGET_OS_SIMULATOR").unwrap().1
        .split_once("#endif").unwrap().0;
    std::fs::write(&file, format!("#include \"guns.h\"\n{simulator}\nint main(void) {{\n{typed}return 0;\n}}\n")).unwrap();
    let built = Command::new(std::env::var("CC").unwrap_or_else(|_| "cc".into()))
        .args(["-std=c11", "-Wall", "-Werror", "-I", concat!(env!("CARGO_MANIFEST_DIR"), "/include"), "-c"])
        .arg(&file)
        .arg("-o")
        .arg(&object)
        .output()
        .expect("a C compiler");
    assert!(built.status.success(), "the functions do not compile: {}", String::from_utf8_lossy(&built.stderr));
    let output = Command::new(&binary).output().unwrap();
    std::fs::remove_dir_all(&folder).unwrap();
    assert_eq!(String::from_utf8(output.stdout).unwrap(), expected);
}
