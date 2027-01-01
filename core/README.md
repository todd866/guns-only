# Guns Only core

Everything that is not a platform shell, in Rust, with its rules modelled in Lean. The shells in
`../apps` pass input in and hand over a surface and an audio buffer. They contain no game.

| Crate | What it owns |
| --- | --- |
| `guns-core` | Deterministic maths, input types, and `Frame`: the one thing the presentation reads |
| `guns-world` | The terrain pack, and the height and slope of the ground, for the simulation and the picture alike |
| `guns-life` | What moves on the land and over it: traffic, birds, farms, animals, boats, and how they take a low jet |
| `guns-models` | Models and their pictures, from a file or from sums (everything that lives on the land is in `living`), up to what a graphics card can be given. Used while loading, so the page has it built small |
| `guns-render` | The picture, through Metal on Apple devices and WebGPU in a browser |
| `guns-flight` | How the F-22 flies: the browser game's model, checked against its recorded flights, and a corrected set of laws. In `helo`, how the helicopter flies, and in `trainer` a small two-seat jet with no computer |
| `guns-app` | The game as a player meets it: controls, cameras, instruments, ground avoidance, menus, settings |
| `guns-audio` | The sound: real recordings and a synthesiser, and measures to judge it without hearing it |
| `guns-ffi` | The C interface that the Swift apps in `../apps/apple` call |
| `guns-web` | The same for a browser page; the page itself is in `../apps/web`, and `build.sh` there makes it |
| `guns-worklet` | The synthesiser alone, for a browser's audio thread |
| `guns-metalfx` | Enlarges the scene with MetalFX on a Mac, and does nothing elsewhere |
| `guns-tools` | Pictures, film and playtests with no display |

## Conventions

- SI units and radians everywhere. Feet and knots exist only in `guns_core::units` and on the HUD.
- World axes: X east, Y up, Z north. Body axes: X right, Y up, Z forward. Both are left-handed:
  `right = up.cross(forward)`.
- The simulation takes steps of exactly 1/120 s and never reads a clock. It calls maths through
  `guns_core::math`, so every platform gets the same bits; Clippy rejects the platform versions.
- Nothing in the renderer, HUD, camera or sound may change the simulation.
- Models: glTF with +Z forward and +Y up. The loader mirrors X into the left-handed world.
- Shaders: put `FRAME_WGSL`, then `LIGHT_WGSL`, in front of your own source. Positions are relative
  to the eye. Lit surfaces use `sun_light`, `sky_light`, `sky_mirror` and `through_air`, so that all
  of them match the sky.
- Light is counted as the brightness of matt white in it: a surface of colour `c` shows
  `c * (sun_light(p) * max(dot(n, frame.sun.xyz), 0.0) + sky_light(n))`. Multiply by `PI` where a
  formula wants light per area.

## Missions

`guns-app/src/mission` holds the missions. Each has a start in the air going in, spoken lines while it is
flown, and a plain `Record` of what happened coming out, for whatever comes next.

| File | What it does |
| --- | --- |
| `list.rs` | The missions, as data: where, what aircraft, what is asked, medals, who stands on the ground. Places live here and nowhere else |
| `words.txt`, `words.rs` | Every word anybody says, and choosing the one that fits. Change words without touching code |
| `run.rs` | One mission going on: what every kind has in common, and which rules it goes by |
| `photographs.rs`, `push.rs`, `low.rs` | The rules of each kind: passes for a photographer, being over a place at a second, and a low way home past somebody with a camera |
| `flypast.rs`, `lead.rs` | Being over the right tent on the last note of a song, and leading a wingman round behind a ridge until it starts |
| `figure.rs`, `ride.rs` | Measuring a manoeuvre from the aircraft's state alone, and an instructor who says it once, takes the aircraft when she must and gives it back. A manoeuvre is a `Figure` in `list.rs`, and every rule in it is a manual's, with its paragraph; nobody gives a grade. The line drawn beside the player's is hers, in the same aircraft from the same place |
| `trail.rs` | Two jets into cloud one behind the other. The rules are numbers in `list.rs` with their paragraphs. Turning too soon is allowed, and the ways of both are drawn from above at the end |
| `held.rs` | Flying a pace, a height and a way to go with two controls, for everybody who is helped or flown for |
| `camera_work.rs` | The photographer: when they see the jet, how they swing and zoom, the shutter and the lens |
| `judge.rs` | What a photograph shows and what it is worth |
| `page.rs`, `push_page.rs`, `low_page.rs`, `flypast_page.rs`, `lead_page.rs`, `ride_page.rs`, `trail_page.rs` | Everything a mission draws over the picture |

