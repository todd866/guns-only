# Mine Link — a staffed survey and recovery yard

The player is a pilot on a four-person watch. Look out over the shaft and most of the traffic should have a job even when both pilots let go of the controls. The unsettling moment is a missing light, a hauler holding short of a berth or a second track hiding in the return lane. The pilot decides whether to send a spare, take a machine over, or go out there.

## How the yard might exist by 2046

This is a conditional industrial scenario. Its dates, budget, equipment ratings and operating rules are design assumptions.

* **2036–38, find a customer and a route.** A depot operator wants graded local material for shielding and test billets. Compare the cost per accepted kilogram at the depot with material launched from Earth, including transit, rejected cargo, spares, insurance and capital replacement. A high metal fraction alone cannot pay for a flight. Choose a target for its transfer windows, spin state, illumination, communication gaps and safe abort opportunities. If the customer or return trajectory disappears, keep the mission robotic.
* **2038–41, measure the body.** Fly a stereo survey, map shadows over several rotations and fit mass from tracking. Land instrument packages at several sites. Measure grain size, cohesion, volatile release, bearing strength and composition at depth. Compare blinded returned samples against remote predictions. [Hayabusa2's sampling campaign](https://www.isas.jaxa.jp/en/topics/002203.html) is precedent for obtaining samples. Continuous extraction and economic recovery remain assumptions.
* **2041–44, qualify an uncrewed line.** Fly small anchor tests, then a closed cutter and a return canister. Reject a site if anchor slip, untracked fragments, cutter wear, thermal cycling or contamination exceeds the trial limits. Demonstrate autonomous stop, restart after darkness and safe failover after a severed link. Ship a representative batch to the actual buyer and record the accepted mass.
* **2044–46, earn the crew visit.** Add a service tender only if maintenance and local intervention justify the life-support burden. Pre-position consumables, shelter, spare return propulsion and a verified return opportunity. Two people stay on bridge and engineering watch while up to two fly short sorties. A tender with no independent escape capability stays uncrewed. Reassess crew economics after each rotation.

The first product is **contained coarse feed**. The second is a **mixed concentrate** with a measured particle-size distribution, contamination limit and assay. Neither implies a bar of precious metal. A customer may buy residue as shielding after inspection. Otherwise it stays bagged on site. Book revenue only after acceptance. A trial delivering ten 240 kg loads at 40% concentrate recovery and 90% acceptance yields 864 kg of accepted product. All costs for that campaign divide by 864, including the mass of replacement tools sent out.

## What the pilot flies around

The primary is fictional. [Sanchez and colleagues](https://arxiv.org/abs/2109.13950) fit a metal-rich surface spectrum for 1986 DA. An estimate of 85% metal in a surface mixture does not establish the interior, strength, ore grade or recoverable inventory. The game borrows a density estimate as a homogeneous bulk assumption. The axes, excavations and nearby bodies are authored.

| Object | Identity and relationships | What a pilot can infer |
| --- | --- | --- |
| Primary | Seed, semiaxes 1550, 1000 and 1180 m, nominal 3790 kg/m³ | A smooth ellipsoid would mass about 2.9 × 10¹³ kg. Cavities and variable density change this. |
| District | Apron, shaft, three chambers, hoist, vent, four claims | A claim belongs to one companion. All other districts belong to the primary. Local positions are in the shared mine frame. |
| Works | Surface lights, gallery, crosscut, cavern rig, freight ring, tender and home pad | A light's duty is distinct from the rock it illuminates. A receiving port identifies a custody transfer even if several ports serve one separator. |
| Crew | Two piloted pods, bridge watch, duty engineer | A pilot remains in a sealed craft during remote operation. Machine ownership can change independently of occupancy. |
| Material | Shift-local lot ID, originating district and position, marker, cutter, carrier, feed mass, processed mass and custody | A pilot can collect someone else's cut. Every accepted kilogram has one destination. |
| Machinery | Light, cutter, hauler, separator, interceptor, battery | Automation is the default. A takeover releases that pilot's old machine only after the new claim succeeds. A dropped link releases its claim. |
| Contact | Clear, unknown, confirmed hostile or synthetic | A training target can cause a simulated kill. It never authorizes live interception. |

A volume-equivalent sphere gives roughly 0.0013 m/s² surface acceleration and 1.78 m/s escape speed before spin. At a hypothetical six-hour rotation the equatorial centrifugal term at 1550 m is about 0.00013 m/s². Local slopes, cavities and rubble matter. The game holds the companion bodies fixed. A physical version needs relative trajectories, exclusion windows and a rotating local gravity field before those claims can be treated as stable neighbours.

The game's 240 kg empty flight mass and 1.5 m envelope are handling parameters. A credible occupied vehicle needs a seated pressure cell, suit clearance, restraints, a hatch, independent breathing supply, protected tanks and an external pallet. Prototype the next hull around a seated human and a rescue extraction path. Budget a roughly 4 m inspection craft and weigh the pressure cell, crew, propulsion, consumables, redundancy and shielding separately before resetting the thrust curves. The current instant braking and very high speed limits compress travel. The operational flight computer should show remaining velocity change, conservative braking distance under load and the return reserve. Losing a remote feed must leave the pilot with local attitude control.

## From untouched rock to a paid shipment

1. **Sound the face.** A light tender provides grazing illumination for stereo cameras. A scout probes a patch before a cutter approaches. [Bennu yielded surprisingly easily to the sampling head](https://www.nasa.gov/missions/surprise-again-asteroid-bennu-reveals-its-surface-is-like-a-plastic-ball-pit/). That is a reason to test each patch, not a measurement of this target.
2. **Close the work volume.** On competent rock proof-load independent anchors and seat a flexible skirt. A [JPL microspine gripper concept](https://robotics.jpl.nasa.gov/what-we-do/research-tasks/a-microspine-gripper-for-the-proposed-asteroid-redirect-mission/) motivates one option. On loose material enclose a small boulder or reject the cut. A bag appears in [NASA's optical mining concept](https://www.nasa.gov/general/optical-mining-of-asteroids-moons-and-planets-to-enable-sustainable-human-exploration-and-space-industrialization/). That volatile-oriented study does not validate a metal separator.
3. **Balance the reaction.** Opposed heads transmit reaction through the fixture. Stop on anchor motion, rising torque, skirt leakage or lost visibility. Capture chips in a shroud, convey mechanically and close a cassette before release. At the game's 6–10.8 m/s ejection speeds loose fragments can escape. The current scoop, drag and expiry stand in for containment, recovery and loss. Magnetic capture alone cannot recover every mineral class.
4. **Transfer custody.** A hauler reserves one cassette and one berth, checks the latch, then leaves the work cell. Dispatch holds it clear if the return corridor is occupied. Weigh by a known impulse and measured acceleration, reconcile against the cutter ledger, quarantine discrepancies and keep the original lot ID. A crewed pod can substitute for a failed hauler.
5. **Separate and store.** Use sealed size classification, magnetic separation where appropriate and independent assay. Bridge watches reserve, heat, residue storage and contamination. A jam isolates a line. No venting tailings into traffic. The simulated plant currently combines four receiving points into one queue with zero transport delay.
6. **Dispatch.** Seal, label, mate and tug the consignment to a customer. Reconcile accepted, rejected, retained, lost and still-in-transit mass. A delivered mining credit today represents receipt at the yard. Processing and depot acceptance should become distinct contracts.

### Executable balance

One credit unit corresponds to 20 kg of raw feed. A full hold is 12 units. Released mass equals free plus lost plus both holds plus queued feed plus concentrate plus residue, all converted to grams. A partially sorted lot contributes only its remainder to queued feed. Custody progresses from free to one hold to received to sorted. Lost is terminal. Excavated barren rock and the uncut asteroid are outside this ledger.

Each second, the modeled separator branch adds 30 kJ when its array sees the sun, up to 600 kJ, and rejects up to 8 kJ of heat. It may spend 24 kJ on one kilogram if at least 120 kJ remains and 12 kJ of additional heat fits under 120 kJ. The other 12 kJ of input is outside this thermal node. This is a small buffered load with a simplified radiator, separate from life support and propulsion. At steady state the heat limit permits about two kilograms every three seconds. The nominal marker yields are 300, 400, 200 and 600 grams per kilogram for cobalt, gold, emerald and platinum respectively. These are invented mixed product yields. The labels are survey shorthand.

A full buffer in shadow can run 20 kg before reserve. The shared Rust and Lean example starts with 240 kg, waits 60 seconds in darkness, then runs 400 seconds in light. It ends with 144 kg concentrate, 96 kg residue and 5760 kJ spent. Run `core/lean/check-mine-site.sh` to check the proofs and generated rows. The Rust test reads those same rows. This checks selected agreement, not a proof of the full Rust simulation.

## Why a pilot matters in a fight

**Playable exercise.** Return on keyboard, LB + Y on a pad or hold Play and click on the remote. Both seats opt in. Either can cancel or exit. The working craft are parked and the mining line pauses. The exercise copies the terrain, starts two opposing pilots above the shaft and gives each side a fixed sentry and four autonomous drones. The machines trade fire and recover after four seconds. Their firing lanes leave room for people to break through, ambush a rival or remove a sentry. The machines currently target each other. Neither pilot takes damage from that crossfire.

Space, RT or click fires pulses. Four clean hits break a pilot's simulated ship apart. The victim sees the blast from a pulled-back camera. Respawn takes 2.5 seconds with 1.5 seconds of protection that ends on firing. A pilot scores five for a rival, three for a sentry and one for a drone. A shot blocked by terrain cannot hit a pilot behind it. Exit restores the working pods and requires trigger release before live tools rearm. A disconnected shift still resets transient state.

**Playable freight incidents.** The second and fifth cassette returns draw different groups of raiders. The receiver seals on approach. Both crews see a four-second classification window during which the interceptors track contacts and the escort weapon cannot fire. Two rack guns and two interceptors engage confirmed threats automatically. Their firing lanes exclude the pilots, shuttle and rock. A heavy raider can disable the rack with four hits. Any remaining contacts withdraw at 32 seconds. Once the lane clears and the 18-second repair timer expires, the receiver can accept the waiting cassette exactly once.

During an incident the drill control switches to escort duty. Return, LB + Y or Play + centre click toggles escort for that seat. Release the hauler first if operating remotely. The glass tracks a heavy cutter first and falls back to the closest scout. An edge chevron guides the turn when the contact is behind you. The fifth shipment draws a pincer attack. If both pilots choose escort, each gets a different cutter while both cutters are alive. With a single escort the glass prioritises an unjammed cutter with the longest active lock. Hold the usual trigger and keep a confirmed raider in the reticle for a clear shot. An amber cross and HOLD FIRE identify a blocked line to the indicated target. The pilot weapon checks terrain, the shuttle, the other pilot, active defenders and the three sides of the receiving frame. The open centre of the frame permits a shot. Close escorts attract fire. Losing shields knocks the pod out of escort duty and leaves cargo intact. The other pilot can keep mining. Returning to extraction requires trigger release. In a drill the live line and contact clock remain paused.

A narrow amber ranging beam and a countdown signal a cutter targeting the receiver. The cutter needs three seconds of uninterrupted sight inside 106 metres. A pilot strike clears its lock, including on the last simulation tick, and jams it for a second. Terrain masks also reset the timer. Automatic guns damage the cutter without jamming it. Four hits disable the rack for 18 seconds. The two pilots can split the attack or continue working and leave the batteries to defend the site. Both seats run the same incident clock.

**Future incidents.** A suspicious tug shadows a freight return. A pilot can escort a stranded hauler through a crosscut, relocate a light, assume control of an interceptor, or defend the pod. Escalating consequences include a missed shipment and a disabled machine before a human casualty. A real emergency should interrupt a drill and restore local control.

**Playable apron line.** A cutter indexes across six surveyed sites. An empty shuttle must settle within four metres of the clamp below 1.5 m/s for an uninterrupted 18 seconds. The final four seconds show the beam. A successful cut hands a sealed 20 kg cobalt-marked parcel to the shuttle. A site already excavated by a pilot is skipped. The shuttle carries the parcel back to a rack at home. The plant accepts it in the same queue as crew cargo. A complete untouched strip yields 120 kg of recoverable feed. The volume removed also represents untracked barren material. Automatic output never pays a pilot contract.

Use H on a keyboard, RB + Y on a pad or hold Play and press the lower ring edge on a sideways remote. The same command gives control back. The piloted craft brakes and the camera and flight controls move to the shuttle. Fly the usual axes, or hold click to advance on the remote. Maintain the clear link to both stops inside 175 m of the rack. The machine brakes at this boundary. A second takeover is refused while the link is occupied. Starting a drill releases remote control. Exiting the drill resumes automatic work.

### Orbital dispatch

Each pilot can open the shuttle camera independently. Watching parks that pilot’s pod while the shuttle continues under automatic guidance or its current operator. Taking control from the camera uses the same exclusive handoff as the pod. Entering a practice drill releases the link and closes both cameras.

| Command | Keyboard | Controller | Sideways remote |
| --- | --- | --- | --- |
| Watch or return to pod | I | D-pad up | Play + up |
| Request west | J | D-pad left | Play + left |
| Request east | L | D-pad right | Play + right |
| Take or release the shuttle | H | RB + Y | Play + down |

The next order waits for the shuttle to return empty at the rack, after the current load has changed custody. Repeat a pending order to cancel it. Matching requests in the same input batch count once. Conflicting orders leave the queue unchanged. The shuttle repeats an assigned strip until it runs out of surveyed cuts or receives another assignment. It then resumes any remaining apron work. After the last apron load it waits for orders.

| Station | Sites | Marker | Cut time | Mixed product per full cassette |
| --- | ---: | --- | ---: | ---: |
| Apron | 6 | Cobalt | 18 s | 6 kg |
| West, inner face of claim 0 | 4 | Gold | 11 s | 8 kg |
| East, inner face of claim 2 | 4 | Platinum | 28 s | 12 kg |

The shuttle passes through a staging point above the receiver on both legs of an orbital run. The manual link reaches 650 m on those runs and the terminal speed limit is 42 m/s. Three stationary cutters index across their respective strips. A successful latch and cut edits the same rock field that the pilots see. A removed patch is skipped. Each automated lot weighs 20 kg regardless of the marker. Once all fourteen intact loads finish sorting, 280 kg of raw feed yields 116 kg of mixed product and 164 kg of residue. No pilot credit is awarded for automated loads. The route choice trades time to first product against yield per cassette.

### Standing down and changing sites

The Mac holds the working lease. Every material change records the excavations, damaged seams, stock in space, pilot holds, shuttle cassette, cutter positions and orders, FIFO separator queue, energy and heat. Each record includes both parked craft. Between changes their locations refresh every five simulation seconds. An offline yard does no work. A returning pilot starts stationary with the same cargo. Release any held buttons, then steer to depart or open Dispatch. Each seat holds position independently until its first fresh command. Shutdown discards manual control, votes, motion and training scores. A live attack starts its approach again. Completed waves stay clear and a damaged receiver still blocks delivery during repair.

On a new connection the host sends the record in order before either clock advances. Both seats rebuild a fresh rock from the survey, apply its cuts and reconstruct output and residue from the sorted kilograms of each lot. The reader checks quantities, single custody, distinct cutter sites, lengths and a checksum before replacing the scene. The checksum detects accidental damage only. A damaged local record falls back to the separate crew bank. Old profiles keep their bank and begin on the first survey. A guest never adopts the host’s record as its own. Mine Link uses service revision 14.

A 96 kg mixed-concentrate shipment earns another radiator. This is a game economy assumption. The second panel increases modeled heat rejection from 8 to 12 kJ per second. The same electrical reserve still applies. At quota, or when the crew exhausts a survey, both pilots can sign off from the dispatch camera. Press Space on the keyboard, A on a controller or click the sideways remote without Play. A second press or leaving the camera withdraws that vote. The first signature suspends new cuts. An inbound cassette must still reach the rack. Any floating fragments must be recovered or expire, the holds emptied and every receipt fully separated before the shipment can leave. The team can stay and work the other deposits.

The next lease keeps crew credits and cumulative shipments. It opens fresh prospects on the next of three terrain layouts. The layouts repeat after the third. Closing a site leaves its uncut rock and contained residue behind. There is no live flight back to a closed lease. The crew can sign off below quota if all strips or all pilot seams are exhausted, or as the excavation limit approaches. An early departure only credits actual product.

**Where the model stops.** Rust tracks the leased site, parcel custody, processing, control claims, contact policy and the paired drill. Lean checks custody, separator bounds, machine handoff, the training boundary, joint consent and product conservation through shipment. Wire decoding, applied cuts and the replay of an interrupted shipment are exercised in Rust. Remote operation of the remaining machines, crew rescue, depot rendezvous and long-term damage beyond receiver repair still need work. The other background haulers carry visual cargo only.
