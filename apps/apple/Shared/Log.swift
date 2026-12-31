import Foundation
import os

private let logger = Logger(subsystem: "com.gunsonly", category: "game")

/// The game's log: to the system's for a device, and to standard error for a test run.
/// Called from any thread, so it belongs to no actor.
func writeLog(level: UInt32, text: UnsafePointer<CChar>?, length: UInt32) {
    guard let text else { return }
    let bytes = UnsafeRawBufferPointer(start: text, count: Int(length))
    let message = String(decoding: bytes, as: UTF8.self)
    #if os(tvOS)
        FrameHistory.record(message)
        let line = FrameHistory.accepts(message) ? "\(FrameHistory.origin) \(message)" : message
    #else
        let line = message
    #endif
    let type: OSLogType = level == 1 ? .error : level <= 3 ? .default : .debug
    logger.log(level: type, "\(line, privacy: .public)")
    let name = ["", "error", "warn", "info", "debug", "trace"][min(Int(level), 5)]
    FileHandle.standardError.write(Data("[guns] \(name): \(line)\n".utf8))
}

#if os(macOS) || os(tvOS)
import Network

/// One LAN shift. All Network callbacks run on the main queue, alongside the game clock.
/// TCP preserves the order of the simulation steps. Reconnect restores the host’s last lease record.
@MainActor
final class MineLink {
    private let service: String
    private static let hello = Data("GUNSMINE/6".utf8)
    private let receive: (Data) -> Void
    private let disconnected: () -> Void
    private var listener: NWListener?
    private var browser: NWBrowser?
    private var peer: NWConnection?
    private var watchdog: DispatchSourceTimer?
    private var pending = 0
    private var stopped = false
    private(set) var connected = false

    init(host: Bool, trial: Bool = false, receive: @escaping (Data) -> Void, disconnected: @escaping () -> Void) {
        #if MINE_LINK_LOOPBACK
        service = "_gunsloop14._tcp"
        #else
        service = trial ? "_gunstrial14._tcp" : "_gunsmine14._tcp"
        #endif
        self.receive = receive
        self.disconnected = disconnected
        let tcp = NWProtocolTCP.Options()
        tcp.noDelay = true
        let parameters = NWParameters(tls: nil, tcp: tcp)
        if host {
            parameters.acceptLocalOnly = true
            do {
                let listener = try NWListener(using: parameters)
                self.listener = listener
                listener.service = .init(type: service)
                listener.newConnectionHandler = { [weak self] connection in
                    MainActor.assumeIsolated {
                        guard let self, !self.stopped, self.peer == nil else { connection.cancel(); return }
                        self.attach(connection)
                    }
                }
                listener.stateUpdateHandler = { [weak self] state in
                    if case .failed = state { MainActor.assumeIsolated { self?.fail() } }
                }
                listener.start(queue: .main)
            } catch {
                DispatchQueue.main.async { [weak self] in self?.fail() }
            }
        } else {
            let browser = NWBrowser(for: .bonjour(type: service, domain: "local."), using: .tcp)
            self.browser = browser
            browser.browseResultsChangedHandler = { [weak self] results, _ in
                MainActor.assumeIsolated {
                    guard let self, !self.stopped, self.peer == nil, let game = results.first else { return }
                    #if MINE_LINK_LOOPBACK
                    // A local smoke test must only ever join its own advertisement.
                    guard let loop = game.interfaces.first(where: { $0.type == .loopback }) else { return }
                    parameters.requiredInterface = loop
                    #endif
                    self.attach(NWConnection(to: game.endpoint, using: parameters))
                }
            }
            browser.stateUpdateHandler = { [weak self] state in
                if case .failed = state { MainActor.assumeIsolated { self?.fail() } }
            }
            browser.start(queue: .main)
        }
    }

