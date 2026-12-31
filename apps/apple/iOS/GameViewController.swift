import CoreMotion
import GunsCore
import UIKit

/// Gives the game a screen, a 60 Hz clock, multi-touch, motion sensors and native touch controls.
final class GameViewController: UIViewController {
    private var game: Game?
    private var stormRequested = false

    func flyStorm() {
        if let game { game.stormWings() } else { stormRequested = true }
    }
    private var link: CADisplayLink?
    private let motion = CMMotionManager()
    private let overlay = TouchOverlay()
    private var shownControls = GunsControls()
    private var fingers: [ObjectIdentifier: (id: UInt32, on: UInt32)] = [:]
    private var nextFinger: UInt32 = 1
    private var away = false
    private var metal: MetalView { view as! MetalView }

    override var supportedInterfaceOrientations: UIInterfaceOrientationMask { .landscape }
    override var prefersStatusBarHidden: Bool { true }
    // Keeping the home indicator dimmed instead of auto-hiding avoids flicker on every touch.
    override var prefersHomeIndicatorAutoHidden: Bool { false }
    override var preferredScreenEdgesDeferringSystemGestures: UIRectEdge { .all }

    override func loadView() {
        let view = MetalView()
        overlay.frame = view.bounds
        overlay.autoresizingMask = [.flexibleWidth, .flexibleHeight]
        view.addSubview(overlay)
        self.view = view
    }

    override func viewDidLayoutSubviews() {
        super.viewDidLayoutSubviews()
        if game == nil, view.bounds.width > 0 { start() }
        reportGlass()
    }

    override func viewSafeAreaInsetsDidChange() {
        super.viewSafeAreaInsetsDidChange()
        reportGlass()
    }

    override func viewDidAppear(_ animated: Bool) {
        super.viewDidAppear(animated)
        view.becomeFirstResponder()
    }

