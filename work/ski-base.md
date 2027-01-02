title: Arrive at two ski hills in Free Drive
area: world
rank: 100
size: 3h
state: done
needs:
skills: art, rust
files: core/crates/guns-app/src/wheels/skibase.rs core/crates/guns-models/src/skibase.rs core/crates/guns-models/src/lodge.rs core/crates/guns-render/src/land/skibase.rs
---
## Why

Give the driver and passenger a view of the lodge, the last run and the moving lift before the invitation appears.

## Good looks like

Each approach shows the way in, with room for two cars. The doors, prompts, solo and paired controls stay the same.

## Prove it

From core use the drive tour with hill,resort,ski and the still-tv or still-tv-dusk preset. The ski views include the chair, lodge and deck at eye level, a pair, falling snow and summer. The count after a pair is for the last pane. The land and body counters cover different draws.

## Looking from the road

* Before, both angled views and both approaches showed a shop or an open snowfield. From the parked truck at Hilltop the bus was the only clear destination. At dusk the shop lit up across the approach.
* First pass, a spruce came through the Hilltop deck and a single band of yellow glass dominated both buildings. Moved the chalet east without moving the tree. Set dark panes between the lit ones above the doors, braced the bays and faced the deck in courses of stone.
* Second pass, the spruce cleared the chalet. From below the loading wheel the hub, spokes, chairs and hanging skis read separately. The bus hid the loading area at Alyeska. The kiosk filled the second driver's view at Hilltop. Moved both off the approaches. The first squall showed thawed grass, so selected the next cold front for the snow picture.
* Third pass, from the parked truck the portal and chairs stood clear of the buses. Both panes looked through the entrance, but the mountain was cropped above the first truck. Set the Hilltop arch farther into the lot and brought the parked cars down from behind the lift. The cloud front now drops snow below the lodge. Red boards were still standing outside in summer. Gave the whole rack load a seasonal material.
* The first cost checks found 730 triangles on the guest carrying skis and a distant upper bound of 12,285 at Alyeska. Used thin skis and flat woven tape on the net. The unchanged limits now hold. Land scenery for the bases is one static batch apiece. The model check counted 4,650 fixed triangles at Hilltop and 5,851 at Alyeska. Including the largest guest and chair populations gives upper bounds of 11,290 and 17,331 close, 7,400 and 11,901 at distance.
* The original parked Hilltop land draw included 455,510 triangles of paving and 254,412 of buildings. Road draws included offscreen ends of long index ranges. Trimmed those whole triangle groups against the frustum, retaining the square distance test, overlap order, tree detail and sight limits. Paving fell to 434,641.
* Final views, the two rows of vehicles frame the Hilltop approach and the kiosk sits beside the lane. The sign nearly touches the upper edge in the first pane. The ski rack frames remain on the grass with the gear gone in summer. The amber panes and post lights stand out at dusk. The eastward view across the resort lot still looks mainly at the kiosk, while the lift is clear when facing the hill. The deck, lodge and loading views use fixed eye-height cameras.

## Television geometry

The matched tour used the TV preset. These are submitted land triangles and calls per frame. The counts include land outside the stops.

| View | Before | After |
| --- | ---: | ---: |
| Hilltop road | 1,245,537 / 107 | 1,225,378 / 104 |
| Hilltop parked | 1,580,181 / 110 | 1,563,962 / 108 |
| Alyeska road | 594,529 / 93 | 593,383 / 88 |
| Alyeska parked | 596,102 / 89 | 587,751 / 81 |

The separate body counter was added for the first lodge pass, before changing any Hilltop bodies. Parked, it went from 22,397 / 25 to 32,975 / 37. The combined count fell by 5,641 triangles but rose by ten calls. On the approach the two counters went from 1,262,719 / 128 to 1,245,570 / 130. The occupied bounds of groups of buildings now reject whole groups off screen. Adjacent ranges in the same order share a call. Software pictures cannot settle frame time on the television.

## Verification

The locked quick tests passed for guns-app and guns-tools (1,923 passed, 24 ignored), and for guns-models, guns-render and guns-world (339 passed, two ignored). This includes both ski doors, paired invitations, first drive, save and rally, plus the new clock, lane, exit and triangle checks. All five crates passed locked all-target Clippy with warnings denied. So did guns-web for wasm32-unknown-unknown. Hardware timing and a live two-controller drive remain open.

