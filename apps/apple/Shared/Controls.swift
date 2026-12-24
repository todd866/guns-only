import GameController
import GunsCore

/// Reports what everybody's hands are doing. What any of it means, and whose it is, is decided in the game.
///
/// Buttons come from handlers, not polling: tvOS delivers Back as a pulse that can be over before the
/// next picture. Sticks and the remote's pad are read once for each picture.
@MainActor
final class Controls {
    /// One controller, from when it connects until it goes. Its number is never used again.
    private final class Hand {
        let controller: GCController
        let id: UInt32
        let model: UInt32
        let rumble: Rumble?
        #if os(tvOS)
            var remote: SidewaysRemote?
        #endif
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
    /// What the last frame reported, in order, for the answer.
    private var reported: [UInt32] = []

    var backIsDown: Bool { hands.contains { $0.buttons & GUNS_BUTTON_MENU != 0 } }

    func start() {
        for name: Notification.Name in [.GCControllerDidConnect, .GCControllerDidDisconnect] {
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
        hands.removeAll { hand in !connected.contains { $0 === hand.controller } }
        for controller in connected where !hands.contains(where: { $0.controller === controller }) {
            guard controller.extendedGamepad != nil || controller.microGamepad != nil else { continue }
            let hand = Hand(controller, id: next)
            next += 1
            hands.append(hand)
            listen(to: hand)
        }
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

    /// A press that came through the system, which does not say from what: the one used last.
    func press(_ button: UInt32, down: Bool) {
        let hand = hands.first { $0.controller === GCController.current } ?? hands.first
        hand?.press(button, down: down)
    }

    func key(_ key: UInt32, down: Bool) {
        if down {
            if keys & key == 0 { keysPressed |= key }
            keys |= key
        } else {
            keys &= ~key
        }
    }

    /// Lets go of everything, for when the app goes away in the middle of a press.
    func release() {
        (keys, keysPressed) = (0, 0)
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
            all.append(held)
        }
        all = Array(all.prefix(Int(GUNS_HANDS)))
        reported = all.map(\.id)
        frame.count = UInt32(all.count)
        withUnsafeMutableBytes(of: &frame.held) { room in
            all.withUnsafeBytes { room.copyMemory(from: $0) }
        }
    }

    /// Lights each controller's lamp for its player, and turns its motors.
    func feel(_ feedback: GunsFeedback) {
        withUnsafeBytes(of: feedback.hands) { bytes in
            for (answer, id) in zip(bytes.bindMemory(to: GunsHand.self), reported) {
                guard let hand = hands.first(where: { $0.id == id }) else { continue }
                hand.rumble?.set(low: answer.rumble_low, high: answer.rumble_high)
                let lamp = GCControllerPlayerIndex(rawValue: Int(answer.player) - 1) ?? .indexUnset
                if hand.controller.playerIndex != lamp { hand.controller.playerIndex = lamp }
            }
        }
    }
}
