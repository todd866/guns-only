import GameController
import GunsCore

/// Reports what everybody's hands are doing. What any of it means, and whose it is, is decided in the game.
///
/// Buttons come from handlers, not polling: tvOS delivers Back as a pulse that can be over before the
/// next picture. Sticks and the remote's pad are read once for each picture.
@MainActor
final class Controls {
    // A controller can briefly vanish during wake. Remember its seat key for
    // the object's lifetime without retaining disconnected hardware or input.
    private struct Identity {
        weak var controller: GCController?
        let id: UInt32
    }
    private var identities: [Identity] = []

    /// Button state and haptics belong to one uninterrupted connection.
    private final class Hand {
        let controller: GCController
        let id: UInt32
        let model: UInt32
        let rumble: Rumble?
        #if os(tvOS)
            var remote: SidewaysRemote?
        #endif
        var reconnected = false
        var buttons: UInt32 = 0
        var pressed: UInt32 = 0

        @MainActor
        init(_ controller: GCController, id: UInt32) {
            self.controller = controller
            self.id = id
            model = Self.model(of: controller)
            rumble = controller.haptics.flatMap { Rumble($0) }
        }

        /// The same for two of one kind, every time.
        private static func model(of controller: GCController) -> UInt32 {
            let name = (controller.vendorName ?? "") + "/" + controller.productCategory
            let hash = name.utf8.reduce(2_166_136_261 as UInt32) { ($0 ^ UInt32($1)) &* 16_777_619 }
            // What these print on the four buttons is not where Apple's names have it, or cannot be told.
            let unsure = ["8bitdo", "nintendo", "switch", "joy-con"].contains { name.lowercased().contains($0) }
            return max(hash & ~GUNS_MODEL_UNSURE, 1) | (unsure ? GUNS_MODEL_UNSURE : 0)
        }

        func press(_ button: UInt32, down: Bool) {
            if down {
                if buttons & button == 0 { pressed |= button }
                buttons |= button
            } else {
                buttons &= ~button
            }
        }
    }

    /// The keyboard is always there on a Mac, and is number 1. Controllers begin at 2.
    private static let keyboard: UInt32 = 1
    private var next: UInt32 = 2
    private var hands: [Hand] = []
    private var keys: UInt32 = 0
    private var keysPressed: UInt32 = 0

    var backIsDown: Bool { hands.contains { $0.buttons & GUNS_BUTTON_MENU != 0 } }

    private let connectedDevices: () -> [GCController]

    init(connectedDevices: @escaping () -> [GCController] = { GCController.controllers() }) {
        self.connectedDevices = connectedDevices
    }

