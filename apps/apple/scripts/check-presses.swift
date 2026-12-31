// From apps/apple, compile with tvOS/PressOwners.swift and run the resulting executable.
@main
struct CheckPresses {
    final class Press {}

    static func main() {
        let left = Press(), right = Press(), other = Press()
        defer { withExtendedLifetime((left, right, other)) {} }
        let a = ObjectIdentifier(left), b = ObjectIdentifier(right), c = ObjectIdentifier(other)
        var presses = PressOwners()

        // Both players hold the same direction. The last one to move is now the second.
        precondition(presses.begin(a, player: 2, button: 8))
        precondition(presses.begin(b, player: 3, button: 8))
        precondition(!presses.begin(a, player: 3, button: 8))
        precondition(presses.end(a) == .init(player: 2, button: 8))
        precondition(presses.end(a) == nil)
        precondition(presses.end(b) == .init(player: 3, button: 8))

        // Overlapping presses for one player: neither release nor repeat early.
        precondition(presses.begin(a, player: 2, button: 1))
        precondition(!presses.begin(b, player: 2, button: 1))
        precondition(presses.end(b) == nil)
        precondition(presses.end(a) == .init(player: 2, button: 1))

        // A replacement gets a new number. Late cancellation cannot release its Back button.
        precondition(presses.begin(a, player: 2, button: 4))
        precondition(presses.begin(b, player: 3, button: 2))
        presses.keep { $0 == 3 }
        precondition(presses.begin(c, player: 4, button: 4))
        precondition(presses.end(a) == nil)
        precondition(presses.end(c) == .init(player: 4, button: 4))
        precondition(presses.end(b) == .init(player: 3, button: 2))
        print("System presses stayed with their controllers")
    }
}
