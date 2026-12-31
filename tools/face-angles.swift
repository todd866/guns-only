// Exercise Vision and the camera adapter with upright, unmirrored calibration
// frames. Never request camera access. Measure changes from the neutral pose.
import Foundation
import Vision

@main
struct CheckHeadAngles {
    static func main() throws {
        let frames = URL(fileURLWithPath: CommandLine.arguments[1], isDirectory: true)
        precondition(HeadCamera.angles([]) == nil)
        precondition(!HeadCamera.fresh(1.0, after: 1.01, now: 1.02))
        precondition(!HeadCamera.fresh(1.5, after: 1.01, now: 1.75))
        precondition(HeadCamera.fresh(1.8, after: 1.01, now: 1.84))
        var clock = CameraCadence()
        precondition(!clock.accepts(.nan))
        for hz in [24, 30, 60, 120] {
            let start = Double(hz)
            var accepted = 0
            var previous = -Double.infinity
            for i in 0..<(hz * 4) {
                let time = start + Double(i) / Double(hz) + (i.isMultiple(of: 2) ? 0 : 0.004)
                if clock.accepts(time) {
                    precondition(time - previous > 0.021)
                    previous = time
                    accepted += 1
                }
            }
            print(hz, "Hz source, frames accepted in four seconds", accepted)
            precondition(accepted == 4 * min(hz, 30))
        }
        func sample(_ name: String) throws -> (right: Double, up: Double) {
            let request = VNDetectFaceRectanglesRequest()
            let url = frames.appendingPathComponent(name + ".png")
            try VNImageRequestHandler(url: url, orientation: .up).perform([request])
            guard let angles = HeadCamera.angles(request.results ?? []) else {
                fatalError("No confident head pose for \(name)")
            }
            return angles
        }
        let zero = try sample("ahead")
        for (name, x, y) in [("left", -1, 0), ("right", 1, 0), ("up", 0, 1), ("down", 0, -1)] {
            let a = try sample(name)
            let right = a.right - zero.right
            let up = a.up - zero.up
            let along = right * Double(x) + up * Double(y)
            let across = right * Double(y) - up * Double(x)
            print(name, "right", right * 180 / .pi, "up", up * 180 / .pi)
            precondition(along > 0.14 && along < 0.65 && abs(across) < along / 2, "Unexpected direction for \(name)")
        }
    }
}