    private func start() {
        let size = metal.pixels
        guard let game = Game(layer: metal.metalLayer, width: size.width, height: size.height, flags: GUNS_START_PHONE) else {
            fatalError("The game did not start; see the log.")
        }
        self.game = game
        if stormRequested { flyStorm() }
        reportGlass()
        if motion.isDeviceMotionAvailable {
            game.canTilt()
            startMotion()
        }
        let link = CADisplayLink(target: self, selector: #selector(tick))
        link.preferredFrameRateRange = CAFrameRateRange(minimum: 60, maximum: 60, preferred: 60)
        link.add(to: .main, forMode: .common)
        self.link = link
    }

    private func reportGlass() {
        guard let game, view.bounds.width > 0, view.bounds.height > 0 else { return }
        let b = view.bounds
        let s = view.safeAreaInsets
        game.glass(
            wide: Float(b.width), tall: Float(b.height),
            left: Float(s.left), top: Float(s.top), right: Float(s.right), bottom: Float(s.bottom))
    }

    private func startMotion() {
        guard motion.isDeviceMotionAvailable, !motion.isDeviceMotionActive else { return }
        motion.deviceMotionUpdateInterval = 1.0 / 60.0
        motion.startDeviceMotionUpdates(using: .xArbitraryZVertical)
    }

    /// Anticlockwise degrees from portrait: 90 with the home bar on the right, 270 on the left.
    private var screenAngle: Double {
        switch view.window?.windowScene?.interfaceOrientation {
        case .landscapeRight: 90
        case .landscapeLeft: 270
        case .portraitUpsideDown: 180
        default: 0
        }
    }

    @objc private func tick(_ link: CADisplayLink) {
        guard let game else { return }
        if let sample = motion.deviceMotion {
            let r = sample.attitude.rotationMatrix
            let axes = GunsAxes(
                right: (Float(r.m11), Float(r.m21), Float(r.m31)),
                top: (Float(r.m12), Float(r.m22), Float(r.m32)),
                out: (Float(r.m13), Float(r.m23), Float(r.m33)))
            game.feel(at: sample.timestamp, axes: axes, turned: screenAngle)
        }
        let size = metal.pixels
        let feedback = game.show(at: link.targetTimestamp, width: size.width, height: size.height)
        shownControls = game.touchControls()
        overlay.update(shownControls)

        let awake = feedback.flags & GUNS_FEEDBACK_KEEP_AWAKE != 0
        if UIApplication.shared.isIdleTimerDisabled != awake {
            UIApplication.shared.isIdleTimerDisabled = awake
        }
    }

    func enter() {
        away = false
        link?.isPaused = false
        if game != nil { startMotion() }
    }

    func leave() {
        guard !away else { return }
        away = true
        link?.isPaused = true
        if motion.isDeviceMotionActive {
            motion.stopDeviceMotionUpdates()
            game?.stopFeeling()
        }
        fingers.removeAll()
        overlay.setPressed([])
        UIApplication.shared.isIdleTimerDisabled = false
        game?.leave()
    }

    // MARK: Multi-touch

    override func touchesBegan(_ touches: Set<UITouch>, with event: UIEvent?) {
        send(touches, phase: GUNS_TOUCH_DOWN)
    }

    override func touchesMoved(_ touches: Set<UITouch>, with event: UIEvent?) {
        send(touches, phase: GUNS_TOUCH_MOVE)
    }

    override func touchesEnded(_ touches: Set<UITouch>, with event: UIEvent?) {
        send(touches, phase: GUNS_TOUCH_UP)
    }

    override func touchesCancelled(_ touches: Set<UITouch>, with event: UIEvent?) {
        send(touches, phase: GUNS_TOUCH_LOST)
    }

    private func send(_ touches: Set<UITouch>, phase: UInt32) {
        guard let game else { return }
        var list: [GunsTouch] = []
        list.reserveCapacity(touches.count)
        for touch in touches {
            let key = ObjectIdentifier(touch)
            let point = touch.location(in: view)
            let entry: (id: UInt32, on: UInt32)
            if phase == GUNS_TOUCH_DOWN {
                entry = (nextFinger, target(at: point))
                nextFinger &+= 1
                fingers[key] = entry
            } else if let existing = fingers[key] {
                entry = existing
                if phase == GUNS_TOUCH_UP || phase == GUNS_TOUCH_LOST {
                    fingers.removeValue(forKey: key)
                }
            } else {
                continue
            }
            list.append(GunsTouch(
                finger: entry.id, phase: phase, on: entry.on,
                x: Float(point.x), y: Float(point.y), time: touch.timestamp))
        }
        game.touch(list)
        overlay.setPressed(Set(fingers.values.map(\.on)))
    }

    private func target(at point: CGPoint) -> UInt32 {
        guard shownControls.buttons != GUNS_BUTTONS_NONE else { return GUNS_ON_PICTURE }
        let items: [(UInt32, (Float, Float, Float, Float))] = [
            (GUNS_ON_FASTER, shownControls.faster),
            (GUNS_ON_SLOWER, shownControls.slower),
            (GUNS_ON_VIEW, shownControls.view),
            (shownControls.buttons == GUNS_BUTTONS_FIGHT ? GUNS_ON_BRAKE : GUNS_ON_WHEELS, shownControls.wheels),
            (GUNS_ON_CENTRE, shownControls.centre),
            (GUNS_ON_LEVER, shownControls.lever),
        ]
        for (on, box) in items where cgRect(box).contains(point) { return on }
        return GUNS_ON_PICTURE
    }
}

/// A view whose layer is what the game draws on.
final class MetalView: UIView {
    override class var layerClass: AnyClass { CAMetalLayer.self }
    override var canBecomeFirstResponder: Bool { true }
    var metalLayer: CAMetalLayer { layer as! CAMetalLayer }

    override init(frame: CGRect) {
        super.init(frame: frame)
        backgroundColor = .black
        isMultipleTouchEnabled = true
    }

    required init?(coder: NSCoder) { return nil }

    override func layoutSubviews() {
        super.layoutSubviews()
        let scale = traitCollection.displayScale > 0 ? traitCollection.displayScale : 1
        if metalLayer.contentsScale != scale { metalLayer.contentsScale = scale }
    }

    var pixels: (width: UInt32, height: UInt32) {
        let scale = traitCollection.displayScale > 0 ? traitCollection.displayScale : 1
        return (
            UInt32(max(1, (bounds.width * scale).rounded())),
            UInt32(max(1, (bounds.height * scale).rounded()))
        )
    }
}

/// A material behind each control, never over the outside view or the flight instruments.
/// The Metal view still handles each finger, including a held pull while using the gun.
private final class FlightKey: UIVisualEffectView {
    let label = UILabel()
    private var radius: CGFloat = -1
    private var held: UIColor?
    private var limit = false

