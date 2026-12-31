// swiftc -D FRAME_HISTORY_TEST Shared/Log.swift scripts/check-history.swift -o /tmp/check-history
import Foundation

@main
struct CheckHistory {
    static func main() throws {
        precondition(FrameHistory.accepts("50.0 pictures a second, longest gap 20.0 ms, work 6.5 ms"))
        precondition(FrameHistory.accepts("view change panes=2 share=80 before_draw=3.50 wait=2.00 draw=5.00 ms Shown"))
        precondition(!FrameHistory.accepts("view change panes=2\nnoise"))
        precondition(FrameHistory.accepts("display period 20000 us 1920x1080"))
        for event in FrameHistory.Event.allCases {
            precondition(FrameHistory.accepts("frame event " + event.rawValue))
        }
        let swap = "hill shadows frame=481 panes=2 draw=5.71 wait=13.04 ms"
        precondition(FrameHistory.accepts(swap))
        precondition(!FrameHistory.accepts(swap + " extra"))
        precondition(!FrameHistory.accepts("hill shadows frame=1 panes=two draw=5.71 wait=0.00 ms"))
        precondition(!FrameHistory.accepts("frame event "))
        precondition(!FrameHistory.accepts("frame event tick user=unexpected"))
        precondition(!FrameHistory.accepts("pad 1 connected"))
        precondition(!FrameHistory.accepts("display period 20000 us\npad 1 connected"))
        var trace = FrameHistory.RallyTrace()
        var emitted: [String] = []
        for i in 0...1953 {
            let t = Double(i) * 0.02 + (i >= 10 ? 0.055 : 0) + (i >= 33 ? 1 : 0) + (i >= 1861 ? 0.02 : 0)
            trace.record(target: t + 0.02, entered: t, returned: t + (i == 9 ? 0.061 : 0.004),
                         period: 0.02) { emitted.append($0) }
            if i < 31 { precondition(emitted.isEmpty) }
        }
        precondition(emitted == ["rally tick=10 gap=75.00 previous_callback=61.00 outside_callback=14.00 ms",
                                 "rally tick=1861 gap=40.00 previous_callback=4.00 outside_callback=36.00 ms"])
        precondition(FrameHistory.accepts(emitted[0]))
        let folder = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        defer { try? FileManager.default.removeItem(at: folder) }
        func read(_ name: String) throws -> String {
            try String(contentsOf: folder.appendingPathComponent(name + ".log"), encoding: .utf8)
        }
        for line in ["one", "two", "three", "four", "five", "six", "oversized"] {
            try FrameHistory.append(Data((line + "\n").utf8), to: folder, capacity: 9)
        }
        let previous = try read("previous")
        let current = try read("current")
        precondition(previous == "four\n")
        precondition(current == "five\nsix\n")
        try FileManager.default.removeItem(at: folder)
        try FrameHistory.append(Data("again".utf8), to: folder, capacity: 9)
        let fresh = try read("current")
        precondition(fresh == "again")
    }
}