    private func attach(_ connection: NWConnection) {
        peer = connection
        listener?.cancel()
        listener = nil
        browser?.cancel()
        browser = nil
        let timer = DispatchSource.makeTimerSource(queue: .main)
        watchdog = timer
        timer.setEventHandler { [weak self] in self?.fail() }
        timer.schedule(deadline: .now() + 10)
        timer.activate()
        connection.stateUpdateHandler = { [weak self] state in
            MainActor.assumeIsolated {
                guard let self, !self.stopped else { return }
                switch state {
                case .ready:
                    self.write(Self.hello)
                    self.read()
                case .failed, .cancelled:
                    self.fail()
                default: break
                }
            }
        }
        connection.start(queue: .main)
    }

    func send(_ data: Data) {
        guard connected else { return }
        write(data)
    }

    private func write(_ data: Data) {
        guard (1...512).contains(data.count), pending < 64 else { fail(); return }
        var packet = Data([UInt8(data.count >> 8), UInt8(truncatingIfNeeded: data.count)])
        packet.append(data)
        pending += 1
        peer?.send(content: packet, completion: .contentProcessed { [weak self] error in
            MainActor.assumeIsolated {
                guard let self, !self.stopped else { return }
                self.pending -= 1
                if error != nil { self.fail() }
            }
        })
    }

    /// Read exactly a two-byte big-endian length or the announced payload.
    private func read(payload: Int? = nil) {
        let count = payload ?? 2
        peer?.receive(minimumIncompleteLength: count, maximumLength: count) { [weak self] data, _, end, error in
            MainActor.assumeIsolated {
                guard let self, !self.stopped else { return }
                guard let data, data.count == count, error == nil else { self.fail(); return }
                if payload == nil {
                    let length = data.reduce(0) { ($0 << 8) | Int($1) }
                    guard (1...512).contains(length), !end else { self.fail(); return }
                    self.read(payload: length)
                    return
                }
                self.watchdog?.schedule(deadline: .now() + 10)
                if self.connected {
                    self.receive(data)
                } else {
                    guard data == Self.hello else { self.fail(); return }
                    self.connected = true
                }
                if end { self.fail() } else { self.read() }
            }
        }
    }

    private func fail() {
        guard !stopped else { return }
        stop()
        disconnected()
    }

    func stop() {
        stopped = true
        connected = false
        watchdog?.cancel()
        watchdog = nil
        peer?.cancel()
        peer = nil
        listener?.cancel()
        listener = nil
        browser?.cancel()
        browser = nil
    }
}
#endif

#if os(tvOS) || FRAME_HISTORY_TEST
/// Performance reports, display changes and a closed set of frame lifecycle events.
enum FrameHistory {
    /// The display target is chosen before tick runs. Compare late targets with
    /// the preceding callback. Batch diagnostics so normal ticks never format strings.
    struct RallyTrace {
        private struct Sample {
            let target, entered, returned: Double
        }
        private var samples: [Sample] = []
        private static let limit = 32
        private var firstTick = 0

        init() { samples.reserveCapacity(Self.limit) }

        mutating func record(target: Double, entered: Double, returned: Double, period: Double,
                             emit: (String) -> Void) {
            samples.append(Sample(target: target, entered: entered, returned: returned))
            guard samples.count == Self.limit else { return }
            defer {
                // Carry one sample over to catch gaps at the batch boundary.
                let last = samples[Self.limit - 1]
                firstTick += Self.limit - 1
                samples.removeAll(keepingCapacity: true)
                samples.append(last)
            }
            guard period.isFinite, period > 0 else { return }
            func ms(_ seconds: Double) -> String {
                String(format: "%.2f", locale: Locale(identifier: "en_US_POSIX"), seconds * 1000)
            }
            for i in 1..<samples.count {
                let a = samples[i - 1], b = samples[i]
                let gap = b.target - a.target
                guard gap >= 1.5 * period, gap <= 0.25 else { continue }
                emit("rally tick=\(firstTick + i) gap=\(ms(gap)) previous_callback=\(ms(a.returned - a.entered)) outside_callback=\(ms(b.entered - a.returned)) ms")
            }
        }
    }

