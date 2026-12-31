// From the repository root, build with swiftc -swift-version 6 -I core/crates/guns-ffi/include
// apps/apple/Shared/{Controls,Rumble}.swift apps/apple/scripts/check-reconnect.swift -o /tmp/check-reconnect
import GameController
import GunsCore

@main
struct CheckReconnect {
    @MainActor
    static func main() async throws {
        for seat in 0...1 {
            for tap in [false, true] {
                try await check(seat: seat, tap: tap)
            }
        }
        print("Both seats passed held and tapped confirm, partner throttle and fresh press checks")
    }

    @MainActor
    static func check(seat: Int, tap: Bool) async throws {
        let notifications = NotificationCenter()
        let first = GCController.withExtendedGamepad()
        let second = GCController.withExtendedGamepad()
        let pads = seat == 0 ? [first, second] : [second, first]
        var reads = 0
        let controls = Controls {
            reads += 1
            return reads == 1 ? pads : Array(pads.reversed())
        }
        controls.start(notifications: notifications)
        func read(returned: UInt32? = nil) -> [GunsHeld] {
            var frame = GunsFrame()
            controls.read(into: &frame)
            let expected = returned.map { id in
                withUnsafeBytes(of: frame.held) {
                    $0.bindMemory(to: GunsHeld.self).prefix(Int(frame.count)).firstIndex { $0.id == id }!
                }
            }
            precondition(frame.reconnected == (expected.map { UInt32(1) << $0 } ?? 0))
            return withUnsafeBytes(of: frame.held) {
                $0.bindMemory(to: GunsHeld.self).prefix(Int(frame.count)).filter { $0.input.device == GUNS_DEVICE_PAD }
            }
        }
        let ids = read().map(\.id)
        precondition(ids.count == 2 && ids[0] != ids[1])
        first.extendedGamepad!.leftTrigger.setValue(1)
        first.extendedGamepad!.buttonA.setValue(1)
        if tap { first.extendedGamepad!.buttonA.setValue(0) }
        second.extendedGamepad!.buttonX.setValue(1)
        second.extendedGamepad!.rightTrigger.setValue(0.75)
        try await Task.sleep(for: .milliseconds(100))

        // Both objects are already back when the main queue processes the disconnect.
        notifications.post(name: .GCControllerDidDisconnect, object: first)
        notifications.post(name: .GCControllerDidConnect, object: first)
        for _ in 0..<100 where reads < 3 { try await Task.sleep(for: .milliseconds(10)) }
        precondition(reads == 3)
        let after = read(returned: ids[seat])
        precondition(after[seat].input.left_trigger == 1)
        precondition(after.map(\.id) == ids)
        precondition(after[1 - seat].input.buttons == GUNS_BUTTON_X && after[1 - seat].input.pressed == GUNS_BUTTON_X)
        precondition(after[1 - seat].input.right_trigger == 0.75)
        guard after[seat].input.buttons == 0 && after[seat].input.pressed == 0 else {
            print("Stale confirm on returning pad", after[seat].input.buttons, after[seat].input.pressed)
            exit(1)
        }
        first.extendedGamepad!.leftTrigger.setValue(0)
        first.extendedGamepad!.buttonA.setValue(0)
        try await Task.sleep(for: .milliseconds(100))
        precondition(read().allSatisfy { $0.input.pressed == 0 })
        first.extendedGamepad!.buttonA.setValue(1)
        try await Task.sleep(for: .milliseconds(100))
        precondition(read()[seat].input.pressed == GUNS_BUTTON_A)
        precondition(read()[seat].input.pressed == 0)
    }
}
