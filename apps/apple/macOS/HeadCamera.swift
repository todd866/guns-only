import AVFoundation
import Vision

/// Follow the camera's cadence across small timing errors. A missed frame
/// starts a new interval rather than scheduling a burst to catch up.
struct CameraCadence {
    private var due = -Double.infinity

    mutating func accepts(_ time: Double) -> Bool {
        guard time.isFinite, time >= due else { return false }
        due = (time - due < 0.012 ? due : time - 0.004) + 1.0 / 30.0
        return true
    }
}

/// Only angles cross the capture queue. No preview, recording or microphone input.
/// Each enable gets a fresh session so an old permission response cannot restart capture.
final class HeadCamera: NSObject, AVCaptureVideoDataOutputSampleBufferDelegate, @unchecked Sendable {
    private let queue = DispatchQueue(label: "flight.head", qos: .userInitiated)
    private let session: AVCaptureSession
    private let request = VNDetectFaceRectanglesRequest()
    private var cadence = CameraCadence()
    @MainActor private var neutralAfter = -Double.infinity

    @MainActor func recenter() { neutralAfter = ProcessInfo.processInfo.systemUptime }

    static func fresh(_ start: Double, after: Double, now: Double) -> Bool {
        start > after && now >= start && now - start < 0.25
    }
    typealias Pose = (right: Double, up: Double, time: Double)
    private let update: @MainActor @Sendable (HeadCamera, Pose?) -> Void

    init(session: AVCaptureSession = AVCaptureSession(),
         update: @escaping @MainActor @Sendable (HeadCamera, Pose?) -> Void) {
        self.session = session
        self.update = update
        super.init()
        // A disconnected camera can stop delivering frames without another
        // sample reaching Vision. Watch only this activation's session.
        for name in [AVCaptureSession.runtimeErrorNotification, AVCaptureSession.wasInterruptedNotification,
                     AVCaptureSession.didStopRunningNotification] {
            NotificationCenter.default.addObserver(self, selector: #selector(interrupted(_:)), name: name, object: session)
        }
    }

    func requestAccess() async -> Bool {
        await AVCaptureDevice.requestAccess(for: .video)
    }

    func start() {
        queue.async { [self] in
            let output = AVCaptureVideoDataOutput()
            guard let device = AVCaptureDevice.default(.builtInWideAngleCamera, for: .video, position: .unspecified)
                    ?? AVCaptureDevice.default(for: .video),
                  let input = try? AVCaptureDeviceInput(device: device),
                  session.canAddInput(input) else { failed(); return }
            session.addInput(input)
            if session.canSetSessionPreset(.vga640x480) { session.sessionPreset = .vga640x480 }
            guard session.canAddOutput(output) else { failed(); return }
            output.alwaysDiscardsLateVideoFrames = true
            session.addOutput(output)
            if let link = output.connection(with: .video), link.isVideoMirroringSupported {
                link.automaticallyAdjustsVideoMirroring = false
                link.isVideoMirrored = false
            }
            output.setSampleBufferDelegate(self, queue: queue)
            session.startRunning()
            if !session.isRunning { failed() }
        }
    }

    @objc private func interrupted(_ notification: Notification) { failed() }

    private func failed() {
        Task { @MainActor in update(self, nil) }
    }

    func stop() {
        NotificationCenter.default.removeObserver(self)
        queue.async { [self] in session.stopRunning() }
    }

    // Vision measures pitch about X. In an upright, unmirrored laptop
    // frame an upward nod decreases pitch, as a right turn decreases yaw.
    static func angles(_ faces: [VNFaceObservation]) -> (right: Double, up: Double)? {
        guard let face = faces.max(by: { $0.boundingBox.width < $1.boundingBox.width }),
              face.confidence >= 0.65, let yaw = face.yaw?.doubleValue, let pitch = face.pitch?.doubleValue else { return nil }
        return (-yaw, -pitch)
    }

    func captureOutput(_ output: AVCaptureOutput, didOutput frame: CMSampleBuffer, from connection: AVCaptureConnection) {
        let time = CMSampleBufferGetPresentationTimeStamp(frame).seconds
        guard cadence.accepts(time) else { return }
        let start = ProcessInfo.processInfo.systemUptime
        do {
            try VNImageRequestHandler(cmSampleBuffer: frame, orientation: .up).perform([request])
            guard let pose = Self.angles(request.results ?? []) else { return }
            Task { @MainActor in
                guard Self.fresh(start, after: neutralAfter, now: ProcessInfo.processInfo.systemUptime) else { return }
                // Time calibration from the samples, even if the main thread was busy.
                update(self, (pose.right, pose.up, start))
            }
        } catch { failed() }
    }
}
