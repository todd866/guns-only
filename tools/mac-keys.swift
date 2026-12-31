// Windowless check of the Mac keyboard data crossing the native engine boundary.
import GunsCore

@main
@MainActor
struct MacKeys {
    static func main() {
        let controls = Controls()
        func read(_ held: UInt32, _ pressed: UInt32, line: UInt = #line) {
            var frame = GunsFrame()
            controls.read(into: &frame)
            let board = frame.held.0
            precondition(frame.count == 1 && board.id == 1 && board.input.device == GUNS_DEVICE_KEYBOARD)
            precondition(board.input.keys == held && board.input.keys_pressed == pressed,
                         "line \(line): got \(board.input.keys), \(board.input.keys_pressed), expected \(held), \(pressed)")
        }
        func down(_ code: UInt16) { precondition(controls.macKey(code, down: true)) }
        func up(_ code: UInt16) { precondition(controls.macKey(code, down: false)) }

        let turn = GUNS_KEY_DOWN | GUNS_KEY_RIGHT | GUNS_KEY_W
        down(125); down(124); down(13)
        down(49); up(49); down(17); up(17)
        read(turn, turn | GUNS_KEY_SPACE | GUNS_KEY_T)
        read(turn, 0)
        down(33); up(33)
        read(turn, GUNS_KEY_DIM)
        down(30); up(30)
        read(turn, GUNS_KEY_BRIGHTEN)
        up(125); up(124); up(13)
        for (first, second, num, bit) in [(18, 28, 83, GUNS_KEY_ONE), (19, 25, 84, GUNS_KEY_TWO), (20, 29, 85, GUNS_KEY_THREE)] {
            down(11)
            down(UInt16(first)); up(UInt16(first))
            read(GUNS_KEY_B, GUNS_KEY_B | bit)
            down(UInt16(second)); down(UInt16(num))
            read(GUNS_KEY_B | bit, bit)
            up(UInt16(second)); read(GUNS_KEY_B | bit, 0)
            up(UInt16(num)); up(11); read(0, 0)
        }
        down(49); down(4)
        read(GUNS_KEY_SPACE | GUNS_KEY_H, GUNS_KEY_SPACE | GUNS_KEY_H)
        controls.release()

        let aliases: [(UInt16, UInt16, UInt32)] = [(0, 12, GUNS_KEY_A), (2, 14, GUNS_KEY_D), (36, 76, GUNS_KEY_ENTER)]
        for (first, second, action) in aliases {
            down(first); read(action, action)
            down(second); up(first); read(action, 0)
            up(second); read(0, 0)
        }
        down(49); controls.releaseKeys()
        precondition(controls.macKey(49, down: true, repeating: true))
        read(0, 0)
        down(49); read(GUNS_KEY_SPACE, GUNS_KEY_SPACE)
        controls.release()
        read(0, 0)
        print("Mac keyboard passed: roll, pull, throttle stops, brake, gun, padlock, help, aliases and interruption")
    }
}