    func start(notifications: NotificationCenter = .default) {
        for name: Notification.Name in [.GCControllerDidConnect, .GCControllerDidDisconnect] {
            notifications.addObserver(
                self, selector: #selector(somethingChanged(_:)), name: name, object: nil)
        }
        updateDevices(connectedDevices())
    }

    /// Outside the actor because no thread is promised for these notifications.
    @objc nonisolated private func somethingChanged(_ notification: Notification) {
        // A pad can wake again before the main queue enumerates devices. Preserve
        // the disconnect edge without moving a controller across actors.
        let lost = notification.name == .GCControllerDidDisconnect
            ? (notification.object as? GCController).map(ObjectIdentifier.init) : nil
        Task { @MainActor in self.updateDevices(self.connectedDevices(), disconnected: lost) }
    }

    func updateDevices(_ connected: [GCController], disconnected: ObjectIdentifier? = nil) {
        hands.removeAll { hand in
            ObjectIdentifier(hand.controller) == disconnected || !connected.contains { $0 === hand.controller }
        }
        #if os(tvOS)
            presses.keep { id in hands.contains { $0.id == id } }
        #endif
        identities.removeAll { $0.controller == nil }
        for controller in connected where !hands.contains(where: { $0.controller === controller }) {
            guard controller.extendedGamepad != nil || controller.microGamepad != nil else { continue }
            let id: UInt32
            let known = identities.first { $0.controller === controller }
            if let known {
                id = known.id
            } else {
                id = next
                next += 1
                identities.append(Identity(controller: controller, id: id))
            }
            let hand = Hand(controller, id: id)
            hand.reconnected = known != nil
            hands.append(hand)
            listen(to: hand)
        }
        hands.sort { $0.id < $1.id }
    }

    private func listen(to hand: Hand) {
        let controller = hand.controller
        func watch(_ button: GCControllerButtonInput?, _ bit: UInt32) {
            button?.pressedChangedHandler = { [weak hand] _, _, down in hand?.press(bit, down: down) }
        }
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
            // The game turns it, because it knows whether it is held for play or for a menu.
            hand.remote = SidewaysRemote(controller)
            hand.remote?.changed = { [weak hand] button, down in hand?.press(Self.bit(button), down: down) }
        #endif
    }

    #if os(tvOS)
        private static func bit(_ button: SidewaysRemote.Button) -> UInt32 {
            switch button {
            case .up: GUNS_BUTTON_UP
            case .down: GUNS_BUTTON_DOWN
            case .left: GUNS_BUTTON_LEFT
            case .right: GUNS_BUTTON_RIGHT
            case .middle: GUNS_BUTTON_CLICK
            case .playPause: GUNS_BUTTON_PLAY_PAUSE
            case .back: GUNS_BUTTON_MENU
            }
        }
    #endif

    #if os(tvOS)
        private var presses = PressOwners()

        func press(_ button: UInt32, down: Bool, key: ObjectIdentifier) {
            if down {
                // Only identified GameController callbacks may start presses with multiple devices.
                guard hands.count == 1, let hand = hands.first,
                    presses.begin(key, player: hand.id, button: button) else { return }
                hand.press(button, down: true)
            } else if let held = presses.end(key) {
                hands.first { $0.id == held.player }?.press(held.button, down: false)
            }
        }
    #endif

    #if os(macOS)
        /// Codes name a place on the keyboard, so the layout stays under the same fingers in any language.
        private static let macKeys: [UInt16: UInt32] = [
            126: GUNS_KEY_UP, 125: GUNS_KEY_DOWN, 123: GUNS_KEY_LEFT, 124: GUNS_KEY_RIGHT,
            12: GUNS_KEY_A, 14: GUNS_KEY_D, 7: GUNS_KEY_X, 6: GUNS_KEY_Z, 48: GUNS_KEY_TAB,
            0: GUNS_KEY_A, 2: GUNS_KEY_D, 13: GUNS_KEY_W, 1: GUNS_KEY_S,
            49: GUNS_KEY_SPACE, 5: GUNS_KEY_G, 4: GUNS_KEY_H, 15: GUNS_KEY_R, 17: GUNS_KEY_T,
            8: GUNS_KEY_C, 9: GUNS_KEY_V, 35: GUNS_KEY_P, 34: GUNS_KEY_I, 38: GUNS_KEY_J, 40: GUNS_KEY_K, 37: GUNS_KEY_L,
            36: GUNS_KEY_ENTER, 76: GUNS_KEY_ENTER, 53: GUNS_KEY_ESCAPE,
            // Power stops on either end of the number row and the keypad.
            18: GUNS_KEY_ONE, 19: GUNS_KEY_TWO, 20: GUNS_KEY_THREE, 11: GUNS_KEY_B,
            33: GUNS_KEY_DIM, 30: GUNS_KEY_BRIGHTEN,
            28: GUNS_KEY_ONE, 25: GUNS_KEY_TWO, 29: GUNS_KEY_THREE,
            83: GUNS_KEY_ONE, 84: GUNS_KEY_TWO, 85: GUNS_KEY_THREE,
        ]

        // Several physical keys share actions. Only the last
        // physical release ends the action. Repeats cannot reclaim a paused jet.
        private var heldCodes = Set<UInt16>()

        func macKey(_ code: UInt16, down: Bool, repeating: Bool = false) -> Bool {
            guard let bit = Self.macKeys[code] else { return false }
            if down {
                if !repeating && heldCodes.insert(code).inserted { key(bit, down: true) }
            } else if heldCodes.remove(code) != nil && !heldCodes.contains(where: { Self.macKeys[$0] == bit }) {
                key(bit, down: false)
            }
            return true
        }
    #endif

    func key(_ key: UInt32, down: Bool) {
        if down {
            if keys & key == 0 { keysPressed |= key }
            keys |= key
        } else {
            keys &= ~key
        }
    }

    func releaseKeys() {
        (keys, keysPressed) = (0, 0)
        #if os(macOS)
            heldCodes.removeAll(keepingCapacity: true)
        #endif
    }

    /// Lets go of everything, for when the app goes away in the middle of a press.
    func release() {
        releaseKeys()
        #if os(tvOS)
            presses = PressOwners()
        #endif
        for hand in hands {
            (hand.buttons, hand.pressed) = (0, 0)
            hand.rumble?.set(low: 0, high: 0)
            #if os(tvOS)
                hand.remote?.release()
            #endif
        }
    }

    /// Everything that is held, for this picture. A press is reported once.
    func read(into frame: inout GunsFrame) {
        let pads = UInt32(hands.filter { $0.controller.extendedGamepad != nil }.count)
        var all: [GunsHeld] = []
        frame.reconnected = 0
        #if os(macOS)
            var board = GunsHeld()
            board.id = Self.keyboard
            board.model = Self.keyboard
            board.input.device = GUNS_DEVICE_KEYBOARD
            board.input.keys = keys
            board.input.keys_pressed = keysPressed
            board.input.pads = pads
            all.append(board)
        #endif
        keysPressed = 0
        for hand in hands {
            var held = GunsHeld()
            held.id = hand.id
            held.model = hand.model
            held.input.pads = pads
            held.input.buttons = hand.buttons
            held.input.pressed = hand.pressed
            hand.pressed = 0
            if let pad = hand.controller.extendedGamepad {
                held.input.device = GUNS_DEVICE_PAD
                held.input.left_x = pad.leftThumbstick.xAxis.value
                held.input.left_y = pad.leftThumbstick.yAxis.value
                held.input.right_x = pad.rightThumbstick.xAxis.value
                held.input.right_y = pad.rightThumbstick.yAxis.value
                held.input.left_trigger = pad.leftTrigger.value
                held.input.right_trigger = pad.rightTrigger.value
            } else {
                #if os(tvOS)
                    guard let remote = hand.remote else { continue }
                    held.input.device = GUNS_DEVICE_REMOTE
                    if let thumb = remote.thumb {
                        (held.input.touch_x, held.input.touch_y) = (thumb.x, thumb.y)
                        held.input.touching = 1
                    }
                #else
                    continue
                #endif
            }
            // A disconnect and return can both happen between pictures. The
            // game needs the edge even when this device never left the list.
            if hand.reconnected && all.count < Int(GUNS_HANDS) {
                frame.reconnected |= 1 << all.count
                hand.reconnected = false
            }
            all.append(held)
        }
        all = Array(all.prefix(Int(GUNS_HANDS)))
        frame.count = UInt32(all.count)
        withUnsafeMutableBytes(of: &frame.held) { room in
            all.withUnsafeBytes { room.copyMemory(from: $0) }
        }
    }

    /// Lights each controller's lamp for its player, and turns its motors.
    func feel(_ feedback: GunsFeedback) {
        withUnsafeBytes(of: feedback.hands) { handBytes in
            withUnsafeBytes(of: feedback.ids) { idBytes in
                let answers = handBytes.bindMemory(to: GunsHand.self)
                let ids = idBytes.bindMemory(to: UInt32.self)
                for (answer, id) in zip(answers, ids) where id != 0 {
                    guard let hand = hands.first(where: { $0.id == id }) else { continue }
                    hand.rumble?.set(low: answer.rumble_low, high: answer.rumble_high)
                    let lamp = GCControllerPlayerIndex(rawValue: Int(answer.player) - 1) ?? .indexUnset
                    if hand.controller.playerIndex != lamp { hand.controller.playerIndex = lamp }
                }
            }
        }
    }
}
