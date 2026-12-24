import GameController

#if os(tvOS)

/// The Apple TV remote as a game controller: held sideways with the ring under one thumb, and upright in menus.
///
/// This file needs nothing but GameController. Copy it into any game (MIT, as the rest of this repository):
///
///     let remote = SidewaysRemote(controller)      // nil for a proper controller
///     remote.changed = { button, down in ... }     // every press and release, as the remote has them
///     let stick = remote.stick(ringOn: .left)      // each picture: right and up, -1...1, as the player sees it
///
/// What each control should do in a game is in docs/game/remote.md.
@MainActor
final class SidewaysRemote {
    /// Named as they lie when the remote is upright.
    enum Button: CaseIterable { case up, down, left, right, middle, playPause, back }
    /// Which hand has the ring.
    enum End { case left, right }

    /// A thumb nearer to the middle than this asks for nothing, and one that only rests at the edge asks for this much.
    static let middle: Float = 0.35
    static let rests: Float = 0.70

    private let pad: GCMicroGamepad
    /// What a press on the first remote, whose glass clicks as one piece, was when it went down.
    private var glass: Button?
    private(set) var held: Set<Button> = []
    var changed: ((Button, Bool) -> Void)?

    init?(_ controller: GCController) {
        guard controller.extendedGamepad == nil, let pad = controller.microGamepad else { return nil }
        self.pad = pad
        // Where the thumb is, not how far it has slid; and turned by us, who know how it is held.
        pad.reportsAbsoluteDpadValues = true
        pad.allowsRotation = false
        let profile = controller.physicalInputProfile
        if let ring = profile.dpads[GCInputDirectionalCardinalDpad] {
            watch(ring.up, .up)
            watch(ring.down, .down)
            watch(ring.left, .left)
            watch(ring.right, .right)
            watch(profile.buttons[GCInputDirectionalCenterButton] ?? pad.buttonA, .middle)
        } else {
            pad.buttonA.pressedChangedHandler = { [weak self] _, _, down in
                MainActor.assumeIsolated { self?.clicked(down) }
            }
        }
        watch(pad.buttonX, .playPause)
        watch(pad.buttonMenu, .back)
    }

    private func watch(_ button: GCControllerButtonInput, _ name: Button) {
        button.pressedChangedHandler = { [weak self] _, _, down in
            MainActor.assumeIsolated { self?.press(name, down) }
        }
    }

    private func press(_ button: Button, _ down: Bool) {
        if down { held.insert(button) } else { held.remove(button) }
        changed?(button, down)
    }

    /// Near the edge of the glass it is the ring, and elsewhere the middle.
    private func clicked(_ down: Bool) {
        if !down {
            if let glass { press(glass, false) }
            glass = nil
            return
        }
        var button = Button.middle
        if let thumb, (thumb.x * thumb.x + thumb.y * thumb.y).squareRoot() > 0.5 {
            button = abs(thumb.x) > abs(thumb.y) ? (thumb.x > 0 ? .right : .left) : (thumb.y > 0 ? .up : .down)
        }
        glass = button
        press(button, true)
    }

    /// Where the thumb lies, right and up as the remote has them. An untouched pad reads exactly zero.
    var thumb: SIMD2<Float>? {
        let at = SIMD2(pad.dpad.xAxis.value, pad.dpad.yAxis.value)
        return at == .zero ? nil : at
    }

    /// Right and up as the player sees them while it is held sideways. A thumb that rests on the ring is gentle, and one that
    /// presses it goes all the way.
    func stick(ringOn end: End) -> SIMD2<Float> {
        let at = thumb ?? .zero
        let far = (at.x * at.x + at.y * at.y).squareRoot()
        var way = at
        var most: Float = 1
        if held.isDisjoint(with: [.up, .down, .left, .right]) {
            guard far > Self.middle else { return .zero }
            most = Self.rests * min((far - Self.middle) / (1 - Self.middle), 1)
        } else if far <= Self.middle {
            way = SIMD2(
                (held.contains(.right) ? 1 : 0) - (held.contains(.left) ? 1 : 0),
                (held.contains(.up) ? 1 : 0) - (held.contains(.down) ? 1 : 0))
        }
        let long = (way.x * way.x + way.y * way.y).squareRoot()
        guard long > 0 else { return .zero }
        way *= most / long
        return end == .left ? SIMD2(-way.y, way.x) : SIMD2(way.y, -way.x)
    }

    /// Lets go of everything, for when the app goes away in the middle of a press.
    func release() {
        held = []
        glass = nil
    }
}

#endif
