# Two children, one Alaska

Apple TV is the primary development target. Couch co-op is the reason to make this game. The question after a good round is “Where shall we go now?” A child should be able to answer by pointing at something on the television.

## First playable trip

A fresh Apple TV session opens on foot at Elmendorf. The two young adults belong here. Nobody asks them to justify taking a plane or a truck. Give each a recognisable colour and silhouette. Carry those through flight gear, outdoor clothes and a racing helmet. Changing equipment is part of an activity and never a character selection screen.

The first proof is a run across the ramp, a drive, a flight and a return to the same place. Let either child lead. Preserve the parked vehicles and both controller assignments. No mandatory story, permission checks, cutscene, fantasy sightings or tutorial before they can move. Save the broader world for later.

### Integration

* On a fresh TV the native shell loads Alaska and opens the base. The first TV menu choice on normal return is Explore the Base. Preserve explicit resumes, demos and the phone and desktop launches.
* On foot, use A or the remote centre beside a vehicle. A second controller joins in place. Each player has a separate camera. Solo X or Play starts free flight. With two people, X or Play browses activities, A or centre invites or accepts and X or Play passes. The first shared flight uses the existing two-plane pylon race. Towing, parking and the mine reuse the same invitation path.
* Keep flight selection behind the existing app activity switch. A shared activity holds the exploration session in memory. Pause and choose Back to Exploring to restore it. A cold restart is a separate save problem.
* Keep the solo jet and two-plane race distinct in tests. A race in Cubs does not establish simultaneous free flight in two fighter jets. Test that separately before claiming it. From a stopped car at the base, either driver can press B to launch. The other can join in a second jet. D-pad Up returns each pilot to the car they left. The route planner offers [skiing and snowboarding at Alyeska](alyeska.md).
* Use the same world coordinates for both players. Future places can offer activities through the same invitation and return path. Make leaving the ramp a choice. Respect independent movement while someone else is looking around.

### Controller recovery

On TV, the first active controller gets P1. An untouched controller can provide a default button diagram while waiting. A or a centre click on another controller joins. P1 is blue on the left and P2 is gold on the right. An underline responds to live input. Pause keeps both labels and underlines the player who last moved the menu. A device can go away without freeing its seat. Once both panes have owners, a spare remote can still pause or recover a lost seat. It cannot join as a third explorer, including during a trip away from the base. A turn of the stick in a menu counts once, and simultaneous menu commands use the lowest numbered player with a fresh command.

From the base either player can pause. Swap Controllers exchanges the two owners in place. Drive Together resets the pair to the road in separate vehicles. Play Solo on This Controller keeps the confirming player’s walker or vehicle and uses the whole screen. A pilot leaving the shared flight this way returns to their own parked car. In a shared job, Player Leaves removes the person who confirms. The remaining player keeps their own return position on the trip and back at the base. A new press can join again. Settings includes sound. The front menu also offers Drive directly. In paired jets both pilots start with the saved handling setting and can change assistance separately.

The executable Lean model in `core/lean/Couch.lean` covers exploration capacity, seat protection, command ownership and all eight driving pause layouts and the full route map. Regenerate the fixtures with `lean --run core/lean/Couch.lean` and the same command with `drive` and `planner` arguments. Compare with `core/lean/vectors/couch.txt`, `drive.txt` and `planner.txt`. The Rust tests compare all three files with production decisions. Other activities have separate journey tests. The model does not certify Apple input delivery or flight physics.

### Evidence

Run `tools/check-couch` for the Lean comparisons and Rust journeys. Pass a new output directory to capture the ramp, shared flight, convoy, mountain trip, Alyeska and two offshore pairings at 1280×720. On a worker without a GPU use `core/gpu-env tools/check-couch DIR` for SwiftShader. Keep these software results separate from Metal measurements. Check that the two players can identify their own view and see their feet. Check controller loss while an invitation is pending. Repeat on an Apple TV with two physical controllers.

The silent tvOS simulator run in `apps/apple/scripts/check-couch-simulator.sh` takes a
dedicated shutdown simulator UUID, its simulator app and a new output directory.
Pass `tank` as the fourth argument for just the Robot Marines trip. Two virtual
Apple gamepads take the normal controller path. P1 holds LT and taps Y on foot.
P2 passes, then invites from a parked car. The test checks the gunner’s recoil,
the driver’s movement, the player indices and both parked positions on return.
The simulator cannot establish physical controller latency or TV frame rate.

## What we can build on

Source review of private `native-unified` at `cba23c26`. Paths below are relative to `core/crates/guns-app` unless marked otherwise. This is a development branch. Private main at `5da5f35f` predates it.