    init(_ text: String, size: CGFloat = 11, weight: UIFont.Weight = .semibold) {
        super.init(effect: nil)
        isUserInteractionEnabled = false
        overrideUserInterfaceStyle = .dark
        label.font = .systemFont(ofSize: size, weight: weight)
        label.text = text
        label.textAlignment = .center
        label.clipsToBounds = true
        contentView.addSubview(label)
        let center = NotificationCenter.default
        for change in [UIAccessibility.reduceTransparencyStatusDidChangeNotification,
                       UIAccessibility.darkerSystemColorsStatusDidChangeNotification] {
            center.addObserver(self, selector: #selector(updateMaterial), name: change, object: nil)
        }
        updateMaterial()
    }

    required init?(coder: NSCoder) { return nil }

    override func layoutSubviews() {
        super.layoutSubviews()
        label.frame = contentView.bounds
    }

    func shape(_ value: CGFloat) {
        guard value != radius else { return }
        radius = value
        // The solid pressed and high-contrast fills need the same outline as the glass.
        label.layer.cornerRadius = value
        if #available(iOS 26.0, *) {
            cornerConfiguration = .uniformCorners(radius: .fixed(Double(value)))
        } else {
            layer.cornerRadius = value
            clipsToBounds = true
        }
    }

    @objc private func updateMaterial() {
        let opaque = UIAccessibility.isReduceTransparencyEnabled || UIAccessibility.isDarkerSystemColorsEnabled
        if opaque {
            effect = nil
        } else if #available(iOS 26.0, *) {
            let glass = UIGlassEffect(style: .regular)
            glass.tintColor = UIColor(red: 0.06, green: 0.13, blue: 0.21, alpha: 0.38)
            effect = glass
        } else {
            effect = UIBlurEffect(style: .systemThinMaterialDark)
        }
        layer.borderWidth = opaque ? 1.5 : 0.75
        paint()
    }

    func press(_ color: UIColor?) {
        guard color != held else { return }
        held = color
        paint()
    }

    func atLimit(_ value: Bool) {
        guard value != limit else { return }
        limit = value
        paint()
    }

    private func paint() {
        let opaque = UIAccessibility.isReduceTransparencyEnabled || UIAccessibility.isDarkerSystemColorsEnabled
        let ink = limit ? UIColor.systemOrange : .white
        label.textColor = held == nil ? ink : .black
        label.backgroundColor = held ?? UIColor(white: 0.015, alpha: opaque ? 1 : 0.25)
        layer.borderColor = ink.withAlphaComponent(limit || opaque ? 1 : 0.42).cgColor
    }
}

/// Draws the translucent on-glass buttons and lever at the exact rectangles `guns_controls` asks for.
/// Disappears whenever the game reports `GUNS_BUTTONS_NONE` (menus, or while a controller is in use).
private final class TouchOverlay: UIView {
    private static let heldFill = UIColor(red: 214/255, green: 236/255, blue: 250/255, alpha: 1)
    private let faster = FlightKey("+", size: 28, weight: .light)
    private let slower = FlightKey("\u{2212}", size: 28, weight: .light)
    private let pairTitle = TouchOverlay.makeCaption()
    private let viewButton = FlightKey("VIEW")
    private let wheelsButton = FlightKey("WHEELS")
    private let centreButton = FlightKey("CENTRE")
    private let track = UIView()
    private let detent = UIView()
    private let fullStop = UIView()
    private let idleStop = UIView()
    private let brakeStop = UIView()
    private let burnerRange = UIView()
    private let handle = FlightKey("", weight: .bold)
    private let leverTitle = TouchOverlay.makeCaption()

    private var pressed: Set<UInt32> = []

    override init(frame: CGRect) {
        super.init(frame: frame)
        isUserInteractionEnabled = false
        backgroundColor = .clear
        isOpaque = false
        isHidden = true

        track.backgroundColor = UIColor(white: 1, alpha: 0.40)
        track.layer.shadowColor = UIColor.black.cgColor
        track.layer.shadowOpacity = 0.5
        track.layer.shadowRadius = 2
        track.layer.shadowOffset = .zero

        detent.backgroundColor = UIColor(white: 1, alpha: 0.65)

        fullStop.backgroundColor = .systemOrange
        idleStop.backgroundColor = detent.backgroundColor
        brakeStop.backgroundColor = .systemOrange
        burnerRange.backgroundColor = .systemOrange
        handle.shape(10)

        leverTitle.text = "POWER"

        for child in [track, burnerRange, detent, fullStop, idleStop, brakeStop, handle, leverTitle,
                      faster, slower, pairTitle, viewButton, wheelsButton, centreButton] {
            child.isHidden = true
            addSubview(child)
        }
    }

    required init?(coder: NSCoder) { return nil }

    func setPressed(_ down: Set<UInt32>) {
        guard down != pressed else { return }
        pressed = down
        paintButtons()
    }

    private var fighting = false

