/// A system press keeps the controller it began on, even if somebody else moves a stick.
/// Controller numbers are never reused. Keep neither the controller nor the UIKit event alive.
struct PressOwners {
    struct Held: Equatable {
        let player: UInt32
        let button: UInt32
    }

    private var active: [ObjectIdentifier: Held] = [:]

    mutating func begin(_ key: ObjectIdentifier, player: UInt32, button: UInt32) -> Bool {
        guard active[key] == nil else { return false }
        let held = Held(player: player, button: button)
        let first = !active.values.contains(held)
        active[key] = held
        return first
    }

    mutating func end(_ key: ObjectIdentifier) -> Held? {
        guard let held = active.removeValue(forKey: key), !active.values.contains(held) else { return nil }
        return held
    }

    mutating func keep(_ connected: (UInt32) -> Bool) {
        active = active.filter { connected($0.value.player) }
    }
}
