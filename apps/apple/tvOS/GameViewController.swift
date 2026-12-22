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
    private var link: CADisplayLink?
    private var metal: MetalView { view as! MetalView }

    override func loadView() { view = MetalView() }

    override func viewDidLayoutSubviews() {
        super.viewDidLayoutSubviews()
        if game == nil, view.bounds.width > 0 { start() }
    }

    override func viewDidAppear(_ animated: Bool) {
        super.viewDidAppear(animated)
        // Controllers report to us only while our view is first responder.
        view.becomeFirstResponder()
    }

    private func start() {
        let size = metal.pixels
        guard let game = Game(layer: metal.metalLayer, width: size.width, height: size.height, flags: 0) else {
            fatalError("The game did not start; see the log.")
        }
        self.game = game
        let link = CADisplayLink(target: self, selector: #selector(tick))
        link.add(to: .main, forMode: .common)
        self.link = link
    }

    @objc private func tick(_ link: CADisplayLink) {
        guard let game else { return }
        let size = metal.pixels
        let feedback = game.show(at: link.targetTimestamp, width: size.width, height: size.height)

        let systemBack = feedback.flags & GUNS_FEEDBACK_SYSTEM_BACK != 0
        // Never change hands while Back is down, or one press would be seen by both sides.
        if controllerUserInteractionEnabled != systemBack, !game.controls.backIsDown {
            controllerUserInteractionEnabled = systemBack
        }
        let awake = feedback.flags & GUNS_FEEDBACK_KEEP_AWAKE != 0
        if UIApplication.shared.isIdleTimerDisabled != awake {
            UIApplication.shared.isIdleTimerDisabled = awake
        }
    }

    func enter() { link?.isPaused = false }

    func leave() {
        link?.isPaused = true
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
        case .menu where !controllerUserInteractionEnabled: button = GUNS_BUTTON_MENU
        case .select: button = GUNS_BUTTON_A
        case .playPause: button = GUNS_BUTTON_PLAY_PAUSE
        case .upArrow: button = GUNS_BUTTON_UP
        case .downArrow: button = GUNS_BUTTON_DOWN
        case .leftArrow: button = GUNS_BUTTON_LEFT
        case .rightArrow: button = GUNS_BUTTON_RIGHT
        default: return false
        }
        game?.controls.press(button, down: down)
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
