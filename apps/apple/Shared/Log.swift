import Foundation
import os

private let logger = Logger(subsystem: "com.gunsonly", category: "game")

/// The game's log: to the system's for a device, and to standard error for a test run.
/// Called from any thread, so it belongs to no actor.
func writeLog(level: UInt32, text: UnsafePointer<CChar>?, length: UInt32) {
    guard let text else { return }
    let bytes = UnsafeRawBufferPointer(start: text, count: Int(length))
    let line = String(decoding: bytes, as: UTF8.self)
    let type: OSLogType = level == 1 ? .error : level <= 3 ? .default : .debug
    logger.log(level: type, "\(line, privacy: .public)")
    let name = ["", "error", "warn", "info", "debug", "trace"][min(Int(level), 5)]
    FileHandle.standardError.write(Data("[guns] \(name): \(line)\n".utf8))
}
