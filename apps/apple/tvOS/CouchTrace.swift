#if targetEnvironment(simulator)
import Foundation
import GameController
import GunsCore

/// Two identically modelled pads, in reverse enumeration order. Feed the normal
/// native frame path and inspect the live simulation after Metal presentation.
@MainActor
final class CouchTrace {
    private enum Step: Int {
        case base, join, cars, pickRally, quickReturn, quickRelease, quickDrive
        case tankHold, tankPass, tankList, tankAsk, tankJoin, tankFire, tankDrive, tankPause, tankEnd, tankBack
        case pauseSwap, chooseSwap, swapped, swappedDrive, pauseSolo, chooseSolo, solo, returnGuest, guestDrive, boardAgain, driveAfterTow, brakeAgain, driverGames, driverTow, parkedAsk, parkedJoin
        case cabin, bothCabins, cabinTurn, cabinStraight, truckOutside, launchJet, jetAndTruck, recoverCar, chaseCar, drive, stop, park, inviteTow, offerTow, tow, pauseTow, leaveTow, back
        case walk, settle, inviteRace, offerRace, reconnect, rejoin, askAgain, confirm, race, pauseRace, leaveRace, home
        case moonList, moonOffer, moonDescent, moonFlare, moonLand, moonDrive, moonGuide, moonDrill, moonLoad, pauseMoon, leaveMoon, moonReturn
        case passLead, passBrake, passStopped, passWalk, passFootList, passFootMeet, passRecall, passCarList, passCarMeet, passRelease
        case declineParked, choosePass, offerPass, arrivePass, passJet, passWing, passLand, parkBuggy, climbAlone, boardBuggy, climb, coupe, oneKart, bothKarts, kartSeat, kartDrive, arc, flux, jade, odyssey, tugs, sleds, pickups, tourers, tourerDrive, pausePass, leavePass, returnBase
        case boardTruck, askDriver, offerDriver, horn, passDriver, routes, snowTab, snowOffer, joinSnow, board, ski, ride, boardHelmet, skiHelmet, lostSkier, replaceSkier, resumeSkier, leaveSnow
        case dismount, pickMine, offerMine, enterMine, flyPods, lostPod, heldPod, releasePod, resumePod, lostPilot, reclaimPilot, pauseMine, leaveMine, mineReturn, readyBase
        case pickGold, offerGold, enterGold, cutGold, scoopGold, unloadGold, goldDelivered, pauseGold, leaveGold, goldReturn
        case pickSlope, bothAsk, offerSlope, lostGuest, reclaimGuest, selectAgain, askSlopeAgain, enterSlope, slopeReturn
        case pickKarts, offerKarts, kartGrid, firstGate, steerWide, offTrack, resetKart, sprint, podium, requestRematch, rematch, launchAgain, lostKart, replaceKart, neutralKart, resumeKart
        case teamGrid, teamSprint, teamPodium, pauseKarts, leaveKarts, kartReturn, stroll, farFromCars, recallSecond, walkerJet, walkerReturn, rampList, rampAsk, rampChoose, rampStart, rampClear, rampRoll, rampStop, rampPause, rampEnd, rampReturn, recallFirst, driveAgain, lostTruck, heldTruck, neutralTruck, resumeTruck, done
        case openHill, askHill, joinHill, chooseGear, startPair, inflate, wingAndBoard, leaveHill, backAtCars
        case bothJet, firstJet, joinFlight, freeJets, landGuest, flyOverCar, firstReturn, drivePair
        case wakePair, resumePair, releasePair
        case rallyLeads, truckJoins, truckLands, bothParked
        case guestRoams, suggestTow, declineTow, hostRoams, waitForWalkers, suggestRace, declineRace
        case retryTow, passRetry, meetList, meetWalker, findTruck, mixedList, mixedAsk, lostSender, heldSender, releaseSender, retryList, retryAsk, mixedJoin, findGuest, truckOnlyDrive, brakeTruck
        case bothMissing, sameChoice, leftClaim, wrongSide, chooseSides, readySides, resumeSides, driveSides
        case pullAway, parkApart, catchUpMenu, catchUp, driveTogether
        case unplugPickup, sparePickup, releasePickup, resumePickup
        case unplugJet, spareJet, resumeJet, unplugDriver, spareDriver, releaseDriver, returnPilot
    }

    private let quickSeat = ["--check-quick-left", "--check-quick-right"].firstIndex {
        ProcessInfo.processInfo.arguments.contains($0)
    }
    private let checkTank = ProcessInfo.processInfo.arguments.contains("--check-tank")
    private var gunnerFired = false
    private let checkSwap = ProcessInfo.processInfo.arguments.contains("--check-swap")
    private let checkWing = ProcessInfo.processInfo.arguments.contains("--check-wing")
    private let checkJet = ProcessInfo.processInfo.arguments.contains("--check-jet")
    private let checkFirst = ProcessInfo.processInfo.arguments.contains("--check-first-jet")
    private let checkWalk = ProcessInfo.processInfo.arguments.contains("--check-walk")
    private let checkTour = ProcessInfo.processInfo.arguments.contains("--check-tour")
    private let destination = ["--moon", "--mars", "--venus", "--alaska"].firstIndex {
        ProcessInfo.processInfo.arguments.contains($0)
    } ?? 0
    private let checkMoon = ProcessInfo.processInfo.arguments.contains("--check-moon")
    private let checkPass = ProcessInfo.processInfo.arguments.contains("--check-parked-pass")
    private let checkKarts = ProcessInfo.processInfo.arguments.contains("--check-karts")
    private let checkHandoff = ProcessInfo.processInfo.arguments.contains("--check-handoff")
    private var replacedFirst = false
    private var applePads: Bool { quickSeat != nil || checkTank || checkMoon || checkHandoff || checkSwap || checkWing || checkJet || checkFirst || checkWalk || checkPass }
    private var unplugged: Bool { step == .unplugPickup || step == .unplugJet || step == .unplugDriver }
    private var step = Step.base
    private var tick = 0
    private var frames = 0
    private var goldRange = 0.0
    private var before: [Double] = []
    private var parkedRound = false
    private var parked: [Double] = []
    private var beforeFlyover: [Double] = []
    private var returned: [Double] = []
    private var routesAtStop = (0.0, 0.0)
    private var stoppedAt = 0.0
    private var openingAttempts = 0
    private var failed = false
    // Allow a headless simulator to report the same state as the UI test.
    private let logSteps = ProcessInfo.processInfo.arguments.contains("--log-couch")
    // Hold only the scripted clock. The display and simctl remain responsive
    // while the host captures this frame, even on a busy simulator.
    private let captureID = ProcessInfo.processInfo.environment["COUCH_CAPTURE"].flatMap { UUID(uuidString: $0) }
    private let captureSteps = Set((ProcessInfo.processInfo.environment["COUCH_STEPS"] ?? "").split(separator: " ").map(String.init))
    private var capture: (path: String, deadline: TimeInterval)?
    var awaitingCapture: Bool {
        guard let pending = capture else { return false }
        if FileManager.default.fileExists(atPath: pending.path) {
            capture = nil
            return false
        }
        if ProcessInfo.processInfo.systemUptime < pending.deadline { return true }
        capture = nil
        failed = true
        result = "failed capture timeout \(result)"
        return false
    }

    private(set) var result = "base" {
        didSet {
            if logSteps && oldValue != result {
                if let captureID, captureSteps.contains(result) {
                    let path = NSHomeDirectory() + "/tmp/couch-\(captureID.uuidString)-\(result)"
                    capture = (path, ProcessInfo.processInfo.systemUptime + 30)
                }
                FileHandle.standardError.write(Data("Couch step \(result)\n".utf8))
            }
        }
    }

    // The focused journeys use Apple snapshots through the same handlers, polling
    // and player feedback as hardware. Keep the scripted disconnect journey
    // separate so it can reproduce precise device IDs and one-frame losses.
    private let notifications = NotificationCenter()
    private lazy var controls = Controls { [weak self] in
        guard let self else { return [] }
        return self.step == .base ? self.pads : Array(self.pads.reversed())
    }
    private var pads: [GCController] = []
    private var expected = GunsFrame()

    init() {
        if applePads {
            pads = [.withExtendedGamepad(), .withExtendedGamepad()]
            if quickSeat != nil { controls.start(notifications: notifications) }
            else { controls.updateDevices(pads) }
            stageInput()
        }
    }

    // Set controls one display interval before reading them. Button callbacks
    // may arrive on the main queue after setValue returns.
    private func stageInput() {
        var next = GunsFrame()
        script(&next)
        // A fresh device enumeration can come back reversed. The two connected
        // objects must retain their IDs, even when the children swap seats.
        if step == .swapped && tick == 0 { controls.updateDevices(Array(pads.reversed())) }
        // The first object in the adapter belongs to P2 after solo and rejoin.
        // Remove it, then enumerate the spare first. The surviving pad must
        // move to slot zero without losing P1's car or indicator.
        if unplugged && tick == 0 {
            pads.removeFirst()
            controls.updateDevices(pads)
        }
        if (step == .sparePickup || step == .spareJet || step == .spareDriver) && tick == 0 {
            pads.append(.withExtendedGamepad())
            controls.updateDevices(Array(pads.reversed()))
        }
        // P2 offered a ski trip. P1 drops before answering. Keep P2 in
        // the first adapter slot even when the replacement is listed first.
        if checkHandoff && tick == 0 {
            if step == .lostGuest {
                pads.removeLast()
                controls.updateDevices(pads)
            } else if step == .reclaimGuest {
                pads.append(.withExtendedGamepad())
                controls.updateDevices(Array(pads.reversed()))
                replacedFirst = true
            } else if step == .goldReturn {
                controls.updateDevices(Array(pads.reversed()))
            }
        }
        // P2 drops on the exact frame P1 presses Down to join. Retain
        // the object so it can reconnect behind the surviving driver.
        if step == .bothMissing && tick == 0 {
            // Both identities were lost. P2's new controller appears first.
            pads = [.withExtendedGamepad(), .withExtendedGamepad()]
            controls.updateDevices(pads)
        }
        let activePads = pads.dropFirst(step == .lostSender ? 1 : 0)
        if tick == 0 && (step == .lostSender || step == .heldSender) {
            controls.updateDevices(Array(activePads.reversed()))
        }
        if step == .quickReturn, tick == 0, let quickSeat {
            // The first pad belongs to the right player. Both devices are
            // already visible in reverse order when either notification runs.
            let pad = pads[1 - quickSeat]
            notifications.post(name: .GCControllerDidDisconnect, object: pad)
            notifications.post(name: .GCControllerDidConnect, object: pad)
            next.reconnected = 1 << (1 - quickSeat)
        }
        expected = next
        // Both virtual pads release Y before the read. Keep the pressed edge
        // on each one, including P1 in the second enumerated slot.
        expected.held.0.input.buttons &= ~GUNS_BUTTON_Y
        expected.held.1.input.buttons &= ~GUNS_BUTTON_Y
        for (controller, held) in zip(activePads, [next.held.0, next.held.1]) {
            let pad = controller.extendedGamepad!
            let input = held.input
            pad.leftThumbstick.setValueForXAxis(input.left_x, yAxis: input.left_y)
            pad.rightThumbstick.setValueForXAxis(input.right_x, yAxis: input.right_y)
            pad.leftTrigger.setValue(input.left_trigger)
            pad.rightTrigger.setValue(input.right_trigger)
            pad.leftShoulder.setValue(input.buttons & GUNS_BUTTON_LB == 0 ? 0 : 1)
            pad.buttonA.setValue(input.buttons & GUNS_BUTTON_A == 0 ? 0 : 1)
            pad.buttonB.setValue(input.buttons & GUNS_BUTTON_B == 0 ? 0 : 1)
            pad.buttonX.setValue(input.buttons & GUNS_BUTTON_X == 0 ? 0 : 1)
            // A quick vehicle tap can be over before the next display refresh.
            if input.pressed & GUNS_BUTTON_Y != 0 {
                pad.buttonY.setValue(1)
                pad.buttonY.setValue(0)
            }
            pad.rightShoulder.setValue(input.buttons & GUNS_BUTTON_RB == 0 ? 0 : 1)
            pad.buttonMenu.setValue(input.buttons & GUNS_BUTTON_MENU == 0 ? 0 : 1)
            let vertical: Float = input.buttons & GUNS_BUTTON_DOWN != 0 ? -1 : (input.buttons & GUNS_BUTTON_UP != 0 ? 1 : 0)
            pad.dpad.setValueForXAxis(input.buttons & GUNS_BUTTON_RIGHT == 0 ? 0 : 1, yAxis: vertical)
        }
    }

