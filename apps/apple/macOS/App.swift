import AppKit

@main
@MainActor
final class AppDelegate: NSObject, NSApplicationDelegate {
    private var window: NSWindow?
    // Lazy, because NSObject's initialiser may run on any thread and a view may not.
    private lazy var view = GameView(frame: NSRect(x: 0, y: 0, width: 1280, height: 800))

    static func main() {
        let app = NSApplication.shared
        let delegate = AppDelegate()
        app.setActivationPolicy(.regular)
        app.delegate = delegate
        // The application holds its delegate weakly, so it has to be kept here.
        withExtendedLifetime(delegate) { app.run() }
    }

    func applicationDidFinishLaunching(_ notification: Notification) {
        NSApp.mainMenu = menu()
        let window = NSWindow(
            contentRect: view.frame, styleMask: [.titled, .closable, .miniaturizable, .resizable],
            backing: .buffered, defer: false)
        window.title = "Guns Only"
        window.collectionBehavior = [.fullScreenPrimary]
        window.backgroundColor = .black
        window.contentMinSize = NSSize(width: 640, height: 400)
        window.isReleasedWhenClosed = false
        window.contentView = view
        window.center()
        window.makeKeyAndOrderFront(nil)
        window.makeFirstResponder(view)
        NSApp.activate()
        self.window = window
        view.start()
        if !Game.isDemo && !ProcessInfo.processInfo.arguments.contains("--window") {
            window.toggleFullScreen(nil)
        }
    }

    func applicationDidBecomeActive(_ notification: Notification) {
        view.returnToWindow()
    }

    // Keys go elsewhere once another app is in front, so the flight waits.
    func applicationDidResignActive(_ notification: Notification) {
        if !Game.isDemo { view.leave() }
    }

    func applicationShouldTerminateAfterLastWindowClosed(_ sender: NSApplication) -> Bool { true }

    private func menu() -> NSMenu {
        let app = NSMenu()
        app.addItem(withTitle: "Hide Guns Only", action: #selector(NSApplication.hide(_:)), keyEquivalent: "h")
        app.addItem(.separator())
        app.addItem(withTitle: "Quit Guns Only", action: #selector(NSApplication.terminate(_:)), keyEquivalent: "q")
        let window = NSMenu(title: "Window")
        window.addItem(withTitle: "Minimize", action: #selector(NSWindow.performMiniaturize(_:)), keyEquivalent: "m")
        let full = window.addItem(
            withTitle: "Full Screen", action: #selector(NSWindow.toggleFullScreen(_:)), keyEquivalent: "f")
        full.keyEquivalentModifierMask = [.command, .control]
        let flight = NSMenu(title: "Flight")
        for hint in ["Arrows  ·  Roll and pitch", "W / S  ·  More or less power", "A / D  ·  Rudder"] {
            flight.addItem(withTitle: hint, action: nil, keyEquivalent: "")
        }
        flight.addItem(.separator())
        for (title, action) in [
            ("Toggle Circuit Cues    X", #selector(GameView.circuitGuide(_:))),
            ("Landing Gear    G", #selector(GameView.gear(_:))),
            ("Change View    C", #selector(GameView.changeView(_:))),
            ("Restart Flight    R", #selector(GameView.restartFlight(_:))),
            ("Pause    Esc", #selector(GameView.pauseFlight(_:)))
        ] {
            let item = flight.addItem(withTitle: title, action: action, keyEquivalent: "")
            item.target = view
        }
        let viewMenu = NSMenu(title: "View")
        viewMenu.addItem(withTitle: "Drag to look · Release to center", action: nil, keyEquivalent: "")
        viewMenu.addItem(.separator())
        for (title, action, key) in [
            ("Camera Head Tracking", #selector(GameView.toggleTracking(_:)), "k"),
            ("Recenter Head Tracking", #selector(GameView.centreTracking(_:)), "j")
        ] {
            let item = viewMenu.addItem(withTitle: title, action: action, keyEquivalent: key)
            item.keyEquivalentModifierMask = [.option]
            item.target = view
        }
        let bar = NSMenu()
        for menu in [app, flight, viewMenu, window] {
            let item = NSMenuItem()
            item.submenu = menu
            bar.addItem(item)
        }
        return bar
    }
}