- `App::begin_mission`, `App::record`, `App::take_cues` are the edges. `career.rs` keeps scores, the album, the callsign and
  what people think of the player, as lines of text beside the settings. A damaged line costs only itself.
- A photograph is about fifty ordinary pictures over one opening of the shutter, from all over the lens, averaged by
  `guns_render::Darkroom`, one with each picture on the display. The album stores no pictures: it keeps where everything was
  and takes them again.
- A mission names its map. When that is not the land there now, `App::bound_for` says so and the shell brings it: in the apps
  `Traveller`, on a thread of its own, and in a browser by loading the page again, which reads where to go from the line
  `over` in the settings. The same happens for a place chosen in the menu: what there is to fly is `Go` in menu.rs, and the page of it, in groups that are the same for both maps, is choose.rs.
- `Mission::when` is the day of the year and the hour. `Conditions` (when.rs) makes the sun, the leaves and the snow of it.
- Words that are not public are built in from the folder named in `GUNS_STORY`: every `words-*.txt` there, in the form of
  `words.txt`, replaces what is said at the same moments. Without it the missions play the same with other words.
- In a push everybody's turn is worked out backwards from the picture at the time, in `list.rs`. `tests/push.rs` flies it on
  every device; `guns mission push FOLDER 1280x720 keyboard first 1 60,0,-4` keeps pictures so many seconds before it.
- The photograph mission has several lights, each a mission of its own in `list.rs`: `sky` is its sun, mist and snow, and
  `opens_after` the one that has to have earned a medal. `Career::light` is the one last flown. `GUNS_LIGHT=topside-dawn guns
  mission …` flies another. The hills' shadows for a new sun are worked out
  a few rows with each picture (`hill_shadow.rs` in guns-render), beforehand when `App::next_sun` knows what is next.
- On the low route `Record.lowest` is how low it went, and `notes` say `low`, `as-told` or `right`, with `saved` when ground
  avoidance had to fly, `town` and `hay`. A mission's `life` is who lives there for it; `after` is its ground once the hay has
  gone. `guns mission low FOLDER 1280x720 keyboard regular 1 5,96,176 160` keeps pictures by the second, at so many metres.
- In the flypast the song sets the time. `Flypast::song` is how far through it is, for the sound. `notes` say `right-tent`,
  `wrong-tent` or `missed`, and `Record.late` is seconds after the last note. A story's facts, in `Base.facts`, choose the
  words. `guns mission flypast FOLDER 1280x720 keyboard regular 1 60,121 wrong` flies to the other tent; `hold` is the ridge.
- `guns mission loop FOLDER 1280x720 pad expert 1 30,58 weak` flies the loop with one thing wrong: `slow`, `weak`, `hard`,
  `leaning` or `stops`. A ride is always flown with the aircraft's own stick, whatever the settings say.
- `guns mission trail FOLDER 1280x720 pad expert 1 70,118,165 fast` turns when the leader says he is turning, and hurries;
  `early` only turns, and `silent` says nothing. `Weather::blanket` is a layer of cloud over the whole map.
- `help.rs` is the help for the hands. It works the same stick and lever as anybody, and never changes how the jet flies.
- `scripted.rs` has players of four skills for every device. `tests/topside.rs` flies them, and medals are set from their scores.
- `guns mission FOLDER 1280x720 remote regular` keeps what such a player sees. `bad-belly`, `bad-high`, `bad-never`, `bad-close`
  and `bad-gear` each do one thing wrong.
- Tell `renderer.land.next` where the camera will jump to, and the trees there are grown beforehand.

## On the ground

- `guns-app/src/back` is backing a C-17 up. `body.rs` rolls it, `spots.rs` is the three goes as data, `crew.rs` is the loadmaster
  and the pilot when the game is either, `mod.rs` holds everybody to the rules, `words.txt` is what they say.
- `App::back_up(Back)` starts it. `Back::pilot` and `Back::master` are places on the couch; nobody is the game.
- `guns back FOLDER 960x540 ramp|drives|both pad|keyboard|remote|touch 5 good|wrong|silent|useless` keeps a picture every five
  seconds. Two more numbers begin at one go and at a second of it.
