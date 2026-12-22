import CoreHaptics
import GameController

/// A gamepad's two motors, driven like a volume control: one endless buzz each, turned up and down.
/// Pads without motors, or that the system cannot rumble, simply have none of these.
@MainActor
final class Rumble {
    private let heavy: Motor
    private let light: Motor?

    init?(_ haptics: GCDeviceHaptics) {
        let sides = haptics.supportedLocalities.isSuperset(of: [.leftHandle, .rightHandle])
        guard let heavy = Motor(haptics, sides ? .leftHandle : .default) else { return nil }
        self.heavy = heavy
        light = sides ? Motor(haptics, .rightHandle) : nil
    }

    func set(low: Float, high: Float) {
        heavy.set(light == nil ? max(low, high) : low)
        light?.set(high)
    }
}

@MainActor
private final class Motor {
    private let engine: CHHapticEngine
    private var player: (any CHHapticPatternPlayer)?
    private var strength: Float = 0

    init?(_ haptics: GCDeviceHaptics, _ place: GCHapticsLocality) {
        guard let engine = haptics.createEngine(withLocality: place) else { return nil }
        self.engine = engine
        engine.playsHapticsOnly = true
        // Both arrive on a thread of the haptic server's choosing.
        engine.stoppedHandler = { @Sendable [weak self] _ in
            Task { @MainActor [weak self] in self?.player = nil }
        }
        engine.resetHandler = { @Sendable [weak self] in
            Task { @MainActor [weak self] in self?.player = nil }
        }
    }

    func set(_ wanted: Float) {
        guard wanted != strength, (wanted == 0) != (strength == 0) || abs(wanted - strength) > 0.03
        else { return }
        strength = wanted
        do {
            if wanted == 0 {
                try player?.stop(atTime: CHHapticTimeImmediate)
                player = nil
                return
            }
            if player == nil {
                try engine.start()
                let buzz = CHHapticEvent(
                    eventType: .hapticContinuous,
                    parameters: [CHHapticEventParameter(parameterID: .hapticIntensity, value: 1)],
                    relativeTime: 0, duration: TimeInterval(GCHapticDurationInfinite))
                player = try engine.makePlayer(with: CHHapticPattern(events: [buzz], parameters: []))
                try level(wanted)
                try player?.start(atTime: CHHapticTimeImmediate)
            } else {
                try level(wanted)
            }
        } catch {
            player = nil // rumble is a nicety: try again at the next change
        }
    }

    private func level(_ value: Float) throws {
        let level = CHHapticDynamicParameter(
            parameterID: .hapticIntensityControl, value: value, relativeTime: 0)
        try player?.sendParameters([level], atTime: CHHapticTimeImmediate)
    }
}
