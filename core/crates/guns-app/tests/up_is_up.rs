//! Every non-aircraft mode uses up-is-up: pushing a stick, ring, or arrow key UP looks UP (or moves the menu selection UP,
//! or climbs in the drone). Aeroplanes and helicopters keep their own flight-stick convention and are not tested here.

use guns_app::foot::Foot;
use guns_app::foot::errand;
use guns_app::mine::space::Space;
use guns_app::quad::Practice;
use guns_app::shootout::Shootout;
use guns_app::wheels::{Wheels, Which};
use guns_app::{App, Go, Plain, Terrain};
use guns_core::{Device, DeviceInput, button, key};
use guns_render::guns_world::{Ground, Pack, roads::Roads, towns::Towns};
use std::sync::{Arc, LazyLock};

static ALASKA: LazyLock<Terrain> = LazyLock::new(|| {
    let read = |name: &str| std::fs::read(format!("{}/../../assets/world/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap();
    let ground = Arc::new(Ground::read(&Pack::open(&read("alaska.gwp")).unwrap()).unwrap());
    let towns = Arc::new(Towns::read(&read("alaska.gwt")).unwrap());
    Terrain::new(ground, Some(towns)).with_roads(Some(Arc::new(Roads::read(&read("alaska.gwr")).unwrap())))
});

/// Plain-word contract: in every non-aircraft mode, the stick pushed up (`y = +1.0`) looks up.
#[test]
fn the_stick_pushed_up_looks_up() {
    // 1. Space Mine — Pad right stick up, Remote ring up (after sideways), Keyboard UP arrow.
    {
        let mut space = Space::new(1);
        let up0 = space.ship.att.up();
        let pad_up = DeviceInput { device: Device::Pad as u32, pads: 1, right: [0.0, 1.0], ..Default::default() };
        for _ in 0..24 {
            space.read(&pad_up);
            space.tick();
        }
        assert!(space.ship.att.forward().dot(up0) > 0.25, "mine (pad): right stick pushed up must look up");

        let mut space = Space::new(1);
        let up0 = space.ship.att.up();
        // Sideways remote with ring on left: button::RIGHT is the far/top edge -> sideways() produces left = [0.0, +1.0].
        let remote_raw = DeviceInput { device: Device::Remote as u32, buttons: button::RIGHT, ..Default::default() };
        let remote_up = guns_app::remote::sideways(&remote_raw, guns_app::remote::End::Left);
        assert!(remote_up.left[1] > 0.9, "sideways remote top edge must be +Y: {:?}", remote_up.left);
        for _ in 0..24 {
            space.read(&remote_up);
            space.tick();
        }
        assert!(space.ship.att.forward().dot(up0) > 0.20, "mine (remote): ring pushed up must look up");

        let mut space = Space::new(1);
        let up0 = space.ship.att.up();
        let key_up = DeviceInput { device: Device::Keyboard as u32, keys: key::UP, ..Default::default() };
        for _ in 0..24 {
            space.read(&key_up);
            space.tick();
        }
        assert!(space.ship.att.forward().dot(up0) > 0.25, "mine (keyboard): UP arrow must look up");

        // Through App::advance as well (ensures App::space_read never re-inverts Y).
        let mut app = App::new(Box::new(Plain), b"begun yes\n", false);
        app.advance(0.0, &DeviceInput::default());
        app.fly_to(Go::Space, &DeviceInput::default());
        let up0 = app.space().unwrap().ship.att.up();
        for i in 1..=20 {
            app.advance(f64::from(i) / 60.0, &pad_up);
        }
        assert!(app.space().unwrap().ship.att.forward().dot(up0) > 0.25, "mine (App pad): right stick pushed up must look up");
    }

    // 2. Hangar Match (Shootout) — Pad right stick up, Keyboard I.
    {
        let mut game = Shootout::new(1);
        let before = game.fighters[0].pitch;
        let pad_up = DeviceInput { device: Device::Pad as u32, pads: 1, right: [0.0, 1.0], ..Default::default() };
        // Advance past count-in so player look input is active.
        for _ in 0..600 {
            game.read(&[Some(pad_up), None, None, None]);
            game.tick();
        }
        let cam = game.show(0.0, (1920, 1080)).views[0].camera;
        assert!(game.fighters[0].pitch > before + 0.1 && cam.att.forward().y > 0.1, "hangar match (pad): right stick pushed up must look up");
    }

    // 3. On Foot (Errands) — Pad right stick up.
    {
        let mut foot = Foot::new(errand::find("to-the-jet").unwrap(), Vec::new(), &*ALASKA);
        foot.drives = false;
        let before_y = foot.camera(&*ALASKA).att.forward().y;
        let pad_up = DeviceInput { device: Device::Pad as u32, pads: 1, right: [0.0, 1.0], ..Default::default() };
        for _ in 0..24 {
            foot.read(&pad_up, 1920.0, None, &*ALASKA, 1.0 / 60.0);
            foot.tick(&*ALASKA, None, &[]);
            foot.follow(0.0, 1.0 / 60.0);
        }
        let after_y = foot.camera(&*ALASKA).att.forward().y;
        assert!(after_y > before_y + 0.2, "on foot (pad): right stick pushed up must look up ({before_y:.3} -> {after_y:.3})");
    }

    // 4. Driving (Truck — both Behind and Inside cameras) — Pad right stick up.
    {
        let mut wheels = Wheels::new(Which::Truck, &*ALASKA);
        let pad_up = DeviceInput { device: Device::Pad as u32, pads: 1, right: [0.0, 1.0], ..Default::default() };
        wheels.inside = false;
        let behind_before = wheels.camera(&*ALASKA).att.forward().y;
        wheels.inside = true;
        let inside_before = wheels.camera(&*ALASKA).att.forward().y;
        for _ in 0..30 {
            wheels.read(&pad_up, &*ALASKA);
            wheels.tick(&*ALASKA, None, &[]);
            wheels.follow(0.0, 1.0 / 60.0);
        }
        wheels.inside = false;
        let behind_after = wheels.camera(&*ALASKA).att.forward().y;
        wheels.inside = true;
        let inside_after = wheels.camera(&*ALASKA).att.forward().y;
        assert!(behind_after > behind_before + 0.15, "driving behind (pad): right stick pushed up must look up ({behind_before:.3} -> {behind_after:.3})");
        assert!(inside_after > inside_before + 0.15, "driving inside (pad): right stick pushed up must look up ({inside_before:.3} -> {inside_after:.3})");
    }

    // 5. Drone (Quad) — Pad right stick up climbs upward.
    {
        let mut quad = Practice::new(&*ALASKA);
        let start_y = quad.own.quad.pos.y;
        let pad_up = DeviceInput { device: Device::Pad as u32, pads: 1, right: [0.0, 1.0], ..Default::default() };
        for _ in 0..90 {
            quad.read(&pad_up, 1.0 / 60.0);
            quad.tick(guns_core::V3::ZERO);
            quad.tick(guns_core::V3::ZERO);
        }
        assert!(quad.own.quad.pos.y > start_y + 0.5, "drone (pad): right stick pushed up must climb up ({start_y:.2} -> {:.2})", quad.own.quad.pos.y);
    }

    // 6. Menus — Pad left stick pushed down steps down, pushed up steps back up.
    {
        let mut app = App::new(Box::new(Plain), b"begun yes\n", false);
        let pad = DeviceInput { device: Device::Pad as u32, pads: 1, ..Default::default() };
        app.advance(0.0, &pad);
        app.advance(0.1, &DeviceInput { pressed: button::MENU, buttons: button::MENU, ..pad });
        let first = app.told().iter().position(|t| t.lit).expect("a lit menu item");
        app.advance(0.2, &DeviceInput { left: [0.0, -1.0], ..pad });
        let after_down = app.told().iter().position(|t| t.lit).expect("a lit menu item");
        app.advance(0.3, &pad);
        app.advance(0.4, &DeviceInput { left: [0.0, 1.0], ..pad });
        let after_up = app.told().iter().position(|t| t.lit).expect("a lit menu item");
        assert!(after_down > first && after_up == first, "menus (pad): stick pushed up must move selection up ({first} -> {after_down} -> {after_up})");
    }

    // 7. Free-look camera (`Hands::look` / `camera::camera`) — Pad right stick pushed up looks up.
    {
        let mut app = App::new(Box::new(Plain), b"begun yes\n", false);
        app.fly_to(Go::About, &DeviceInput::default());
        let idle = DeviceInput { device: Device::Pad as u32, pads: 1, ..Default::default() };
        app.advance(0.1, &idle);
        let base_up = app.scene().camera.att.forward().dot(app.frame().player.att.up());
        let pad_up = DeviceInput { device: Device::Pad as u32, pads: 1, right: [0.0, 1.0], ..Default::default() };
        for i in 1..=20 {
            app.advance(0.1 + f64::from(i) / 60.0, &pad_up);
        }
        let looked_up = app.scene().camera.att.forward().dot(app.frame().player.att.up());
        assert!(looked_up > base_up + 0.2, "free-look camera (pad): right stick pushed up must look up ({base_up:.3} -> {looked_up:.3})");
    }
}