    func input(_ frame: inout GunsFrame) {
        guard applePads else { return script(&frame) }
        frame.shown_at = expected.shown_at
        controls.read(into: &frame)
        guard !failed, step != .done else { return }
        if quickSeat != nil, frame.reconnected != expected.reconnected {
            failed = true
            result = "failed \(step) return mask \(frame.reconnected)/\(expected.reconnected)"
            return
        }
        guard frame.count == expected.count else {
            failed = true
            result = "failed \(step) connected pads \(frame.count)/\(expected.count)"
            return
        }
        let samples = [(frame.held.0, expected.held.0), (frame.held.1, expected.held.1)]
        for (actual, wanted) in samples.prefix(Int(expected.count)) {
            let a = actual.input, w = wanted.input
            guard a.device == GUNS_DEVICE_PAD, a.pads == expected.count,
                  a.buttons == w.buttons, a.pressed == w.pressed,
                  abs(a.left_x - w.left_x) < 0.01, abs(a.left_y - w.left_y) < 0.01,
                  abs(a.right_x - w.right_x) < 0.01, abs(a.right_y - w.right_y) < 0.01,
                  abs(a.left_trigger - w.left_trigger) < 0.01, abs(a.right_trigger - w.right_trigger) < 0.01 else {
                failed = true
                result = "failed \(step) pad \(actual.id) buttons \(a.buttons)/\(w.buttons) edges \(a.pressed)/\(w.pressed)"
                return
            }
        }
    }

