import GameController
import GunsCore

/// Reports what the player's hands are doing. What any of it means is decided in the game.
///
/// Buttons come from handlers, not polling: tvOS delivers Back as a pulse that can be over before the
/// next picture. Sticks and the remote's pad are read once for each picture.
@MainActor
final class Controls {
    private var active: GCController?
    private var buttons: UInt32 = 0
    private var pressed: UInt32 = 0
    private var keys: UInt32 = 0
    private var keysPressed: UInt32 = 0
    private var pads: UInt32 = 0
    /// The keyboard was touched more recently than any controller.
    private var typing = false
    private var dropped = false
    private var rumble: Rumble?

    var backIsDown: Bool { buttons & GUNS_BUTTON_MENU != 0 }

    func start() {
        for name: Notification.Name in [
            .GCControllerDidConnect, .GCControllerDidDisconnect, .GCControllerDidBecomeCurrent,
        ] {
            NotificationCenter.default.addObserver(
                self, selector: #selector(somethingChanged), name: name, object: nil)
        }
        refresh()
    }

    /// Outside the actor because no thread is promised for these notifications.
    @objc nonisolated private func somethingChanged() {
        Task { @MainActor in self.refresh() }
    }

    private func refresh() {
        let connected = GCController.controllers()
        for controller in connected { listen(to: controller) }
        pads = UInt32(connected.filter { $0.extendedGamepad != nil }.count)
        if let active, !connected.contains(where: { $0 === active }) {
            dropped = true
            release()
        }
        // The one used last; before any has been touched, a gamepad in preference to the remote.
        let current = connected.first { $0 === GCController.current }
            ?? connected.first { $0.extendedGamepad != nil } ?? connected.first
        guard current !== active else { return }
        rumble?.set(low: 0, high: 0)
        active = current
        if let haptics = current?.haptics { rumble = Rumble(haptics) } else { rumble = nil }
    }

    private func listen(to controller: GCController) {
        if let pad = controller.extendedGamepad {
            watch(pad.buttonA, GUNS_BUTTON_A)
            watch(pad.buttonB, GUNS_BUTTON_B)
            watch(pad.buttonX, GUNS_BUTTON_X)
            watch(pad.buttonY, GUNS_BUTTON_Y)
            watch(pad.leftShoulder, GUNS_BUTTON_LB)
            watch(pad.rightShoulder, GUNS_BUTTON_RB)
            watch(pad.leftThumbstickButton, GUNS_BUTTON_L3)
            watch(pad.rightThumbstickButton, GUNS_BUTTON_R3)
            watch(pad.dpad.up, GUNS_BUTTON_UP)
            watch(pad.dpad.down, GUNS_BUTTON_DOWN)
            watch(pad.dpad.left, GUNS_BUTTON_LEFT)
            watch(pad.dpad.right, GUNS_BUTTON_RIGHT)
            watch(pad.buttonOptions, GUNS_BUTTON_OPTIONS)
            watch(pad.buttonMenu, GUNS_BUTTON_MENU)
        }
        #if os(tvOS)
            if controller.extendedGamepad == nil, let remote = controller.microGamepad {
                // Positions on the pad, so that the game can place the middle of the stick itself.
                remote.reportsAbsoluteDpadValues = true
                remote.allowsRotation = false
                let profile = controller.physicalInputProfile
                // The first remote has no ring, and its pad clicks as one piece.
                watch(profile.buttons[GCInputDirectionalCenterButton] ?? remote.buttonA, GUNS_BUTTON_CLICK)
                watch(remote.buttonX, GUNS_BUTTON_PLAY_PAUSE)
                watch(remote.buttonMenu, GUNS_BUTTON_MENU)
                if let ring = profile.dpads[GCInputDirectionalCardinalDpad] {
                    watch(ring.up, GUNS_BUTTON_UP)
                    watch(ring.down, GUNS_BUTTON_DOWN)
                    watch(ring.left, GUNS_BUTTON_LEFT)
                    watch(ring.right, GUNS_BUTTON_RIGHT)
                }
            }
        #endif
    }

    private func watch(_ button: GCControllerButtonInput?, _ bit: UInt32) {
        button?.pressedChangedHandler = { [weak self] _, _, down in self?.press(bit, down: down) }
    }

    func press(_ button: UInt32, down: Bool) {
        typing = false
        if down {
            if buttons & button == 0 { pressed |= button }
            buttons |= button
        } else {
            buttons &= ~button
        }
    }

    func key(_ key: UInt32, down: Bool) {
        typing = true
        if down {
            if keys & key == 0 { keysPressed |= key }
            keys |= key
        } else {
            keys &= ~key
        }
    }

    /// Lets go of everything, for when the app or the controller goes away in the middle of a press.
    func release() {
        (buttons, pressed, keys, keysPressed) = (0, 0, 0, 0)
        rumble?.set(low: 0, high: 0)
    }

    /// The input for this picture. A press is reported once.
    func read() -> GunsInput {
        var input = GunsInput()
        // One picture with no device tells the game that the one in use has gone.
        if dropped {
            dropped = false
            return input
        }
        input.pads = pads
        input.buttons = buttons
        input.pressed = pressed
        input.keys = keys
        input.keys_pressed = keysPressed
        (pressed, keysPressed) = (0, 0)

        if let pad = active?.extendedGamepad {
            input.left_x = pad.leftThumbstick.xAxis.value
            input.left_y = pad.leftThumbstick.yAxis.value
            input.right_x = pad.rightThumbstick.xAxis.value
            input.right_y = pad.rightThumbstick.yAxis.value
            input.left_trigger = pad.leftTrigger.value
            input.right_trigger = pad.rightTrigger.value
            let moved = [
                input.left_x, input.left_y, input.right_x, input.right_y, input.left_trigger, input.right_trigger,
            ].contains { abs($0) > 0.3 }
            if moved { typing = false }
            if !typing {
                input.device = GUNS_DEVICE_PAD
                return input
            }
        }
        #if os(tvOS)
            if !typing, let remote = active?.microGamepad {
                input.device = GUNS_DEVICE_REMOTE
                input.touch_x = remote.dpad.xAxis.value
                input.touch_y = remote.dpad.yAxis.value
                // Nothing says that a thumb is resting on the pad, but an untouched pad reads exactly zero.
                input.touching = input.touch_x != 0 || input.touch_y != 0 ? 1 : 0
                return input
            }
        #else
            // A Mac always has a keyboard to fall back on.
            input.device = GUNS_DEVICE_KEYBOARD
        #endif
        return input
    }

    func feel(_ feedback: GunsFeedback) {
        rumble?.set(low: feedback.rumble_low, high: feedback.rumble_high)
    }
}
