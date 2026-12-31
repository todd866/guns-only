# A coast worth crossing

Design proposal. The playable map is still Alaska. Keep the calibrated Alaska terrain and its airfields available as a reference while experimenting with a separate, condensed Pacific coast.

## Three ways to get there

* Pick an activity. Put the player in the right equipment at its start, facing the right way. No unlock tour. A mountain drive starts below the first hairpin, never at the summit.
* Take the long way. Allow the trip by road, water or air without selecting a mission. A driver can see a floatplane land, follow the inlet to the dock and switch to a boat.
* Ride a reusable starship between regional pads. Make the vertical departure, changing horizon and final landing worth watching. Offer an immediate skip for passengers. Flying it manually should be its own activity. The ordinary activity shortcut stays available without a pad, fare or countdown.

A pad is a place. Put it near an interchange, ferry terminal or airfield, with a short final drive into town. Let a child on the ground watch the other player arrive. Give passenger skips and manual flights distinct simulation rules. Never accelerate the entire clock or move an uninvolved player to make one trip shorter.

## Try this scale first

These are invented route lengths for a greybox experiment. They are neither real mileage nor shipping dimensions. Evaluate at a moving average of 80 km/h on the main road. Use a continuous inland alternative through the north and optional island and ferry loops.

| Leg | Road km | Moving minutes | Where to stop |
| --- | ---: | ---: | --- |
| Arctic coast to Anchorage | 40 | 30 | Snow fields, mountain pass, Elmendorf |
| Anchorage to the Inside Passage | 36 | 27 | Glaciers, floatplane docks, island ferries |
| Inside Passage to Vancouver | 44 | 33 | Forest roads, archipelago, ski lifts |
| Vancouver to Seattle | 12 | 9 | Harbour, bridges, city streets |
| Seattle to the Oregon coast | 24 | 18 | Rainforest and dunes |
| Oregon coast to San Francisco | 36 | 27 | Redwood roads and bay crossing |
| San Francisco to Los Angeles | 32 | 24 | Cliff road, valley raceway, city freeway |
| Los Angeles to Baja California, Mexico | 16 | 12 | Beaches, desert trails and launch pads |
| Whole route | 240 | 180 | Before stops or detours |

Test the air route separately. A 165 km straight crossing at 750 km/h takes 13 minutes 12 seconds in cruise. Leave open water and sky beyond the coastal road for long turns and approaches. Keep local runway lengths, braking distances, street widths, vehicle speeds, gravity and steering in physical units. Cut repetitive links and compose new headlands, passes and islands to separate regions. Keep enough quiet road between activities to see the next destination coming. Check the skyline from altitude as well as from the road.

The existing [highway](../../core/crates/guns-app/src/wheels/highway.rs) alone reaches 98.4 km on the fine map. The existing [Elmendorf runway](../../core/crates/guns-world/src/maps.rs) is 3,048 m long. Uniformly shrinking both would break the approach and still leave little room for the rest of the coast. Preserve local geometry, rebuild the connections and use a separate map identity for saves.

## Weather

Place fronts by region and arrival time. Use the playable terrain and local wind for the air a vehicle moves through. See [weather on a compressed coast](shared-world.md#weather-on-a-compressed-coast) for the proposed translation and the current Alaska limits.

## Split-screen travel contract

Both views share one timeline and use stable region and local position identifiers. Each camera needs its own nearby terrain, roads, collision and visible people. Share loaded regions when close. Keep both players' immediate collision surfaces resident before spending memory on distant detail. Budget the hardest pairing, one child driving a city street while the other approaches a different region at flight speed. The current map-wide terrain and the 80 MB asset budget preclude simply loading a copy of Alaska for every region.

A joint trip requires consent. Keep ordinary controls available to a driver who receives an invitation. Prepare both arrival spots before moving anyone. Cancellation, a missing region or losing a controller during the invitation leaves everyone where they were. A shared activity during a trip returns to that trip first. A second return restores the original parked vehicles. An independent journey needs a separate per-player destination and must preserve the partner's current activity. Test independent travel before offering it. Today the Hatcher shortcut is solo or by agreement.

## First slice

Start with the existing [Hatcher Pass line](../../core/crates/guns-app/src/course/all/hatcher-pass.txt). Compare time to first steering input, visibility of the next bend, and whether both players can drive, stop and leave separately. Then try a short pad-to-pad hop entirely within Alaska. Use an original stainless steel passenger vehicle with a tall cylindrical hull, fins, a high cabin and landing supports. Keep hot exhaust and the landing area apart from the walking path. Do not require a continental map to prove the trip is fun.
