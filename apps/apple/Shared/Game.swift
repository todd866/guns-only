import Foundation
import GunsCore
import QuartzCore

/// The game, and the little that both apps do for it: keep its settings, carry its rumble and play its sound.
@MainActor
final class Game {
    /// Flies by itself, for pictures and for checking a machine.
    static let isDemo = ProcessInfo.processInfo.arguments.contains("--demo")

    /// "--space": fly the set path in space by itself, for timing a machine.
    private static let isSpace = ProcessInfo.processInfo.arguments.contains("--space")

    /// "--silent": skip creating the audio output session (used for silent on-device benches).
    private static let isSilent = ProcessInfo.processInfo.arguments.contains("--silent")

    /// "--hangar 4": the match in the hangar by itself, in so many pictures at once, for timing a machine.
    private static let hangar: UInt32 = {
        let words = ProcessInfo.processInfo.arguments
        guard let at = words.firstIndex(of: "--hangar"), at + 1 < words.count, let many = UInt32(words[at + 1]) else { return 0 }
        return min(many, 4)
    }()

    // A repeatable, silent start for the remote test. Leave the player's own trip alone.
    #if os(tvOS)
        static let checkingMarines = ProcessInfo.processInfo.arguments.contains("--check-marines")
        static let checkingRally = ProcessInfo.processInfo.arguments.contains("--check-rally")
        static let checkingPass = ProcessInfo.processInfo.arguments.contains("--check-pass")
        static let checkingCity = ProcessInfo.processInfo.arguments.contains("--check-city")
        static let checkingWoods = ProcessInfo.processInfo.arguments.contains("--check-woods")
        static let checkingBase = checkingMarines || checkingRally || checkingWoods || checkingCity || checkingPass || ProcessInfo.processInfo.arguments.contains("--check-base")
        /// Says where the game is to whoever tests it from outside. "--check-state" does only that: the game opens as it does for anybody.
        static let tellsState = checkingBase || ProcessInfo.processInfo.arguments.contains("--check-state")
    #else
        static let checkingBase = false
    #endif

    #if os(tvOS) && targetEnvironment(simulator)
        let couchTrace = Game.checkingBase && ProcessInfo.processInfo.arguments.contains("--check-couch") ? CouchTrace() : nil
    #endif

    #if os(macOS) || os(tvOS)
    private static let trial = !checkingBase && ProcessInfo.processInfo.arguments.contains("--mine-trial")
    private var trialFrames = [Double]()
    private var previousFrame: Double?
    private var reported = false

    private func measureTrial(at time: Double) {
        let ore = guns_link_trial(engine, host)
        guard link?.connected == true else {
            trialFrames.removeAll(keepingCapacity: true)
            previousFrame = nil
            return
        }
        guard !reported, trialFrames.count < 7200 else { return }
        if let previousFrame, time > previousFrame { trialFrames.append(1000 * (time - previousFrame)) }
        previousFrame = time
        if ore >= 12 && !trialFrames.isEmpty {
            reported = true
            let sorted = trialFrames.sorted()
            let p95 = sorted[(sorted.count - 1) * 95 / 100]
            let fps = 1000 * Double(sorted.count) / sorted.reduce(0, +)
            let line = "Mine Link trial host=\(host) bank=\(ore) frames=\(sorted.count) fps=\(fps) p95_ms=\(p95)\n"
            FileHandle.standardError.write(Data(line.utf8))
        }
    }

    private var link: MineLink?
    private var session: UInt32 = 0
    private var retryAt = 0.0
    #if os(macOS)
    private let host: UInt32 = 1
    #else
    private let host: UInt32 = 0
    #endif

    private func disconnect() {
        link?.stop()
        link = nil
        retryAt = CACurrentMediaTime() + 1
        _ = guns_link_receive(engine, host, nil, 0)
    }

    private func exchange(at time: Double) {
        let current = guns_link_id(engine)
        if current != session {
            link?.stop()
            link = nil
            session = current
            retryAt = 0
        }
        guard current != 0 else { return }
        if link == nil && CACurrentMediaTime() >= retryAt {
            link = MineLink(host: host == 1, trial: Self.trial, receive: { [weak self] packet in
                guard let self else { return }
                let ok = packet.withUnsafeBytes {
                    guns_link_receive(self.engine, self.host, $0.bindMemory(to: UInt8.self).baseAddress, UInt32(packet.count))
                }
                if ok == 0 { self.disconnect() }
            }, disconnected: { [weak self] in self?.disconnect() })
        }
        guard let link, link.connected else { return }
        var bytes = [UInt8](repeating: 0, count: 512)
        let n = guns_link_packet(engine, host, time, &bytes)
        if n > 0 { link.send(Data(bytes.prefix(Int(n)))) }
    }
    #endif

