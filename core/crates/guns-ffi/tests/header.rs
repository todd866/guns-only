//! Compiles the C header, and checks that both sides lay out every struct and number every flag alike.

use guns::abi::{Config, Feedback, Frame, Hand, VERSION, feedback, start};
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

#[test]
fn both_sides_agree() {
    let (mut source, mut expected) = (String::new(), String::new());
    layout!(
        source,
        expected,
        "GunsConfig" = Config { version, flags, layer, width, height, log, saved, assets, saved_len, reserved }
    );
    layout!(source, expected, "GunsFrame" = Frame { shown_at, width, height, held, count, reserved });
    layout!(source, expected, "GunsFeedback" = Feedback { flags, hands });
    layout!(source, expected, "GunsHand" = Hand { player, rumble_low, rumble_high });
    layout!(source, expected, "GunsHeld" = Held { id, model, input });
    layout!(source, expected, "GunsInput" = DeviceInput { device, buttons, pressed, keys, keys_pressed, touching, pads });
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
        GUNS_START_DEMO = start::DEMO,
        GUNS_START_MAC = start::MAC,
        GUNS_START_METALFX = start::METALFX,
        GUNS_START_PICTURES = start::PICTURES,
        GUNS_FEEDBACK_SYSTEM_BACK = feedback::SYSTEM_BACK,
        GUNS_FEEDBACK_KEEP_AWAKE = feedback::KEEP_AWAKE,
        GUNS_FEEDBACK_TIMING = feedback::TIMING,
        GUNS_FEEDBACK_SAVE = feedback::SAVE,
        GUNS_FEEDBACK_PICTURE = feedback::PICTURE,
        GUNS_FEEDBACK_QUIET = feedback::QUIET,
    );

    // A flag added to the header and not here would slip through, so count them.
    let header = include_str!("../include/guns.h");
    let defined = header.lines().filter(|l| l.starts_with("#define GUNS_") && l.split(' ').count() > 2).count();
    assert_eq!(defined, expected.lines().filter(|l| l.starts_with("GUNS_")).count());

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
    let output = Command::new(&binary).output().unwrap();
    std::fs::remove_dir_all(&folder).unwrap();
    assert_eq!(String::from_utf8(output.stdout).unwrap(), expected);
}