- `tests/back.rs` has players for every device who are good, slow, silent, wrong or asleep.
- `airlifter_open.glb` is the same airlifter on its wheels with its ramp down, made by `heavies.py`. It is seen close only from the ramp.
- `guns-app/src/bush` is a gravel bar and a small aeroplane, from the first look to the sheet at the end. With a pad and with keys it is
  flown by hand from the seat, and whoever sits on the right only talks; with the remote's ring and a thumb on glass `Guide` in `mod.rs`
  has the rest. `mod.rs` has its stages and what is written down; `guest.rs` plays it with any controller, by hand or by pointing. The aeroplane is
  `guns_flight::cub`: strips of wing, tail and fin that each meet their own air, and tyres on gravel. `Arm` in it flies for tests
  and for whoever points with a thumb. The bars themselves are `guns_world::bars`. `guns cub bar DIR` draws a whole go, and
  `assets/models/cub.py` makes the model.

## One radio between two

- `guns-flight/src/car` is anything on four wheels: springs, tyres that share their grip between going and turning, and one set of
  numbers for each vehicle in `makes.rs`. `tow.rs` is a jet on a bar behind it.
- `guns-app/src/wheels` is driving about: `under.rs` finds what a wheel stands on and what is in the way, `hands.rs` is one lever and
  a stick, `trail.rs` is smoke, dust and rubber. `guns-app/src/tow` is the tow; its figures are all in `rules.rs`.
- `guns drive FOLDER 1280x720 truck behind 2 10 power` slides the truck about and keeps pictures, `to:EAST,NORTH@13` in place of
  `power` goes there by road, and `guns tow FOLDER 1280x720 10 good two` tows the jet with two people. `cargo test -p guns-app --test
  drive -- --ignored --nocapture` lists where the roads are too rough for a car.
- `guns-app/src/foot` is a person out of the seat. `person.rs` walks and runs, and is stopped by what stops a truck; `hands.rs` is the
  same stick and one button as in the air. A `Point` is anything walked or driven up to: a place, a prompt and an outcome. `gate.rs`
  is the first of them. `errand.rs` reads an errand from a text file: see [content.md](../docs/game/content.md).
- `guns errands [FILE...]` checks that every place in an errand is there, dry and clear, and can be reached the way it says.
  `guns foot FOLDER 1280x720 pad|keyboard|remote|phone behind|eyes [FROM TO EVERY]` plays one and keeps pictures.
- `guns-flight/src/quad.rs` is a drone with four motors and the computer that keeps it upright. It takes one `Ask` a tick, from a
  hand, a script or another computer. `guns-app/src/quad` flies it: `room.rs` is what there is to hit, as boxes at any angle, and
  tells what stands between two places; `course.rs` is where to go; a `Flown` is one drone with whoever flies it. `racer.rs` is a
  computer that flies the blue one round the same way, a little quicker than the player's best. The hangar is `guns-models/src/living/hangar.rs`: its walls are drawn from the boxes that are hit.
- `guns quad FOLDER 1280x720 pad|keyboard|remote|phone behind|eye [FROM TO EVERY]` flies it round and keeps pictures.
- `guns-app/src/nordo`: `signs.rs` is what a hand can look like, `hand.rs` turns held and tapped buttons into signs, `talk.rs` is who
  says what and who takes it for what, `home.rs` is the flying, `guest.rs` is the game when it is one of them, and people for tests.
- `App::talk_with_hands(round, seats)` starts it. The same round and the same buttons give the same misunderstandings.
- The pilot is made in code when the trainer is loaded: `guns-models/src/signer.rs` is his shape, `cloth.rs` what he is made
  of, and `jets/signs.rs` puts his fingers where `Surfaces::signs` says. The jet he sits in leaves out its own pilot (`signs.apart`).
- `guns nordo talk FOLDER 960x540 4 pad 1 two` plays round 1 with two people and keeps pictures; `guns nordo still OUT.png 3` is
  one sign as large as a television has it, and `guns nordo signs FOLDER` is all of them.

## The sky

| File | What it does |
| --- | --- |
| `weather.rs` | The three named times of day, with exact sun angles, and what the weather holds |
| `atmosphere.rs` | Tables of scattered and absorbed light, after Hillaire 2020 |
| `cloud_field.rs` | Where the cumulus stand and their shape, grown from a seed |
| `clouds.rs` | Lighting, marching and settling them, and the cirrus above |
| `finish.rs`, `film.rs` | Exposure, glow, the pilot's eyesight, film response, enlarging |

