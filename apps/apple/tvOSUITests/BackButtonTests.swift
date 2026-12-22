import XCTest

/// Apple's rule for games, played out with a simulated remote: Back pauses and resumes a flight, and
/// only on the title does it leave for the Home Screen.
final class BackButtonTests: XCTestCase {
    @MainActor
    func testBackLeavesOnlyFromTheTitle() {
        let app = XCUIApplication()
        app.launch()
        XCTAssertTrue(app.wait(for: .runningForeground, timeout: 60))
        settle("0 title")

        press(.select, "1 flying")
        press(.menu, "2 paused")
        XCTAssertEqual(app.state, .runningForeground, "Back must not leave a flight")
        press(.menu, "3 resumed")
        XCTAssertEqual(app.state, .runningForeground, "Back must not leave the pause menu")

        press(.menu, "4 paused again")
        // "End flight" is the last line, and pressing down stops there.
        for _ in 0..<6 {
            XCUIRemote.shared.press(.down)
            Thread.sleep(forTimeInterval: 0.3)
        }
        press(.select, "5 title again")
        press(.menu, "6 after Back on the title")
        let patience = Date.now.addingTimeInterval(10)
        while app.state == .runningForeground, Date.now < patience {
            Thread.sleep(forTimeInterval: 0.25)
        }
        XCTAssertNotEqual(app.state, .runningForeground, "Back on the title must go Home")
    }

    @MainActor
    private func press(_ button: XCUIRemote.Button, _ picture: String) {
        XCUIRemote.shared.press(button)
        settle(picture)
    }

    /// Waits longer than the game's quarter second of deafness after a Back press, then keeps a picture
    /// whether or not the test passes.
    @MainActor
    private func settle(_ name: String) {
        Thread.sleep(forTimeInterval: 1.5)
        let picture = XCTAttachment(screenshot: XCUIScreen.main.screenshot())
        picture.name = name
        picture.lifetime = .keepAlways
        add(picture)
    }
}
