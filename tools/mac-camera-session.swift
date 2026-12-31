// Exercise the actual view without opening a window, camera, audio or permission dialog.
import AppKit
import GunsCore
import QuartzCore

@MainActor final class Game {
    static let isDemo = false
    let controls = Controls()
    init?(layer: CAMetalLayer, width: UInt32, height: UInt32, flags: UInt32) { fatalError() }
    func show(at time: Double, width: UInt32, height: UInt32) -> GunsFeedback { fatalError() }
    func headPose(_ x: Double = 0, _ y: Double = 0, reset: Bool = false) {}
    func leave() {}
}

@MainActor final class HeadCamera {
    static var requests = [HeadCamera]()
    typealias Pose = (right: Double, up: Double, time: Double)
    let update: @MainActor @Sendable (HeadCamera, Pose?) -> Void
    var reply: CheckedContinuation<Bool, Never>?
    var starts = 0, stops = 0
    init(update: @escaping @MainActor @Sendable (HeadCamera, Pose?) -> Void) { self.update = update }
    func requestAccess() async -> Bool {
        await withCheckedContinuation { reply = $0; Self.requests.append(self) }
    }
    func grant() { reply!.resume(returning: true); reply = nil }
    func recenter() {}
    func start() { starts += 1 }
    func stop() { stops += 1 }
}

@main @MainActor struct CameraSession {
    static func main() async {
        NSApplication.shared.setActivationPolicy(.prohibited)
        let view = GameView(frame: NSRect(x: 0, y: 0, width: 1280, height: 800))
        let item = NSMenuItem(title: "", action: #selector(GameView.toggleTracking(_:)), keyEquivalent: "")
        func request() async -> HeadCamera {
            let count = HeadCamera.requests.count
            view.toggleTracking(item)
            for _ in 0..<100 where HeadCamera.requests.count == count { await Task.yield() }
            precondition(HeadCamera.requests.count == count + 1 && item.state == .mixed)
            return HeadCamera.requests[count]
        }
        view.returnToWindow()
        let first = await request()
        view.leave()
        first.grant()
        for _ in 0..<30 { await Task.yield() }
        precondition(first.starts == 0 && first.stops == 0)
        view.returnToWindow()
        view.returnToWindow()
        precondition(first.starts == 1)
        first.update(first, (0.1, 0, 1))
        precondition(item.state == .mixed)
        first.update(first, (0.1, 0, 1.1))
        first.update(first, (0.1, 0, 1.2))
        precondition(item.state == .on)
        view.centreTracking(nil)
        precondition(item.state == .mixed)
        for i in 0...3 { first.update(first, (0, 0, 2 + Double(i) / 10)) }
        precondition(item.state == .on)
        first.update(first, nil)
        precondition(first.stops == 1 && item.state == .off)
        let canceled = await request()
        view.toggleTracking(item)
        canceled.grant()
        let next = await request()
        next.grant()
        for _ in 0..<100 where next.starts == 0 { await Task.yield() }
        first.update(first, nil)
        precondition(canceled.starts == 0 && next.starts == 1 && next.stops == 0)
        view.leave()
        view.returnToWindow()
        precondition(next.stops == 1 && next.starts == 1 && item.state == .off)
        print("Mac camera permission, calibration, recenter, interruption and cancellation passed")
    }
}