| Area | Evidence | Missing proof or work |
|---|---|---|
| First minute | `src/app.rs` front_door starts on Dogfight. Drive and Rescue are separate choices. `src/choose.rs` groups several games under ForTwo. | Two children can start together without reading through a solo catalogue. Preserve direct access to the existing games. |
| Who is playing | `src/couch.rs` keeps four places, consumes the join press and lets a replacement controller reclaim a place. In solo play an idle first controller can yield its place after six seconds. | A child who pauses to watch a sibling keeps their place during exploration and transitions. Test both orders of remote and pad. |
| Invitations | In `src/app.rs`, meet can show TOGETHER offering the hoist, then choose Go::Pair outside a helicopter. `tests/crew.rs` expects two jets in free flight. | Match the offer to the actual destination and device. Never pull kids out of the yard because someone pressed Join. |
| Shared jobs | `src/crew` supports the hoist. `tests/crew.rs` covers a mid-rescue join, an absent operator, a dead battery and agreement to swap. Backing, towing and silent signals have their own roles. | Prove the same people stay together through two different jobs. Four taking turns on the hoist is different from four racing in `src/race`. |
| Exploration | `src/foot` has walking, a truck, points and errands. `src/app.rs` clears activities in nothing_beside. The separate living-world branch at `db196814` adds interiors, traffic, a dog and conversations centred on one player position. | Keep two explorers and local changes alive outside a job. Reuse places selectively. A child must be able to play offline with authored dialogue and no typing, account or chat service. |
| Split screen | The native mine has a cooperative raid and a separate competitive game. An existing split capture shows the computer in the right seat, the join instruction at the far upper right and controls against the bottom edge. | Show the second child's arrival unmistakably. Test both halves from the sofa with the edges of the picture masked. Keep the mine available directly. A hangar arcade machine could lead there later. |
| tvOS | `apps/apple/Shared/Controls.swift` and SidewaysRemote feed real device types into the core. `apps/apple/tvOSUITests/BackButtonTests.swift` checks the base, Pause, main menu and exit. The simulator also runs a two-controller trip. | Assert what actually opened, who controls it and what Back restores. A successful build or a simulated button cannot prove physical remote feel. |

## How to grow the world

Give each small game a place, a visible invitation, two jobs, a way to fool around and one change that survives the round. Keep the same players and their individual help settings. Keep shared local state separate from round scores. Save a safe return point on suspension. Restore people by explicit input after a cold launch.

Use one view while both can see what matters. When one goes indoors or heads down the road, give each a view before either loses control. Rejoin smoothly when both are close. Either can offer to regroup. Nobody gets dragged away by surprise. Join, leave, retry and swap must work without a lobby.

Keep these later trips in reserve until the base works well.

| Place | What they do together | What stays behind |
|---|---|---|
| River bend | Ask a local, cast from either bank and help net a catch. | A photo and their parked trucks |
| Ski hill | Ski or snowboard independently and meet at the bottom. | Two tracks down the hill |
| Airfield fence | One flies a low pass, one lines up the photograph. Each can ask for another run. | Their picture in the hangar |
| River | One scouts a gravel bar from the air, the other marks a landing strip from the ground. | A new place to start a trip |
| Fairground | One builds a course with cones, the other tries it. Swap and beat the team's best time. | Their course, ready tomorrow |

Keep the standard dogfight available. Any wider combat decisions stay with the owner. Keep the name Guns Only for release. Keep it free and open source across Apple platforms. Follow the [release plan](apple-release.md) and the [vehicle and camera checks](vehicle-art.md). The store category is still open.

## Evidence before calling it ready

- **Sofa test.** Observe a pair of children with a caregiver present. No coaching. Can each show which character is theirs, cause something to happen in the first minute, swap jobs, recover a miss and find another game? Note where an adult intervened. Repeat with sound off and with a less confident player leading. Keep only anonymous observations.
- **Inputs.** Test a remote alone, remote plus pad in both orders, then two pads. Add a third and fourth where supported. Unplug either pad during a lift, suspend, resume, reconnect and retry. Check for stolen seats, stuck inputs and lost progress. A phone is optional.
- **Picture and sound.** Check daylight and dusk at sofa distance. Use shape and movement as well as colour, a visible equivalent for every important call and a distinct sound for success. Keep both children's cues legible through camera changes. No essential action should depend on reading a sentence.
- **Hardware.** Start with an A15 Apple TV 4K if available. Record model, tvOS, revision, inputs, render size, cold start to control, peak memory and frame times after twenty minutes. Compare the same route solo, together and split, including the transition. Apply [the existing budgets](budgets.md) to each. Report missing measurements as unknown. Label simulator and Mac evidence separately.
- **Content cost.** The board gate reports 79 of 80 MB in assets and 22 of 22 MB in models at the reviewed revision. Measure the combined build before importing another pack. Reuse props and preload the next job while the current scene remains playable.