    private func script(_ frame: inout GunsFrame) {
        frames += 1
        frame.shown_at = Double(frames) / 24
        var first = GunsHeld(), second = GunsHeld()
        // The kart journey starts with the same two pads that finished the tour.
        first.id = step.rawValue >= Step.heldTruck.rawValue ? 46 : (checkKarts || step.rawValue >= Step.replaceSkier.rawValue ? 44 : 41)
        second.id = step.rawValue >= Step.replaceKart.rawValue ? 45 : (checkKarts || step.rawValue >= Step.rejoin.rawValue ? 43 : 42)
        first.model = 7
        second.model = 7
        let single = step == .lostSender || unplugged || step == .lostGuest || step == .lostPilot || step == .lostTruck || step == .reconnect || step == .lostPod || step == .lostSkier || step == .lostKart
        first.input.device = GUNS_DEVICE_PAD
        first.input.pads = single ? 1 : 2
        second.input = first.input
        if !failed {
            switch step {
            case .base: first.input.left_x = 0.22
            case .tankHold:
                // Y is a short tap after LT has been held across several polls.
                first.input.left_trigger = 1
                if tick == 8 { first.input.pressed = GUNS_BUTTON_Y }
            case .tankList:
                if tick == 0 { second.input.pressed = GUNS_BUTTON_DOWN }
                if [5, 10, 15, 20].contains(tick) { second.input.pressed = GUNS_BUTTON_UP }
            case .tankFire:
                second.input.left_trigger = 1
                second.input.right_trigger = 1
            case .tankDrive:
                first.input.right_trigger = 1
            case .declineParked:
                if tick == 0 { second.input.pressed = GUNS_BUTTON_DOWN }
                if tick == 8 { second.input.pressed = GUNS_BUTTON_A }
                if tick >= 10 && tick < 60 { second.input.right_trigger = 1 }
                if tick == 18 { first.input.pressed = GUNS_BUTTON_B }
            case .cabinTurn:
                first.input.left_x = -0.8
                second.input.left_x = 0.8
            case .swapped, .kartReturn:
                if (step == .swapped || checkPass) && tick < 42 { first.input.right_trigger = 1 }
            case .quickReturn, .quickRelease, .quickDrive:
                first.input.right_trigger = step == .quickRelease && quickSeat == 0 ? 0 : 1
                second.input.right_trigger = step == .quickRelease && quickSeat == 1 ? 0 : 1
            case .swappedDrive:
                first.input.right_trigger = 1
            case .guestDrive:
                second.input.right_trigger = 1
            case .chooseSwap, .chooseSolo:
                // To the line about the two players: four down to Settings and in, six down to In this game and in, two down.
                // What has just come up takes no press for half a second.
                var pad = step == .chooseSwap ? second : first
                if [0, 4, 8, 12, 32, 36, 40, 44, 48, 52, 72, 76].contains(tick) { pad.input.pressed = GUNS_BUTTON_DOWN }
                if tick == 16 || tick == 56 { pad.input.pressed = GUNS_BUTTON_A }
                // Turned to the right, the line says that the other leaves.
                if tick == 80, step == .chooseSolo { pad.input.pressed = GUNS_BUTTON_RIGHT }
                if step == .chooseSwap { second = pad } else { first = pad }
            case .freeJets:
                first.input.left_x = -0.32
                second.input.left_x = 0.32
                if checkFirst { second.input.right_trigger = 1 }
            case .landGuest:
                if tick < 42 { second.input.right_trigger = 1 }
            case .flyOverCar:
                first.input.left_x = -0.25
                first.input.right_trigger = 1
                second.input.right_trigger = 0.7
                if tick == 32 { second.input.pressed = GUNS_BUTTON_UP }
            case .firstReturn:
                if tick < 42 { first.input.right_trigger = 1 }
                second.input.right_trigger = 0.7
            case .wakePair, .resumePair:
                second.input.right_trigger = 1
                if step == .resumePair {
                    if tick == 0 { first.input.pressed = GUNS_BUTTON_A }
                    if tick >= 6 { first.input.right_trigger = 0.85 }
                }
            case .drivePair:
                first.input.right_trigger = 0.85
                second.input.right_trigger = 0.65
            case .jetAndTruck:
                first.input.right_trigger = 0.75
                second.input.left_x = 0.32
            case .kartGrid, .firstGate, .steerWide, .offTrack, .resetKart, .sprint:
                if step == .steerWide { second.input.left_x = 0.84 }
                first.input.right_trigger = 1
                second.input.right_trigger = 0.72
            case .launchAgain, .lostKart, .replaceKart, .neutralKart, .resumeKart, .teamSprint:
                first.input.right_trigger = 1
                if step != .neutralKart { second.input.right_trigger = 1 }
            case .replaceSkier, .reclaimPilot, .pauseMine, .leaveMine, .mineReturn:
                first.input.left_y = 1
            case .stroll:
                first.input.left_y = 1
                second.input.left_y = -1
            case .moonList:
                if tick < 24 + destination * 4 && tick.isMultiple(of: 4) { second.input.pressed = GUNS_BUTTON_X }
            case .moonDescent:
                if tick == 0 { first.input.pressed = GUNS_BUTTON_A }
                if tick < 60 { second.input.right_trigger = 0.65 }
            case .moonDrive, .moonGuide:
                first.input.buttons = GUNS_BUTTON_X
                second.input.buttons = GUNS_BUTTON_X
                if step == .moonDrive && tick == 0 {
                    first.input.pressed = GUNS_BUTTON_X
                    second.input.pressed = GUNS_BUTTON_X
                }
            case .moonDrill:
                first.input.buttons = GUNS_BUTTON_A
                second.input.buttons = GUNS_BUTTON_A
                if tick == 0 {
                    first.input.pressed = GUNS_BUTTON_A
                    second.input.pressed = GUNS_BUTTON_A
                }
            case .passLead:
                first.input.right_trigger = 0.95
            case .passCarMeet:
                // Hold gas through the move. The buggy must wait for neutral.
                second.input.right_trigger = 1
            case .climbAlone:
                second.input.right_trigger = 0.72
            case .driveAfterTow, .drive, .climb, .kartDrive, .tourerDrive, .driveAgain:
                first.input.right_trigger = 0.85
                second.input.right_trigger = 0.65
            case .spareDriver:
                first.input.right_trigger = 1
            case .unplugJet, .spareJet, .resumeJet:
                first.input.right_trigger = 0.65
                if step == .spareJet { second.input.left_x = 0.8 }
            case .unplugPickup, .sparePickup, .releasePickup, .resumePickup:
                first.input.right_trigger = 0.65
                if step == .sparePickup || step == .resumePickup { second.input.right_trigger = 1 }
            case .lostTruck, .heldTruck, .neutralTruck, .resumeTruck:
                if step != .neutralTruck { first.input.right_trigger = 1 }
                second.input.right_trigger = 0.35
            case .stop, .brakeAgain, .passBrake:
                first.input.buttons = GUNS_BUTTON_RB
                second.input.buttons = GUNS_BUTTON_RB
            case .lostPod, .heldPod, .releasePod, .resumePod:
                first.input.left_x = -1
                if step != .releasePod {
                    second.input.left_x = 1
                    second.input.right_trigger = 1
                }
            case .cutGold:
                first.input.right_trigger = 1
                second.input.right_trigger = 1
            case .scoopGold, .unloadGold:
                let thrust: Float = step == .unloadGold ? -0.38 : (goldRange > 24 ? 0.27 : 0)
                first.input.left_y = thrust
                second.input.left_y = thrust
            case .resumeSides where tick >= 4:
                // The tourer was still moving when both controllers vanished.
                second.input.left_trigger = 1
                second.input.right_trigger = 1
            case .driveSides:
                first.input.right_trigger = 1
                second.input.left_trigger = 1
                second.input.right_trigger = 1
            case .pullAway, .parkApart:
                first.input.left_trigger = 1
                first.input.right_trigger = 1
                second.input.right_trigger = 1
                if step == .parkApart { second.input.left_trigger = 1 }
            case .catchUpMenu:
                if tick == 0 { second.input.pressed = GUNS_BUTTON_DOWN }
            case .catchUp:
                if tick == 0 { second.input.pressed = GUNS_BUTTON_X }
            case .driveTogether:
                first.input.right_trigger = 0.9
                second.input.right_trigger = 0.65
                if tick == 32 { second.input.pressed = GUNS_BUTTON_UP }
            case .heldSender:
                second.input.left_y = 1
            case .guestRoams:
                second.input.left_y = -1
                // Navigate the list after the other player has started moving.
                if tick == 8 { first.input.pressed = GUNS_BUTTON_DOWN }
            case .hostRoams:
                first.input.left_y = 1
            case .waitForWalkers:
                first.input.right_x = 0.45
                second.input.right_y = -0.35
            case .findTruck:
                first.input.right_trigger = 1
            case .findGuest:
                // Release before truckOnlyDrive asks the guest to reverse.
                if tick < 40 { second.input.left_trigger = 1 }
            case .truckOnlyDrive:
                first.input.right_trigger = 0.87
                second.input.left_trigger = 0.94
            case .brakeTruck:
                first.input.left_trigger = 1
                first.input.right_trigger = 1
                second.input.right_trigger = 0.8
            case .walk, .flyPods:
                first.input.left_y = 1
                second.input.left_y = -1
            default: break
            }
            if tick == 0 {
                switch step {
                case .stop, .brakeAgain, .passBrake:
                    first.input.pressed = GUNS_BUTTON_RB
                    second.input.pressed = GUNS_BUTTON_RB
                case .guestRoams, .openHill: first.input.pressed = GUNS_BUTTON_X
                case .suggestTow, .retryTow: first.input.pressed = GUNS_BUTTON_A
                case .tankAsk, .tankBack: second.input.pressed = GUNS_BUTTON_A
                case .tankJoin: first.input.pressed = GUNS_BUTTON_DOWN
                case .tankPause: second.input.pressed = GUNS_BUTTON_MENU
                case .tankEnd: second.input.pressed = GUNS_BUTTON_DOWN
                case .tankPass, .declineTow, .passRetry: second.input.pressed = GUNS_BUTTON_B
                case .hostRoams: second.input.pressed = GUNS_BUTTON_X
                case .suggestRace: second.input.pressed = GUNS_BUTTON_A
                case .declineRace: first.input.pressed = GUNS_BUTTON_B
                case .mixedList, .retryList: second.input.pressed = GUNS_BUTTON_X
                case .mixedAsk, .retryAsk: second.input.pressed = GUNS_BUTTON_A
                case .lostSender, .mixedJoin: first.input.pressed = GUNS_BUTTON_DOWN
                case .resumeSides: second.input.pressed = GUNS_BUTTON_A
                case .sameChoice, .teamGrid:
                    first.input.pressed = GUNS_BUTTON_A
                    second.input.pressed = GUNS_BUTTON_A
                case .leftClaim: first.input.pressed = GUNS_BUTTON_A
                case .wrongSide: second.input.pressed = GUNS_BUTTON_A
                case .chooseSides: second.input.pressed = GUNS_BUTTON_X
                case .meetList: first.input.pressed = GUNS_BUTTON_X
                case .meetWalker: first.input.pressed = GUNS_BUTTON_RB
                case .findTruck: first.input.pressed = GUNS_BUTTON_LB
                case .findGuest: second.input.pressed = GUNS_BUTTON_LB
                case .askHill, .inflate: first.input.pressed = GUNS_BUTTON_A
                case .joinHill: second.input.pressed = GUNS_BUTTON_A
                case .chooseGear:
                    first.input.pressed = GUNS_BUTTON_RIGHT
                    second.input.pressed = GUNS_BUTTON_RIGHT
                case .bothJet:
                    first.input.pressed = GUNS_BUTTON_B
                    second.input.pressed = GUNS_BUTTON_B
                case .joinFlight, .rallyLeads: second.input.pressed = GUNS_BUTTON_B
                case .landGuest: second.input.pressed = GUNS_BUTTON_UP
                case .firstJet, .truckJoins: first.input.pressed = GUNS_BUTTON_B
                case .bothParked: second.input.pressed = GUNS_BUTTON_UP
                case .firstReturn, .truckLands: first.input.pressed = GUNS_BUTTON_UP
                case .leaveHill: second.input.pressed = GUNS_BUTTON_B
                case .pauseSwap, .pauseSolo: second.input.pressed = GUNS_BUTTON_MENU
                case .swapped, .solo: first.input.pressed = GUNS_BUTTON_A
                case .spareJet, .sparePickup, .returnGuest, .join, .tow, .rejoin, .confirm, .replaceKart: second.input.pressed = GUNS_BUTTON_A
                case .spareDriver, .reclaimGuest, .reclaimPilot, .heldTruck, .parkBuggy, .rematch, .offerKarts, .boardTruck, .ski, .dismount, .enterMine, .enterGold, .enterSlope: first.input.pressed = GUNS_BUTTON_A
                case .coupe: first.input.pressed = GUNS_BUTTON_Y
                case .oneKart, .arc, .flux, .jade, .odyssey, .tugs, .sleds, .pickups, .tourers, .skiHelmet:
                    first.input.pressed = GUNS_BUTTON_Y
                    second.input.pressed = GUNS_BUTTON_Y
                case .bothKarts, .pickRally, .boardHelmet: second.input.pressed = GUNS_BUTTON_Y
                case .bothCabins, .truckOutside: first.input.pressed = GUNS_BUTTON_R3
                case .cabin, .chaseCar, .kartSeat: second.input.pressed = GUNS_BUTTON_R3
                case .returnPilot, .launchJet, .recoverCar, .walkerJet, .walkerReturn: second.input.pressed = GUNS_BUTTON_UP
                case .routes: first.input.pressed = GUNS_BUTTON_UP
                case .recallFirst, .boardBuggy: first.input.pressed = GUNS_BUTTON_LB
                case .resetKart, .recallSecond: second.input.pressed = GUNS_BUTTON_LB
                case .snowTab: first.input.pressed = GUNS_BUTTON_LB
                case .replaceSkier: first.input.pressed = GUNS_BUTTON_B
                case .kartGrid where checkPass: second.input.pressed = GUNS_BUTTON_DOWN
                case .requestRematch, .kartGrid, .joinSnow, .ride: second.input.pressed = GUNS_BUTTON_A
                case .board: second.input.pressed = GUNS_BUTTON_RIGHT
                case .leaveSnow, .slopeReturn: second.input.pressed = GUNS_BUTTON_B
                case .boardAgain, .cars, .park, .snowOffer, .bothAsk, .startPair:
                    first.input.pressed = GUNS_BUTTON_A
                    second.input.pressed = GUNS_BUTTON_A
                case .driverGames, .driverTow: first.input.pressed = GUNS_BUTTON_DOWN
                case .parkedAsk: first.input.pressed = GUNS_BUTTON_A
                case .parkedJoin: second.input.pressed = GUNS_BUTTON_DOWN
                case .rampAsk, .rampStart, .rampReturn: second.input.pressed = GUNS_BUTTON_A
                case .rampChoose, .rampRoll: first.input.pressed = GUNS_BUTTON_A
                case .rampClear: second.input.pressed = GUNS_BUTTON_Y
                case .rampStop: second.input.pressed = GUNS_BUTTON_A
                case .rampPause: second.input.pressed = GUNS_BUTTON_MENU
                case .rampEnd: second.input.pressed = GUNS_BUTTON_DOWN
                case .inviteTow: first.input.pressed = GUNS_BUTTON_X
                case .choosePass: second.input.pressed = checkPass ? GUNS_BUTTON_DOWN : GUNS_BUTTON_Y
                case .offerPass: second.input.pressed = GUNS_BUTTON_A
                case .arrivePass: first.input.pressed = checkPass ? GUNS_BUTTON_DOWN : GUNS_BUTTON_A
                case .passWalk: second.input.pressed = GUNS_BUTTON_A
                case .passFootList, .passCarMeet: second.input.pressed = GUNS_BUTTON_X
                case .passFootMeet: second.input.pressed = GUNS_BUTTON_RB
                case .passRecall: second.input.pressed = GUNS_BUTTON_LB
                case .passCarList: second.input.pressed = GUNS_BUTTON_DOWN
                case .passJet: second.input.pressed = GUNS_BUTTON_B
                case .passWing: first.input.pressed = GUNS_BUTTON_B
                case .passLand:
                    first.input.pressed = GUNS_BUTTON_UP
                    second.input.pressed = GUNS_BUTTON_UP
                case .offerTow, .race: first.input.pressed = GUNS_BUTTON_A
                case .pauseMoon, .pauseTow, .pauseRace, .pausePass, .pauseMine, .pauseGold, .pauseKarts:
                    first.input.pressed = GUNS_BUTTON_A
                    second.input.pressed = GUNS_BUTTON_MENU
                case .askDriver, .inviteRace, .askAgain: second.input.pressed = GUNS_BUTTON_X
                case .horn: first.input.pressed = GUNS_BUTTON_X
                case .passDriver: first.input.pressed = GUNS_BUTTON_B
                case .moonOffer, .offerDriver, .offerRace, .offerMine, .offerGold, .offerSlope, .askSlopeAgain: second.input.pressed = GUNS_BUTTON_A
                case .leaveMoon, .leaveTow, .leaveRace, .leavePass, .leaveMine, .leaveGold, .leaveKarts: second.input.pressed = GUNS_BUTTON_DOWN
                case .moonReturn, .back, .home, .returnBase, .mineReturn, .goldReturn, .kartReturn: second.input.pressed = GUNS_BUTTON_A
                default: break
                }
            }
            // The sender presses A as the other controller drops. It must
            // not board a car when the pending invitation closes.
            if step == .lostGuest && tick == 0 { second.input.pressed = GUNS_BUTTON_A }
            if step == .openHill && tick == 6 { first.input.pressed = GUNS_BUTTON_UP }
            if step == .chooseGear && tick == 6 { first.input.pressed = GUNS_BUTTON_RIGHT }
            if step == .rampList && [0, 5, 10].contains(tick) { second.input.pressed = GUNS_BUTTON_DOWN }
            if step == .pickKarts {
                if tick == 0 { first.input.pressed = checkPass ? GUNS_BUTTON_DOWN : GUNS_BUTTON_X }
                if tick == 4 || tick == 8 { first.input.pressed = GUNS_BUTTON_UP }
            }
            if step == .pickGold && tick.isMultiple(of: 4) { second.input.pressed = GUNS_BUTTON_X }
            if step == .pickMine && tick.isMultiple(of: 4) { second.input.pressed = GUNS_BUTTON_X }
            if step == .selectAgain {
                if tick == 0 { second.input.pressed = GUNS_BUTTON_X }
                if tick == 4 { second.input.pressed = GUNS_BUTTON_UP }
            }
            // Holding both confirmations must never turn one request into
            // consent to the other. Release before P1 asks again.
            if checkWalk && step == .bothAsk && tick < 12 {
                first.input.buttons |= GUNS_BUTTON_A
                second.input.buttons |= GUNS_BUTTON_A
            }
            if step == .pickSlope && tick == 0 {
                first.input.pressed = GUNS_BUTTON_X
                second.input.pressed = GUNS_BUTTON_X
            }
            if step == .pickSlope && tick == 4 {
                first.input.pressed = GUNS_BUTTON_DOWN
                second.input.pressed = GUNS_BUTTON_UP
            }
            if (step == .mixedList || step == .retryList) && tick == 6 { second.input.pressed = GUNS_BUTTON_DOWN }
            // Neither driver's shortcut may replace a list or invitation on the other pane.
            if (step == .mixedList || step == .mixedAsk) && tick == 8 { first.input.pressed = GUNS_BUTTON_UP }
            if (step == .driverGames || step == .parkedAsk) && tick == 8 { second.input.pressed = GUNS_BUTTON_UP }
            if step == .inviteTow && tick == 4 { first.input.pressed = GUNS_BUTTON_X }
            if checkPass && step == .choosePass && tick == 6 { second.input.pressed = GUNS_BUTTON_Y }
            first.input.buttons |= first.input.pressed
            second.input.buttons |= second.input.pressed
        }
        frame.count = single ? 1 : 2
        if step.rawValue >= Step.unplugPickup.rawValue && step.rawValue < Step.unplugDriver.rawValue {
            frame.held.0 = first
            frame.held.1 = second
            return
        }
        frame.held.0 = step == .lostSender || step == .reconnect || step == .lostPod || step == .lostKart ? first : second
        frame.held.1 = first
    }

