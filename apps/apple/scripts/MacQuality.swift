// Exercise the app's Metal entry point without opening a window or an audio device.
import Foundation
import GunsCore
import Metal
import QuartzCore

let layer = CAMetalLayer()
layer.device = MTLCreateSystemDefaultDevice()
layer.pixelFormat = .bgra8Unorm
layer.frame = CGRect(x: 0, y: 0, width: 1280, height: 720)
layer.drawableSize = layer.frame.size
var config = GunsConfig()
config.version = GUNS_VERSION
config.flags = GUNS_START_MAC | GUNS_START_PICTURES
if CommandLine.arguments.contains("--metalfx") { config.flags |= GUNS_START_METALFX }
config.layer = Unmanaged.passUnretained(layer).toOpaque()
config.width = 1280
config.height = 720
let created = CommandLine.arguments[1].withCString { path in
    config.assets = path
    return guns_create(&config)
}
guard let engine = created else { exit(1) }
defer { guns_destroy(engine) }
var frame = GunsFrame()
frame.width = config.width
frame.height = config.height
var feedback = GunsFeedback()
var drawn = 0
for _ in 0..<12 {
    frame.shown_at = CACurrentMediaTime()
    let status = autoreleasepool { guns_frame(engine, &frame, &feedback) }
    guard status >= 0 else { exit(2) }
    if status == 1 { drawn += 1 }
    if drawn >= 3 { break }
    Thread.sleep(forTimeInterval: 0.02)
}
guard drawn == 3 else { exit(3) }
print("Metal presented three frames")
