import Foundation
import GunsCore
import QuartzCore

/// The game, and the little that both apps do for it: keep its settings, carry its rumble and play its sound.
@MainActor
final class Game {
    /// Flies by itself, for pictures and for checking a machine.
    static let isDemo = ProcessInfo.processInfo.arguments.contains("--demo")

    let controls = Controls()
    private let engine: OpaquePointer
    private let sound: Sound?
    private static let settings = "settings"
    #if os(macOS)
        private static let files = "Contents/Resources/assets"
    #else
        private static let files = "assets"
    #endif

    /// Nil when it could not start. The log says why.
    init?(layer: CAMetalLayer, width: UInt32, height: UInt32, flags: UInt32) {
        let saved = [UInt8](UserDefaults.standard.data(forKey: Self.settings) ?? Data())
        let engine: OpaquePointer? = saved.withUnsafeBufferPointer { saved in
            var config = GunsConfig()
            config.version = GUNS_VERSION
            config.flags = flags | (Self.isDemo ? GUNS_START_DEMO : 0)
            config.layer = Unmanaged.passUnretained(layer).toOpaque()
            config.width = width
            config.height = height
            config.log = writeLog
            config.saved = saved.baseAddress
            config.saved_len = UInt32(saved.count)
            // The folder is copied into the app whole, from core/assets.
            let folder = Bundle.main.bundleURL.appending(path: Self.files).path(percentEncoded: false)
            return folder.withCString { folder in
                config.assets = folder
                return guns_create(&config)
            }
        }
        guard let engine else { return nil }
        self.engine = engine
        sound = Sound(engine)
        controls.start()
    }

    /// Draws the picture that will be seen at a time, and returns what the game asks for.
    func show(at time: CFTimeInterval, width: UInt32, height: UInt32) -> GunsFeedback {
        var frame = GunsFrame()
        frame.shown_at = time
        frame.width = width
        frame.height = height
        frame.input = controls.read()
        var feedback = GunsFeedback()
        guard guns_frame(engine, &frame, &feedback) >= 0 else {
            fatalError("The graphics card is gone; see the log.")
        }
        if feedback.flags & GUNS_FEEDBACK_SAVE != 0 && !Self.isDemo { save() }
        if feedback.flags & GUNS_FEEDBACK_PICTURE != 0 { keepPicture() }
        controls.feel(feedback)
        sound?.play(quiet: feedback.flags & GUNS_FEEDBACK_QUIET != 0)
        return feedback
    }

    /// The app is leaving the screen: the game pauses, draws that once and goes quiet.
    func leave() {
        guns_suspend(engine)
        controls.release()
        sound?.rest()
    }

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
        var bytes = [UInt8](repeating: 0, count: 65_536)
        let count = guns_saved(engine, &bytes, UInt32(bytes.count))
        if count > 0 { UserDefaults.standard.set(Data(bytes.prefix(Int(count))), forKey: Self.settings) }
    }
}