Group 0 is the same for every pass that draws the world, and is declared by `FRAME_WGSL` and
`LIGHT_WGSL`: 0 frame, 1 air, 2 clouds (uniforms), 3 `smooth_clamp`, 4 `tiled` (samplers), 5 ambient
(uniform), 6 transmittance, 7 sky view, 8 air volume, 9 cloud shade, 10 cloud layer, 11 cloud reach
(textures). With the hills' two and the land's own, the ground reads all 16 textures a stage may use.

Clouds are drawn before anything solid. `through_air` looks up how much cloud stands in front of a
point, so solid things, smoke and tracers all sit rightly in cloud, and no depth buffer is stored:
the multisampled targets are memoryless and must be cleared at the start of the scene pass.

`EYES_WGSL` is what load does to the pilot's sight. The HUD should be drawn through it too.

Drawing never waits for clouds to grow. Grow them on another thread, or behind a loading screen in
a browser, and hand them over:

    let field = CloudField::grow(&weather, renderer.cloud_grid());
    renderer.give_clouds(&field);

Until the field in hand matches `Scene::weather` the sky has cirrus but no cumulus. `Scene::light`
may change at any time; a new sun relights the clouds once, on the graphics card.

`sun_light` holds the shadows of clouds and hills, not of jets or trees. Each lit solid pixel pays for
6 texture reads: 3 in `sun_light` and 3 in `through_air`.

## The helicopter

- `guns_flight::helo` works the rotor out from its blades. `Helo` takes stick positions; `Hands` and `Spot` are the
  help, and move the same sticks. `data.rs` names the sources and marks what is a surrogate.
- `cargo test -p guns-flight --test helo -- --nocapture figures` prints it beside published figures.
- `guns_app::helo` has the sorties: a clearing, a ship, a winch. One `Sortie` value says everything about a flight, so a
  mission is `HeloPlay::new(sortie, help, land)`. `App` holds one beside the jet, and `Group::Helicopter` in choose.rs is what its menu offers.
- Its files are fetched only when it is chosen (`craft.rs`): `Screen` reads them from the assets folder, and a web page is told by
  a bit from `Game::frame`. Meanwhile the jet flies on and the game says that it is on its way.
- `App::sea`, `App::company` and `App::torch` tell the renderer what differs from place to place. Over the sea the land is not drawn.
- Lakes and rivers are water to it, from the map's own cover: it floats for `FLOATS` seconds, then fills.
- `core/assets/models/pack.py` makes the small files from the workshop's. `guns helo app DIRECTORY` draws it through the
  game: the menu, the wait and each trip.
- `guns helo all DIRECTORY` draws it, `guns helo clearing DIRECTORY` flies a sortie and keeps pictures, and
  `guns helo time` times them.
- `guns gunship DIRECTORY` draws eleven views of the tandem helicopter at 1280 by 720 in each light and quality.
  To repeat a few, append a quality (`tv` or `mac`), a day (`snow`, `dusk`, `summer` or `night`) and view names.
  For example, `guns gunship target/views tv snow pilot front turn` gives both seats and the bank over the arm.
  These are staged pictures. The flight and boarding tests are in the two `tests/gunship.rs` files.
- The ship's blocks are written twice: `helo/deck.rs` to stand on, and the model's `build.py` to look at.
- `guns-app/src/scene` has what is flown on somebody's voice: `hover.rs`, a square to stay over, and `lift.rs`, a winch whose
  hook the pilot cannot see. `patter.rs` makes the operator's calls from the true gap, `voice.rs` says them one at a time,
  and `words.txt` is every word. The help is `Push`, one direction and one lever, the same on every device.
- `App::begin_scene(kind, before, minutes)` starts one, and `App::scene_outcome()` says how it went once it is over. Give the
  outcome and the minutes of light it cost to the next.
- With `GUNS_STORY` set, a moment in any `flown-*.txt` of that folder replaces ours whole. The form is in `scene/words.rs`.
- `tests/scenes.rs` has a player for every device who knows only the words he hears, and others who are heavy-handed, do
  nothing or go the wrong way. `guns helo scene lift|dusk|hover FOLDER 960x540 0 [phone|desk] [FROM HOW_MANY]` keeps pictures.
