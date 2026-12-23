import AppKit
import GunsCore
import QuartzCore

/// Gives the game a screen, the display's clock and a keyboard.
final class GameView: NSView {
    private let metal = CAMetalLayer()
    private var game: Game?
    private var link: CADisplayLink?
    private var awake: (any NSObjectProtocol)?
    private var timing = false

    override init(frame: NSRect) {
        super.init(frame: frame)
        wantsLayer = true
        layerContentsRedrawPolicy = .never
    }

    required init?(coder: NSCoder) { return nil }

    override func makeBackingLayer() -> CALayer { metal }
    override var acceptsFirstResponder: Bool { true }

    /// The display's own pixels, read for every picture: the window can move to another display.
    private var pixels: (width: UInt32, height: UInt32) {
        let size = convertToBacking(bounds).size
        return (UInt32(max(size.width, 1)), UInt32(max(size.height, 1)))
    }

    func start() {
        let size = pixels
        // Off until it has been checked on a real Mac.
        let scaler = ProcessInfo.processInfo.arguments.contains("--metalfx") ? GUNS_START_METALFX : 0
        guard let game = Game(layer: metal, width: size.width, height: size.height, flags: GUNS_START_MAC | GUNS_START_PICTURES | scaler) else {
            let alert = NSAlert()
            alert.messageText = "Guns Only could not start"
            alert.informativeText = "The graphics card could not be opened. The system log says why."
            alert.runModal()
            NSApp.terminate(nil)
            return
        }
        self.game = game
        // Follows whichever display the window is on, at that display's own rate.
        let link = displayLink(target: self, selector: #selector(tick))
        link.add(to: .main, forMode: .common)
        self.link = link
    }

    @objc private func tick(_ link: CADisplayLink) {
        guard let game else { return }
        let size = pixels
        let feedback = game.show(at: link.targetTimestamp, width: size.width, height: size.height)
        keepAwake(feedback.flags & GUNS_FEEDBACK_KEEP_AWAKE != 0)
        // The system's own display adds what the graphics card spends, which the game cannot see.
        let wanted = feedback.flags & GUNS_FEEDBACK_TIMING != 0
        if wanted != timing {
            timing = wanted
            metal.developerHUDProperties = wanted ? ["mode": "default"] : nil
        }
    }

    private func keepAwake(_ wanted: Bool) {
        if wanted, awake == nil {
            awake = ProcessInfo.processInfo.beginActivity(
                options: [.userInitiated, .idleDisplaySleepDisabled], reason: "Flying")
        } else if !wanted, let activity = awake {
            ProcessInfo.processInfo.endActivity(activity)
            awake = nil
        }
    }

    func leave() {
        game?.leave()
        keepAwake(false)
    }

    override func viewDidChangeBackingProperties() {
        super.viewDidChangeBackingProperties()
        metal.contentsScale = window?.backingScaleFactor ?? 1
    }

    // MARK: Keyboard

    override func keyDown(with event: NSEvent) {
        guard !event.modifierFlags.contains(.command), let key = Self.keys[event.keyCode] else {
            super.keyDown(with: event)
            return
        }
        NSCursor.setHiddenUntilMouseMoves(true)
        if !event.isARepeat { game?.controls.key(key, down: true) }
    }

    override func keyUp(with event: NSEvent) {
        guard let key = Self.keys[event.keyCode] else {
            super.keyUp(with: event)
            return
        }
        game?.controls.key(key, down: false)
    }

    /// Codes name a place on the keyboard, so the layout stays under the same fingers in any language.
    private static let keys: [UInt16: UInt32] = [
        126: GUNS_KEY_UP, 125: GUNS_KEY_DOWN, 123: GUNS_KEY_LEFT, 124: GUNS_KEY_RIGHT,
        12: GUNS_KEY_A, 14: GUNS_KEY_D, 7: GUNS_KEY_X, 48: GUNS_KEY_TAB,
        0: GUNS_KEY_A, 2: GUNS_KEY_D, 13: GUNS_KEY_W, 1: GUNS_KEY_S,
        49: GUNS_KEY_SPACE, 5: GUNS_KEY_G, 4: GUNS_KEY_H, 15: GUNS_KEY_R, 17: GUNS_KEY_T,
        8: GUNS_KEY_C, 35: GUNS_KEY_P, 34: GUNS_KEY_I, 38: GUNS_KEY_J, 40: GUNS_KEY_K, 37: GUNS_KEY_L,
        36: GUNS_KEY_ENTER, 76: GUNS_KEY_ENTER, 53: GUNS_KEY_ESCAPE,
    ]
}
