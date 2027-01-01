import XCTest

/// Apple's rule for games, played out with a simulated remote: Back pauses and resumes the dogfight, and
/// only on the title does it leave for the Home Screen.
final class BackButtonTests: XCTestCase {
    @MainActor
    func testBackLeavesOnlyFromTheTitle() {
        let app = XCUIApplication()
        app.launchArguments += ["--check-state", "--silent"]
        app.launch()
        XCTAssertTrue(app.wait(for: .runningForeground, timeout: 60))
        let game = app.descendants(matching: .any)["game-state"]
        XCTAssertTrue(game.waitForExistence(timeout: 60))
        settle("1 in the air")
        XCTAssertEqual(game.value as? String, "playing")

        press(.menu, "2 paused")
        XCTAssertEqual(game.value as? String, "paused")
        press(.menu, "3 resumed")
        XCTAssertEqual(game.value as? String, "playing")

        press(.menu, "4 paused again")
        XCTAssertEqual(game.value as? String, "paused")
        // "Main menu" is the last line but one: pressing down stops at "Settings", and once up is there.
        for button in Array(repeating: XCUIRemote.Button.down, count: 10) + [.up] {
            XCUIRemote.shared.press(button)
            Thread.sleep(forTimeInterval: 0.3)
        }
        press(.select, "5 title again")
        XCTAssertEqual(game.value as? String, "front")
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

#if targetEnvironment(simulator)
final class CouchJourneyTests: XCTestCase {
    @MainActor
    func testSwapSoloAndRejoin() { runCouch(["--check-swap"]) }

    @MainActor
    func testPilotReplacementWhileTruckKeepsDriving() { runCouch(["--check-jet"]) }

    @MainActor
    func testFirstPilotReturnsToTruck() { runCouch(["--check-first-jet"]) }

    @MainActor
    func testIndependentWalkersPassRaceAndRecallTheirOwnCars() { runCouch(["--check-walk"]) }

    @MainActor
    func testReplacementPadKeepsItsSeatThroughSkiingGoldRunAndDriving() { runCouch(["--check-handoff"]) }

    @MainActor
    func testFirstPlayerInvitesWingAndBoard() { runCouch(["--check-wing"]) }

    @MainActor
    func testTwoPlayersReturnAfterTowingAndFlying() { runCouch(["--check-tour"]) }

    @MainActor
    func testMarsStations() { runCouch(["--check-moon", "--mars"]) }

    @MainActor
    func testVenusCloudDeck() { runCouch(["--check-moon", "--venus"]) }

    @MainActor
    func testAstronautTraining() { runCouch(["--check-moon", "--alaska"]) }

    @MainActor
    func testMoonLandingAndIndependentCoreSamples() { runCouch(["--check-moon"]) }

    @MainActor
    func testParkedDriversShareATankAndRecoverBothCars() { runCouch(["--check-tank"]) }

    @MainActor
    func testParkedDriversInviteClimbAndRecoverTheirCars() { runCouch(["--check-parked-pass"]) }

    @MainActor
    func testTwoPlayersRaceAfterSkiingAndReturnToTheirCars() { runCouch(["--check-karts"]) }

    @MainActor
    private func runCouch(_ arguments: [String]) {
        let app = XCUIApplication()
        app.launchArguments += ["--check-base", "--check-couch"] + arguments
        app.launch()
        defer { app.terminate() }
        let game = app.descendants(matching: .any)["game-state"]
        XCTAssertTrue(game.waitForExistence(timeout: 90))
        var last = ""
        // The simulation advances one fixed step per rendered frame. A busy
        // simulator may still be making progress after 150 seconds. Bound
        // both the time spent on any one step and the whole journey.
        let clock = ContinuousClock()
        let deadline = clock.now.advanced(by: .seconds(300))
        var progressDeadline = clock.now.advanced(by: .seconds(45))
        repeat {
            let state = game.value as? String ?? ""
            if state != last {
                last = state
                progressDeadline = clock.now.advanced(by: .seconds(45))
                print("Two controllers: \(state)")
                let parkedStep = arguments.contains("--check-parked-pass") && ["declineParked", "choosePass", "offerPass", "passJet", "passWing", "passLand", "passStopped", "passFootList", "passFootMeet", "passRecall", "passCarList", "passCarMeet", "passRelease", "returnBase"].contains(state)
                if parkedStep || state.hasPrefix("moon") || ["guestRoams", "suggestTow", "hostRoams", "suggestRace", "declineRace", "retryTow", "passRetry", "meetList", "meetWalker", "findTruck", "mixedAsk", "lostSender", "heldSender", "releaseSender", "retryAsk", "mixedJoin", "findGuest", "brakeTruck", "catchUpMenu", "catchUp", "driveTogether", "bothMissing", "sameChoice", "leftClaim", "wrongSide", "chooseSides", "readySides", "driveSides", "rallyLeads", "truckLands", "bothParked", "parkedJoin", "bothJet", "firstJet", "freeJets", "landGuest", "flyOverCar", "firstReturn", "wakePair", "resumePair", "releasePair", "drivePair", "unplugJet", "spareJet", "resumeJet", "unplugDriver", "spareDriver", "releaseDriver", "returnPilot", "askHill", "chooseGear", "wingAndBoard", "backAtCars", "chooseSwap", "swappedDrive", "chooseSolo", "solo", "returnGuest", "driveAfterTow", "unplugPickup", "sparePickup", "resumePickup", "driverGames", "parkedAsk", "parkedJoin", "cars", "cabin", "bothCabins", "cabinTurn", "cabinStraight", "jetAndTruck", "recoverCar", "drive", "stop", "tow", "walk", "race", "climbAlone", "climb", "kartDrive", "tourerDrive", "offerDriver", "snowOffer", "ride", "boardHelmet", "skiHelmet", "lostSkier", "replaceSkier", "resumeSkier", "flyPods", "lostPod", "heldPod", "resumePod", "mineReturn", "readyBase", "pickGold", "offerGold", "enterGold", "cutGold", "scoopGold", "unloadGold", "goldDelivered", "pauseGold", "goldReturn", "pickSlope", "bothAsk", "offerSlope", "lostGuest", "reclaimGuest", "askSlopeAgain", "enterSlope", "pickKarts", "kartGrid", "offTrack", "podium", "requestRematch", "teamPodium", "lostKart", "replaceKart", "farFromCars", "recallSecond", "walkerJet", "walkerReturn", "rampList", "rampAsk", "rampChoose", "rampStart", "rampReturn", "driveAgain", "lostTruck", "heldTruck", "done"].contains(state) || state.hasPrefix("failed") {
                    let image = XCTAttachment(screenshot: XCUIScreen.main.screenshot())
                    image.name = "Two controllers \(state)"
                    image.lifetime = .keepAlways
                    add(image)
                }
            }
            if state == "done" || state.hasPrefix("failed") { break }
            Thread.sleep(forTimeInterval: 0.25)
        } while clock.now < deadline && clock.now < progressDeadline
        if last != "done" && !last.hasPrefix("failed") {
            let image = XCTAttachment(screenshot: XCUIScreen.main.screenshot())
            image.name = "Timeout at \(last)"
            image.lifetime = .keepAlways
            add(image)
            let reason = clock.now >= progressDeadline ? "No progress for 45 seconds" : "Journey exceeded five minutes"
            return XCTFail("\(reason) at \(last)")
        }
        XCTAssertEqual(last, "done")
    }
}
#endif