- Blown snow has a place: `HeloFlight::front` is how far it has come along the helicopter, and `Rotors::snow_at` where its
  middle is. It is left behind at speed and comes forward from the tail as the helicopter slows.
- `scene/snow.rs` is a landing that is all about that: three clearings, each looked at once and flown into without a hover.
  The stick has the speed and the drift, and any climb is a go-around. `helo_guest::Arriver` flies it for tests and pictures;
  `GUNS_PACE=0.3` makes him slow down too soon, and `GUNS_VIEW=chase` looks from beside it.
- `scene/auto.rs` comes down without the engines, in rounds of twenty-odd seconds. In practice they run on and catch the
  rotor; the last round has none. `Heard::free` says that the air alone turns the rotor, and then its gears sing: the note
  in `guns-audio/src/helo.rs` is what a player goes by. `helo_guest::Faller` flies it with that note and the stick alone.
- `guns helo time-scenes` times the scenes in the thick of the snow.
- `Season` in the renderer is the time of year as numbers: snow on the ground, snow in the air, frost on the glass. Snow
  blown up by a rotor is in `light.wgsl`, for everything that is seen through it, and the cold windscreen in `windscreen.wgsl`. A blanket
  of cloud and deep snow cost nothing where there is neither: what fills the picture is built twice, and the second time,
  with `THICK`, only when a scene has one of them (`InAir` in `gpu.rs`).

## The trainer

- `guns_flight::trainer` is a small twin-jet of about 1960, worked out from wind-tunnel derivatives. `data.rs` names the
  sources by number and marks what is a surrogate. The stick moves the tail and nothing else does.
- `Hands` are a pilot's: how hard the stick is pulled, not how many G are wanted. A spring and a weight on the stick settle
  where the tail goes. `Help` is a pitch damper and a trim that follows, and works through the same tail.
- `Trainer::gauge` is the angle-of-attack gauge (0.6 approach, 1.0 stall) and `buffet` how hard the wing shakes.
- It looks as `JetKind::Swift` in `Livery::School`. `JetFrame::dials` is what its round dials show, `dials.rs` in the renderer
  turns the needles, and `guns trainer all DIRECTORY` draws it.
- `cargo test -p guns-flight --test trainer -- --nocapture figures` prints it beside published figures, and `flying` in place
  of `figures` flies a loop, a stall, one engine out and the rest, as the manual says to.
- In the game it flies inside `Flight`: `Flight::in_the_trainer()` puts the same beginning in its seat, and
  `flight/trainer.rs` turns what the runway, a leader or an instructor asks into what an arm would do. `Jet` is then only
  its picture, with `Jet::worn` for its speeds, so whatever knows the jet knows this too. A player's own stick goes
  straight through. It has nothing that saves it: the instructor takes it before the ground or somebody else does.
- `Go::SCHOOL` is its page. `craft.rs` has the files of every aircraft that comes only when it is chosen; `App::wants` says
  which one the shell should fetch. A mission's `craft` says what flies it.
- `guns trainer app DIRECTORY 1920x1080 1 [about,off,overhead,straight-in,follow,loop]` draws it in the game, and
  `guns trainer time` times it beside the jet.

## Several people on one couch

- `guns-app/src/inbox/` is the mail a campaign's day begins with, read from text files: [docs/game/inbox.md](../docs/game/inbox.md).
  `guns inbox FOLDER` checks them.
- `guns-app/src/front.rs` is where the game opens and where a flight ends, and `guns-app/week/` the first week: [docs/game/inbox.md](../docs/game/inbox.md).
- `guns-app/src/foot/day.rs` joins errands, the mail and a flight into a day: [docs/game/inbox.md](../docs/game/inbox.md).
- `guns-app/src/props/` is what stands on the map on some days and not on others: [docs/game/props.md](../docs/game/props.md). Its
  shapes are in `guns-models/src/living/props.rs`. `guns props FOLDER 960x540` draws one place on each day, and `guns props cost
  1920x1080` says what two hundred of them take.
- `guns-app/src/radio/` is the radio in a truck: [docs/game/radio.md](../docs/game/radio.md).
- `guns-app/src/couch.rs` gives each controller a place, 1 to 4, that outlives a flat battery: [docs/game/couch.md](../docs/game/couch.md).
  A shell reports everything that is held as `Held`; `App::advance_all` takes it, and `App::advance` is one person.