## Second look from the road

Compared the two approaches, both parked trucks and the six ski cameras against Fairview and downtown. Kept the original frames and eight passes at 768 by 432, with still-tv, still-tv-dusk and Mac daylight quality. A temporary preset selected Mac quality for the same cameras. The capture tool is unchanged in the branch.

* In daylight the original yellow and blue panels read as solid walls beside the shop fronts. Shared the town sky reflection and interior lighting, set the front panes behind the posts and put the lamps farther back than the silhouettes. The deck view now catches the sky at a grazing angle.
* The original plinth looked painted on. Replaced its separate rectangles with staggered courses, broken dark joints and light along the upper lips. Upright stained boards show most clearly on the hut beside the wheel. The door and fascia are deep red.
* The roof edge was straight and thin. Rolled the snow over it in sections and put snow on rails, treads, racks and hut. The first shade pass left a dark stripe halfway down the stone and put stone on the door handles. Took the shadow down to the ground and gave the handles their own finish.
* The Hilltop gate read as crossed white lines. The first solid ridge touched the top of the parked view and the posts came through the snow. Lowered the summit and post ends. The red doors remain visible between the two iron lanterns.
* The chair view showed a flat red back and square heads. Rounded the helmets and shoulders, bent the sleeves, thinned the skis and poles and rolled the edge of the seat pads. The helmet crown initially brought another body batch into the parked TV picture. Fitting the crown to the original silhouette restored the call count.
* The first tyre paths turned towards the parked row but the banks were below ground. Corrected the height offset and brought the bank markers inside the parked view. A separate worn strip leads to the steps.
* The final two passes centred the bars within each opening and kept the room lighting visible beyond the distance where the fine bars fade. From the truck at dusk a few upper rooms now stay dark. From below the deck the lamps and people show through. The snow and paired views retain the gate and the approach. In summer the rack load and lot tracks disappear.

## Second pass geometry

The unchanged stop test gives upper bounds including moving bodies. The distant column is at 300 m.

| Stop | Fixed before → after | Near before → after | Distant before → after |
| --- | ---: | ---: | ---: |
| Hilltop | 4,650 → 4,554 | 11,290 → 12,938 | 7,400 → 7,274 |
| Alyeska | 5,851 → 5,659 | 17,331 → 18,927 | 11,901 → 11,643 |

Matched TV daylight frames include the surrounding world. Each entry gives triangles / calls.

| View | Land before | Land after | Bodies before | Bodies after |
| --- | ---: | ---: | ---: | ---: |
| Hilltop road | 1,225,378 / 104 | 1,225,282 / 104 | 20,192 / 26 | 20,268 / 26 |
| Hilltop parked | 1,563,962 / 108 | 1,563,866 / 108 | 32,975 / 37 | 33,935 / 37 |
| Alyeska road | 593,383 / 88 | 593,191 / 88 | 37,328 / 37 | 37,598 / 37 |
| Alyeska parked | 587,751 / 81 | 587,559 / 81 | 43,966 / 41 | 44,606 / 41 |

Land and body calls also matched in the dusk and Mac captures wherever the tour printed counters. The three fixed eye cameras save a picture without printing counts. No texture or full screen pass was added.

## Second pass checks

Locked quick tests passed unchanged for guns-app and guns-tools (1,923 passed, 24 ignored), guns-models (68 passed), guns-render (228 passed, two ignored) and guns-world (43 passed). This includes rally, saves, first drive, the couch journey and both ski stops. Locked all-target Clippy passed with warnings denied for all five. Both the locked build and Clippy with warnings denied passed for guns-web on wasm32-unknown-unknown. Both demo picture checks passed.

The full gate was left for integration because its private word check consults the shared Git directory outside the worktree. The software stills do not establish frame time, stability in motion or readability with two players on a television.

## Landing

Two faults were left in the pictures, and both are mended. The day lodges kept a white roof on green grass in summer: the roof's snow now gives way to green sheet metal. On a snowy day the ploughed banks at Alyeska stood up as loose white wedges: they are laid in twice as many sections now, swell and sink along their length, and run out to nothing at both ends.
