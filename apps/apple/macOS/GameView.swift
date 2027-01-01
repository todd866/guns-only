import AppKit
import AVFoundation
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
        if let look = drag {
            game.headPose(look.x, look.y)
            if origin == nil, link.targetTimestamp >= returnBy { clearDrag() }
        }
        let feedback = game.show(at: link.targetTimestamp, width: size.width, height: size.height)
        if feedback.flags & GUNS_FEEDBACK_KEEP_AWAKE == 0 { clearDrag() }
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

    // A quarter-window drag gives the same pose as a 19° head turn.
    // Keep sending a stationary pose while held and neutral during the return.
    private var origin: NSPoint?
    private var drag: NSPoint?
    private var returnBy = 0.0

    private func clearDrag() {
        guard drag != nil else { return }
        origin = nil
        drag = nil
        game?.headPose(reset: true)
    }

    override func mouseDown(with event: NSEvent) {
        let p = convert(event.locationInWindow, from: nil)
        if !Game.isDemo, bounds.width > 0, bounds.height > 0 {
            let x = Float(2 * (p.x - bounds.minX) / bounds.width - 1)
            let y = Float(2 * (p.y - bounds.minY) / bounds.height - 1)
            if game?.mapClick(x, isFlipped ? -y : y) == true { return }
        }
        guard awake != nil, tracker == nil, !Game.isDemo else { return }
        if drag == nil { game?.headPose() }
        origin = event.locationInWindow
        drag = .zero
    }

    override func mouseDragged(with event: NSEvent) {
        guard let origin else { return }
        let p = event.locationInWindow
        drag = NSPoint(x: min(0.5, max(-0.5, (p.x - origin.x) * 1.35 / bounds.width)),
                       y: min(0.35, max(-0.35, (p.y - origin.y) * 0.9 / bounds.height)))
    }

    override func mouseUp(with event: NSEvent) {
        guard origin != nil else { return }
        origin = nil
        drag = .zero
        returnBy = CACurrentMediaTime() + 0.6
    }

    private var tracker: HeadCamera?
    private weak var trackingItem: NSMenuItem?
    private var aim = CameraAim()
    private var inFront = false
    private enum Capture { case off, requesting, granted, running }
    private var capture = Capture.off

    @objc func toggleTracking(_ item: NSMenuItem) {
        guard tracker == nil else { stopTracking(); return }
        guard inFront else { return }
        clearDrag()
        trackingItem = item
        let camera = HeadCamera { [weak self] source, pose in
            guard let self, tracker === source, capture == .running else { return }
            guard let pose else {
                if aim.centered { stopTracking() } else { unavailable(denied: false) }
                return
            }
            if aim.accepts(right: pose.right, up: pose.up, at: pose.time) {
                trackingItem?.state = .on
                game?.headPose(pose.right, pose.up)
            }
        }
        tracker = camera
        capture = .requesting
        item.state = .mixed
        Task { @MainActor in
            guard tracker === camera else { return }
            let allowed = await camera.requestAccess()
            guard tracker === camera else { return }
            guard allowed else { unavailable(denied: true); return }
            capture = .granted
            startWhenActive()
        }
    }

    // Permission can take focus. Only this outstanding request may start
    // on return. A camera already running stops when the pilot leaves.
    func returnToWindow() {
        inFront = true
        startWhenActive()
    }

    private func startWhenActive() {
        guard inFront, capture == .granted, let tracker else { return }
        capture = .running
        centreTracking(nil)
        tracker.start()
    }

    @objc func centreTracking(_ sender: Any?) {
        clearDrag()
        aim = CameraAim()
        tracker?.recenter()
        if tracker != nil { trackingItem?.state = .mixed }
        game?.headPose(reset: true)
    }

    private func unavailable(denied: Bool) {
        stopTracking()
        guard let window else { return }
        let alert = NSAlert()
        alert.messageText = denied ? "Camera access is off" : "Camera unavailable"
        alert.informativeText = denied
            ? "Allow Guns Only in Privacy & Security → Camera, then turn on Camera Head Tracking in View."
            : "Check your camera connection, then turn on Camera Head Tracking in View."
        if denied { alert.addButton(withTitle: "Open Camera Settings") }
        alert.addButton(withTitle: "Close")
        alert.beginSheetModal(for: window) { response in
            if denied, response == .alertFirstButtonReturn,
               let url = URL(string: "x-apple.systempreferences:com.apple.preference.security?Privacy_Camera") {
                NSWorkspace.shared.open(url)
            }
        }
    }

    func stopTracking() {
        clearDrag()
        capture = .off
        tracker?.stop()
        tracker = nil
        trackingItem?.state = .off
        game?.headPose(reset: true)
    }

    func leave() {
        inFront = false
        if capture == .running || capture == .off { stopTracking() }
        game?.leave()
        keepAwake(false)
    }

    override func viewDidChangeBackingProperties() {
        super.viewDidChangeBackingProperties()
        metal.contentsScale = window?.backingScaleFactor ?? 1
    }

    // One edge through the same input path as a physical key.
    private func tap(_ bit: UInt32) {
        game?.controls.key(bit, down: true)
        game?.controls.key(bit, down: false)
    }

    @objc func circuitGuide(_ sender: Any?) { tap(GUNS_KEY_X) }
    @objc func gear(_ sender: Any?) { tap(GUNS_KEY_G) }
    @objc func changeView(_ sender: Any?) { tap(GUNS_KEY_C) }
    @objc func restartFlight(_ sender: Any?) { tap(GUNS_KEY_R) }
    @objc func pauseFlight(_ sender: Any?) { tap(GUNS_KEY_ESCAPE) }

    // MARK: Keyboard

    override func keyDown(with event: NSEvent) {
        guard !event.modifierFlags.contains(.command),
              game?.controls.macKey(event.keyCode, down: true, repeating: event.isARepeat) == true else {
            super.keyDown(with: event)
            return
        }
        NSCursor.setHiddenUntilMouseMoves(true)
    }

    override func keyUp(with event: NSEvent) {
        guard game?.controls.macKey(event.keyCode, down: false) == true else {
            super.keyUp(with: event)
            return
        }
    }

    override func flagsChanged(with event: NSEvent) {
        // A system shortcut can consume the key-up for a held flight key.
        if event.modifierFlags.contains(.command) {
            game?.controls.releaseKeys()
        } else {
            game?.controls.key(GUNS_KEY_SHIFT, down: event.modifierFlags.contains(.shift))
        }
        super.flagsChanged(with: event)
    }
}