    let controls = Controls()
    private let engine: OpaquePointer
    #if os(tvOS)
        private var nextHeatCheck: Double = 0
        private var underPressure = false
        private var lastDisplay: (Int, UInt32, UInt32)?
        func displayPeriod(_ duration: Double, width: UInt32, height: UInt32) {
            guard duration.isFinite, duration > 0, duration <= 1 else { return }
            // Check independently of mode changes, including on the first frame.
            let now = CACurrentMediaTime()
            if now >= nextHeatCheck {
                nextHeatCheck = now + 1
                let heat = ProcessInfo.processInfo.thermalState
                let hot = heat == .serious || heat == .critical
                if hot != underPressure {
                    guns_thermal_pressure(engine, hot ? 1 : 0)
                    underPressure = hot
                }
            }
            let micros = Int((duration * 1_000_000).rounded())
            let display = (micros, width, height)
            // Adjacent microseconds are the same display mode. Logging both
            // can displace minutes of useful frame history on a 50 Hz TV.
            if let lastDisplay, lastDisplay.1 == width, lastDisplay.2 == height,
               abs(lastDisplay.0 - micros) <= 1 { return }
            lastDisplay = display
            FrameHistory.record("display period \(micros) us \(width)x\(height)")
            guns_display_period(engine, duration)
        }
    #endif
    private let sound: Sound?
    #if os(macOS) || os(tvOS)
        private static let pacific = ProcessInfo.processInfo.arguments.contains("--pacific")
            && !checkingBase && !trial && !isDemo && !isSpace && hangar == 0
    #else
        private static let pacific = false
    #endif
    private static let settings = pacific ? "settings.pacific" : "settings"
    #if os(macOS)
        private static let files = "Contents/Resources/assets"
    #else
        private static let files = "assets"
    #endif

    // A single worker owns the layer during Metal setup. The display link and all
    // input start on the main actor only after ownership of the engine returns.
    private struct Startup: @unchecked Sendable {
        let layer: CAMetalLayer
        let width: UInt32
        let height: UInt32
        let flags: UInt32
        let saved: [UInt8]
        let folder: String

        nonisolated func create() -> OpaquePointer? {
            saved.withUnsafeBufferPointer { bytes in
                var config = GunsConfig()
                config.version = GUNS_VERSION
                config.flags = flags
                config.layer = Unmanaged.passUnretained(layer).toOpaque()
                config.width = width
                config.height = height
                config.log = writeLog
                config.saved = bytes.baseAddress
                config.saved_len = UInt32(bytes.count)
                return folder.withCString { path in
                    config.assets = path
                    return guns_create(&config)
                }
            }
        }
    }

    private static func startup(_ layer: CAMetalLayer, _ width: UInt32, _ height: UInt32, _ flags: UInt32) -> Startup {
        #if os(macOS) || os(tvOS)
        let trial = Self.trial
        #else
        let trial = false
        #endif
        let saved = trial ? Array("begun yes\n".utf8) : (checkingBase ? [] : [UInt8](UserDefaults.standard.data(forKey: settings) ?? Data()))
        var options = flags | (isDemo ? GUNS_START_DEMO : 0) | hangar * GUNS_START_HANGAR | (isSpace ? GUNS_START_SPACE : 0)
        if pacific { options |= GUNS_START_PACIFIC }
        #if os(tvOS)
            if checkingMarines { options |= GUNS_START_MARINES }
            else if checkingRally { options |= GUNS_START_RALLY }
            else if checkingPass { options |= GUNS_START_PASS }
            else if checkingCity { options |= GUNS_START_CITY }
            else if checkingWoods { options |= GUNS_START_WOODS }
            else if checkingBase { options |= GUNS_START_BASE }
        #endif
        return Startup(layer: layer, width: width, height: height, flags: options, saved: saved,
                       folder: Bundle.main.bundleURL.appending(path: files).path(percentEncoded: false))
    }

    #if os(tvOS)
    private struct Created: @unchecked Sendable { let engine: OpaquePointer? }

    static func load(layer: CAMetalLayer, width: UInt32, height: UInt32) async -> Game? {
        FrameHistory.event(.loading)
        let job = startup(layer, width, height, 0)
        let result = await Task.detached(priority: .userInitiated) { Created(engine: job.create()) }.value
        guard let engine = result.engine else { return nil }
        FrameHistory.event(.engine)
        return Game(engine: engine)
    }
    #else
    convenience init?(layer: CAMetalLayer, width: UInt32, height: UInt32, flags: UInt32) {
        guard let engine = Self.startup(layer, width, height, flags).create() else { return nil }
        self.init(engine: engine)
    }
    #endif

    private init(engine: OpaquePointer) {
        #if os(macOS) || os(tvOS)
        let trial = Self.trial
        #else
        let trial = false
        #endif
        self.engine = engine
        sound = (Self.checkingBase || trial || Self.isSilent) ? nil : Sound(engine)
        controls.start()
    }