- A scene for two says so in `App::takes_two`, and finds what each person does in `App::party`. Nobody there is `None`: play that
  part by computer, and never pause for one of them.
- `crew/` is the hoist for two. `CALLS` in it are the calls of a real manual, in order. `crew/guests.rs` has people who are careful,
  rough, asleep, or fly by the words alone, on every device; `tests/crew.rs` sits them down in pairs.
- `guns helo crew FOLDER 1920x1080` keeps a picture of each step.

- `pair/` is the rejoin for two: two `Flight`s, each the other's `Body::Person`, under the rules of `mission/rejoin.rs`. Nobody
  speaks in it: only the leader sees how fast the other comes, and says it. `tests/pair.rs`
  flies it with good and bad hands on every device; `guns pair FOLDER 1920x1080 1` keeps pictures.
- `teach/sofa.rs` gives each person three or four things to try, the first time in a seat. A scene says what each of them is doing.
- `guns-render/src/panes.rs` cuts the display. What does not depend on who looks is there once; `App::draw_panes` draws a scene in each. A
  scaler such as MetalFX is not used while there is more than one. `guns time --panes` says what one to four pictures cost.

## Teaching

`guns-app/src/teach` teaches somebody to fly while they are flying.

- `mod.rs` asks for one skill at a time, watches the flying, says it more plainly, shows it, and moves on. `known.rs` is
  what a player has shown they can do, kept in the save; help fades with it. `words.txt` is every line, and may be edited alone.
- `tuesday.rs` is the first flight. `caption.rs` draws a line, and under it the control for whatever is in the player's hands.
- `school.rs` is all that the rest of the game calls.
- A mission that needs a skill calls `teacher.want(Want::new(Skill::Low))`. Nothing is said to somebody who has it. Hold your
  own lines while `teacher.busy()`, and call `teacher.hush(true)` while somebody else is speaking.
- Nothing is drawn on the display until it has been met: ask `teacher.shows(Item::Height)`.
- `comfort.rs` fits the controls to a person: one hand, moved buttons, which way is up. Read controls after it, not before.
- `tests/beginners.rs` plays people who saw at the stick, freeze, press everything or read nothing, on every device.
  `guns learn FOLDER 1280x720 pad` keeps a picture of every line.

## The land

- A mission chooses its map from `guns_world::maps`: `CANYON`, the first, or `ALASKA`, the real country round
  Anchorage. Each names its files in `assets/world`, its runways, its snow line and where a flight usually begins. The
  layouts are in `FORMAT.md` there; the credits are in `ATTRIBUTION.md` and must be shown in the game.
- Alaska has roads as a graph (`guns_world::roads`), and buildings and paving (`guns_world::towns`). `land.roads()` and
  `land.towns()` give the ones being drawn. `made.rs` lays roads on the ground as sheets with no depth of their own;
  `towns.rs` draws every building as one box, of six triangles beyond 2.5 km.
- `north.wgsl` is the ground of a northern map, chosen when the pipelines are made, so that neither map pays for
  the other. Call `land.expect(map)` before the first picture to make them early.
- Stand on `guns_app::Terrain`, not on the ground alone, wherever buildings matter: it knows their roofs.
  `roof` is for a jet, `struck` for anything with a size, and `deck` is a level roof that a helicopter can stand on. The first
  map's village and airfield are not in it, and nothing runs into those.
- A web page begins with a draft of the map: `Pack::is_draft`, and `draft` in apps/web/pack.py.
- `assets/scenery/scenery.gws` holds trees and buildings. `pack.py` beside it makes it from the
  scenery kit.
- Nothing on the land moves, so the motion of any pixel of it follows from its depth and the two
  cameras.
- `guns go DIRECTORY alaska-off-24` goes from the valley to a place in the menu as the apps do, and draws it.
- `guns land all DIRECTORY` draws every named view; `guns land cost -` times the first map's and `guns land cost-alaska -`
  Alaska's. With `GUNS_BARE` set there are no roads or buildings, which shows what those cost.
- `guns world all DIRECTORY` draws the jet over the land. `guns world strip` keeps 48 frames of low
  flight, and `guns world steady` follows motion from frame to frame and reports what flickers.

## What lives on the land

`guns-life` says where everything is, and `guns-render/src/life` draws it. Its models are built from sums when the
game starts, so they are nothing to download.