    enum Event: String, CaseIterable {
        case loading, engine, controls, active, inactive, waiting, linked, tick, returned
    }

    #if os(tvOS)
    static func event(_ event: Event) {
        let message = "frame event " + event.rawValue
        message.withCString { writeLog(level: 3, text: $0, length: UInt32(message.utf8.count)) }
    }
    #endif

    static let origin: String = {
        #if targetEnvironment(simulator)
            let args = ProcessInfo.processInfo.arguments
            let source = args.contains("--check-couch") && args.contains("--check-base") ? "scripted" : "simulator"
        #else
            let args = ProcessInfo.processInfo.arguments
            let source: String
            if args.contains("--check-marines") { source = "device_marines" }
            else if args.contains("--check-rally") { source = "device_rally" }
            else if args.contains("--check-pass") { source = "device_pass" }
            else if args.contains("--check-city") { source = "device_city" }
            else if args.contains("--check-woods") { source = "device_woods" }
            else { source = "device" }
        #endif
        let revision = Bundle.main.url(forResource: "TVRevision", withExtension: "txt")
            .flatMap { try? String(contentsOf: $0, encoding: .utf8) } ?? "unknown"
        return "source=\(source) revision=\(revision)"
    }()
    private static let writer = DispatchQueue(label: "game.frames", qos: .utility)
    private static let session = UUID().uuidString
    private static let limit = 1_048_576

    static func accepts(_ line: String) -> Bool {
        guard line.utf8.count <= 512, !line.contains(where: { $0.isNewline }) else { return false }
        if line.hasPrefix("frame event ") {
            return Event(rawValue: String(line.dropFirst("frame event ".count))) != nil
        }
        if line.hasPrefix("hill shadows ") {
            return line.wholeMatch(of: #/hill shadows frame=[0-9]+ panes=[0-9]+ draw=[0-9]+[.][0-9]+ wait=[0-9]+[.][0-9]+ ms/#) != nil
        }
        return line.hasPrefix("rally tick=") || (line.first?.isNumber == true && line.contains(" pictures a second, longest gap ")) ||
            line.hasPrefix("to keep up the pace, the scene is now drawn at ") ||
            line.hasPrefix("view change panes=") || line.hasPrefix("display period ") || line == "suspended"
    }

    static func record(_ line: String) {
        guard accepts(line) else { return }
        let date = Date()
        writer.async {
            let folder = URL.cachesDirectory.appendingPathComponent("FrameHistory")
            do {
                let time = date.ISO8601Format()
                let heat = ProcessInfo.processInfo.thermalState.rawValue
                let entry = Data("\(time) \(session) thermal=\(heat) \(origin) \(line)\n".utf8)
                try append(entry, to: folder, capacity: limit)
            } catch {
                logger.debug("Frame history unavailable")
            }
        }
    }

    /// Called only on the serial writer. tvOS may reclaim the cache at any time.
    static func append(_ entry: Data, to folder: URL, capacity: Int) throws {
        guard entry.count <= capacity else { return }
        let files = FileManager.default
        let current = folder.appendingPathComponent("current.log")
        let previous = folder.appendingPathComponent("previous.log")
        try files.createDirectory(at: folder, withIntermediateDirectories: true)
        if files.fileExists(atPath: current.path) {
            let handle = try FileHandle(forWritingTo: current)
            let size = try handle.seekToEnd()
            if size + UInt64(entry.count) <= UInt64(capacity) {
                defer { try? handle.close() }
                try handle.write(contentsOf: entry)
                return
            }
            try handle.close()
            if files.fileExists(atPath: previous.path) { try files.removeItem(at: previous) }
            try files.moveItem(at: current, to: previous)
        }
        try entry.write(to: current, options: .atomic)
    }
}
#endif