    /// Draws the picture that will be seen at a time, and returns what the game asks for.
    func show(at time: CFTimeInterval, width: UInt32, height: UInt32) -> GunsFeedback {
        var frame = GunsFrame()
        frame.shown_at = time
        frame.width = width
        frame.height = height
        #if os(tvOS) && targetEnvironment(simulator)
            if let couchTrace { couchTrace.input(&frame) } else { controls.read(into: &frame) }
        #else
            controls.read(into: &frame)
        #endif
        var feedback = GunsFeedback()
        guard guns_frame(engine, &frame, &feedback) >= 0 else {
            fatalError("The graphics card is gone; see the log.")
        }
        #if os(macOS) || os(tvOS)
        #if os(tvOS)
            if Self.checkingMarines || Self.checkingRally || Self.checkingWoods || Self.checkingCity || Self.checkingPass { return feedback }
        #endif
        if Self.trial { measureTrial(at: CACurrentMediaTime()) }
        exchange(at: time)
        if Self.trial { return feedback }
        #endif
        if feedback.flags & GUNS_FEEDBACK_SAVE != 0 && !Self.isDemo && !Self.checkingBase { save() }
        if feedback.flags & GUNS_FEEDBACK_PICTURE != 0 { keepPicture() }
        #if os(tvOS) && targetEnvironment(simulator)
            if let couchTrace { couchTrace.observe(engine, feedback) } else { controls.feel(feedback) }
        #else
            controls.feel(feedback)
        #endif
        sound?.play(quiet: feedback.flags & GUNS_FEEDBACK_QUIET != 0)
        return feedback
    }

    /// The app is leaving the screen: the game pauses, draws that once and goes quiet.
    #if os(macOS)
    func mapClick(_ x: Float, _ y: Float) -> Bool {
        guns_map_click(engine, x, y) != 0
    }

    func headPose(_ right: Double = 0, _ up: Double = 0, reset: Bool = false) {
        guns_head_pose(engine, right, up, reset ? 1 : 0)
    }
    #endif

    func leave() {
        #if os(tvOS)
            lastDisplay = nil
        #endif
        #if os(macOS) || os(tvOS)
        if link != nil { disconnect() }
        #endif
        guns_suspend(engine)
        controls.release()
        sound?.rest()
    }

    #if os(iOS)
        func stormWings() { guns_storm_wings(engine) }

        /// Tells the game how large the glass is in points and what each edge needs.
        func glass(wide: Float, tall: Float, left: Float, top: Float, right: Float, bottom: Float) {
            guns_glass(engine, wide, tall, left, top, right, bottom)
        }

        /// Reports fingers that came down, moved or lifted since the last picture.
        func touch(_ touches: [GunsTouch]) {
            guard !touches.isEmpty else { return }
            touches.withUnsafeBufferPointer { guns_touch(engine, $0.baseAddress, UInt32($0.count)) }
        }

        /// Where the native touch controls belong right now, in points on the glass.
        func touchControls() -> GunsControls {
            var out = GunsControls()
            _ = guns_controls(engine, &out)
            return out
        }

        func canTilt() { guns_can_tilt(engine) }

        func feel(at time: Double, axes: GunsAxes, turned: Double) {
            var copy = axes
            guns_feel(engine, time, &copy, turned)
        }

        func stopFeeling() { guns_stop_feeling(engine) }
    #endif

    /// Puts a photograph in the Pictures folder. An Apple TV has nowhere to put one, and never asks.
    private func keepPicture() {
        var bytes: UnsafePointer<UInt8>?
        let count = guns_picture(engine, &bytes)
        var kept = false
        #if os(macOS)
            if let bytes, count > 0, let pictures = FileManager.default.urls(for: .picturesDirectory, in: .userDomainMask).first {
                let folder = pictures.appending(path: "Guns Only", directoryHint: .isDirectory)
                let clock = DateFormatter()
                clock.locale = Locale(identifier: "en_US_POSIX")
                clock.dateFormat = "yyyy-MM-dd HH.mm.ss"
                let stamp = clock.string(from: Date())
                do {
                    try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
                    try Data(bytes: bytes, count: Int(count)).write(to: folder.appending(path: "Topside \(stamp).png"))
                    kept = true
                } catch {
                    NSLog("could not keep a photograph: %@", error.localizedDescription)
                }
            }
        #endif
        guns_picture_kept(engine, kept ? 1 : 0)
    }

    private func save() {
        // The album is in there too.
        var bytes = [UInt8](repeating: 0, count: 1 << 18)
        let count = guns_saved(engine, &bytes, UInt32(bytes.count))
        if count > 0 { UserDefaults.standard.set(Data(bytes.prefix(Int(count))), forKey: Self.settings) }
    }
}
