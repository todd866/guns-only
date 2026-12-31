import AVFoundation

@main @MainActor struct CameraEvents {
    static func main() async throws {
        // Empty capture sessions never ask for permission or open any devices.
        // Only a failure of the current session should reach the cockpit.
        let other = AVCaptureSession()
        for event in [AVCaptureSession.runtimeErrorNotification, AVCaptureSession.wasInterruptedNotification,
                      AVCaptureSession.didStopRunningNotification] {
            let session = AVCaptureSession()
            var failures = 0
            let camera = HeadCamera(session: session) { _, pose in
                precondition(pose == nil)
                failures += 1
            }
            NotificationCenter.default.post(name: event, object: other)
            NotificationCenter.default.post(name: event, object: session)
            for _ in 0..<100 where failures == 0 { await Task.yield() }
            precondition(failures == 1)
            camera.stop()
            NotificationCenter.default.post(name: event, object: session)
            for _ in 0..<10 { await Task.yield() }
            precondition(failures == 1)
        }
        precondition(!HeadCamera.fresh(1, after: 1, now: 1.05))
        precondition(!HeadCamera.fresh(2, after: 1, now: 2.5))
        precondition(HeadCamera.fresh(2, after: 1, now: 2.05))
        print("Mac capture interruptions and stale sample rejection passed")
    }
}