- Where a thing is follows from a seed and the time of the flight alone. How it takes fright follows from the path
  the jet flew: call `Life::step` for every tick. Two flights along one path meet the same life.
- `Life::picture` works out what a camera sees. It takes no new memory, and puffs of dust have a fixed limit.
- Sound takes its time. Creatures and people act when it reaches them; birds also see a jet coming.
- Nothing can be hit. There is no bird strike and there is not to be one: flocks scatter well clear, and a test
  flies through them to make sure. `Life::keep_birds_from` keeps them off runways, approaches and the paths of
  heavy aircraft.
- Traffic drives the lanes between old fields, or with `Life::use_roads` the real roads and railway of a map.
- `Life::add_homes` gives some houses smoke, washing and somebody in the yard.
- A mission calls `Life::ask` for things at places, keeps the number it gets, and finds what happened to them in
  `Life::happenings` after each step: animals startled, people who waved, filmed, or shook a fist.
  `Life::dismiss` sends them home.
- `Life::taxiing` gives jets on the ground, to be added to `Frame::others`.

`guns life all DIRECTORY` draws every scene, `guns life cost -` times the processor, `guns life load DIRECTORY`
times the graphics card with and without, and `guns time --life` does so in flight.

## How fast it is

Launch the macOS app with `--ultra` for a supersampled scene, longer vegetation and street
detail ranges, more contact-shadow samples and higher resolution clouds. This takes precedence
over `--metalfx`. The scene starts at twice the display dimensions, capped at 4096 pixels on
the long edge. Live frame pacing can reduce it. Instruments stay at display resolution.

After building the Mac release, `../apps/apple/scripts/check-mac-quality.sh` verifies
standard and Ultra scene sizes and presents frames on a windowless Metal layer.

For a repeatable offscreen drive, run
`guns drive frames 1920x1080 seward onefps ultra 2 6 woods`.
Use `mac` for the standard setting or replace `woods` with `pass` for the alpine route.
The capture renders 50 steps per simulated second and writes one PNG per second.
Timings include simulation, submission and the GPU wait, excluding file output and readback.

`guns time` flies the jet over the land with no window and prints how long frames take, at the Mac's
settings and the Apple TV's. `--metalfx` adds the Mac's smaller settings enlarged by MetalFX. It reads `assets/` where it was built; give another place with
`--assets` and `--models`. It stops if the jet or its cockpit is missing.

Save a run with `guns time --write before.tsv`. Repeat with the same options and
`--compare before.tsv --write after.tsv`, or compare the saved runs with
`guns time --compare before.tsv --read after.tsv`. Choose fresh filenames. The tool never
overwrites a run. It compares the median time between finished frames for each view,
including each formation with `--panes`. Exit 1 names every view more than 5% slower.
Exit 2 means the runs could not be compared, including software rendering, a change of
graphics card or driver, or different workloads. A repeat at the end checks for heating
and leaves the first measurement intact.

## Enlarging the scene outside this crate

On a Mac use `guns-metalfx`, whose first page shows how. It has never run on one: run `guns metalfx
DIRECTORY` first, which finds out which way MetalFX counts and says so.

For another scaler, with `Quality { upscaler: true, scale, .. }` call `draw_scene`, give what it returns to the scaler
(for MetalFX: depth is reversed, motion is in scene pixels toward the picture before), then call
`finish`. `draw` still works, and stretches the picture plainly. Flames, lamps and glass have the
motion of what is behind them.

## The sound

The game puts one `Heard` on a `Board` for each picture, and `Synth::render` turns it into samples on the
audio thread. It never allocates, locks or waits, takes any number of samples at a time, and gives the same
samples everywhere. In a browser the same numbers go to an `AudioWorklet` that runs `guns-worklet`.

**Judge it against the real thing, never against our own numbers.** The first version met every loudness
target it was given, and a sound-recognition model heard it as static. What it hears now is real: a few
seconds each from public US military and Park Service recordings, in `assets/sound`, played as overlapping
scraps in random order so that no loop is ever heard. `SOURCES.md` there credits every clip, and `cut.py`
makes both. Only works of the US government marked as public domain may be added, and no clip may hold
words that anyone could make out.

