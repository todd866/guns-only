import Foundation

/// Calibrate on a brief cluster of still samples. A single passing face or
/// a sample queued before the pilot clicked cannot become straight ahead.
struct CameraAim {
    private var first: (time: Double, right: Double, up: Double)?
    private var last = -Double.infinity
    private(set) var centered = false

    mutating func accepts(right: Double, up: Double, at time: Double) -> Bool {
        guard time.isFinite, time > last, abs(right) <= 1.6, abs(up) <= 1.6 else { return false }
        defer { last = time }
        if centered { return true }
        guard let first, time - last < 0.18,
              abs(right - first.right) < 0.055, abs(up - first.up) < 0.055 else {
            first = (time, right, up)
            return false
        }
        centered = time - first.time >= 0.16
        return centered
    }
}
