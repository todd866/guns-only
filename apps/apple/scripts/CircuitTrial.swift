// Start with an empty profile, press Return once and wait for Alaska.
// No application window, user defaults, microphone, camera or audio output.
import Foundation
import QuartzCore
import Metal
import GunsCore

@main
struct CircuitTrial {
    @MainActor static func main() throws {
        let layer = CAMetalLayer()
        layer.device = MTLCreateSystemDefaultDevice()
        layer.pixelFormat = .bgra8Unorm
        layer.drawableSize = CGSize(width: 1280, height: 720)
        layer.frame = CGRect(origin: .zero, size: layer.drawableSize)
        var config = GunsConfig()
        config.version = GUNS_VERSION
        config.flags = GUNS_START_MAC | GUNS_START_PICTURES
        config.layer = Unmanaged.passUnretained(layer).toOpaque()
        config.width = 1280
        config.height = 720
        let engine = CommandLine.arguments[1].withCString { path in
            config.assets = path
            return guns_create(&config)
        }
        guard let engine else { print("Could not open the Metal engine"); exit(1) }
        defer { guns_destroy(engine) }
        var frame = GunsFrame()
        frame.width = config.width
        frame.height = config.height
        frame.count = 1
        frame.held.0.id = 1
        frame.held.0.model = 1
        frame.held.0.input.device = GUNS_DEVICE_KEYBOARD
        var feedback = GunsFeedback()
        var bytes = [UInt8](repeating: 0, count: 1 << 18)
        var arrived = false
        var drawn = 0
        let deadline = CACurrentMediaTime() + 90
        var step = 0
        while CACurrentMediaTime() < deadline {
            let key: UInt32 = step == 8 ? GUNS_KEY_ENTER : 0
            frame.held.0.input.keys = key
            frame.held.0.input.keys_pressed = key
            frame.shown_at = CACurrentMediaTime()
            if arrived {
                if drawn < 30 { guns_head_pose(engine, drawn < 5 ? 0 : 0.32, 0, 0) }
                if drawn == 30 { guns_head_pose(engine, 0, 0, 1) }
            }
            let status = autoreleasepool { guns_frame(engine, &frame, &feedback) }
            guard status >= 0 else { print("Metal frame failed", status); exit(2) }
            if feedback.flags & GUNS_FEEDBACK_SAVE != 0 {
                let n = guns_saved(engine, &bytes, UInt32(bytes.count))
                let lines = String(decoding: bytes.prefix(Int(n)), as: UTF8.self).split(separator: "\n")
                arrived = lines.contains("over alaska-eagle") && !lines.contains("going on")
            }
            if arrived && status == 1 && feedback.flags & GUNS_FEEDBACK_KEEP_AWAKE != 0 {
                drawn += 1
                if drawn == 60 {
                    print(layer.device!.name, "Return opened alaska-eagle, 60 active frames including look and reset")
                    return
                }
            }
            step += 1
            Thread.sleep(forTimeInterval: 1.0 / 60)
        }
        print("Circuit timed out", arrived, drawn, feedback.flags)
        exit(3)
    }
}