| File | What it does |
| --- | --- |
| `bank.rs` | Opens the recordings, and makes a few seconds of one last for ever |
| `cockpit.rs`, `outside.rs` | The F-22 from within and from beside it: recordings blended by how it flies, with what must answer the controls at once made on the spot |
| `helo.rs` | The helicopter from within and from beside it, each scrap of recording laid so that its blade beats fall on the blades of the one being flown; the slap on the way down; and `many`, ninety jets at once |
| `anthem.rs` | A real airman's anthem at a flypast: sung phrase by phrase as the mission says, over loudspeakers, on a radio or from the crowd |
| `away.rs` | Distance: late, lower once past, dull, and cancelled in moving bands by the echo off the ground |
| `ear.rs` | Plugs, headset, helmet and canopy, and the listener's own breath, heart and boots, which grow as the world goes |
| `place.rs`, `room.rs`, `strike.rs` | Rooms, how they ring, and the things that happen in them |
| `radio.rs` | What a set does to a voice. There are no voices yet |

From the game: `app.play(Cue::GatePassed)` for anything heard once; `Cue` lists what there is. A page of the
story calls `app.set_sound_scene(Some(heard))` with a `Place`, a `Wearing`, and whichever of `open` (the
canopy), `apu`, `stopped`, `stir` and `mains` it needs, and `None` to go back to the flight. The far room at
`MassBrief` follows `stir` late, as over a slow link. An engine winds down when `stopped` goes back up.

A recording with blades in it is cut with `"beat"` in `cut.py`, which stretches it so that every blow falls in the
same place, and `Beating` then joins scraps of it on the beat. The slap follows `slap` in `guns-app/src/sound.rs`:
it comes when the air through the disc nearly stops while the helicopter still moves along, which is a descent.
Ninety jets are heard by themselves when enough of `Frame::others` are near with their power up.

No boom is heard aboard or by a camera flying alongside. Tones are few and plain, as in a real headset.

`cargo run --profile quick -p guns-audio --example hear -- FOLDER [PIECE]` writes a standard flight, every cue
and each place to WAV files, and prints loudness, peaks, octave levels and what it costs. It
needs no graphics card and plays nothing. `--heard FILE OUT.wav [outside]` makes the sound of a flight that was
really flown: the test of the slap writes one where `GUNS_HEARD` says.

## Working without a graphics card

`./gpu-env COMMAND` runs a command on a software device. For example:

    cargo build --profile quick -p guns-tools
    ./gpu-env target/quick/guns shot /tmp/out.png 1280x720
    ./gpu-env target/quick/guns sky evening-3000-sun /tmp 960x540

`guns sky` alone lists the named views. `guns sky all DIR` draws them all, `guns sky strip DIR` flies
through a cloud, `guns sky leaving DIR` keeps every frame of coming out of it, and `guns sky cost DIR 3840x2160 0` times whole frames on a real graphics card.

`guns fly DIR` flies the demo that the apps have with `--demo`, and keeps a picture of each part.

Named pictures of aircraft, from `assets/models` or `--models DIR`:

    ./gpu-env target/quick/guns jets chase /tmp/chase.png 1280x720 --detail 0

The scenes are `chase`, `pass`, `below`, `formation`, `far`, `roll`, `flame`, `cockpit-ahead`, `cockpit-left`,
`cockpit-back`, `cockpit-turn`, `vapour` and `engines`. `exhaust`, `edge`, `crowd` and `high` are places where drawing has gone
wrong before. `steady` measures whether a far jet flickers or changes suddenly.

Textures take a quarter of the memory once packed. Run this again whenever a model's PNG files change:

    cargo build --profile quick -p guns-tools --features bake
    target/quick/guns bake MODELS OUT
    ./gpu-env target/quick/guns jets chase /tmp/chase.png 1280x720 --baked OUT

## Aircraft in the renderer

- Load with `renderer.jets.load` and `load_cockpit`. Until then the world is drawn without them. Give
  them packed textures wherever the device has `TEXTURE_COMPRESSION_ASTC`, and the PNG files elsewhere.
- In the cockpit seat, put the camera at `head::motion(jet).eye(jet, renderer.jets.eye(kind))`.
- Displays: draw into one texture laid out as `models::SCREENS` and hand it to
  `jets.show_on_displays` once.
- A pass that draws the ground adds `jets::ground_shadow_wgsl(group)` to its source, binds
  `jets.ground.group`, and multiplies sunlight by `jet_shadow(p)`.
- The pass that reads the finished scene looks it up at `shimmered(ndc)` from `SHIMMER_WGSL`.