Start with the ranked [work board](../../work/README.md). The milestone is the uninterrupted trip from the ramp through a flight and back to the vehicles.

### Fast travel from the base

On foot at the base, Y on a gamepad starts Hatcher Pass 4x4 in solo play. With a partner, Y selects the trip and A sends the invitation. Either player can also cycle through the shared games with X or Play until Hatcher Pass 4x4 appears. A or centre accepts on foot. Get out first if driving. Gas, brake, horn and the exit press stay with the vehicle. A driver can press B on a gamepad to pass without stopping. On foot the partner can pass with X or Play.

Each player begins in an all-wheel-drive buggy on the gravel climb. The road is open and untimed. Pause and choose Back to Exploring to return. If the pair stops to play another game on the mountain, return once to the mountain and again to the original base. These returns are held in memory. See the [Pacific coast travel proposal](pacific.md) for the longer-term design.

For silent offscreen checks run `guns drive OUT 960x540 seward mountain`, `convoy` and `together` with separate output directories. They exercise the 4x4 trip, the tow after parking and the air race respectively.

### When one player stays behind

The full route map pauses both views. Losing its controller releases the map for the other player. A press on the frame when it closes cannot board a vehicle. Close it before asking the other player to play a game. When the first driver takes a route or launches the submarine, a partner on foot stays beside their own parked vehicle. Two seated drivers can still set out in convoy. An invitation while diving leaves A assigned to sonar. Return to the car with Y, get out with A and press A again to accept. Leaving the race should put both players back where they accepted.

The offscreen `seward shore` check exercises the dive and the invitation from the ramp. `seward dive-pair` pairs a submarine with a jet. Check the water surface, cameras, controls and instruments on each side separately.

In the tvOS simulator, `CouchJourneyTests` feeds two same-model controllers into the native frame loop in reverse order. It checks seat feedback, driving, parking, towing, walking, a controller replacement, racing and the trip to Hatcher Pass. It then opens Snow, tests that a simultaneous press cannot accept an invitation, starts the skier before the snowboarder and checks that the same driver and walker return. The simulator uses a synthetic clock. Physical pairing, the controller lights, performance and whether a child can follow the prompts still need the sofa test.

The `--check-walk` run keeps two Apple controller snapshots connected in reverse order. Each walker browses Games while the other moves. The pair decline towing and a race, accept a fresh race invitation and return to the same two positions. Each uses LB to return to their own vehicle. The two drivers then drive away and use opposite pedals.

The separate `--check-wing` run uses two Game Controller snapshots throughout. P1 invites P2 to Alyeska. After the speed wing and snowboard run, both return to their exact positions, board a pickup and a rally car and fly with P2 leading. P1 returns to the truck while P2 continues flying. After both land, the drivers start towing from Games, return to the same parked cars and drive away. The `--check-first-jet` run covers the opposite launch order.

The simulator journey continues after Snow. The driver gets out, the other walker offers Mine Rescue and both fly their own pods before returning to their previous places. The Rust front test also replaces each pad under thrust and checks that the missing pilot stops firing while the other keeps steering.

### A playable dwarf (proposal)

Later, a lift at an Alaskan quarry could let either player take over as a dwarf. Keep the air base opening unchanged. Give the dwarf a survey lamp, a rock saw and a folding rule. The first thing you see down the shaft is daylight through a crack high in the wall. Cut steps up to it, or use the stone you cut to build an arch across the gap. There is no prescribed solution. The tunnel, the arch and whatever else you make are still there on the next visit.

Keep the geology and lighting in the same visual world as the mountain above. Let the player snap cuts to a grid, then show exposed strata, fractured edges and tool marks. Reuse the cut material as dressed stone, ramps or supports. Leave room for a child to spend an afternoon building an underground railway with no mission running.

This needs a per-player change of character and tools. The other player can keep driving on the surface, enter the same shaft or leave separately. Each seat remembers its own surface position and vehicle. A shared activity needs both players to accept and should restore the dwarf to the tunnel and the driver to the truck. Never rewrite either player's input assignment when a character changes.

Prototype one small excavatable site before changing the regional terrain. Keep a common record of cuts and placements for both views. Resolve conflicting edits once, preserve an exit, and prevent placement inside a player. Rebuild only affected sections, including neighbours across a cut boundary. Test simultaneous cuts, replacement controllers, leaving in either order, reloading a build and split-screen frame times with the two cameras far apart. This is separate from the existing space-pod mining game.
