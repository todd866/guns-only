// Two real engines, both on one Mac. No windows, sound output or user defaults.
// Frame intervals include both renderers, network scheduling and the sleep below.
import Foundation
import QuartzCore
import Metal
import GunsCore

@MainActor final class Pilot {
    let layer = CAMetalLayer()
    let engine: OpaquePointer
    let host: UInt32
    var ore: UInt32 = 0
    var link: MineLink!
    var count = 0
    var record = Data()
    var sentRecord = Data()
    var drawn = 0
    var skipped = 0
    var frames = [Double]()
    var renderTimes = [Double]()
    var previous = 0.0
    // Exercise the same native mixer as Sound.swift into disposable memory.
    // Never open a device or an audio session on the machine running the test.
    let voice: OpaquePointer
    var left = [Float](repeating: 0, count: 512)
    var right = [Float](repeating: 0, count: 512)
    var peak: Float = 0
    var blocks = 0
    var leftDrive = 0
    var rightDrive = 0

    func sampleMixer() {
        guns_sound_render(voice, &left, &right, 512)
        var l: Float = 0, r: Float = 0
        for i in 0..<512 {
            let a = left[i], b = right[i]
            l += a*a
            r += b*b
            peak = max(peak,abs(a),abs(b))
        }
        precondition(l.isFinite && r.isFinite && peak < 1, "invalid cockpit samples")
        if l+r>0.001 {
            blocks += 1
            if l>1.35*r { leftDrive += 1 }
            if r>1.35*l { rightDrive += 1 }
        }
    }
    init(_ host: UInt32, saved: [UInt8] = Array("begun yes\n".utf8)) {
        self.host = host
        let layer = self.layer
        layer.device = MTLCreateSystemDefaultDevice()
        layer.pixelFormat = .bgra8Unorm
        layer.drawableSize = CGSize(width: 1280, height: 720)
        layer.frame = CGRect(x: 0, y: 0, width: 1280, height: 720)
        var config = GunsConfig()
        config.version = GUNS_VERSION
        config.flags = host == 1 ? GUNS_START_MAC : 0
        config.layer = Unmanaged.passUnretained(layer).toOpaque()
        config.width = 1280
        config.height = 720
        engine = saved.withUnsafeBufferPointer { save in
            config.saved = save.baseAddress
            config.saved_len = UInt32(save.count)
            return CommandLine.arguments[1].withCString { path in
                config.assets = path
                return guns_create(&config)
            }
        }!
        voice = guns_sound_create(engine, 48000)!
        print("engine",host,layer.device!.name)
    }
    func start() {
        link = MineLink(host: host == 1, trial: true, receive: { [weak self] data in
            guard let self else { return }
            let result = data.withUnsafeBytes { guns_link_receive(self.engine, self.host, $0.bindMemory(to: UInt8.self).baseAddress, UInt32(data.count)) }
            if result == 0 { print("packet rejected"); exit(2) }
            if host == 0 && data.first == 0xfe {
                precondition(data.count > 3 && data.count <= 512)
                let offset = Int(data[data.startIndex+1]) + 256*Int(data[data.startIndex+2])
                precondition(offset == record.count, "out-of-order lease log")
                record.append(contentsOf: data.dropFirst(3))
            }
            count += 1
        }, disconnected: { print("disconnected"); exit(3) })
    }
    func tick() {
        var frame = GunsFrame()
        frame.width = 1280
        frame.height = 720
        let t = CACurrentMediaTime()
        frame.shown_at = t
        var feedback = GunsFeedback()
        let status = guns_frame(engine, &frame, &feedback)
        if previous > 0 { renderTimes.append(1000*(CACurrentMediaTime()-t)) }
        if status < 0 { print("graphics error",status); exit(4) }
        if status == 1 { drawn += 1 } else { skipped += 1 }
        let start = CACurrentMediaTime()
        ore = guns_link_trial(engine,host)
        if drawn + skipped == 1 { print("host",host,"first trial call (ms)",1000*(CACurrentMediaTime()-start)) }
        guard link.connected else { return }
        sampleMixer()
        if previous > 0 { frames.append(1000*(t-previous)) }
        previous = t
        var bytes = [UInt8](repeating: 0, count: 512)
        let n = guns_link_packet(engine,host,t,&bytes)
        if host == 1 && n > 3 && bytes[0] == 0xfe {
            sentRecord.append(contentsOf: bytes[3..<Int(n)])
        }
        if n > 0 { link.send(Data(bytes.prefix(Int(n)))) }
    }
    func profile() -> Data {
        var buffer = [UInt8](repeating: 0, count: 1 << 18)
        let size = guns_saved(engine, &buffer, UInt32(buffer.count))
        return Data(buffer.prefix(Int(size)))
    }
    func savedLog() -> String {
        let text = String(decoding: profile(), as: UTF8.self)
        let line = text.split(separator: "\n").first { $0.hasPrefix("mine-log ") }
        return String(line?.dropFirst("mine-log ".count) ?? "")
    }
    func resetShift() {
        link.stop()
        precondition(guns_link_receive(engine, host, nil, 0) == 1)
        ore = guns_link_trial(engine, host)
        precondition(ore == 0, "a new shift starts with empty holds before host sync")
        previous = 0
    }
    func finish(requireFlight: Bool = true) {
        link.stop()
        let times = frames.sorted()
        print("host",host,"drawn",drawn,"skipped",skipped,"bank",ore,"received",count,"frames",times.count,"p95 (ms)",times.isEmpty ? 0 : times[(times.count - 1)*95/100],"max (ms)",times.last ?? 0)
        let work = renderTimes.sorted()
        if !work.isEmpty { print("host",host,"guns_frame p95 (ms)",work[(work.count-1)*95/100]) }
        print("host",host,"active PCM blocks",blocks,"peak",peak,"left/right dominant",leftDrive,rightDrive)
        guns_sound_destroy(voice)
        guns_destroy(engine)
        if !requireFlight { return }
        precondition(blocks>30 && peak>0.01 && leftDrive>0 && rightDrive>0, "missing cockpit audio")
    }
}
@main struct Trial {
    // A fresh host process for each pass. The tvOS app reports its own
    // result through the existing --mine-trial path on the simulator.
    @MainActor static func withSimulator(_ url: URL, resume: Bool) async throws {
        let seed = resume ? try Data(contentsOf: url) : Data("begun yes\n".utf8)
        let pilot = Pilot(1, saved: Array(seed))
        pilot.start()
        var deadline = CACurrentMediaTime() + 90
        var delivered = false
        while CACurrentMediaTime() < deadline {
            autoreleasepool { pilot.tick() }
            if pilot.count > 10 && pilot.ore == 12 && !delivered {
                delivered = true
                deadline = CACurrentMediaTime() + 4
                print("Mac bank",pilot.ore,"after",pilot.count,"packets")
            }
            try? await Task.sleep(for: .milliseconds(9))
        }
        guard delivered && pilot.ore == 12 && pilot.count > 20 else {
            print("delivery failed, guest packets",pilot.count,"ore",pilot.ore)
            pilot.link.stop()
            exit(4)
        }
        if resume {
            let received = pilot.sentRecord.map { String(format: "%02x", $0) }.joined()
            let profile = String(decoding: seed, as: UTF8.self)
            precondition(!received.isEmpty && profile.contains("mine-log " + received + "\n"))
            print("restored lease bytes",pilot.sentRecord.count)
        } else {
            precondition(!pilot.savedLog().isEmpty)
            try pilot.profile().write(to: url, options: .withoutOverwriting)
        }
        pilot.finish(requireFlight: !resume)
    }