    private func paintButtons() {
        func paint(_ key: FlightKey, _ control: UInt32, _ active: UIColor = TouchOverlay.heldFill) {
            key.press(pressed.contains(control) ? active : nil)
        }
        paint(faster, GUNS_ON_FASTER)
        paint(slower, GUNS_ON_SLOWER)
        paint(wheelsButton, fighting ? GUNS_ON_BRAKE : GUNS_ON_WHEELS, fighting ? .systemOrange : Self.heldFill)
        paint(viewButton, GUNS_ON_VIEW)
        paint(centreButton, GUNS_ON_CENTRE)
        paint(handle, GUNS_ON_LEVER)
    }

    func update(_ c: GunsControls) {
        if c.buttons == GUNS_BUTTONS_NONE {
            if !isHidden { isHidden = true }
            return
        }
        if isHidden { isHidden = false }

        let fight = c.buttons == GUNS_BUTTONS_FIGHT
        if fighting != fight {
            fighting = fight
            paintButtons()
            wheelsButton.label.text = fight ? "BRAKE" : "WHEELS"
            faster.label.text = fight ? "GUN" : "+"
            slower.label.text = fight ? "LOCK" : "\u{2212}"
            let face = UIFont.systemFont(ofSize: fight ? 12 : 28, weight: fight ? .bold : .light)
            faster.label.font = face
            slower.label.font = face
        }
        let fastBox = place(faster, c.faster, round: true)
        let slowBox = place(slower, c.slower, round: true)
        let title = c.title.map { String(cString: $0) } ?? ""
        if !fight, !title.isEmpty, !fastBox.isNull {
            pairTitle.text = title
            let y = slowBox.isNull ? fastBox.maxY + 10 : (fastBox.maxY + slowBox.minY) * 0.5 - 8
            pairTitle.frame = CGRect(x: fastBox.midX - 44, y: y, width: 88, height: 16)
            pairTitle.isHidden = false
        } else {
            pairTitle.isHidden = true
        }

        _ = place(viewButton, c.view, round: false)
        _ = place(wheelsButton, c.wheels, round: fight)
        _ = place(centreButton, c.centre, round: false)

        let leverBox = cgRect(c.lever)
        let trackBox = cgRect(c.track)
        let handleBox = cgRect(c.handle)
        let showLever = !leverBox.isNull && !trackBox.isNull && !handleBox.isNull
        track.isHidden = !showLever
        burnerRange.isHidden = !showLever || !fight
        detent.isHidden = !showLever
        fullStop.isHidden = !showLever || !fight
        idleStop.isHidden = !showLever || !fight
        brakeStop.isHidden = !showLever || !fight
        handle.isHidden = !showLever
        leverTitle.isHidden = !showLever
        if showLever {
            track.frame = trackBox
            track.layer.cornerRadius = trackBox.width * 0.5
            detent.frame = CGRect(x: trackBox.midX - 11, y: trackBox.midY - 1, width: 22, height: 2)
            fullStop.frame = detent.frame.offsetBy(dx: 0, dy: -trackBox.height * 0.5)
            idleStop.frame = detent.frame.offsetBy(dx: 0, dy: trackBox.height * 0.25)
            brakeStop.frame = detent.frame.offsetBy(dx: 0, dy: trackBox.height * 0.5)
            burnerRange.frame = CGRect(x: trackBox.minX, y: trackBox.minY, width: trackBox.width, height: trackBox.height * 0.5)
            handle.frame = handleBox
            handle.label.text = fight ? title : nil
            let limit = fight && (title == "AB" || title == "BRAKE")
            handle.atLimit(limit)
            leverTitle.frame = CGRect(x: leverBox.minX - 6, y: leverBox.maxY - 15, width: leverBox.width + 12, height: 14)
        }
    }

    private func place(_ label: FlightKey, _ raw: (Float, Float, Float, Float), round: Bool) -> CGRect {
        let box = cgRect(raw)
        if box.isNull {
            label.isHidden = true
            return .null
        }
        label.isHidden = false
        if label.frame != box { label.frame = box }
        label.shape(round ? box.height * 0.5 : 14)
        return box
    }

    private static func makeCaption() -> UILabel {
        let label = UILabel()
        label.font = .systemFont(ofSize: 10, weight: .medium)
        label.textColor = .white
        label.textAlignment = .center
        label.layer.shadowColor = UIColor.black.cgColor
        label.layer.shadowOpacity = 1
        label.layer.shadowRadius = 1.5
        label.layer.shadowOffset = CGSize(width: 0, height: 0.5)
        label.clipsToBounds = false
        return label
    }
}

private func cgRect(_ raw: (Float, Float, Float, Float)) -> CGRect {
    raw.2 > 0 && raw.3 > 0
        ? CGRect(x: CGFloat(raw.0), y: CGFloat(raw.1), width: CGFloat(raw.2), height: CGFloat(raw.3))
        : .null
}