    func observe(_ engine: OpaquePointer, _ feedback: GunsFeedback) {
        guard !failed, step != .done else { return }
        defer { if applePads && !failed { stageInput() } }
        tick += 1
        var state = GunsCouchState()
        guns_couch_state(engine, &state)
        let pos = withUnsafeBytes(of: state.positions) { Array($0.bindMemory(to: Double.self)) }
        goldRange = state.goldRange
        let paused = feedback.flags & GUNS_FEEDBACK_QUIET != 0
        func fail(_ reason: String) {
            failed = true
            let moved = returned.count == pos.count ? zip(pos, returned).map { $0 - $1 } : []
            result = "failed \(step) \(reason) views=\(state.panes) walkers=\(state.walking) offer=\(state.invitation) paused=\(paused) at=\(pos) moved=\(moved)"
        }
        if applePads {
            controls.feel(feedback)
            let swapped = [Step.swapped, .swappedDrive, .pauseSolo, .chooseSolo].contains(step)
            let players: [UInt32] = step == .solo ? [0, 1] : (swapped ? [1, 2] : [2, 1])
            if step.rawValue >= Step.unplugDriver.rawValue {
                guard feedback.ids.0 == 4, feedback.hands.0.player == 2, pads[0].playerIndex == .index2 else {
                    return fail("pilot changed seats when driver left")
                }
                if !unplugged {
                    guard feedback.ids.1 == 5, feedback.hands.1.player == 1, pads[1].playerIndex == .index1 else {
                        return fail("replacement driver changed seats")
                    }
                }
            } else if step.rawValue >= Step.unplugPickup.rawValue {
                guard feedback.ids.0 == 3, feedback.hands.0.player == 1, pads[0].playerIndex == .index1 else {
                    return fail("surviving driver pad")
                }
                if !unplugged {
                    guard feedback.ids.1 == 4, feedback.hands.1.player == 2, pads[1].playerIndex == .index2 else {
                        return fail("spare P2 pad")
                    }
                }
            } else if step.rawValue >= Step.bothMissing.rawValue {
                let waiting = step == .bothMissing || step == .sameChoice
                let leftOnly = step == .leftClaim || step == .wrongSide
                let owners: [UInt32] = waiting ? [0, 0] : (leftOnly ? [0, 1] : [2, 1])
                guard feedback.ids.0 == 4, feedback.ids.1 == 5,
                      [feedback.hands.0.player, feedback.hands.1.player] == owners,
                      pads.map({ $0.playerIndex.rawValue }) == owners.map({ Int($0) - 1 }) else {
                    return fail("ambiguous spare assignment")
                }
            } else if step == .lostSender {
                guard feedback.ids.0 == 3, feedback.hands.0.player == 1,
                      pads[1].playerIndex == .index1 else { return fail("driver lost the pickup pad") }
            } else if step == .lostGuest {
                guard feedback.ids.0 == 2, feedback.hands.0.player == 2,
                      pads[0].playerIndex == .index2 else { return fail("sender changed seats") }
            } else if step != .base {
                guard feedback.ids.0 == 2, feedback.ids.1 == (replacedFirst ? 4 : 3),
                      [feedback.hands.0.player, feedback.hands.1.player] == players else { return fail("pad ownership") }
                guard pads.map({ $0.playerIndex.rawValue }) == players.map({ Int($0) - 1 }) else {
                    return fail("player indicators")
                }
            }
        } else if step == .lostTruck {
            guard feedback.ids.0 == 45, feedback.hands.0.player == 2 else { return fail("rally driver changed seats") }
        } else if step == .lostPod {
            guard feedback.ids.0 == 44, feedback.hands.0.player == 1 else { return fail("pod pilot changed seats") }
        } else if step == .lostKart {
            guard feedback.ids.0 == 44, feedback.hands.0.player == 1 else { return fail("kart driver changed seats") }
        } else if step == .lostGuest || step == .lostSkier || step == .lostPilot {
            guard feedback.ids.0 == 43, feedback.hands.0.player == 2 else { return fail("boarder changed seats") }
        } else if step != .base && step != .reconnect {
            let firstID: UInt32 = step.rawValue >= Step.heldTruck.rawValue ? 46 : (checkKarts || step.rawValue >= Step.replaceSkier.rawValue ? 44 : 41)
            let id: UInt32 = step.rawValue >= Step.replaceKart.rawValue ? 45 : (checkKarts || step.rawValue >= Step.rejoin.rawValue ? 43 : 42)
            guard feedback.ids.0 == id, feedback.hands.0.player == 2,
                  feedback.ids.1 == firstID, feedback.hands.1.player == 1 else { return fail("seat ownership") }
        }
        func moved(_ previous: [Double]) -> Bool {
            [0, 3].allSatisfy { i in
                let dx = pos[i] - previous[i], dz = pos[i + 2] - previous[i + 2]
                return dx * dx + dz * dz > 0.25
            }
        }
        func gridDistance(_ i: Int) -> Double {
            let dx = pos[i] - before[i], dz = pos[i+2] - before[i+2]
            return (dx*dx + dz*dz).squareRoot()
        }
        // Announce a view only after its input has reached the rendered frames.
        // The previous step can still be on screen when the state machine advances.
        guard tick >= 3 else { return }
        let announce: Int
        switch step {
        case .declineParked: announce = 30
        case .choosePass where checkPass, .tankHold: announce = 10
        case .tankList: announce = 23
        default: announce = 3
        }
        if tick == announce { result = String(describing: step) }
        switch step {
        case .base:
            guard state.walking == 1, state.panes == 1 else {
                if tick > 240 { fail("base never opened") }
                return
            }
        case .join, .rejoin:
            guard state.walking == 3, state.panes == 2, state.invitation == 0 else { return fail("join") }
            if checkWalk {
                guard tick >= 20 else { return }
                before = pos
                parked = pos
            }
        case .guestRoams, .hostRoams:
            guard state.panes == 2, state.walking == 3, state.invitation == 0 else {
                return fail("browsing interrupted exploration")
            }
            let walker = step == .guestRoams ? 3 : 0
            guard gridDistance(3-walker) < 0.15 else { return fail("stick moved the browser") }
            guard tick >= 100 else { return }
            guard gridDistance(walker) > 6 else { return fail("walker \(walker/3+1) travelled \(gridDistance(walker)) m while partner browsed") }
        case .retryTow, .passRetry:
            guard state.invitation == (step == .retryTow ? 2 : 0), state.tow == 0,
                  state.walking == 3, state.panes == 2, pos == returned else {
                return fail("simultaneous ask lost the towing choice or moved a walker")
            }
            guard tick >= 24 else { return }
        case .suggestTow, .suggestRace:
            guard state.invitation == (step == .suggestTow ? 2 : 1), state.walking == 3 else {
                return fail("wrong walker or game")
            }
            guard tick >= 22 else { return }
        case .declineTow, .declineRace:
            guard state.invitation == 0, state.walking == 3, state.panes == 2, state.tow == 0, state.race == 0 else {
                return fail("pass left an activity open")
            }
            guard tick >= 28 else { return }
            before = pos
        case .waitForWalkers:
            guard tick >= 32 else { return }
            guard hypot(pos[0]-pos[3], pos[2]-pos[5]) > 15 else { return fail("walkers stayed together") }
            returned = pos
        case .meetList, .meetWalker:
            guard tick >= 24 else { return }
            let gap = hypot(pos[0]-pos[3],pos[2]-pos[5])
            guard state.walking == 3, state.panes == 2, state.invitation == 0,
                  hypot(pos[3]-returned[3],pos[5]-returned[5]) < 0.15,
                  step == .meetList ? gap >= 15 : (gap > 2 && gap < 4.5) else {
                return fail("walking catch up gap \(gap)")
            }
        case .findTruck, .findGuest:
            let truckOnly = step == .findTruck
            if tick == 6 { before = pos }
            guard tick >= 44 else { return }
            guard gridDistance(truckOnly ? 0 : 3) < 0.3 else { return fail("held pedal moved recalled car") }
            guard state.panes == 2, state.walking == (truckOnly ? 2 : 0), state.truckSeats == 1,
                  hypot(pos[0]-parked[0], pos[2]-parked[2]) < 5 else { return fail("wrong pickup recall") }
            guard state.tourerSeats == (truckOnly ? 0 : 2) else { return fail("wrong guest car") }
            let target = truckOnly ? returned : parked
            guard hypot(pos[3]-target[3], pos[5]-target[5]) < (truckOnly ? 0.15 : 5) else {
                return fail("recall moved the other player")
            }
            before = pos
        case .mixedList, .mixedAsk, .lostSender, .heldSender, .releaseSender, .retryList, .retryAsk:
            let offering = step == .mixedAsk || step == .retryAsk
            guard !paused, state.tow == 0, state.plannerOpen == 0, state.walking == 2, state.truckSeats == 1, state.panes == 2,
                  state.invitation == (offering ? 10 : 0),
                  gridDistance(0) < 0.5, gridDistance(3) < 0.15 else {
                return fail("walker inviting a parked driver")
            }
            guard tick >= 24 else { return }
        case .back where checkWalk:
            guard !paused, state.tow == 0, state.invitation == 0, state.panes == 2,
                  state.walking == 2, state.truckSeats == 1, state.tourerSeats == 0,
                  gridDistance(0) < 0.5, gridDistance(3) < 0.15 else {
                return fail("tow changed the parked driver or distant walker")
            }
            guard tick >= 24 else { return }
        case .truckOnlyDrive:
            guard tick >= 38 else { return }
            guard state.truckSeats == 1, state.tourerSeats == 2, gridDistance(0) > 6,
                  gridDistance(0) > gridDistance(3) else { return fail("independent pedals after recall") }
        case .brakeTruck:
            // Allow three seconds to stop, then measure one second of travel.
            if tick == 72 { before = pos }
            guard tick >= 96 else { return }
            guard state.panes == 2, state.truckSeats == 1, state.tourerSeats == 2,
                  gridDistance(0) < 0.3, gridDistance(3) > 3 else {
                return fail("both triggers on P1: truck \(gridDistance(0)) m, P2 \(gridDistance(3)) m")
            }
        case .bothMissing, .sameChoice, .leftClaim, .wrongSide, .chooseSides, .readySides, .resumeSides, .driveSides:
            guard paused == (step != .resumeSides && step != .driveSides), state.walking == 0, state.truckSeats == 1, state.tourerSeats == 2,
                  state.panes == 2, state.invitation == 0 else { return fail("recovery paused=\(paused) pickup=\(state.truckSeats) tourer=\(state.tourerSeats)") }
            guard tick >= (step == .resumeSides ? 96 : step == .driveSides ? 42 : 24) else { return }
            if step == .resumeSides { before = pos }
            if step == .driveSides {
                guard gridDistance(0) > 5, gridDistance(0) > gridDistance(3) else {
                    return fail("P1 spare did not drive pickup")
                }
            }
        case .pullAway:
            if tick > 160 { return fail("cars could not separate") }
            guard tick >= 48, hypot(pos[0]-pos[3], pos[2]-pos[5]) > 30 else { return }
        case .parkApart:
            guard tick >= 110 else { return }
            before = pos
        case .catchUpMenu:
            guard tick >= 24 else { return }
            guard gridDistance(0) < 0.5, gridDistance(3) < 0.5, state.invitation == 0,
                  hypot(pos[0]-pos[3], pos[2]-pos[5]) > 15 else { return fail("parking for catch up") }
        case .catchUp:
            guard tick >= 24 else { return }
            let gap = hypot(pos[0]-pos[3], pos[2]-pos[5])
            guard gridDistance(0) < 0.5, gridDistance(3) > 1, gap > 6, gap < 14.5,
                  state.truckSeats == 1, state.tourerSeats == 2, state.invitation == 0,
                  state.walking == 0, state.panes == 2 else { return fail("catch up gap \(gap)") }
            before = pos
        case .driveTogether:
            guard tick >= 42 else { return }
            guard state.jet == 0, state.truckSeats == 1, state.tourerSeats == 2 else {
                return fail("moving driver switched to a jet")
            }
            guard gridDistance(0) > 2, gridDistance(3) > 2 else { return fail("drive after catch up") }
        case .tankHold:
            guard state.walking == 3, state.panes == 2, state.tankWave == 0,
                  state.invitation == (tick <= 8 ? 0 : 21) else { return fail("LT then Y on foot") }
            guard tick >= 20 else { return }
        case .tankPass:
            guard state.walking == 3, state.invitation == 0, state.tankWave == 0 else { return fail("decline on foot") }
        case .tankList, .tankAsk:
            guard state.truckSeats == 1, state.tourerSeats == 2, state.walking == 0, state.panes == 2,
                  state.invitation == (step == .tankList ? 0 : 22) else { return fail("parked tank invitation") }
            guard tick >= (step == .tankList ? 36 : 18) else { return }
            parked = pos
        case .tankJoin, .tankFire, .tankDrive:
            guard !paused, state.panes == 2, state.tankWave == 1, state.invitation == 0 else {
                return fail("tank entry and seats")
            }
            if step == .tankJoin {
                guard tick >= 12 else { return }
                before = pos
            } else if step == .tankFire {
                gunnerFired = gunnerFired || state.gunnerRecoil != 0
                guard gridDistance(0) < 1 else { return fail("P2 fire moved the hull") }
                guard tick >= 30 else { return }
                guard gunnerFired else { return fail("missing P2 recoil") }
                before = pos
            } else {
                guard tick >= 60 else { return }
                guard gridDistance(0) > 3 else { return fail("P1 throttle did not move tank") }
            }
        case .tankPause:
            guard paused else { return fail("gunner pause") }
        case .tankEnd:
            guard paused else { return fail("left tank early") }
            if state.endSelected == 0 { tick = 0; return }
        case .tankBack:
            guard !paused, state.tankWave == 0, state.panes == 2, state.walking == 0,
                  state.truckSeats == 1, state.tourerSeats == 2, state.invitation == 0,
                  zip(pos, parked).allSatisfy({ abs($0 - $1) < 0.5 }) else { return fail("lost parked cars after tank") }
            guard tick >= 18 else { return }
        case .cars:
            guard tick >= 24 else { return }
            guard state.walking == 0, state.panes == 2 else { return fail("boarding") }
            before = pos
        case .pickRally:
            guard state.rallySeats == 2, state.walking == 0 else { return fail("guest rally car") }
            if checkWing && tick < 24 { return }
            if checkJet || checkWing { parked = pos }
        case .quickReturn, .quickRelease, .quickDrive:
            guard let quickSeat, !paused, state.panes == 2, state.walking == 0,
                  state.truckSeats == 1, state.rallySeats == 2 else { return fail("changed vehicles or paused") }
            let returning = 3 * quickSeat
            if step == .quickReturn {
                guard gridDistance(returning) < 0.3 else { return fail("held trigger moved returning car") }
                guard tick >= 48 else { return }
                guard gridDistance(3 - returning) > 1 else { return fail("partner stopped") }
            } else if step == .quickDrive {
                guard tick >= 48 else { return }
                guard gridDistance(returning) > 1, gridDistance(3 - returning) > 1 else {
                    return fail("both drivers must move after release")
                }
            }
            before = pos
        case .pauseSwap, .chooseSwap, .pauseSolo, .chooseSolo:
            guard paused else { return fail("pause menu") }
            guard tick >= (step == .chooseSwap || step == .chooseSolo ? 90 : 16) else { return }
        case .swapped:
            guard !paused, state.panes == 2, state.rallySeats == 2 else { return fail("swap moved vehicles") }
            guard gridDistance(0) < 0.5, gridDistance(3) < 0.5 else { return fail("held gas crossed swap") }
            guard tick >= 50 else { return }
            before = pos
        case .swappedDrive:
            guard tick >= 45 else { return }
            guard gridDistance(0) < 0.5, gridDistance(3) > 5 else { return fail("wrong throttle after swap") }
            before = pos
        case .solo:
            guard !paused, state.panes == 1, state.walking == 0, state.rallySeats == 1,
                  tick > 3 || abs(pos[0] - before[3]) + abs(pos[2] - before[5]) < 5 else { return fail("solo lost rally car") }
            guard tick >= 8 else { return }
        case .returnGuest:
            guard state.panes == 2, state.rallySeats == 1, state.truckSeats == 2 else { return fail("guest lost pickup") }
            guard tick >= 14 else { return }
            let gap = hypot(pos[0] - pos[3], pos[2] - pos[5])
            guard (3...35).contains(gap) else { return fail("guest joined at \(gap) m") }
            before = pos
        case .guestDrive:
            guard tick >= 48 else { return }
            guard state.panes == 2, gridDistance(3) > 4 else { return fail("guest could not drive") }
        case .boardAgain, .driveAfterTow:
            guard state.panes == 2, state.rallySeats == 1, state.truckSeats == 2,
                  state.walking == 0 else { return fail("wrong vehicles after tow") }
            if step == .boardAgain {
                before = pos
            } else {
                guard tick >= 44 else { return }
                guard moved(before) else { return fail("driver stalled after tow") }
            }
        case .cabin, .bothCabins, .truckOutside:
            guard state.firstCabin == (step == .bothCabins ? 1 : 0), state.secondCabin == 1,
                  state.rallySeats == 2, state.panes == 2 else { return fail("independent cabin cameras") }
            guard tick >= 24 else { return }
            parked = pos
        case .cabinTurn, .cabinStraight:
            guard state.firstCabin == 1, state.secondCabin == 1, state.truckSeats == 1,
                  state.rallySeats == 2, state.panes == 2 else { return fail("cabin ownership after towing") }
            guard tick >= 36 else { return }
        case .bothJet:
            guard tick >= 18 else { return }
            guard state.jet == 0, state.walking == 0, state.truckSeats == 1, state.rallySeats == 2 else {
                return fail("both tried to launch")
            }
            parked = pos
        case .firstJet:
            guard tick >= 16 else { return }
            guard state.jet == 2, state.rallySeats == 2, state.panes == 2 else { return fail("first pilot launch") }
            before = pos
        case .rallyLeads:
            guard tick >= 16 else { return }
            guard state.jet == 1, state.panes == 2, state.truckSeats == 1,
                  zip(pos.prefix(3), parked.prefix(3)).allSatisfy({ abs($0 - $1) < 0.25 }) else {
                return fail("rally pilot moved the parked truck")
            }
        case .truckLands:
            guard tick >= 18 else { return }
            guard state.jet == 1, state.plannerOpen == 0, state.truckSeats == 1, gridDistance(3) > 40,
                  zip(pos.prefix(3), parked.prefix(3)).allSatisfy({ abs($0 - $1) < 0.25 }) else {
                return fail("truck return interrupted rally pilot")
            }
        case .bothParked:
            guard tick >= 16 else { return }
            guard state.jet == 0, state.walking == 0, state.rallySeats == 2, state.truckSeats == 1,
                  state.panes == 2, zip(pos, parked).allSatisfy({ abs($0 - $1) < 0.25 }) else {
                return fail("lost parked vehicles after mountain and jets")
            }
        case .joinFlight, .truckJoins:
            guard tick >= 12 else { return }
            guard state.jet == 3, state.panes == 2 else { return fail("joining jet") }
            before = pos
        case .freeJets:
            guard tick >= 54 else { return }
            guard state.jet == 3, state.panes == 2, gridDistance(0) > 100, gridDistance(3) > 100 else {
                return fail("independent jets stalled")
            }
        case .landGuest:
            guard tick >= 50 else { return }
            guard state.jet == 2, state.rallySeats == 2,
                  zip(pos.suffix(3), parked.suffix(3)).allSatisfy({ abs($0 - $1) < 0.25 }) else {
                return fail("guest lost rally car")
            }
            before = pos
        case .flyOverCar:
            guard tick >= 48 else { return }
            guard state.jet == 2, state.rallySeats == 2, gridDistance(0) > 120, gridDistance(3) > 4 else {
                return fail("P1 jet or P2 car stalled")
            }
        case .firstReturn:
            guard tick >= 50 else { return }
            guard state.jet == 0, state.plannerOpen == 0, state.rallySeats == 2, state.truckSeats == 1,
                  zip(pos.prefix(3), parked.prefix(3)).allSatisfy({ abs($0 - $1) < 0.15 }) else {
                return fail("first pilot lost truck")
            }
            before = pos
        case .wakePair:
            guard paused, state.panes == 2 else { return fail("suspension lost the pair") }
            guard tick >= 16 else { return }
        case .resumePair:
            guard !paused, state.panes == 2, state.walking == 0 else { return fail("resume after suspension") }
            guard tick >= 48 else { return }
            guard gridDistance(0) > 1, gridDistance(3) < 0.5 else {
                return fail("wake travel P1 \(gridDistance(0)) P2 \(gridDistance(3))")
            }
        case .releasePair:
            guard tick >= 8 else { return }
            before = pos
        case .drivePair:
            guard tick >= 40 else { return }
            guard moved(before), state.panes == 2, state.walking == 0 else { return fail("drive after P1 flight") }
        case .launchJet:
            guard state.jet == 1, state.panes == 2, state.walking == 0 else { return fail("jet launch") }
            before = pos
        case .jetAndTruck:
            guard tick >= 36 else { return }
            guard state.jet == 1, moved(before), abs(pos[3] - before[3]) + abs(pos[5] - before[5]) > 100 else {
                return fail("jet and truck must both travel")
            }
            if checkJet { before = pos }
        case .unplugJet, .spareJet:
            guard state.jet == 1, state.panes == 2, pos.suffix(3) == before.suffix(3) else {
                return fail("unattended jet moved")
            }
            guard tick >= 30 else { return }
            guard gridDistance(0) > 1 else { return fail("pilot loss stopped truck") }
            before = pos
        case .resumeJet:
            guard tick >= 25 else { return }
            guard state.jet == 1, moved(before), gridDistance(3) > 50 else { return fail("flight did not resume") }
            before = pos
        case .unplugDriver, .spareDriver, .releaseDriver:
            guard state.jet == 1, state.panes == 2, state.truckSeats == 1 else { return fail("lost truck seat") }
            guard tick >= (step == .releaseDriver ? 8 : 40) else { return }
            guard gridDistance(3) > 10 else { return fail("missing driver stopped jet") }
            if step == .releaseDriver && gridDistance(0) > 0.5 { return fail("held trigger moved truck") }
            before = pos
        case .returnPilot:
            guard state.jet == 0, state.panes == 2, state.truckSeats == 1, state.rallySeats == 2,
                  zip(pos.suffix(3), parked.suffix(3)).allSatisfy({ abs($0 - $1) < 0.1 }) else {
                return fail("replacement pilot lost parked rally car")
            }
            guard tick >= 18 else { return }
        case .recoverCar:
            guard state.jet == 0, state.secondCabin == 1, state.rallySeats == 2, state.panes == 2,
                  zip(pos.suffix(3), parked.suffix(3)).allSatisfy({ abs($0 - $1) < 0.1 }) else {
                return fail("pilot lost parked cabin")
            }
            guard tick >= 24 else { return }
        case .chaseCar:
            guard state.secondCabin == 0, state.walking == 0 else { return fail("exit cabin camera") }
            before = pos
        case .drive:
            guard tick >= 36 else { return }
            guard moved(before) else { return fail("both cars must move") }
        case .stop, .brakeAgain: guard tick >= 72 else { return }
        case .park:
            guard state.walking == 3 else { return fail("parking") }
            parked = pos
        case .inviteTow: guard tick >= 8 else { return }
        case .offerTow: guard state.invitation == 2 else { return fail("tow invitation") }
        case .driverGames, .driverTow:
            guard state.jet == 0, state.walking == 0, state.panes == 2 else { return fail("jet interrupted Games") }
            guard tick >= 24 else { return }
        case .parkedAsk:
            guard state.invitation == 2, state.walking == 0, state.jet == 0 else { return fail("parked invitation") }
            guard tick >= 24 else { return }
            parked = pos
            parkedRound = true
        case .tow, .parkedJoin, .mixedJoin:
            guard state.tow == 1 else { return fail("tow") }
            guard tick >= 24 else { return }
        case .pauseMoon, .pauseTow, .pauseRace, .pausePass, .pauseMine, .pauseGold, .pauseKarts, .rampPause:
            guard paused else { return fail("pause") }
            if step == .pauseGold && tick < 32 { return }
        case .leaveMoon, .leaveTow, .leaveRace, .leavePass, .leaveMine, .leaveGold, .leaveKarts, .rampEnd:
            guard paused else { return fail("left before choosing return") }
            if state.endSelected == 0 { tick = 0; return }
        case .back where parkedRound:
            guard !paused, state.walking == 0, state.panes == 2,
                  state.rallySeats == (checkSwap ? 1 : 2), state.truckSeats == (checkSwap ? 2 : 1),
                  zip(pos, parked).allSatisfy({ abs($0 - $1) < 0.5 }) else { return fail("parked return") }
            before = pos
        case .back:
            guard !paused, state.walking == 3, state.panes == 2, pos == parked else { return fail("tow return") }
        case .walk:
            guard tick >= 24 else { return }
            guard moved(parked) else { return fail("both walkers must move") }
        case .settle:
            guard tick >= 24 else { return }
            returned = pos
        case .offerRace, .confirm: guard state.invitation == 1 else { return fail("race invitation") }
        case .reconnect:
            guard state.invitation == 0, state.panes == 2, feedback.ids.0 == 41,
                  feedback.hands.0.player == 1 else { return fail("unplug") }
        case .race:
            guard state.race == 1 && state.panes == 2 else {
                if tick > 480 { fail("race never opened") }
                return
            }
            guard tick >= 24 else { return }
        case .declineParked:
            guard state.jet == 0, state.walking == 0, gridDistance(0) < 0.5, gridDistance(3) < 0.5
                else { return fail("declining moved a parked car") }
            if tick == 15 && state.invitation != 1 { return fail("missing invitation before decline") }
            guard tick >= 68 else { return }
            guard state.invitation == 0 else { return fail("decline left an invitation open") }
        case .choosePass where checkPass:
            guard state.invitation == 0, state.walking == 0, state.truckSeats == 1, state.rallySeats == 2
                else { return fail("shortcut changed a vehicle or asked early") }
            guard tick >= 30 else { return }
            returned = pos
        case .offerPass where checkPass:
            guard state.invitation == 3, state.walking == 0, state.truckSeats == 1, state.rallySeats == 2,
                  zip(pos,returned).allSatisfy({ abs($0 - $1) < 0.5 }) else { return fail("parked invitation") }
            guard tick >= 24 else { return }
        case .offerPass:
            guard state.invitation == 3, pos == returned else { return fail("trip consent") }
        case .arrivePass:
            guard state.walking == 0, state.panes == 2,
                  [0, 3].allSatisfy({ abs(pos[$0] + 9522) < 80 && abs(pos[$0 + 2] - 51406) < 80 })
                else { return fail("Hatcher Pass arrival") }
            before = pos
        case .passJet, .passWing, .passLand:
            guard tick >= 28 else { return }
            let jets = step == .passJet ? 1 : (step == .passWing ? 3 : 0)
            guard Int(state.jet) == jets, state.panes == 2, state.walking == 0,
                  abs(state.routeMetres.0 - routesAtStop.0) < 1, abs(state.routeMetres.1 - routesAtStop.1) < 1 else {
                return fail("flight lost a route on the pass")
            }
            if step == .passLand {
                guard zip(pos, parked).allSatisfy({ abs($0 - $1) < 0.6 }) else { return fail("flight moved a buggy") }
                before = pos
            }
        case .moonList:
            guard tick >= 30 + destination * 4 else { return }
        case .moonOffer:
            guard state.invitation == UInt32(17 + destination) else { return fail("moon invitation") }
            guard tick >= 16 else { return }
        case .moonDescent:
            guard state.lunarPhase == 1, state.panes == 1 else { return fail("shared descent") }
            guard tick >= 165 else { return }
            guard state.lunarAltitude > 10, state.lunarAltitude < 55 else { return fail("descent rate") }
        case .moonFlare:
            guard tick < 390 else { return fail("touchdown") }
            guard state.lunarPhase == 2 else { return }
        case .moonLand:
            guard state.panes == 2, state.lunarAltitude == 0 else { return fail("rover deployment") }
            guard tick >= 20 else { return }
            before = pos
        case .moonDrive:
            guard tick >= 180 else { return }
            guard moved(before), pos[0] < before[0], pos[3] > before[3] else { return fail("diverging rovers") }
        case .moonGuide:
            guard tick >= 245 else { return }
            guard hypot(pos[0]+36,pos[2]-68) < 9, hypot(pos[3]-52,pos[5]-84) < 9 else { return fail("outcrops") }
        case .moonDrill:
            guard tick >= 36 else { return }
        case .moonLoad:
            guard state.lunarCores.0 == 1, state.lunarCores.1 == 2 else { return fail("core ownership") }
            guard tick >= 18 else { return }
        case .moonReturn:
            guard !paused, state.walking == 3, state.panes == 2, state.lunarPhase == 0, pos == returned
                else { return fail("lunar return") }
        case .passLead:
            guard tick >= 62 else { return }
            // The staggered start already contributes to the gap. Check
            // individual movement here and the route gap after braking.
            guard gridDistance(0) > 10, gridDistance(3) < 0.5 else {
                return fail("travel P1 \(gridDistance(0)) P2 \(gridDistance(3))")
            }
        case .passBrake:
            guard tick >= 80 else { return }
            before = pos
            routesAtStop = state.routeMetres
            guard routesAtStop.1 - routesAtStop.0 >= 25 else { return fail("no lead after braking") }
        case .passStopped, .passWalk, .passFootList, .passFootMeet, .passRecall, .passCarList, .passCarMeet, .passRelease:
            let walking = step == .passWalk || step == .passFootList || step == .passFootMeet
            let joined = step == .passCarMeet || step == .passRelease
            let gap = hypot(pos[0]-pos[3],pos[2]-pos[5])
            guard !paused, state.panes == 2, state.jet == 0, state.invitation == 0,
                  state.walking == (walking ? 2 : 0), gridDistance(0) < 0.5,
                  abs(state.routeMetres.0 - routesAtStop.0) < 1 else {
                return fail("meeting changed leader or activity")
            }
            if joined {
                guard gap > 8.5, gap < 18.5, state.routeMetres.1 > state.routeMetres.0,
                      state.routeMetres.1 < routesAtStop.1 else { return fail("buggy meeting gap \(gap)") }
                if step == .passCarMeet && tick == 3 { before = pos }
                guard gridDistance(3) < 0.5 else { return fail("held throttle moved buggy before release") }
            } else {
                guard abs(state.routeMetres.1 - routesAtStop.1) < 1 else { return fail("walker moved route") }
                if step == .passFootMeet {
                    guard gap > 2, gap < 5 else { return fail("walker meeting gap \(gap)") }
                } else if !walking && gridDistance(3) >= 0.5 {
                    return fail("wrong buggy after recall")
                }
            }
            guard tick >= (step == .passCarMeet ? 32 : 16) else { return }
            if step == .passRelease { before = pos }
        case .parkBuggy:
            guard state.walking == 1, state.routeMetres.0 > 1000, state.routeMetres.1 > 1000
                else { return fail("parking erased a route") }
            routesAtStop = state.routeMetres
        case .climbAlone:
            guard tick >= 44 else { return }
            guard state.walking == 1, state.routeMetres.0 == routesAtStop.0,
                  state.routeMetres.1 > 0, state.routeMetres.1 < routesAtStop.1 - 1
                else { return fail("independent route progress") }
        case .boardBuggy:
            guard state.walking == 0, state.routeMetres.0 > 1000, state.routeMetres.1 > 1000
                else { return fail("routes after boarding") }
            before = pos
        case .climb:
            guard tick >= 48 else { return }
            guard moved(before) else { return fail("both buggies must move") }
        case .oneKart:
            guard state.kartSeats == 1 else { return fail("kart changed the other car") }
        case .bothKarts:
            guard state.kartSeats == 3, state.panes == 2 else { return fail("second kart") }
        case .kartSeat:
            guard state.firstCabin == 0, state.secondCabin == 1 else { return fail("independent kart seats") }
            before = pos
        case .kartDrive:
            guard tick >= 36 else { return }
            guard state.kartSeats == 3, state.panes == 2, moved(before) else { return fail("drive both karts") }
        case .arc, .flux, .jade, .odyssey, .tugs, .sleds, .pickups:
            guard state.panes == 2, state.walking == 0, state.firstCabin == 0, state.secondCabin == 1
                else { return fail("vehicle change switched cameras") }
            if step == .pickups && state.truckSeats != 3 { return fail("expected two pickups") }
        case .tourers:
            guard state.tourerSeats == 3 else { return fail("expected two Tourers, seat mask \(state.tourerSeats)") }
            guard state.firstCabin == 0, state.secondCabin == 1
                else { return fail("Tourer camera ownership") }
            before = pos
        case .tourerDrive:
            guard tick >= 48 else { return }
            guard state.tourerSeats == 3, state.panes == 2, moved(before)
                else { return fail("drive both Tourers") }
        case .returnBase where checkPass:
            guard !paused, state.walking == 0, state.panes == 2, state.invitation == 0,
                  state.truckSeats == 1, state.rallySeats == 2,
                  zip(pos,returned).allSatisfy({ abs($0 - $1) < 0.5 }) else { return fail("parked trip return") }
            guard tick >= 24 else { return }
        case .returnBase:
            guard !paused, state.walking == 3, state.panes == 2, pos == returned else { return fail("trip return") }
        case .boardTruck:
            guard state.walking == 2, state.panes == 2 else { return fail("truck before resort") }
            parked = pos
        case .offerDriver, .horn:
            guard state.walking == 2, state.invitation == 1 else { return fail("driver lost invitation") }
            guard tick >= 15 else { return }
        case .passDriver:
            guard state.walking == 2, state.invitation == 0, state.panes == 2, state.plannerOpen == 0 else {
                return fail("driver could not pass in the truck")
            }
        case .routes:
            openingAttempts += 1
            if state.plannerOpen == 0 {
                if openingAttempts >= 2 { return fail("planner did not open") }
                tick = 0
                return
            }
        case .snowOffer:
            guard state.plannerOpen == 1, state.snowGear.0 == 0 else { return fail("same-frame acceptance") }
            guard tick >= 24 else { return }
        case .joinSnow:
            guard state.snowGear.0 == 1, state.snowGear.1 == 1 else { return fail("ski invitation") }
        case .board:
            guard state.snowGear.0 == 1, state.snowGear.1 == 2 else { return fail("independent gear") }
            before = [state.downhill.0, state.downhill.1]
        case .ski:
            guard tick >= 24 else { return }
            guard state.downhill.0 > before[0], state.downhill.1 == before[1] else { return fail("independent start") }
        case .ride:
            guard tick >= 60 else { return }
            guard state.panes == 2, state.downhill.0 > before[0] + 1, state.downhill.1 > before[1] + 1 else {
                return fail("ski and board movement")
            }
            before = [state.downhill.0, state.downhill.1]
        case .boardHelmet, .skiHelmet:
            // Y on the board, then Y on both pads together. Keep the skier
            // in helmet view while their pad is replaced.
            guard tick >= 34 else { return }
            guard state.panes == 2, state.helmetSeats == (step == .boardHelmet ? 2 : 1),
                  state.downhill.0 > before[0], state.downhill.1 > before[1] else {
                return fail("camera or movement crossed seats")
            }
            before = [state.downhill.0, state.downhill.1]
        case .lostSkier:
            guard tick >= 30 else { return }
            guard state.panes == 2, state.helmetSeats == 1, state.downhill.0 == before[0], state.downhill.1 > before[1] + 1 else {
                return fail("only the disconnected skier should stop")
            }
            before = [state.downhill.0, state.downhill.1]
        case .replaceSkier:
            guard tick >= 24 else { return }
            guard state.helmetSeats == 1, state.snowGear.0 == 1, state.snowGear.1 == 2, state.downhill.0 == before[0],
                  state.downhill.1 > before[1] else { return fail("held skier advanced") }
            before = [state.downhill.0, state.downhill.1]
        case .resumeSkier:
            guard tick >= 18 else { return }
            guard state.helmetSeats == 1, state.snowGear.0 == 1, state.snowGear.1 == 2,
                  state.downhill.0 > before[0], state.downhill.1 > before[1] else { return fail("replacement exited or swapped gear") }
        case .leaveSnow:
            guard state.snowGear.0 == 0, state.panes == 2, state.walking == 2,
                  zip(pos, parked).allSatisfy({ abs($0 - $1) < 0.5 }) else { return fail("resort return") }
        case .dismount:
            guard tick >= 24 else { return }
            guard state.walking == 3 else { return fail("leave truck") }
            returned = pos
        case .pickMine:
            guard tick >= 16 else { return }
        case .offerMine:
            guard state.invitation == 4 else { return fail("mine invitation") }
        case .enterMine:
            guard state.localMine == 1, state.panes == 2 else { return fail("local mine") }
            before = pos
        case .lostPod, .heldPod, .releasePod, .resumePod:
            let expected: UInt32 = step == .resumePod ? 3 : 1
            guard state.localMine == 1, state.panes == 2, state.podControls == expected
                else { return fail("pod controls after reconnect") }
            guard tick >= 22 else { return }
        case .lostPilot, .reclaimPilot:
            guard tick >= 10 else { return }
            guard state.panes == 2, state.localMine == 1 else { return fail("mine before pause") }
        case .flyPods:
            guard tick >= 36 else { return }
            guard state.localMine == 1, state.panes == 2, moved(before) else { return fail("fly both pods") }
        case .pickGold:
            guard tick >= 40 else { return }
        case .offerGold:
            guard state.invitation == 8 else { return fail("gold invitation") }
            guard tick >= 12 else { return }
        case .enterGold, .cutGold, .scoopGold, .unloadGold, .goldDelivered:
            guard state.goldRun == 1, state.localMine == 1, state.panes == 2 else { return fail("local gold run") }
            switch step {
            case .enterGold:
                guard state.goldBank == 0 else { return fail("inherited linked ore") }
                guard tick >= 10 else { return }
            case .cutGold:
                guard state.podControls == 3 else { return fail("both beams") }
                guard tick >= 10 else { return }
            case .scoopGold:
                guard tick < 260 else { return fail("scoop stalled \(state.goldHolds)") }
                guard state.goldHolds.0 == 6, state.goldHolds.1 == 6 else { return }
            case .unloadGold:
                guard tick < 180 else { return fail("unload stalled \(state.goldBank)") }
                guard state.goldBank == 12 else { return }
            default:
                guard state.goldBank == 12, state.goldHolds.0 == 0, state.goldHolds.1 == 0 else { return fail("ore accounting") }
                guard tick >= 36 else { return }
            }
        case .openHill:
            guard tick >= 18 else { return }
            guard state.walking == 3, state.invitation == 0 else { return fail("P1 games") }
            returned = pos
        case .askHill:
            guard state.invitation == 9, state.walking == 3 else { return fail("P1 hill invitation") }
            guard tick >= 20 else { return }
        case .joinHill:
            guard state.snowGear.0 == 1, state.snowGear.1 == 1 else { return fail("P2 hill consent") }
        case .chooseGear:
            guard tick >= 20 else { return }
            guard state.snowGear.0 == 3, state.snowGear.1 == 2 else { return fail("wing and board selection") }
            before = [state.downhill.0, state.downhill.1]
        case .startPair:
            guard tick >= 32 else { return }
            guard state.canopy.0 == 0, state.canopy.1 == 0 else { return fail("premature wing") }
        case .inflate:
            if tick > 220 { return fail("canopy never filled") }
            guard state.canopy.0 > 0.9 else { return }
        case .wingAndBoard:
            guard state.panes == 2, state.snowGear.0 == 3, state.snowGear.1 == 2,
                  state.canopy.0 > 0.85, state.canopy.1 == 0,
                  state.downhill.0 > before[0] + 1, state.downhill.1 > before[1] + 1 else {
                return fail("independent wing and board")
            }
            guard tick >= 36 else { return }
        case .leaveHill:
            guard tick >= 12 else { return }
            guard state.snowGear.0 == 0, state.snowGear.1 == 0, state.walking == 3,
                  state.panes == 2, pos == returned else { return fail("return to ramp") }
        case .backAtCars:
            guard state.walking == 3, state.panes == 2, pos == returned else { return fail("ramp positions") }
            guard tick >= 18 else { return }
        case .pickSlope:
            guard tick >= 24 else { return }
        case .bothAsk:
            guard state.invitation == 0, state.walking == 3, state.panes == 2, pos == returned else {
                return fail("simultaneous requests changed the world")
            }
            guard tick >= 20 else { return }
        case .lostGuest, .reclaimGuest:
            // P1's A reconnects the pad beside a parked vehicle. It must
            // neither board that vehicle nor accept P2's cancelled offer.
            guard state.invitation == 0, state.panes == 2, state.walking == 3,
                  state.snowGear.0 == 0, state.snowGear.1 == 0, pos == returned else {
                return fail("invitation survived guest disconnect or rejoin")
            }
            guard tick >= 16 else { return }
        case .selectAgain:
            guard tick >= 12 else { return }
        case .offerSlope, .askSlopeAgain:
            guard tick >= 16 else { return }
            guard state.invitation == 5, state.walking == 3 else { return fail("walk-up ski offer") }
        case .enterSlope:
            guard tick >= 16 else { return }
            guard state.panes == 2, state.snowGear.0 == 1, state.snowGear.1 == 1 else { return fail("walk-up ski trip") }
        case .slopeReturn:
            guard state.snowGear.0 == 0, state.walking == 3, state.panes == 2,
                  pos == returned else { return fail("walk-up ski return") }
        case .pickKarts:
            guard tick >= 20 else { return }
        case .offerKarts:
            guard state.invitation == 6 else { return fail("kart invitation") }
        case .kartGrid:
            guard state.kartSeats == 3, state.panes == 2 else { return fail("kart grid") }
            if tick == 3 { before = pos }
            guard pos == before else { return fail("false start") }
            guard tick >= 52 else { return }
        case .firstGate:
            if tick > 300 { return fail("first gate") }
            guard gridDistance(3) > 78 else { return }
        case .steerWide:
            // The two grid positions give the cross-runway axis, four metres apart.
            let lateral = ((pos[3]-before[3])*(before[3]-before[0]) + (pos[5]-before[5])*(before[5]-before[2])) / 4
            if tick > 80 { return fail("steer out of lane") }
            guard abs(2 + lateral) > 9 else { return }
        case .offTrack:
            guard tick >= 24 else { return }
            parked = pos
        case .resetKart:
            guard (59...62).contains(gridDistance(3)), gridDistance(0) > 80,
                  pos[0] != parked[0] || pos[2] != parked[2] else { return fail("independent checkpoint") }
        case .sprint:
            if tick > 480 { return fail("kart gates") }
            guard state.kartTimes.0 > 0, state.kartTimes.1 > 0 else { return }
            guard state.kartTimes.0 < state.kartTimes.1, moved(before) else { return fail("kart finish order") }
        case .podium: guard tick >= 24 else { return }
        case .requestRematch:
            guard tick >= 18 else { return }
            guard state.kartTimes.0 > 0, state.kartTimes.1 > 0 else { return fail("unilateral rematch") }
        case .rematch:
            guard state.kartTimes.0 == 0, state.kartTimes.1 == 0, state.kartStars == 0, pos == before else { return fail("fresh grid") }
        case .launchAgain:
            if tick > 240 { return fail("rematch launch") }
            guard gridDistance(3) > 30 else { return }
        case .lostKart:
            guard tick >= 120 else { return }
            stoppedAt = gridDistance(3)
            guard (31...66).contains(stoppedAt), gridDistance(0) > 120 else { return fail("lost kart braking") }
        case .replaceKart:
            guard abs(gridDistance(3)-stoppedAt) < 0.3 else { return fail("held replacement trigger") }
            guard tick >= 60 else { return }
            guard state.kartTimes.0 > 0, state.kartTimes.1 == 0 else { return fail("partner finish") }
        case .neutralKart:
            guard abs(gridDistance(3)-stoppedAt) < 0.3 else { return fail("neutral kart moved") }
        case .resumeKart:
            if tick > 350 { return fail("replacement finish") }
            guard state.kartTimes.1 > state.kartTimes.0 else { return }
            guard (200...270).contains(gridDistance(0)) else { return fail("winner kept driving") }
            guard state.kartStars == 0 else { return fail("unpaired gates scored") }
        case .teamGrid:
            guard state.kartTimes.0 == 0, state.kartTimes.1 == 0, state.kartStars == 0, pos == before else {
                return fail("team rematch")
            }
        case .teamSprint:
            if tick > 400 { return fail("team sprint timeout") }
            guard state.kartTimes.0 > 0, state.kartTimes.1 > 0 else { return }
            guard state.kartStars == 3 else { return fail("team gates") }
        case .teamPodium:
            guard state.kartStars == 3, state.panes == 2 else { return fail("team result") }
            guard tick >= 32 else { return }
        case .kartReturn where checkPass:
            guard !paused, state.walking == 0, state.panes == 2, state.kartSeats == 0,
                  state.invitation == 0, state.routeMetres.0 > 1000, state.routeMetres.1 > 1000,
                  abs(state.routeMetres.0 - routesAtStop.0) < 1, abs(state.routeMetres.1 - routesAtStop.1) < 1,
                  zip(pos, parked).allSatisfy({ abs($0 - $1) < 0.5 })
                else { return fail("kart trip lost a buggy or its route") }
            guard tick >= 50 else { return }
            before = pos
        case .kartReturn:
            guard !paused, state.walking == 3, state.panes == 2, pos == returned else { return fail("kart return") }
        case .stroll:
            guard tick >= 105 else { return }
            guard state.walking == 3, moved(returned) else { return fail("wander after race") }
        case .farFromCars:
            guard tick >= 24 else { return }
            guard hypot(pos[0]-pos[3], pos[2]-pos[5]) > 15 else { return fail("walkers did not separate") }
            parked = pos
        case .recallSecond:
            guard state.walking == 1, state.rallySeats == 2 else { return fail("guest back to rally car") }
            guard tick >= 18 else { return }
            guard abs(pos[0]-parked[0]) < 1, abs(pos[2]-parked[2]) < 1 else { return fail("pulled first walker") }
            beforeFlyover = pos
        case .walkerJet:
            guard state.jet == 1, state.panes == 2, state.walking == 1,
                  hypot(pos[0]-beforeFlyover[0],pos[2]-beforeFlyover[2]) < 1 else { return fail("walker lost during jet flight") }
            if tick == 3 { before = pos }
            guard tick >= 42 else { return }
            guard hypot(pos[3]-before[3],pos[5]-before[5]) > 70 else { return fail("jet stalled over walker") }
        case .walkerReturn:
            guard state.jet == 0, state.walking == 1, state.rallySeats == 2,
                  zip(pos, beforeFlyover).allSatisfy({ abs($0 - $1) < 0.5 }) else { return fail("walker or parked car moved") }
            guard tick >= 24 else { return }
        case .rampList:
            guard tick >= 24 else { return }
        case .rampAsk:
            guard state.invitation == 7, state.walking == 1 else { return fail("driver invite to walker") }
            guard tick >= 24 else { return }
            before = pos
        case .rampChoose:
            guard state.rampCrew == 1 else { return fail("C-17 role selection") }
            guard tick >= 24 else { return }
        case .rampStart:
            guard state.rampCrew == 2 else { return fail("P2 on ramp, P1 driving") }
            guard tick >= 24 else { return }
        case .rampClear:
            guard state.rampCrew == 2, state.rampCleared == 1, state.rampMoving == 0 else { return fail("ramp clearance") }
        case .rampRoll:
            guard tick <= 72, state.rampCrew == 2 else { return fail("pilot did not reverse") }
            guard state.rampMoving == 1 else { return }
        case .rampStop:
            guard state.rampCrew == 2, state.rampCleared == 0 else { return fail("stop call") }
            if tick > 144 { return fail("aircraft still moving") }
            guard state.rampMoving == 0 else { return }
        case .rampReturn:
            guard !paused, state.walking == 1, state.panes == 2, state.rallySeats == 2, state.invitation == 0,
                  zip(pos, before).allSatisfy({ abs($0 - $1) < 0.5 }) else { return fail("mixed C-17 return") }
            guard tick >= 24 else { return }
        case .recallFirst:
            guard state.walking == 0, state.truckSeats == 1, state.rallySeats == 2, moved(parked) else { return fail("both back at cars") }
            before = pos
        case .driveAgain:
            guard tick >= 45 else { return }
            guard state.panes == 2, state.walking == 0, moved(before) else { return fail("drive after race") }
            before = pos
        case .lostTruck:
            guard tick >= 56 else { return }
            guard gridDistance(0) < 12, gridDistance(3) > 10 else { return fail("truck did not brake independently") }
            before = pos
        case .heldTruck, .neutralTruck:
            guard state.walking == 0, state.rallySeats == 2, state.invitation == 0,
                  gridDistance(0) < 0.4 else { return fail("replacement drove or left the truck") }
            if step == .heldTruck {
                guard tick >= 28 else { return }
                guard gridDistance(3) > 4 else { return fail("rally driver stalled") }
            }
            before = pos
        case .resumeTruck:
            guard tick >= 40 else { return }
            guard state.panes == 2, state.walking == 0, state.rallySeats == 2, moved(before)
                else { return fail("drive after releasing replacement trigger") }
        case .unplugPickup, .sparePickup, .releasePickup, .resumePickup:
            guard state.panes == 2, state.walking == 0, state.rallySeats == 1, state.truckSeats == 2,
                  state.invitation == 0, !paused else { return fail("changed vehicles after unplug") }
            if step == .resumePickup {
                guard tick >= 44 else { return }
                guard moved(before) else { return fail("pickup did not resume after neutral") }
            } else {
                guard gridDistance(3) < 0.5 else { return fail("spare trigger moved pickup") }
                guard tick >= (step == .releasePickup ? 8 : 28) else { return }
                if step == .releasePickup {
                    guard gridDistance(0) > 5 else { return fail("rally was blocked by spare") }
                    before = pos
                }
            }
        case .mineReturn, .readyBase, .goldReturn:
            guard tick >= 22 else { return }
            guard !paused, state.localMine == 0, state.walking == 3, state.panes == 2,
                  pos == returned else { return fail("mine return") }
        case .home:
            guard !paused, state.walking == 3, state.panes == 2, pos == returned else { return fail("race return") }
        default: break
        }
        tick = 0
        switch step {
        case .join where checkTank: step = .tankHold
        case .tankPass: step = .cars
        case .cars where checkTank: step = .tankList
        case .tankBack: step = .done
        case .pickRally where quickSeat != nil:
            before = pos
            step = .quickReturn
        case .quickDrive: step = .done
        case .pickRally where checkSwap: step = .pauseSwap
        case .pickRally where checkPass:
            before = pos
            step = .declineParked
        case .arrivePass where checkPass:
            parked = pos
            routesAtStop = state.routeMetres
            step = .pickKarts
        case .kartGrid where checkPass: step = .pauseKarts
        case .arrivePass: step = .parkBuggy
        case .kartReturn where checkPass: step = .passJet
        case .passLand: step = .passLead
        case .passRelease: step = .climb
        case .climb where checkPass: step = .pausePass
        case .returnBase where checkPass: step = .done
        // Overlap at the ski trip so both the transition from Gold Run and
        // the invitation to race after skiing stay covered. No flag runs it all.
        // Park the actual pickup and rally car before walking away. Recall
        // after the races must return each driver to the car they chose.
        case .pickRally where checkKarts:
            before = pos
            step = .drive
        case .park where checkKarts: step = .walk
        case .settle where checkKarts: step = .pickSlope
        case .slopeReturn where checkTour: step = .done
        case .join where checkMoon:
            returned = pos
            step = .moonList
        case .moonReturn: step = .done
        case .join where checkHandoff:
            returned = pos
            step = .pickSlope
        case .slopeReturn where checkHandoff: step = .pickGold
        case .goldReturn where checkHandoff: step = .cars
        case .pickRally where checkHandoff:
            guard replacedFirst, state.truckSeats == 1, state.rallySeats == 2 else {
                return fail("wrong vehicles after controller replacement")
            }
            before = pos
            // Exercise the same engine and pad reset as Game.leave(). A long
            // gap must not consume game time or treat held gas as a new press.
            guns_suspend(engine)
            controls.release()
            // The same two pads return in the opposite discovery order.
            controls.updateDevices([])
            controls.updateDevices(Array(pads.reversed()))
            frames += 60 * 24
            step = .wakePair
        case .releasePair: step = .drivePair
        case .join where checkWalk: step = .guestRoams
        case .declineRace: step = .pickSlope
        case .bothAsk where checkWalk: step = .retryTow
        case .passRetry: step = .inviteRace
        case .offerRace where checkWalk: step = .race
        case .home where checkWalk: step = .meetList
        case .home: step = .choosePass
        case .mixedJoin: step = .pauseTow
        case .back where checkWalk: step = .findGuest
        case .findGuest: step = .drivePair
        case .join where checkWing: step = .openHill
        // Keep the same native pads and engine through the whole trip. P2
        // leads after the mountain, then P1 offers a tow from the parked truck.
        case .backAtCars: step = .cars
        case .pickRally where checkWing: step = .rallyLeads
        case .truckJoins: step = .freeJets
        case .freeJets where checkWing:
            before = pos
            step = .truckLands
        case .bothParked: step = .driverGames
        case .back where checkWing: step = .drivePair
        case .pickRally where checkFirst: step = .bothJet
        case .drivePair where checkWalk:
            before = pos
            step = .truckOnlyDrive
        case .truckOnlyDrive: step = .brakeTruck
        case .driveTogether, .drivePair: step = .done
        case .pickRally where checkJet: step = .launchJet
        case .jetAndTruck where checkJet: step = .unplugJet
        case .returnPilot: step = .done
        case .pickRally where !checkSwap: step = .cabin
        case .bothCabins: step = .driverGames
        case .guestDrive: step = .stop
        case .parkedJoin: step = .pauseTow
        case .back where parkedRound && !checkSwap:
            parkedRound = false
            step = .cabinTurn
        case .back where parkedRound: step = .unplugPickup
        case .back where checkSwap: step = .boardAgain
        case .resumePickup: step = .done
        default: step = Step(rawValue: step.rawValue + 1)!
        }
        if step == .done { result = "done" }
    }
}
#endif