    @MainActor static func main() async throws {
        if CommandLine.arguments.count == 4 && ["start","resume"].contains(CommandLine.arguments[3]) {
            try await withSimulator(URL(fileURLWithPath: CommandLine.arguments[2]), resume: CommandLine.arguments[3] == "resume")
            return
        }
        guard CommandLine.arguments.count == 2 else { print("Expected an assets folder"); exit(5) }
        let mac = Pilot(1), tv = Pilot(0)
        mac.start()
        tv.start()
        let end = CACurrentMediaTime() + 55
        var waits = [Double]()
        while CACurrentMediaTime() < end && (mac.ore < 12 || tv.ore < 12) {
            autoreleasepool { mac.tick(); tv.tick() }
            let start = CACurrentMediaTime()
            try? await Task.sleep(for: .milliseconds(8))
            waits.append(1000*(CACurrentMediaTime()-start))
        }
        waits.sort()
        if !waits.isEmpty { print("8 ms timer p95 (ms)",waits[(waits.count-1)*95/100]) }
        let delivered = mac.ore == 12 && tv.ore == 12 && mac.count > 30 && tv.count > 30
        let received = (mac.count, tv.count)
        if delivered {
            let log = mac.savedLog()
            precondition(!log.isEmpty && tv.savedLog().isEmpty)
            mac.resetShift()
            tv.resetShift()
            try? await Task.sleep(for: .seconds(1))
            mac.start()
            tv.start()
            let deadline = CACurrentMediaTime() + 15
            while CACurrentMediaTime() < deadline {
                autoreleasepool { mac.tick(); tv.tick() }
                if mac.count > received.0 + 8 && tv.count > received.1 + 8 { break }
                try? await Task.sleep(for: .milliseconds(8))
            }
            let receivedLog = tv.record.map { String(format: "%02x", $0) }.joined()
            precondition(receivedLog == log, "the guest did not receive the host's saved cuts and receipts")
            print("matched native lease bytes",tv.record.count)
            print("rejoined bank",mac.ore,tv.ore,"new packets",mac.count-received.0,tv.count-received.1)
        }
        mac.finish()
        tv.finish()
        let resumed = mac.count > received.0 + 8 && tv.count > received.1 + 8
        exit(delivered && resumed && mac.ore == 12 && tv.ore == 12 && mac.drawn > 30 && tv.drawn > 30 ? 0 : 1)
    }
}
