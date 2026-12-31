import AVFoundation
import AudioToolbox
import GunsCore

/// Plays what the game's synthesiser makes. The system asks for samples on a thread of its own; nothing
/// here runs on that thread but one call into the core.
@MainActor
final class Sound {
    private static let rate = 48_000.0

    private let engine = AVAudioEngine()
    private let voice: Voice
    private let source: AVAudioSourceNode
    /// Pictures since the last look at the engine, and since there was anything to hear.
    private var pictures = 0
    private var silent = 0
    private var resting: Task<Void, Never>?

    init?(_ game: OpaquePointer) {
        guard let raw = guns_sound_create(game, Self.rate),
            let format = AVAudioFormat(standardFormatWithSampleRate: Self.rate, channels: 2)
        else { return nil }
        let voice = Voice(raw: raw)
        self.voice = voice
        source = Self.source(voice, format)
        #if os(tvOS) || os(iOS)
            // Plays along with whatever music the player already has on, and obeys the silent switch on iPhone.
            try? AVAudioSession.sharedInstance().setCategory(.ambient)
        #endif
        engine.attach(source)
    }

    /// After every picture: keep playing. The system stops the engine when a call comes in or the sound
    /// moves to other speakers, so this looks again every second or so. A long pause lets the speakers go,
    /// which would otherwise keep a Mac awake.
    func play(quiet: Bool) {
        resting?.cancel()
        resting = nil
        silent = quiet ? silent + 1 : 0
        if silent > 3_600 {
            if silent == 3_601 { engine.pause() }
            pictures = 0
            return
        }
        defer { pictures += 1 }
        guard pictures % 60 == 0, !engine.isRunning else { return }
        // A Mac with nothing to play through has an output with no channels, which cannot be connected.
        let out = engine.outputNode.outputFormat(forBus: 0)
        guard out.sampleRate > 0, out.channelCount > 0 else { return }
        engine.connect(source, to: engine.mainMixerNode, format: source.outputFormat(forBus: 0))
        engine.connect(engine.mainMixerNode, to: engine.outputNode, format: nil)
        do {
            #if os(tvOS) || os(iOS)
                try AVAudioSession.sharedInstance().setActive(true)
            #endif
            try engine.start()
            Self.log(3, "sound is playing at \(Int(out.sampleRate)) Hz")
        } catch {
            Self.log(2, "no sound: \(error.localizedDescription)")
        }
    }

    /// The game has gone quiet. Stop asking it for silence, once the last of the sound has died away.
    func rest() {
        pictures = 0
        resting?.cancel()
        resting = Task { [engine] in
            try? await Task.sleep(for: .milliseconds(400))
            if !Task.isCancelled { engine.pause() }
        }
    }

    private static func log(_ level: UInt32, _ line: String) {
        line.withCString { writeLog(level: level, text: $0, length: UInt32(line.utf8.count)) }
    }

    /// Made outside the main actor: the block runs on the audio thread, and one that belonged to the main
    /// actor would stop the app there.
    private nonisolated static func source(_ voice: Voice, _ format: AVAudioFormat) -> AVAudioSourceNode {
        AVAudioSourceNode(format: format) { _, _, frames, list in
            let sides = UnsafeMutableAudioBufferListPointer(list)
            guard sides.count == 2,
                let left = sides[0].mData?.assumingMemoryBound(to: Float.self),
                let right = sides[1].mData?.assumingMemoryBound(to: Float.self)
            else { return kAudioUnitErr_FormatNotSupported }
            guns_sound_render(voice.raw, left, right, frames)
            return noErr
        }
    }
}

/// The core's half. It lives until the node that plays it has gone.
private final class Voice: @unchecked Sendable {
    let raw: OpaquePointer
    init(raw: OpaquePointer) { self.raw = raw }
    deinit { guns_sound_destroy(raw) }
}
