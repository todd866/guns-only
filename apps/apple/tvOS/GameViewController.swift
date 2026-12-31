import GameController
import GunsCore
import UIKit

/// Gives the game a screen, a clock and controllers, and does what it asks in return.
///
/// It is a `GCEventViewController` because of the Back button. While `controllerUserInteractionEnabled`
/// is false the system hands every press to us, Back included. While it is true, a Back press that
/// nobody handles takes the player to the Home Screen, which is what Apple requires at the top level of
/// a game and what no app can do for itself. The game says which it wants, for every picture.
final class GameViewController: GCEventViewController {
    private var game: Game?
    private var loading = false
    private var active = false
    private var firstTick = true
    private var rallyTrace = Game.checkingRally ? FrameHistory.RallyTrace() : nil
    private var systemPresses = Set<ObjectIdentifier>()
    private var link: CADisplayLink?
    private var metal: MetalView { view as! MetalView }

    override func loadView() { view = MetalView() }

    override func viewDidLayoutSubviews() {
        super.viewDidLayoutSubviews()
        guard game == nil, !loading, view.bounds.width > 0, view.bounds.height > 0 else { return }
        loading = true
        let spinner = UIActivityIndicatorView(style: .large)
        spinner.center = CGPoint(x: view.bounds.midX, y: view.bounds.midY)
        spinner.autoresizingMask = [.flexibleLeftMargin, .flexibleRightMargin, .flexibleTopMargin, .flexibleBottomMargin]
        view.addSubview(spinner)
        spinner.startAnimating()
        Task { @MainActor in
            await start()
            spinner.removeFromSuperview()
            loading = false
        }
    }

    override func viewDidAppear(_ animated: Bool) {
        super.viewDidAppear(animated)
        // Controllers report to us only while our view is first responder.
        view.becomeFirstResponder()
    }

    private func start() async {
        let size = metal.pixels
        guard let game = await Game.load(layer: metal.metalLayer, width: size.width, height: size.height) else {
            fatalError("The game did not start; see the log.")
        }
        self.game = game
        FrameHistory.event(.controls)
        // Loading spans scene transitions. Reconcile the delegate's last
        // callback with this window before arming the display clock.
        if let scene = view.window?.windowScene {
            active = scene.activationState == .foregroundActive
        }
        let link = CADisplayLink(target: self, selector: #selector(tick))
        link.isPaused = !active
        link.add(to: .main, forMode: .common)
        self.link = link
        FrameHistory.event(active ? .linked : .waiting)
    }

    @objc private func tick(_ link: CADisplayLink) {
        guard active, let game else { return }
        #if targetEnvironment(simulator)
            if game.couchTrace?.awaitingCapture == true { return }
        #endif
        let entered = rallyTrace != nil ? CACurrentMediaTime() : nil
        let target = link.targetTimestamp
        defer {
            if let entered {
                rallyTrace?.record(target: target, entered: entered,
                                   returned: CACurrentMediaTime(), period: link.duration) { line in
                    line.withCString { writeLog(level: 3, text: $0, length: UInt32(line.utf8.count)) }
                }
            }
        }
        let first = firstTick
        if first {
            firstTick = false
            FrameHistory.event(.tick)
        }
        let size = metal.pixels
        game.displayPeriod(link.duration, width: size.width, height: size.height)
        let feedback = game.show(at: target, width: size.width, height: size.height)

        if first { FrameHistory.event(.returned) }

        let systemBack = feedback.flags & GUNS_FEEDBACK_SYSTEM_BACK != 0
        if Game.checkingBase {
            var phase = systemBack ? "front" : (feedback.flags & GUNS_FEEDBACK_QUIET != 0 ? "paused" : "playing")
            #if targetEnvironment(simulator)
                if let trace = game.couchTrace { phase = trace.result }
            #endif
            if metal.accessibilityValue != phase {
                metal.isAccessibilityElement = true
                metal.accessibilityIdentifier = "game-state"
                metal.accessibilityValue = phase
            }
        }
        // Never change hands while Back is down, or one press would be seen by both sides.
        if controllerUserInteractionEnabled != systemBack, !game.controls.backIsDown, systemPresses.isEmpty {
            controllerUserInteractionEnabled = systemBack
        }
        let awake = feedback.flags & GUNS_FEEDBACK_KEEP_AWAKE != 0
        if UIApplication.shared.isIdleTimerDisabled != awake {
            UIApplication.shared.isIdleTimerDisabled = awake
        }
    }

    func enter() {
        active = true
        FrameHistory.event(.active)
        link?.isPaused = false
        if link != nil { FrameHistory.event(.linked) }
    }

    func leave() {
        active = false
        firstTick = true
        rallyTrace = nil // Never include time spent suspended in a rally trace.
        link?.isPaused = true
        FrameHistory.event(.inactive)
        systemPresses.removeAll()
        game?.leave()
    }

    // MARK: Presses, which arrive here from controllers only while the system owns Back

    override func pressesBegan(_ presses: Set<UIPress>, with event: UIPressesEvent?) {
        let rest = presses.filter { !press($0, down: true) }
        if !rest.isEmpty { super.pressesBegan(rest, with: event) }
    }

    override func pressesEnded(_ presses: Set<UIPress>, with event: UIPressesEvent?) {
        let rest = presses.filter { !press($0, down: false) }
        if !rest.isEmpty { super.pressesEnded(rest, with: event) }
    }

    override func pressesCancelled(_ presses: Set<UIPress>, with event: UIPressesEvent?) {
        let rest = presses.filter { !press($0, down: false) }
        if !rest.isEmpty { super.pressesCancelled(rest, with: event) }
    }

    /// True if the game took it. On the title, Back is left for the system.
    private func press(_ press: UIPress, down: Bool) -> Bool {
        let button: UInt32
        switch press.type {
        case .menu:
            let key = ObjectIdentifier(press)
            if down && controllerUserInteractionEnabled {
                systemPresses.insert(key)
                return false
            }
            if !down && systemPresses.remove(key) != nil { return false }
            button = GUNS_BUTTON_MENU
        case .select: button = GUNS_BUTTON_A
        case .playPause: button = GUNS_BUTTON_PLAY_PAUSE
        case .upArrow: button = GUNS_BUTTON_UP
        case .downArrow: button = GUNS_BUTTON_DOWN
        case .leftArrow: button = GUNS_BUTTON_LEFT
        case .rightArrow: button = GUNS_BUTTON_RIGHT
        default: return false
        }
        game?.controls.press(button, down: down, key: ObjectIdentifier(press))
        return true
    }
}

/// A view whose layer is what the game draws on.
final class MetalView: UIView {
    override class var layerClass: AnyClass { CAMetalLayer.self }
    override var canBecomeFirstResponder: Bool { true }
    var metalLayer: CAMetalLayer { layer as! CAMetalLayer }

    /// Read for every picture, because the player can change the television's resolution at any time.
    var pixels: (width: UInt32, height: UInt32) {
        let scale = traitCollection.displayScale
        return (UInt32(bounds.width * scale), UInt32(bounds.height * scale))
    }
}
