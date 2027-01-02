# Facts in the game, and where they came from

A number, a rule or a procedure that a player could take for true goes here when it goes into the game: what it is, and a link to a public source. If there is none, say **(judgement)** or **(invented)** and why; if there is one but you do not have it, **(link wanted)**. Code that holds the number carries the same label beside it. How people live is in [culture.md](culture.md); map and picture credits are in `core/assets/world/ATTRIBUTION.md`.

Three sources are used so often that they are named once. **V3** is Air Force Manual 11-2F-22A Volume 3, *F-22A Operations Procedures*, 2 July 2026, marked as open to the public; its paragraph follows it. **CS** is the FAA's Chart Supplement for Alaska, 24 December 2026, with its page. **65** is the FAA's controllers' handbook, with its paragraph. We take only how the jet is flown and spoken for: nothing about weapons or tactics is read or used.

## Getting ready

- The flight brief starts at least an hour and a half before take-off, and its first item is a time hack ([V3](https://www.e-publishing.af.mil/) 2.7.4, A2.1). One of its fixed items is complacency.
- Look down both engine intakes for anything that should not be there ([V3](https://www.e-publishing.af.mil/) 3.1). The backup oxygen switch is off before start and before shutdown, or it empties itself (3.4.3).
- Every signal at start comes from the pilot, and the crew chief repeats it when it is safe; nothing that could hurt someone moves until then ([V3](https://www.e-publishing.af.mil/) 3.2.1). Both hands in view whenever people are under the jet (3.3.4).
- About a minute from cold to idle, and it taxies "like an old lady" ([a test pilot's account](https://www.twz.com/f-22-test-pilot-details-the-raptors-incredible-speed)).
- Taxi 150 ft apart staggered or 300 ft in line, 500 ft on ice ([V3](https://www.e-publishing.af.mil/) 3.3.2).
- "Redball", the jet's number and the system: how a pilot calls for a specialist before take-off ([a fighter pilot's glossary](https://www.christianfighterpilot.com/fighterpilotspeak.htm)).

## Runways

- JBER has one open runway, 06/24, of 10,000 by 200 ft. The other is closed and is now numbered 17/35: no scene lands there ([CS](https://www.faa.gov/air_traffic/flight_info/aeronav/digital_products/dafd/) 108 and 109).
- The circuit there is flown at 1,700 ft on the altimeter. The break is to the left on 06 and to the right on 24, always to the north, away from the city ([CS](https://www.faa.gov/air_traffic/flight_info/aeronav/digital_products/dafd/) 108).
- Taking off from 06 by eye, stay at or below 1,200 ft until the far end of the runway ([CS](https://www.faa.gov/air_traffic/flight_info/aeronav/digital_products/dafd/) 109).
- Quiet hours at JBER on weekdays are 9:30 pm to 5 am ([CS](https://www.faa.gov/air_traffic/flight_info/aeronav/digital_products/dafd/) 108).
- Palmer has a runway of 6,006 by 100 ft, numbered 16/34, 249 ft above the sea ([CS](https://www.faa.gov/air_traffic/flight_info/aeronav/digital_products/dafd/) 209).
- The Army's field at Bryant is 5 miles east of the big runway: one runway, 18/36, of 4,088 ft, and helicopters circuit at 1,100 ft on its west side ([CS](https://www.faa.gov/air_traffic/flight_info/aeronav/digital_products/dafd/) 72).

## F-16 flight research

The [NASA simulation survey, F-16 section](https://ntrs.nasa.gov/api/citations/20030013626/downloads/20030013626.pdf#page=44)
describes the clean, gear-up wind-tunnel configuration and the limits of the engine data.
The [AeroBench tables and equations](https://github.com/stanleybak/AeroBenchVVPython/tree/94d44641d56c0881d789208fb8a9deb840a422e3/code/aerobench/lowlevel)
are the numerical reference for the Stevens model. Use its axial, normal and pitch tables,
pitch damping, installed thrust, area of 300 square feet, chord of 11.32 feet, inverse
mass of 0.00157 per slug and reference CG at 35 percent chord. Pitch inertia is 55,814
slug square feet. Use this one transcription throughout, including the idle thrust
of minus 170 pounds force at 10,000 feet and Mach 0.6 where transcriptions differ.

The [controller equilibrium](https://github.com/stanleybak/AeroBenchVVPython/blob/94d44641d56c0881d789208fb8a9deb840a422e3/code/aerobench/lowlevel/low_level_controller.py#L35-L37)
is at 1,000 feet and 502 feet per second. The game solves for pitch, stabilator and
throttle using its own standard atmosphere. Lever travel passes through military power
at 77 percent. The two straight segments meet exactly there. There is no thrust vectoring.

Run `target/quick/guns f16` from core for the trim grid and response histories.
The first pulse raises the trailing edge by one degree for a quarter second. The
second commands full throttle for five seconds then returns to the trim lever position.
The comparison values come from integrating body-axis forward and downward velocity
with fourth-order Runge–Kutta at one millisecond, using the same coefficients. This
checks numerical implementation, not accuracy against flight measurements.

The coupled model uses the same equilibrium with body rates and a quaternion.
The [benchmark angular equations](https://github.com/stanleybak/AeroBenchVVPython/blob/94d44641d56c0881d789208fb8a9deb840a422e3/code/aerobench/lowlevel/subf16_model.py#L57-L80)
use a 30-foot span, engine angular momentum of 160 slug square feet per second
and rounded inverse inertia terms. The game solves the inertia matrix directly
using [the reference inertias](https://github.com/jgoppert/casadi_f16/blob/master/f16.py#L389-L392)
of 9,496, 55,814 and 63,100 slug square feet and a roll-yaw product of 982.
Static rolling and yawing moment tables use absolute sideslip with odd symmetry.
The surface increments use signed sideslip. The model stops at 30 degrees of
sideslip and limits its test inputs to 20 degrees aileron and 30 degrees rudder.
These are surface angles, not pilot control laws.

For commanded positions the [University of Minnesota F-16 simulator manual, actuator models](https://dept.aem.umn.edu/~./faculty/balas/darpa_sec/software/F16Manual.pdf#page=7)
gives a 49.5 ms time constant and maximum rates of 60, 80 and 120 degrees per
second for stabilator, aileron and rudder respectively. The game integrates the
rate-limited and exponential parts of each move separately, including a transition
inside a single tick. The aerodynamic lookup limits still apply. Replaying known
surface positions bypasses this lag. Engine response uses the separate spool model.

The experimental manual flight mode accepts the shared stick, pedal and throttle
inputs. Full back requests nine g without an override. Centred pitch asks for
one g perpendicular to the flight path. Centred roll asks for zero stability-axis
roll rate and leaves the bank in the pilot’s hands. The game estimates surface
authority from its own moment tables and uses the moving actuators above.
Its response gains, 160 degrees per second roll command, minus one g push
and minus six to 23 degree incidence targets are game choices. They are
neither measured limits nor a reconstruction of the aircraft’s control software.
There is no automatic speed hold in this mode.

The engine table stops at Mach 1 and 50,000 feet. Its incidence table spans minus 10 to 45 degrees and the
level solver searches only to 25 degrees. It has no transonic drag correction,
ground contact or production flight control software. The player still
flies the existing fighter. No particular operational F-16 block is claimed.

## Flying

- F-22s never take off or land in formation ([V3](https://www.e-publishing.af.mil/) 3.6.8, 3.26.2). They go one at a time, at least 15 seconds apart, 20 with burner (3.6.4), and join in the air.
- To join, the leader levels off and slows to 300 knots ([V3](https://www.e-publishing.af.mil/) 3.7.2).
- To join in a turn the leader holds 300 knots and 30 degrees of bank. You come about 30 knots faster, about 50 ft below him, on the inside, some 45 degrees off his tail. Within 3,000 ft the most is 50 knots faster from nearly behind him, 30 from the middle and 10 from well out to the side ([T-38C Flying Fundamentals](https://static.e-publishing.af.mil/production/1/aetc/publication/aetcman11-251/aetcman11-251.pdf), AETCMAN 11-251 of 10 September 2024, 6.20). That is a trainer's book, and we fly it in an F-22. How the limit goes between those three is ours. (judgement)
- The leader begins a rejoin with a call or a rock of his wings, and watches the other closely all the way in ([T-38C Flying Fundamentals](https://static.e-publishing.af.mil/production/1/aetc/publication/aetcman11-251/aetcman11-251.pdf), AETCMAN 11-251 of 10 September 2024, 6.20.1). Going past is for the one who joins to decide. In our game for two the leader has to say how fast it looks, which is ours. (judgement)
- Too fast? Go past, early: two lengths behind his tail, about 50 ft below, to the outside, with him in sight, and come back in. The book calls that the right answer and says not to "save" it ([T-38C Flying Fundamentals](https://static.e-publishing.af.mil/production/1/aetc/publication/aetcman11-251/aetcman11-251.pdf), AETCMAN 11-251 of 10 September 2024, 6.21). So the game counts it as well done.
- Going under to his other side is three moves in straight lines: down 20 ft, across no faster than a walk and 20 ft behind his tail, and up. A leader rolls slowly, thirty degrees by the time he has turned thirty ([US Navy primary formation notes](https://www.cnatra.navy.mil/tw4/fitu/assets/docs/syllabus-primary/Form.docx), for a T-34C). Our leader rolls at 4.5 degrees a second.
- How far apart F-22s fly in close and loose formation is not public. Ours: five feet between wing tips close, about 125 ft out in route. "His wing tip just under his canopy" is what lines up on our own model from both. (judgement)
- The air behind a wing rolls whoever flies close beside it away from it, most with the wing tips overlapping by an eighth of a span, and the other way with a quarter. It takes less than 15% of the stick to hold ([NASA, two F/A-18s](https://ntrs.nasa.gov/citations/20030005803)). There the wing man has about a fifth less drag ([NASA](https://ntrs.nasa.gov/citations/20030005804), [and later](https://ntrs.nasa.gov/citations/20080009703)). Ours is worked out from the lift and comes within 3% of a span of those places. The size of the core and how it dies away are chosen. (judgement)
- With help on, the jet turns away by itself when it is about to hit somebody. The US and Sweden flew such a thing on F-16s in 2003: it worked out six seconds ahead the best way out for each aircraft, and flew it at the last moment ([Lockheed Martin](https://news.lockheedmartin.com/2003-07-16-Lockheed-Martin-F-16-Tests-Mid-Air-Collision-Prevention-System)). An F-22 is not known to have it, and when and how hard ours acts is made for play. (invented)
- Whoever loses sight of his leader says "blind" and turns away from where he was. The leader says "visual" and where he is ([V3](https://www.e-publishing.af.mil/) 3.8.6.4).
- On an "ops check" a wingman within 500 lb of the leader's fuel may say "same" ([V3](https://www.e-publishing.af.mil/) 3.13.3.1). Joker is the fuel at which you stop and do the next thing; bingo gets you home with normal reserves (3.19).
- The lowest height with the basic low-level qualification is 500 ft above the ground ([V3](https://www.e-publishing.af.mil/) 3.15.10), at 300 knots or more (3.15.8). When there is too much to do, climb (3.15.11).
- After the jet has pulled itself up to miss the ground, let it finish, call "knock it off", climb, go home and report it: no second pass ([V3](https://www.e-publishing.af.mil/) 7.10).
- In a training fight everybody stays above 5,000 ft over the ground ([V3](https://www.e-publishing.af.mil/) table 3.2) and keeps a bubble of 500 ft round his own aircraft. Nose to nose each gives way to the right, so they pass left to left ([US Navy, training rules](https://navyflightmanuals.tpub.com/P-1230/Acm-Training-Rules-Cont-P-12300036-36.htm), 11 and 12).
- "Fight's on" and "knock it off" are in the F-22 briefing guide ([V3](https://www.e-publishing.af.mil/) table A2.5). "Knock it off" is for any broken training rule or a dangerous situation ([US Navy, training rules](https://navyflightmanuals.tpub.com/P-1230/Acm-Training-Rules-Cont-P-12300036-36.htm), 16).
- Ours in the fight with Halo: a circle six degrees to each side, from within 3,000 ft, for a second, and not nose to nose; whoever held it longest when the time is up; how good he is at each level; and easy flying that turns at up to 6 G and helps with the last few degrees. He flies the same aeroplane by the same limits. (invented)
- Break over the touchdown point, the next jet at least 5 seconds later ([V3](https://www.e-publishing.af.mil/) 3.21). Say "gear down" on base (3.14.3). Wings level by a mile out and 250 ft (3.21.4).
- Touch down in the first 1,500 ft ([V3](https://www.e-publishing.af.mil/) 3.20.1), then move to the side you will turn off, so that the next jet has room (3.20.4). Behind another F-22 leave 3,000 ft at the least and 6,000 for choice, or 9,000 on a still day because of the air behind him (3.20.2). Ours go on downwind until there is a mile.
- The pilot hands the jet back with a code: 1, nothing wrong; 2, something small, and it still flies; 3, not until it is mended ([V3](https://www.e-publishing.af.mil/) 3.29, [glossary](https://www.christianfighterpilot.com/fighterpilotspeak.htm)).
- Rotate at 136 knots and fly at 163 on full dry power: the line-up card printed in [the US Air Force's report](https://www.pacaf.af.mil/Portals/6/180413-PACAF-JB%20Elmendorf-Richardson-Alaska-AIB%20NARRATIVE%20REPORT.pdf?ver=2018-11-15-200849-187) on an F-22 that settled back onto a runway in 2018 (the report notes those sea-level figures were carried into a higher-elevation take-off). Used by the take-off on branch `native-landing`.
- Landing practice begins with 4,000 lb of fuel, between our own two calls to go home at 5,000 and 3,000 lb. A jet with a fight's fuel would come in ten knots faster. (invented)
- The jet is the F-15EX, for both sides. Empty 35,500 lb, 13,550 lb of fuel inside, a wing of 608 sq ft and two F110-GE-129 engines of 17,155 lbf dry and 29,500 lbf with the burner lit each, 9 G and a gun with 500 rounds ([Wikipedia, Boeing F-15EX](https://en.wikipedia.org/wiki/Boeing_F-15EX_Eagle_II)). Length 63.8 ft, span 42.8 ft, height 18.5 ft and 81,000 lb at most ([Boeing](https://www.boeing.com/defense/fighters-and-bombers/f-15ex-eagle)). No tanks or stores are carried.
- It turns 14.6 degrees a second without losing speed, at 10,000 ft with fuel for a fight. Figures quoted in public for the F-15C run from 13.0 to 16.5. How hard it is to roll, pitch and yaw, its drag and its control laws are fitted, and are not the maker's data. (judgement)
- The take-off line-up card two lines up is the F-22's. Ours rotates at 145 knots, which follows from the heavier jet and its wing. (judgement)
- The browser game at `/classic.html` and its recorded flights keep the F-22: fitted to public figures, not to manufacturer's data. Each number in `guns-flight` is labelled. (judgement)
- How late our jet pulls itself up, and how it decides, are made for play. (invented)

## The dogfight

- A run in the dogfight begins with 9,000 lb and the tank is not filled between one opponent and the next. At 3,000 lb whoever is there lets you go, and below 4,500 lb nobody new comes. That is about ten minutes of hard flying. GO HOME puts you three miles from the runway, where the jet lands itself and you may lean on it. Leave it alone and you can fly the whole way. (invented)
- A touch pull uses the first quarter of thumb travel for fine corrections. Beyond that the response increases so that a diagonal drag can still command a hard turn. Moving sideways changes only the roll command. The G the aircraft can deliver still depends on speed and altitude. (judgement)
- The [green projection](hud-optics.md) uses a model of a narrow-band emitter and a reflective combiner. The wavelength, brightness, line spread and field layout are choices for the game. They have not been verified against F-22 avionics. (judgement)
- The [F-16 BMS avionics manual, section on the HUD pitch scale](https://cdn.falcon-bms.com/docs/4.38/TO%201F-16CMAM-34-1-1%20BMS.pdf#page=112) describes the zenith star and the nadir circle. The circle spans 31.4 milliradians with twelve stripes and a 15.7 milliradian extension toward level. The game uses the same reach for its star. Its stroke widths and overlap rules are game choices.
- The [pitch bars and flight path marker](hud-optics.md#reading-the-projected-marks) follow conventions described in the [DCS F-16C guide, items 11 and 13](https://www.digitalcombatsimulator.com/upload/iblock/3dc/5p9ejw7gi488n9zd15csrxxs8os2dflk/DCS_F-16C_Early_Access_Guide_EN.pdf#page=91). An X through the winged circle means its position is limited by the display. The space reserved for the sight and numbers is a game choice.
- The moving circle uses the other aircraft's change of velocity over the last 1/120 second. The sight assumes that acceleration continues until the round arrives. A change of turn can spoil the prediction. (judgement)
- The F-15EX has the same family of gun, an M61A1, and room for 500 rounds; the game loads 480 (judgement). The F-22's gun is an M61A2, a 20 mm with six barrels, carried inside the aircraft, with 480 rounds ([US Air Force, Holloman](https://www.holloman.af.mil/News/Photos/igphoto/2000165167/)). The old game took it from the same page.
- It fires about a hundred rounds a second, and they leave at about 1,030 m/s. Both are rounded public figures, as the old game had them: sure to a few per cent, and nothing here says which ammunition or how the gun is harmonised. (judgement)
- A gun tap completed between pictures requests one flight step of fire. A hold keeps the gun's rate. The sound starts on the first round and repeats every six rounds. The sight keeps the final count for one second after the last round and leaves the warning up below 60 rounds. These are feedback choices for the game. (judgement)
- A round is followed for two seconds. It is a strike if its way passes within 7 m of the middle of the other aircraft, or within 12 m when it comes from no further than 650 m and no more than 30 degrees round from straight behind. Ours, from the old game: a fighter is 13 m across and 19 m long, and the rest of it stands for the gun's own spread and for whoever aims. (judgement)
- Nothing goes through an aircraft between two steps: each step of 1/120 s is swept. (invented)
- Four rounds bring an aircraft down, and each in the nose counts for two. One in an engine halves it and the next puts it out; one on a wing or a tailplane makes it roll to that side a little, and every hole adds drag. Ours. (invented)
- With the gun line within 2.5 degrees of where the rounds would meet him (3 on a remote and a phone), each round is turned 90 per cent of the remaining way (92). It never turns the aircraft. Out to 900 m the sight says a burst strikes when the gun line is anywhere inside that cone; further, only when the gun line itself is on him. Ours, so that whoever has the sight nearly on him hits; 900 m is the old game's own range for the gun. (invented)
- With the engine at full power and a full pull held upside down, 9 G lasts, and the pilot is out after about 6 seconds and himself again after 15: see body.rs. On a pad and with keys, with help off, that was always so; in a dogfight and in the open air it is so on a remote too, where every press of the ring's near side is the whole of a pull. A pull that is let go before the sight closes in costs nothing, and the limit can be switched off in the settings. (invented)
- The gun has 480 rounds, which is not quite five seconds of fire, and it is filled again for each new opponent. He keeps 5,000 ft over the ground and may go where he likes; he can see 110 degrees from his nose for the first six fights, 130 for the next three and 160 thereafter, like the scripted expert. He supposes that somebody he has lost for 9 to 16 seconds is behind him. Ours. (invented)
- The opening opponent waits 13 seconds after losing sight of the player, then flies straight for six seconds. If he still cannot see the player, he resumes his original turn at 80 degrees of bank for 12 seconds. He repeats the straight leg and the turn until he finds the player. A sighting, a predicted close pass or the ground interrupts the search. These are gameplay choices. (judgement)
- The last three pilots before the aces follow the moving sight inside 2,500 m for the opening 20 seconds. After that they return to pursuit outside gun range. With room below, the last roller asks for 120 degrees of bank on the way into the pass. These are choices for the game's difficulty. (invented)
- Nose to nose each gives way to the right and they pass left to left, about 400 m apart: see Flying above. The other one begins 1,800 m ahead and the fight is on at the pass. He keeps 5,000 ft over the ground; the player may go where he likes. (invented)
- Both jets enter the standard fight at 420 KCAS. Both maps use the camera exercise height of 3,600 metres above sea level, raised if needed to clear the starting ground by 2,500 metres. The opponent uses full power on the way in, eases back in wide turns and slows in trail to avoid passing a slower aircraft. The four skill levels request up to 6.5, 7.25, 8.25 and 9 G, subject to the flight controller and available lift. (invented)
- In the clear dogfight view the renderer can enlarge a distant fighter by up to 1.85 times about the point tracked by the sight. The effect falls away with apparent size and ends by 400 metres. The range, flight path and hit tests use the original aircraft. The scale and daytime glint are visual aids chosen in opening pass replays. (judgement)
- On the moving speed scale the arrow points to the speed six seconds ahead at the present rate of change, up to the edge of the scale. The interval comes from the [G1000 Pilot’s Guide for the Diamond DA40, section 2.4](https://static.garmin.com/pumac/G1000%3ADiamond_PilotsGuide.pdf#page=37). In the game the arrow beside the number shows direction and strength. On the padlock strip it shows direction alone. A 0.3 second filter and a threshold of one knot per second keep the arrow quiet in level flight. (judgement)
- On the touch lever in a dogfight, the top is full burner, halfway is maximum dry power and a quarter of the way up is idle. The bottom extends the speed brake. The spacing lets a thumb select idle without braking. (invented)
- His sight takes the player's turn into account while a round is out, and his aim is off by 0.7, 0.5, 0.35 and 0.25 degrees at the four levels, drifting slowly. He believes he is on when his nose is within 3, 1.8, 1.0 and 0.6 degrees of where he thinks a round would meet, has to hold it for 0.6, 0.4, 0.25 and 0.15 s first, and fires bursts of half a second to two, with a pause between. Ours: at 800 m a fighter is half a degree wide, so the first level misses about half of what it fires from there and the last misses little. (invented)

## Radio

- Who you are calling, who you are, where, what you want ([AIM](https://www.faa.gov/air_traffic/publications/atpubs/aim_html/chap4_section_2.html) 4-2-3).
- A military callsign is a word of 3 to 6 letters and a number, and a controller may not shorten it ([65](https://www.faa.gov/air_traffic/publications/atpubs/atc_html/chap2_section_4.html) 2-4-9, 2-4-20).
- At an Air Force field the tower gives the runway, then the wind, then the clearance ([65](https://www.faa.gov/air_traffic/publications/atpubs/atc_html/chap3_section_9.html) 3-9-10).
- For the overhead the tower says "report initial" ([65](https://www.faa.gov/air_traffic/publications/atpubs/atc_html/chap3_section_10.html) 3-10-12). A military tower says "check wheels down" unless you already have.
- In a radar talk-down the controller speaks at least every five seconds and tells you not to answer ([65](https://www.faa.gov/air_traffic/publications/atpubs/atc_html/chap5_section_12.html) 5-12). JBER publishes one, down to 200 ft and half a mile.
- What the controller on the radar aircraft says at check-in, and what the tanker's boom operator says beyond the distances. (judgement)

## The radar aircraft

- A crew of twenty or so. The dish goes round once in ten seconds, so what the screen shows is up to ten seconds old ([Business Insider](https://www.yahoo.com/news/articles/inside-natos-eyes-sky-watching-110701608.html)).
- In an exercise it takes off ahead of the fighters, checks them into the holding area, and receives them back after the fight. Reported by a photography magazine that interviewed two of its pilots in 2015 ([Aviation Photo Digest](https://aviationphotodigest.com/red-flag-alaska-15-3/)).
- After it leaves, its ground crew line up and walk the empty parking space, looking for dropped things ([DVIDS](https://www.dvidshub.net/news/61360/crew-chiefs-specialists-keep-aging-awacs-air)).

## The trainer

- Ours flies like the small twin-jet trainer that Western air forces have used since the 1960s. How it rolls and yaws, its weights and its ceilings are from a NASA report of 1969, *Aircraft Stability and Control Data* ([CR-96008](https://jsbsim.sourceforge.net/NASA_CR-96008.pdf)), and how it pitches from the same report's pages on the fighter with the same wing. Thrust and drag are from a Test Pilot School textbook of 1991 ([USAF Test Pilot School](https://eaa.org/-/media/Files/EAA/EducationResources/SportAviation/ADA320211.ashx)).
- Final approach is 155 knots with 1,000 lb of fuel and one knot more for each further 100 lb. The nose comes up at about 145 knots on the take-off and it flies at about 165. From the Air Force's *T-38C Flying Fundamentals* (2008 edition, superseded by [AETCMAN 11-251](https://static.e-publishing.af.mil/production/1/aetc/publication/aetcman11-251/aetcman11-251.pdf), 10 September 2024).
- A gauge shows how near the wing is to its limit: 0.6 on the approach, a clear jump in the shaking at 0.8, the stall at 1.0. Held right back on the stick it does not drop its nose. It rocks, and sinks: at about 6,000 ft a minute with wheels and flaps down, and clean at 10,000 or more. From the same manual, and [its edition of 2024](https://static.e-publishing.af.mil/production/1/aetc/publication/aetcman11-251/aetcman11-251.pdf) (5.6 and 5.9).
- Close beside each other two of them leave three feet between the wing tips, and the wingman looks down the front edge of the leader's wing. How far back that puts him was measured on our own model. From [the same manual](https://static.e-publishing.af.mil/production/1/aetc/publication/aetcman11-251/aetcman11-251.pdf) (6.12).
- The instructor in the back takes it before it hits the ground or the leader. When he does is ours. (invented)
- How hard the stick has to be pulled, and how fast the tail moves, are guesses. (judgement)

## Departing in trail

- Twenty seconds apart on the runway, then full power to 350 knots and hold it, and no more than 30 degrees of bank: [V3](https://static.e-publishing.af.mil/production/1/af_a3/publication/afman11-2f-22av3/afman11-2f-22av3.pdf) 3.6.4 and 4.3.4.
- With no contact on the leader, he says when he turns and the one behind delays his turn to keep his distance: [V3](https://static.e-publishing.af.mil/production/1/af_a3/publication/afman11-2f-22av3/afman11-2f-22av3.pdf) 4.3.2.1. He waits as many seconds as he waited on the runway: [AETC Manual 11-248](https://static.e-publishing.af.mil/production/1/aetc/publication/aetcman11-248/aetcman11-248.pdf), 9.32.3.3.7.
- 1.5 to 2.5 miles apart, never less than 9,000 feet, and 1,000 feet apart in height until one can see the other or has him on his sensors. Each calls height and heading every 5,000 feet; once "tied", nobody speaks: [V3](https://static.e-publishing.af.mil/production/1/af_a3/publication/afman11-2f-22av3/afman11-2f-22av3.pdf) 4.3.1 to 4.3.3.
- No manual that we have says what to do when the one behind has come out in front. In ours he says what height he stops at, as the rule asks for any change, his leader stops at another, and nobody has words for the rest. (judgement)
- The first turn at two and a half miles, the heights of the cloud, and that his sensors find his leader only once both have turned are ours. (invented)

## Flight school

- The loop is the Air Force's, for the T-38: 500 knots, full power without the burner, 4.5 to 5 G in a straight pull, then just into the light shake, no slower than 150 knots over the top, wings level as the nose comes down through the horizon, 4 to 5 G again at the bottom, and level where it began. It uses 8,000 to 10,000 feet and costs about 500 feet of height or speed. AETC Manual 11-251, [*T-38C Flying Fundamentals*](https://static.e-publishing.af.mil/production/1/aetc/publication/aetcman11-251/aetcman11-251.pdf), 10 September 2024, 5.33 and 5.37. The edition of 2004 has nearly the same numbers, 4.33 and 4.37 ([copy](https://www.vitaf.it/AMVI_Sito/Resource/Manuals/AFMAN11-250V1.pdf)).
- Aerobatics stay 5,000 feet above the ground: [AFMAN 11-2T-38 volume 3](https://static.e-publishing.af.mil/production/1/af_a3/publication/afman11-2t-38v3/afman11-2t-38v3.pdf), 3.10.2.
- The aircraft changes hands in set words, said back each time: "I have the aircraft." "You have the aircraft." [The same volume](https://static.e-publishing.af.mil/production/1/af_a3/publication/afman11-2t-38v3/afman11-2t-38v3.pdf), 3.14.
- None of these manuals says how far off a number is too far, so the sheet gives no grade. It marks a line only where one of them sets a limit and it was broken. (judgement)
- When she takes the aircraft for leaning over or for stopping, how far and how long are ours. (invented)
- Laps of the runway: pull up at no less than 240 knots, never under 200 going round, 220 on the way back, 1.1 to 1.3 miles from the runway, wheels down before the last turn, and wings level 1 to 1.3 miles out. From the Air Force's [*T-38C Flying Fundamentals*](https://static.e-publishing.af.mil/production/1/aetc/publication/aetcman11-251/aetcman11-251.pdf), AETC Manual 11-251 of 10 September 2024, 4.5.
- More than 45 degrees of bank in the last turn means going around. That is written for a slower trainer, [AETC Manual 11-248](https://static.e-publishing.af.mil/production/1/aetc/publication/aetcman11-248/aetcman11-248.pdf), 5.8.3.7; the T-38's own manual lists it only as a cause of trouble. Sinking at 4,000 ft a minute is worse than that, and there he levels the wings and forgets the runway: [11-251](https://static.e-publishing.af.mil/production/1/aetc/publication/aetcman11-251/aetcman11-251.pdf), 4.16.1.3.
- Touch down 150 to 1,000 feet past the end: [AFMAN 11-2T-38 volume 3](https://static.e-publishing.af.mil/production/1/af_a3/publication/afman11-2t-38v3/afman11-2t-38v3.pdf), 3.24.1. The flying manual allows 1,500.
- Pulling up is for the far end of the runway, unless local procedures or the tower say otherwise: the same volume, 3.28. In ours a local procedure lets him do it as soon as he is fast enough, and nobody speaks of it. (invented)
- "Left closed traffic approved", "check wheels down" and "cleared touch-and-go" are the controllers' own words, from FAA Order 7110.65. "Going around" is the pilot's own phrase in the international book, ICAO Doc 4444, 16th edition, 12.3.4.18 ([a copy](https://www.bazl.admin.ch/dam/it/sd-web/jMIWMg9YgaoW/icao_doc_4444_airtrafficmanagement.pdf)). In the last turn the manual asks for a call that the wheels are down and gives no words, so those are ours. (invented)
- The straight part of the way back goes by eight times faster, and the screen says so. How long a lap really takes in ours is about two and a half minutes. (judgement)

## Other people in the sky

- Anchorage International handles about 520 itinerant IFR movements a day (523 in 2022/2023, mostly airliners and air taxis, plus 206 VFR), counting take-offs and landings; Lake Hood beside it handles about 200 VFR aircraft on an average day (197) and Merrill about 230 (202 VFR, 12 IFR, and 17 helicopter), from the FAA's Anchorage Terminal Area Airspace and Procedures Study ([ATAAPS Appendix H, draft of November 2025](https://www.faa.gov/air_traffic/community_engagement/ataaps/ATAAPS_Appendix_H_Flight_Schedule_Report.pdf), tables 5 to 7). Lake Hood peaks in August at 9,616 movements (~310 a day, [Alaska DOT&PF / AEDC report](https://dot.alaska.gov/aias/assets/AEDC-Lake-Hood-Seaplane-Base-Impacts-Report.pdf)). Ours has a big one on the way down every three minutes and thirty others about at once. (judgement)
- They come down to runway 7R at three degrees over the inlet and leave from 33 over the water. Which runway is in use changes with the wind; here it is always these. (judgement)
- Heights are from the FAA's [Chart Supplement for Alaska](https://www.faa.gov/air_traffic/flight_info/aeronav/digital_products/dafd/): 673 feet round Lake Hood, 900 or below going out along Tudor Road and 1,500 coming in, 600 or below across the water to the north, 3,500 going north along the highway and 2,500 coming back.
- Nobody publishes who flies up the Knik or how high. Ours are a Cub that looks at the river, one that lands on a gravel bar, and a tour helicopter that stops at the ice. (invented)
- Meeting head on, each aircraft turns to its right, and the one being overtaken has the right of way: 14 CFR 91.113 ([text](https://www.law.cornell.edu/cfr/text/14/91.113)). Ours see the player early and do all of the giving way, and none of them speaks. (judgement)
- A small one at Merrill or Palmer goes round over the runway while the player is near, and nobody leaves Anchorage to the north while a jet is low by Elmendorf. (invented)
- There are no names, colours or tail numbers of real companies on any of them. (judgement)

## Helicopters

- Lift only when both sides have been called: "Clear up left." "Clear up right." Anyone aboard may say "go around", and that ends it ([DVIDS](https://www.dvidshub.net/news/72379/clear-up-left-clear-up-right-corsair-door-gunners-crew-chiefs-take-off-rockies)).
- The operator in the door talks almost without stopping, counts each movement down, and ends it: "Forward three, two, one. Stop forward." Silence means something is wrong. From a public hoist manual of 2019 ([Orange County Sheriff](https://www.ocsheriff.gov/sites/ocsd/files/2021-02/ASB%20Search%20and%20Rescue%20Training%20Manual%202019-12-19.pdf), page 44).
- In the hoist for two, what is said, by whom and in which order is out of a sheriff's manual of 2019: the count in feet that ends in "stop your forward", the stop within ten feet of lifting off, "You have the load. How's your power?", "Power is good", the second signal before going on, and stopping the winch and pushing the cable against a swing, which can do damage past ten degrees ([Orange County Sheriff](https://www.ocsheriff.gov/sites/ocsd/files/2021-02/ASB%20Search%20and%20Rescue%20Training%20Manual%202019-12-19.pdf), pages 43 to 49 and 62). The Air Force's own manual says to hover as low as does the job (AFMAN 11-2HH-60G volume 3, 6.12.5) and leaves the words to books that are not public. "At the door" and "the load is swinging" are ours, because our helicopter has no skids.
- It counts what is really left, in feet, but the operator says stop before he is there, because the aircraft takes time. How much before is ours. (judgement)
- The running commentary has a name in Australia, patter, and a list of what it must include ([ACT Rural Fire Service](https://esa.act.gov.au/sites/default/files/2024-07/ACTRFS-Helicopter-Winching-Standards_Modified.pdf)).
- Ours flies like a medium twin of the Army's and Navy's kind. Size, weight, blades and control travel are from a NASA report of 1981, *UH-60A Black Hawk Engineering Simulation Program*, [CR-166309](https://ntrs.nasa.gov/citations/19840020737), and its power in level flight is set against a paper of 2004 in the *Journal of the American Helicopter Society*, 49(3) ([NASA copy](https://rotorcraft.arc.nasa.gov/Publications/files/Yeo_JAHS2004.pdf)). Ours comes within about 8% of the measured power, tops out near 160 knots, and with both engines out glides best at 110 and comes down slowest at about 65. (judgement)
- Its rate damping is limited to 10% of each control's travel, as in the Black Hawk's stability augmentation system (NASA CR-166309), and holds no attitude, height, heading or place. Its low-altitude rough air follows the MIL-F-8785C Dryden low-altitude scales from the wind at 20 ft, averaged over the rotor disc, with wake roughness behind trees and buildings and recirculation near walls tuned by feel. (judgement)
- It floats for nine seconds on a lake before it fills. The real one has no floats and goes over in moments. (invented)
- In our winch the operator finishes one direction before she begins the next, and says "stop" to every one, as the manual asks. How near is near enough, how long she waits, and that a third try gets more help are ours. (invented)
- A hovering helicopter blows loose snow into a cloud that hides the ground, and snow going past can look like the aircraft sliding. The pilot picks something fixed to look at. How high ours begins, how thick it gets and that it thins as the snow blows away are guesses. (judgement)
- The ship's circle, its speed and how far it moves in a sea are ours. (judgement)
- On a moving deck: a green light means land or take off. Look at the middle of the ship, which moves least, and land at the top of the swell, never as it is coming up. After that, chocks and chains before anything else. From [Joint Pub 3-04.1](https://www.bits.de/NRANEU/others/jp-doctrine/jp3_04_1%2897%29.pdf) (10 December 1997), old enough to be used for shape only.
- Landing in loose snow: crews keep moving so that their own snow stays behind them, and slow down only as they reach the ground. One flight of the Alaska Army Guard with a reporter aboard went into six clearings ([Alaska's News Source](https://www.alaskasnewssource.com/2024/02/08/black-hawk-training-operations-with-alaska-army-natl-guard/?outputType=amp)).
- Before a landing away from an airfield it is looked at from no lower than 150 feet and no slower than 50 knots. Turning in is at 300 feet and 80 knots, and there has to be power for a high hover and 5 percent more. From [Air Force Manual 11-2HH-60G, volume 3](https://static.e-publishing.af.mil/production/1/af_a3/publication/afman11-2hh-60gv3/afman11-2hh-60gv3.pdf), 24 August 2023, 4.12, 4.13 and 4.17.
- The crew chief in the back reports the cloud as it forms at the tail and comes forward, here of dust ([Army](https://www.army.mil/article/20869/aviators_master_dust_landings_before_heading_to_iraq)). No published source gives the words, so ours are ours. (invented)
- How fast the helicopter must go to keep ahead of its snow is not published. In the game it stays behind the tail above about 20 knots, is at the cabin door at 10, and is past the pilot within a few seconds below 5. (invented)
- The way down in the game begins at 200 feet and 60 knots, comes down about one metre in six, and touches at about 5 to 10 knots. It is taken round after three seconds without the ground, or when it is too fast to stop before the trees. (invented)
- The way up is height first and then forward, and nobody is thought less of for going round. Transport Canada's civil snow leaflet (TP 2228E-35) could not be opened directly, so the climb-out profile is ours, matching the vertical-departure option noted for confined areas and snow whiteout in the [FAA Helicopter Flying Handbook, chapter 10](https://www.faa.gov/sites/faa.gov/files/regulations_policies/handbooks_manuals/aviation/helicopter_flying_handbook/hfh_ch10.pdf). (judgement)
- Coming down without engines is practised with the engines running: the lever goes down and they have nothing to do. Switching one off in flight for it is forbidden. At 150 feet the wings must be level, the speed 80 knots or more, the rotor's speed right and the nose toward the spot, or the power goes back on. It ends no lower than 15 feet and no faster than 30 knots. A start straight ahead is from 500 feet or higher, and one with more than a quarter turn from 800. From [Air Force Manual 11-2HH-60G, volume 3](https://static.e-publishing.af.mil/production/1/af_a3/publication/afman11-2hh-60gv3/afman11-2hh-60gv3.pdf), 24 August 2023, 4.16 and 4.19.
- The air coming up through the rotor keeps it turning, and a flare speeds it up ([FAA Helicopter Flying Handbook](https://www.faa.gov/regulations_policies/handbooks_manuals/aviation/helicopter_flying_handbook), chapter 11).
- In our flight model the flare winds the rotor from 102 to about 115 percent, and it is about half way back when the lever has to come up. That was found by trying it, not from a book. (judgement)
- The rotor's note goes three times as far up and down as a real one would, so that anybody can hear it. (invented)
- The gauge's green band, 95 to 105 percent, and all that the instructor says are ours. (invented)

### Rescue helicopter cockpit layout

- The medium twin-turbine rescue helicopter seats two pilots side by side (pilot on the right, co-pilot on the left) inside a 2.36 m (7 ft 9 in) wide fuselage with hinged cockpit doors, twin flat-pane windscreens with wipers, lower chin windows, overhead greenhouse windows, a central radio/avionics pedestal, an overhead switch and twin engine power-control-lever console, and a modern digital instrument panel with four multifunction displays, standby flight instruments and glare-shield master warning/caution panels ([NASA CR-166309](https://ntrs.nasa.gov/citations/19840020737); [UH-60M overview](https://www.lockheedmartin.com/en-us/products/sikorsky-black-hawk-helicopter.html)).
- Pilot eye (right seat) sits at `(0.61, 0.2235, 3.20)` m in body axes (matching `loc_eye` in `heron_lod0.glb` and `guns-app/src/helo_view.rs`), with the co-pilot eye mirrored at `(-0.61, 0.2235, 3.20)` m (1.22 m lateral seat spacing). (judgement)
- Inner width between side door sills is 2.18 m (±1.09 m from the aircraft centreline); cockpit floorboards sit 1.06 m below the eye with anti-torque pedals 0.68 to 0.78 m ahead, side sills and centre console sit at thigh height (0.56 to 0.62 m below the eye), and the overhead console lower face sits 0.17 to 0.26 m above the eye. (judgement)
- Distance from pilot eye to the main instrument panel face is 0.62 m at the display centreline, tilted back 8°; the glare shield lip sits 0.255 m below and 0.56 to 0.72 m ahead of the eye, sloping smoothly into the nose ahead of the windscreen so the pilot gets 22° to 25° of unobstructed downward view over the nose from the neutral seat (over 30° when leaning forward for hoist or snow landings) with no nose cowling plate intruding across the windscreen. (judgement)
- Four multifunction displays (two per pilot, 0.175 × 0.145 m active screen with 20 bezel soft keys each) plus a central standby row (standby attitude ball, airspeed, altimeter, radar altimeter, HSI compass, torque and rotor needles) show live simulated attitude, calibrated airspeed, radar/baro altitude, vertical speed, heading, torque, rotor RPM and local Alaska shoreline; overhead switches, radio frequencies and caution legends are game artwork rather than operational avionics software. (judgement)

## Talking with hands

- The signs, that many of them are a sign and then a nod on which both act, that fingers upright are one to five and on their side six to nine, that a fist is nought, and that a hand goes down out of sight between two figures: from the Air Force's pamphlet of cockpit signals, AFPAM 11-205 of 9 August 2018, open to the public ([AFPAM 11-205](https://www.e-publishing.af.mil/)).
- "Wheels down" and "I must land now" are the same fist, and the pamphlet itself warns of it ([AFPAM 11-205](https://www.e-publishing.af.mil/)).
- The one with no radio stays about 500 feet off until the other rocks his wings, flies on his wing, comes up level on the way down, and lands when the leader clears him off with a sign and goes round: from the Air Force's manuals for the T-38, AETCMAN 11-251 of 10 September 2024 and AFMAN 11-2T-38 volume 3 ([both](https://www.e-publishing.af.mil/)).
- Our circle, our speeds, the height at which the leader lets go, and what a trainer does on its belly. (invented)
- How fast is "pumped fast", the choice of four answers, that the one who signs makes up his own fuel and his own runway, and the sign for "you are cleared off". (invented)
## The lever

- With coaching on, UNLOAD appears in the heading space while the modelled loss of colour exceeds one quarter of its scale and the pilot is still pulling above the model's sustained 5.4 G. The stick retains its full travel. BLACKOUT shows the whole seconds remaining until the controls return, rounded up from the simulation clock. Sight takes longer to clear. Automatic ground recovery has priority. These are gameplay aids. The timing comes from body.rs and the warning point from paired game replays. (judgement)
- In the dogfight an amber X and PULL UP replace the heading. The [Falcon BMS avionics manual, page 120](https://cdn.falcon-bms.com/docs/4.38/TO%201F-16CMAM-34-1-1%20BMS.pdf#page=120) describes a flashing break X and a spoken warning in that simulator. We use a steady X with the action in writing. AUTO GCAS means that the game has taken the stick. Height above the land replaces range, including on the padlock strip. These are choices for the game. (judgement)
- Ten times a second the game predicts what would happen if the pilot waited another 1.2 seconds to start the pull. It checks the current stick and the available escapes over the actual land. In a dogfight, if recovery starts above 240 m/s with more than 120 m/s of descent, it holds the pull until the flight path at least levels out. During such a dive the warning clears after seven consecutive safe forecasts. The override still takes precedence. The thresholds come from replaying fast dives in the game. (judgement)
- While tracking another jet, hold the same lock control to check the forward sight. Release to track again. The [Falcon manual, Glance Forward](https://falcon.blu3wolf.com/Docs/AF%20manual.pdf#page=450) describes the glance. Here a tap to release and a hold to check ahead share a button. A hold begins at 0.28 seconds. The remote keeps hold to slow down. (judgement)
- All the way back on the lever still applies the brakes. The notch just short of it is idle. In a dogfight, hold B, the left bumper on a two-handed pad or BRAKE on glass to ask for drag at the selected power. That separate control only operates in flight. A player can close the gap to a slower aircraft without having to set the lever again. (invented)
- In a dogfight the thumb reaches full roll 72 points to either side and full pitch 72 points up or down. In the browser these distances are in CSS pixels. Each axis moves its own centre when the thumb goes past a stop. Looking round still uses a circle. (judgement)
- In a dogfight a held key takes 200 ms to pull all the way back and 380 ms to reach full roll. Release centres the command at once. The outer half of the travel returns over at most 100 ms, so a quick second press in the same direction can resume a hard turn. Short aiming taps and changes of direction start from centre. (judgement)
- In a dogfight the three keys 1, 2 and 3 select idle, maximum dry power and full burner. The right hand can use 8, 9 and 0. A tap moves the lever at once. The engines take time to follow. (invented)
- In cruise the F-22 raises the ailerons, lowers the flaperons and turns the rudders out to slow down. See the [Edwards flight test paper, Envelope Expansion Testing](https://man.fas.org/dod-101/sys/ac/docs/f-22-emd-paper.htm). The picture uses the model's hinge limits and leaves room for roll and yaw. With the wheels down only the rudders move for braking. The amount of travel is a visual approximation. (judgement)

## Backing a C-17

- From its operating manual, Air Force Manual 11-2C-17 Volume 3 of 19 August 2024, open to the public: a loadmaster on the ramp talks without a break, about turns, about the distance left and about where to stop; "stop" is obeyed at once, whatever was said before; if they cannot hear each other the pilot stops; and backwards nothing comes within 25 ft of anything ([AFMAN 11-2C-17V3](https://www.e-publishing.af.mil/) 5.12). It gives no script.
- "Number one", "more turn", "less turn", the count from five to "stop", and a walking pace of 3 to 4 knots are not in any open official Air Force manual ([AFMAN 11-2C-17V3](https://www.e-publishing.af.mil/) 5.12 leaves the wording to the crew brief); they come only from secondary extracts of loadmaster cards and our own choice. (judgement)
- "Clear to back", "backing", "straight back" and the ways of saying that a wing is good. (invented)
- 174 ft long and 169 ft 10 in across: [the Air Force's fact sheet](https://www.af.mil/About-Us/Fact-Sheets/Display/Article/1529726/c-17-globemaster-iii/).
- Four seconds of silence before it stops, how hard it pushes and brakes, how much it rocks, where the wheels stand, and that a hard stop can put the ramp on the ground. (judgement)
- The cones, the numbers of the spots, who is parked there, and that people change places after each go. (invented)
- A light cart left since last time: another kind of transport (a French A400M), backing out of a spot at Darwin in Australia that its crew had used for weeks, hit a mobile light unit that somebody had put there meanwhile ([BEA-É safety report A-2024-15-I](https://www.defense.gouv.fr/bea-e/rapports-denquete/rapports-denquete-securite-2024/rapport-denquete-securite-2024-15-i); [Simple Flying summary](https://simpleflying.com/why-c-17-globemaster-taxi-backward-no-tow-truck/)).

## Driving, and towing a jet

- An aircraft that is moved is kept 25 feet from everything, or 10 with people watching the wing tips, and its tail swings wider than its wings in a turn: Air Force manual AFMAN 11-218, 3.7 ([AFMAN 11-218](https://www.e-publishing.af.mil/)).
- It is towed no faster than those who walk with it, anybody on the team may say stop, its own brakes are only for an emergency, and chocks are in before the bar comes off: FAA AC 00-65, section 8 ([AC 00-65](https://www.faa.gov/regulations_policies/advisory_circulars/)).
- Five miles an hour when towing an aircraft (or close beside one) and fifteen for general vehicles on the ramp: [DAFI 13-213](https://static.e-publishing.af.mil/production/1/af_a3/publication/dafi13-213/dafi13-213.pdf), *Airfield Driving* (local base supplements may set stricter limits).
- How far the F-22's nose wheel may be turned is not public. Ours is 60 degrees. (invented)
- Where the jets, the cart and the line are, how hard the bar bangs, being put back a little after a touch, and that the one with the most room is left to himself. (invented)
- What the tug and the truck weigh and how they slide is ours. No truck is as kind as this one when its back steps out. (invented)
- The pickup truck's physical sound engine models a naturally aspirated 5.3-litre (5,328 cc) 90-degree cross-plane pushrod V8 class: 96.01 mm bore, 92.00 mm stroke, 154.9 mm connecting rod, 9.5:1 compression ratio, firing order 1-8-7-2-6-5-4-3 (90-degree crankshaft spacing across 720 degrees, giving uneven 90/180/270/180-degree firing gaps on each bank), warm idle 690 rpm, and 5,600 rpm redline (the truck's five-speed gearbox in `motor.rs` tops out at 4,680 rpm). Published class dimensions and cross-plane V8 firing-order acoustics ([cross-plane V8 firing order](https://en.wikipedia.org/wiki/Firing_order), [cross-plane crankshaft](https://en.wikipedia.org/wiki/Crossplane)); no real make is named in the game. Camshaft timing, primary header lengths (0.43 to 0.55 m), asymmetric downpipes (1.05 and 1.38 m), chambered muffler geometry, and wall damping are chosen for sound rather than measured from a specific exhaust system. (judgement)
- The roads out of the gate and through Anchorage are where they are, from OpenStreetMap ([copyright](https://www.openstreetmap.org/copyright)). Other traffic brakes and hoots, and nobody is ever hurt. (invented)
- Neighbourhood street signs follow the Alaska Traffic Manual / MUTCD conventions (30-inch red octagonal STOP signs, white 25 mph residential and 35 mph collector speed limit signs, yellow diamond pedestrian warnings, and 2.15 m bottom mounting height for snowbank clearance) ([Alaska Traffic Manual](https://dot.alaska.gov/stwddes/dcstraffic/atm.shtml)). The 16 cm vertical concrete kerbs, 1.25 m jointed sidewalks, continental crosswalks, ~44–52 m streetlight spacing, red fire hydrants with Alaskan orange-and-white snow-marker whips, creosote wooden utility poles, mailboxes, transit shelters, kerbside vehicles, and house/block facade details across Government Hill, Mountain View, Downtown, and Fairview are placed procedurally with no real shop names or brands. (judgement)
- The gate, where it stands, the hut, the guard and the card shown there are made up. Nothing about them is how a real one is run, and it stands where the length of the drive wanted it, without a look at where any real one is. (invented)
- A walk is 1.7 m/s and a run 5.2: brisk for both. (judgement)

## The Seward Highway and free driving

- Free Drive map distances are straight lines from the car to the in-game start, park, berth or landmark, rounded to a tenth of a mile. The road can be longer. Stage times are the player's own recorded ticks at 120 Hz. Sign spacing and the positions of two cars shown side by side are for legibility (judgement).
- The Alaska fine terrain grid covers 122.88 km a side (`NEAR_HALF = 61,440 m`, 4,096 × 4,096 at 30 m spacing, centred on 61.31° N, 149.15° W) with a coarse 480 m horizon ring out to `FAR_HALF = 245,760 m` ([OpenStreetMap](https://www.openstreetmap.org/copyright) road graph in `alaska.gwr`, USGS elevation in `alaska.gwp`).
- Checked directly against `alaska.gwr` ([OpenStreetMap](https://www.openstreetmap.org/copyright)) and `alaska.gwp`: the Seward Highway (AK-1) is continuously drivable with zero steps over 5 cm and zero grades over 12% from Downtown Anchorage (0 km) past Potter Marsh (21.8 km), McHugh Creek (25.9 km), Beluga Point (28.4 km), Indian (39.4 km), Bird Creek (44.4 km), Bird Point (48.2 km), Girdwood Junction (60.8 km, plus 4.9 km up the Alyeska Highway spur into Girdwood town), Twenty Mile Flats (70.9 km), Portage Junction (78.8 km, plus 8.1 km along Portage Glacier Road to Portage Lake), and south up Turnagain Pass to the southern fine-map boundary at `north = -61,285 m` (98.4 km / 61.2 miles from Downtown Anchorage).
- Hope Junction and Hope lie inside the southern edge of the map but the Seward Highway dips just south of `-61,440 m` before reaching Hope Junction, so Hope is not joined by road inside `alaska.gwr`; the Anton Anderson Memorial Tunnel to Whittier is flagged as a tunnel and excluded from driving. Real Seward (60.10° N, 149.44° W) lies roughly 134 km south of the map centre (~73 km beyond `NEAR_HALF`). Extending 30 m fine terrain, roads and buildings all the way to Seward would require more than doubling `NEAR_HALF` (an 8,192 × 8,192 grid, ~4× the current 24.3 MB `alaska.gwp` to ~95–100 MB, exceeding the 32 MB `alaska.*` budget in `budgets.md` unless split into a second streamed terrain pack). (judgement)
- Milepost markers, Turnagain Pass turnaround signs, lookouts, own-brand fuel stops, roadside finds, discovery map, cosmetic-only scuffs, one-press road recovery, and free-drive radio stations are ours, with no real brands or people. (invented)
- The four supply runs, cargo and kiosks are invented. Loading takes two seconds within eight metres of a pump. Walking within five metres of the destination kiosk delivers the load. The arrow and distance point straight to the stop. (invented)
- The Turnagain Tourer (1,680 kg, 195 kW AWD, 50 m/s top speed, 0.32 m spring travel, calm highway steering) is ours; all six drivable vehicles (`Kodiak Pickup`, `Turnagain Tourer`, `Chugach Rally`, `Fjord Jackrabbit`, `Northline V8`, `Ramp Tug`) use invented names and tuned handling curves rather than real manufacturer data. (invented)

## What stands about

- The mast, the road works, the snow fence and the lorry by the road to the ramp, and the jet that is away for a day, are made up. None of them is there. (invented)
- How a mast, a net over a tank or a row of sandbags looks is as such things do in general. No picture of a real one was used. (judgement)

## A drone

- It is a small camera drone with rings round its propellers, and of no make. What it weighs, how hard it pulls, how fast it goes and how it slows are ours. (judgement) It carries nothing else.
- Close to the ground it is held up a little, and sinking fast straight down it falls into its own wash and shakes, as anything with propellers does. How much is ours. (judgement)
- The hangar, what stands in it and where it is are made up. No real one was measured or looked for. (invented)
- The blue one keeps to a line that it was given and slows for the corners. How a real one finds its way was not looked at. (invented)
- Flying a drone about a hangar with a jet in it is not a thing anybody allows. (invented)

## A gravel bar

- Look it over at least three times, at different heights, then once more with a wheel on the ground; put it down within an aeroplane's length of the place you chose or go around; brake early or not at all, and never in the last few yards, where it slows faster and sinks; turn while it still rolls, because power from a stop picks up stones: the FAA Alaskan Region's [*Off Airport Ops Guide*](https://www.faasafety.gov/files/gslac/library/documents/2017/Sep/135893/Alaska%20Off%20Airport%20Operations%20Guide.pdf), pages 3 and 6. How high each pass is it does not say; ours are 74, 34 and 10 m. (judgement)
- What the take-off needs and half as much again, and seventy per cent of lift-off speed by half way or stop: [the same guide](https://www.faasafety.gov/files/gslac/library/documents/2017/Sep/135893/Alaska%20Off%20Airport%20Operations%20Guide.pdf), pages 7 and 11.
- Time it both ways, because of the wind ([FAA, techniques at off-airport sites](https://www.faa.gov/media/28686)). At 60 miles an hour a second is 88 feet: arithmetic.
- The aeroplane is a Piper PA-18-150 at 1,750 lb by its maker's [*Super Cub 150 Information Manual*](https://supercubproject.com/downloads/PA-18_Information_Manual.pdf): stall 43 mph with full flap and about 47 without, take-off run 200 ft and 500 ft to clear 50 ft, best climb 960 ft a minute at 75, one in five at 45 with full flap, top speed 130. Ours: 45 and 48, 210 and 554, 987 at 75, 763 ft a minute at 45, 127. How it lifts, drags, pulls and turns between those was not found: fitted to them. (judgement)
- Its big tyres, how gravel drags and grips, and the 92 m it needs on ours with a breeze behind it. (judgement) A real one on such tyres is slower and climbs less well; how much was not found.
- With the stick hard over from level, ours is on its back in 2.6 s, at about 35 degrees a second, having lost 27 ft; nothing published says how fast a real one rolls. (judgement)
- The four bars lie on gravel in the survey, in the main channel. Which strip of each is fit to land on, how long it is, the soft end of one, and their names are invented. (invented)

### Bush plane cockpit layout

- The PA-18-150 seats two people in tandem inside a welded steel-tube fuselage covered in fabric, with a two-piece folding door on the right side (upper window hinges up under the wing, lower panel hinges down), an overhead skylight in the wing root, dual tandem control sticks and rudder pedals, left-wall throttle and elevator trim crank, and wing-root fuel sight gauges ([*Super Cub 150 Information Manual*](https://supercubproject.com/downloads/PA-18_Information_Manual.pdf)).
- Front pilot eye sits at `(0.00, 0.445, 0.07)` m in body axes (right, up, ahead from the centre of gravity), matching `loc_eye` in `cub.glb`, `bush/mod.rs` and `race/mod.rs`. (judgement)
- Top of the firewall and nose cowling sits at `z = 1.10` m, `y = 0.35` m (`1.03` m ahead and `0.095` m below the eye), giving a `5.3°` downward sightline over the nose along the cowling top. (judgement)
- Eye to instrument panel face is `0.67` m (`z = 0.74` m), with the padded glareshield crest at `y = 0.302` m (`0.143` m below the eye, `12.6°` below horizontal) so the panel stays well clear of the over-the-nose sightline. (judgement)
- Cabin inner width between window sills is `0.74` m (`x = ±0.37` m), matching the narrow tandem tube frame; window sills sit at `y = 0.02` m (`0.425` m below the eye), floorboards at `y = -0.52` m (`0.965` m below the eye), side thigh pockets at `y = -0.22` to `-0.08` m, and the wing-root roof and skylight at `y = 0.585` m (`0.14` m above the eye). (judgement)
- Main panel carries seven working flight and engine instruments (airspeed in mph, altimeter in feet with hundreds and thousands pointers, tachometer in rpm, vertical speed in ft/min, oil pressure/temperature, slip ball inclinometer, and fuel quantity), plus an overhead wet magnetic compass at the top centre of the windscreen, left-root sight-tube fuel gauge, switches, circuit breakers, mixture/carb-heat knobs, left-wall throttle quadrant, elevator trim crank, flap handle, dual sticks in leather boots, thermos, bungee cords and folded Alaska map in a side pocket. Exact positions, switch legends and dial scales beyond the manual's airspeed arcs are game artwork. (judgement)

## Air race

- The racing aeroplane is modelled on an unlimited single-seat 540-cubic-inch aerobatic monoplane of the Edge 540 class, built with a steel-tube fuselage, symmetrical composite wing, and fixed faired undercarriage ([Edge 540 specifications](https://en.wikipedia.org/wiki/Zivko_Edge_540)). Published figures (sure to manufacturer / handbook precision unless noted):
- Mass: 531 kg (1,170 lb) empty, 703 kg (1,550 lb) maximum single-seat aerobatic weight (flown in our race; close to the published 698 kg minimum post-race weight), and 816 kg (1,800 lb) maximum take-off weight ([Edge 540 specifications](https://en.wikipedia.org/wiki/Zivko_Edge_540)).
- Geometry: wingspan 7.42 m (24 ft 4 in), wing area 9.1 m² (98 sq ft), aspect ratio 6.05, mean chord 1.23 m, length 6.27 m (20 ft 7 in), and a symmetrical airfoil with zero zero-lift pitching moment ([Edge 540 specifications](https://en.wikipedia.org/wiki/Zivko_Edge_540)).
- Engine and propeller: naturally aspirated six-cylinder fuel-injected horizontally opposed 540-cubic-inch piston engine rated at 310 hp (231 kW) at 2,700 rpm with an inverted oil system ([Edge 540 specifications](https://en.wikipedia.org/wiki/Zivko_Edge_540), base certified 300 hp at 2,700 rpm per [engine maker specifications](https://www.lycoming.com/)), turning a 3-bladed 78 in (1.98 m) composite constant-speed propeller ([Edge 540 specifications](https://en.wikipedia.org/wiki/Zivko_Edge_540), [propeller maker](https://www.hartzellprop.com/)).
- Performance and limits: clean stall speed 51 knots at 703 kg, 75%-power cruise ~180–185 knots, level full-power race speed ~200 knots (370 km/h), manoeuvring speed 170 knots, never-exceed speed 230 knots, climb rate 3,700 ft/min (18.8 m/s), roll rate 420 degrees a second, and structural load limits of ±12 G at 703 kg ([Edge 540 specifications](https://en.wikipedia.org/wiki/Zivko_Edge_540), [aircraft performance database](https://www.doc8643.com/)).
- Drag at known conditions: the maker does not publish a wind-tunnel drag polar. Academic aerodynamic constraint analyses place zero-lift drag coefficient `C_D0` near 0.030 (flat-plate drag area ~0.27 m² on 9.1 m² wing area) ([Georgia Tech aerodynamic design analysis](https://www.gatech.edu/)), which cross-checks against the published 180–185 kt 75%-power cruise and ~200 kt full-power level speed at 310 hp with ~83% constant-speed propeller efficiency. Exact Oswald span efficiency, moments of inertia, tail/fin areas, and control surface deflections are not published and are surrogates fitted to the published stall, climb, roll, and level-speed figures. (judgement)
- Edge 540-class flight model checked against published figures at sea level, 703 kg (`cargo test -p guns-flight --test racer -- --nocapture`, [Edge 540 specifications](https://en.wikipedia.org/wiki/Zivko_Edge_540)):

| Figure | Published / reference | Ours | Difference | Notes |
| --- | --- | --- | --- | --- |
| Level top speed (100% power) | ~200 kt (370 km/h) | 199.6 kt | -0.2% | Full power, sea level, 2,700 rpm |
| Cruise speed (75% power) | 180–185 kt (mid 182.5 kt) | 180.8 kt | -0.9% | Level, sea level |
| Clean stall speed (703 kg) | 51.0 kt | 50.4 kt | -1.1% | 1 G power-off deceleration |
| Best climb rate (sea level) | 3,700 ft/min (18.8 m/s) | 3,805 ft/min | +2.8% | Full power at ~100 kt |
| Roll rate at V_A (170 kt) | 420 deg/s | 417.5 deg/s | -0.6% | Reaches 453 deg/s (+7.9%) at 185 kt (no aeroelastic/stick-force blowback) |
| Sustained G (130–150 kt, level) | ~3.9–4.0 G (ideal polar; not published) | 3.73 G | ~-5% | Lower than ideal polar due to trim drag and prop efficiency at turn speeds |
| Peak G at V_A (170 kt) / 195 kt | 11.1 G theoretical at V_A; ±12 G structural limit | 9.97 G at 170 kt; 12.81 G at 195 kt | -10.2% at V_A | Miss at V_A: tail downforce and speed bleed during pull-up cut peak lift by ~10% |
| Turn radius (156 kt, 5.99 G) | 110.8 m (exact V² / (g √(n²−1))) | 108.8 m | -1.8% | Measured over settled 1 s arc |

- Instructor checks present in the model: induced-drag energy bleed under G, slow level acceleration (120 to 190 kt takes 31.8 s), vertical-line speed loss (180 to 60 kt in 8.7 s, gaining 512 m / 1,681 ft), accelerated stall when over-pulled at speed (stalls at 5.87 G at 135 kt), adverse yaw with aileron without rudder, propeller torque roll, slipstream swirl and P-factor yaw, gyroscopic precession, inverted -1 G flight on the symmetrical wing, and fine-pitch windmilling drag at idle. Not modelled: stick-force / aeroelastic roll-rate limiting above V_A, fully developed spin autorotation, and structural airframe failure above ±12 G (enforced instead by race over-G disqualification). (judgement)
- The twelve-gate course sits over the open water of Knik Arm north of Elmendorf, with the eastern bluffs and Chugach hills close beside it. The gate places and layout are ours. (invented)
- Over flat water the late ground pull-up leaves 3 m of room (6 m over rising land beside the shore) and acts only when a dive would otherwise meet the water, releasing as soon as the sink stops, so flying through the 15–25 m gate window is never interrupted. (invented)
- Inflatable air-race pylons stand 25 m tall and are made of light ripstop fabric designed to tear apart cleanly if struck by a wing ([air racing overview](https://en.wikipedia.org/wiki/Air_racing)). Twin gates are flown wings-level inside the vertical gate window (15–25 m above the surface); single pylons are rounded on the outside.
- Published international pylon-racing rules set: 25 m tall pylons with a 15–25 m gate height window (+2 s for passing too high over the top or too low below 15 m), 10 degrees maximum bank angle through twin level gates (+2 s if exceeded), +3 s for clipping a pylon (3 hits = disqualified / DNF), a 10 G sustained load limit (+2 s for exceeding 10 G for more than 0.6 s), and a 12 G hard structural limit (instant disqualified / DNF) ([published pylon-racing rules](https://www.airracex.com/rule), [air racing overview](https://en.wikipedia.org/wiki/Air_racing)). Our course uses our own gate names and pylon colours, with 18 m centre-to-centre twin gate width (~16 m clear between pylon skins at gate height, widened slightly from 10–14 m for play across keyboard, remote and pad). (judgement)
- Air-race beginner help (`Settings::help`) does two things only: it replaces the stick curve with a gentler progressive expo (`0.35 x + 0.65 x³`, identical `[-1, 1]` endpoints) plus 0.08 s input smoothing, and it draws a visual 110 m centreline lead-in and 15–25 m height brackets on the next twin gate. It never alters the aeroplane's flight model, turn radius, G limit, or energy bleed. (invented)

## Space

- The surface spectrum of (6178) 1986 DA is consistent with a mixture of roughly 85% metal and 15% pyroxene ([Sanchez et al., 2021](https://arxiv.org/abs/2109.13950)). The [fictional mine](mine-site.md) adopts a uniform bulk density of 3,790 kg/m³ and an equivalent-sphere pull of about 0.0013 m/s². Its interior, workings and product yields are invented. (judgement)
- The star field uses the real sky from the Yale Bright Star Catalogue, 5th Revised Ed., via VizieR catalogue V/50 ([Hoffleit & Warren, 1991](https://cdsarc.cds.unistra.fr/viz-bin/cat/V/50)): 9,096 stellar entries (8,404 down to visual magnitude 6.50, rising roughly threefold per magnitude step) with J2000 positions, Pogson visual-magnitude brightness, and physical blackbody colours from catalogued B-V indices ([Ballesteros, 2012](https://arxiv.org/abs/1201.1809)). The faint Milky Way band and Great Rift dust lane are aligned to the J2000 Galactic plane, while their cloud texture and brightness are tuned by eye. (judgement)
- The moored bare-steel spacecraft is 9 m across and about 52 m long, the public outer dimensions of a heavy reusable upper stage ([Starship specifications](https://www.spacex.com/vehicles/starship)). Its open dorsal bay, rails, work lights, windows, and mooring position beside the rock are ours. (invented)
- The one-person pod (240 kg, 1.5 m across, 40 m/s² ahead and 30 m/s² lateral thrust), place-based top speeds (22 m/s in a narrow passage, 60 m/s in a haulage tunnel, 200 m/s in a cavern, 400 m/s outside), and stopping-distance limit are ours. (invented)
- By default the pod's flight computer fires counter-thrusters to stop the pod whenever the movement stick is released, playing like a 3D shooter rather than a drifting spacecraft. In real vacuum with no drag, releasing thrust leaves a craft coasting at constant velocity and stopping on every pause costs far more propellant; automatic zero-drift braking is an explicit playability choice set by the owner. (judgement)
- The 50 m crater tunnel mouth, bending haulage shaft running right through to an opposite exit, three interior caverns (600 m, 440 m, and 380 m across), rotary drill grooves, pale crystal seams, tunnel work lamps, and cavern mining machines are made up. (invented)
- In vacuum no sound crosses outside the hull; only thruster vibrations through the pod's shell, knocks on contact, and the pilot's own breath are heard. (judgement)
- Pod tools: a rapid rivet tool (10/s, 50 m/s) and a slow heavy blasting charge (1.2 s cadence, 18 m/s) whose launch pushes the pod backwards by 2.5 m/s. Ore loads add 240 kg to the 240 kg pod, halving acceleration and slowing turns. (invented)
- Autonomous ore-hauling drones loop along the haulage shaft and caverns; three hostile drone classes (scout, heavy enforcer, and drill sentry) guard the mouth and caverns. (invented)
- The mine raid adds shared blue and gold access keys, three stranded miner escape pods, shield/energy/charge pickups, energy recharge zones, sticky wall flares, a four-bolt plasma upgrade, a guarded central fusion reactor core, and a 45-second escape timer across either shaft exit. Two to four players can fly together in split-screen co-op under Two Players with no friendly fire and automatic teammate respawn. (invented)
- A continuous mining beam carves smooth rounded cavities directly into the asteroid while blasting charges cut 19 m craters. Twenty-four embedded mineral veins (cobalt, gold, emerald, platinum) fracture into drifting ore chunks scooped by a magnetic tether and delivered to the moored ship's bay or cavern mining rig to unlock a wider beam, quad plasma bolts, and high-output thrusters. Mine Arena adds a 2–4 player zero-gravity deathmatch (first to ten). (invented)


## Road book

- The Jackrabbit is a 940 kg, 132 kW buggy with 42 cm of wheel travel. The Northline is a 1,640 kg rear-drive fastback with 286 kW and 23 cm of travel. These are game tuning values in `guns-flight/src/car/makes.rs`. The names, contours, trim and mechanical combinations were drawn up for the game. (invented)
- The three sprints follow points on the existing Seward Highway map. Their names, timing gates and records belong to the game. (invented)

## Free Drive on the water

- The main channel can start to flood while water nearer a bank is still ebbing. See the [Cook Inlet tidal flow study](https://www.fisheries.noaa.gov/s3/dam-migration/tidalflows07-cib-ocean-dynamics-akr.pdf#page=14). The ten-minute tide, bank delay, current speeds and positions of the rips are **(invented)** to make a change of tide playable in one outing.
- The vessels, berths, gate positions, tow length, handling and depth limits are **(invented)**. The twelve seamounts, their contour lines and the sounding chart are a fictional play area. The serpent and three-point ping duel are fantasy. None of these are navigation data.

## Winter at Alyeska

**(invented)** The two runs and chairlift visible from the road at each of Hilltop and Alyeska follow the slopes in the game's Alaska terrain. Their layouts are fictional.

[Alyeska’s mountain report](https://www.alyeskaresort.com/mountain-report-winter/) and [night skiing guide](https://www.alyeskaresort.com/night-skiing-riding/) name the lifts and Refinery Park. The [trail map](https://www.alyeskaresort.com/wp-content/uploads/2024/05/Summer_Winter-2024-Trail-Map-UPDATED.pdf) gives a seven-minute tram trip. See [map credits](../../core/assets/world/ATTRIBUTION.md) for the terrain and OpenStreetMap survey.

[Hilltop Ski Area](https://www.hilltopskiarea.org/the-mountain) is a real hill inside Anchorage, off Abbott Road; [its position](https://en.wikipedia.org/wiki/Hilltop_Ski_Area) agrees with the access road, car parks and lodge on our map. **(invented)** The bus from there to Alyeska, because its slope is not modelled.

**(invented)** Five playable routes join simplified sections of trails. The game transfers riders between finishes, lifts and starts. Park jump shapes, gates, buildings, snow, wind, chair speeds and the speed-wing activity are for play. They give no information about permitted activities or current mountain conditions. **(judgement)** The contact model, wing, trick scores and fall thresholds aim for controllable runs at game scale.

## Fishing and the homestead

- Anchorage-area lakes in the Sand Lake and Jewel Lake neighbourhood (including Sand Lake, Jewel Lake, Campbell Point Lake, Cheney Lake, and Delong Lake) are stocked and managed by the Alaska Department of Fish and Game (ADF&G) for year-round freshwater sport fishing, with open-water fishing from spring ice-out (May) through autumn and winter fishing once lake ice forms ([ADF&G Anchorage Stocked Lakes](https://www.adfg.alaska.gov/index.cfm?adfg=fishingSport.region&region=2)).
- **Rainbow trout** (*Oncorhynchus mykiss*): backbone of Anchorage-area stocked lakes, commonly 18 to 45 cm (7 to 18 in) in lakes and streams, with larger broodstock stocked periodically; caught from spring ice-out through autumn and through ice ([ADF&G Rainbow Trout](https://www.adfg.alaska.gov/index.cfm?adfg=rainbowtrout.main)). Sure to published species range.
- **Arctic char** (*Salvelinus alpinus*): lake-resident char stocked in Anchorage lakes including Sand Lake; light spots on a dark olive-brown back with bright orange-red bellies and white-edged lower fins in autumn, typically 25 to 65 cm in lake fisheries (ADF&G catch-and-release trophy benchmark 76 cm / 30 in) ([ADF&G Arctic Char](https://www.adfg.alaska.gov/index.cfm?adfg=arcticchar.main)). Sure to published species profile.
- **Arctic grayling** (*Thymallus arcticus*): stocked in select Anchorage lakes including Sand Lake and Beach Lake; marked by a tall iridescent sail-like dorsal fin, maturing around 25 to 30 cm with adults commonly 30 to 46 cm (ADF&G trophy benchmark 46 cm / 18 in) and favouring surface flies and small spinners in spring through autumn ([ADF&G Arctic Grayling](https://www.adfg.alaska.gov/index.cfm?adfg=arcticgrayling.main)). Sure to published species profile.
- **Landlocked chinook salmon** (*Oncorhynchus tshawytscha*): hatchery chinook stocked into Anchorage-area lakes, especially in autumn and winter, remaining smaller than sea-run kings at roughly 20 to 45 cm in landlocked lakes ([ADF&G Chinook Salmon](https://www.adfg.alaska.gov/index.cfm?adfg=chinooksalmon.main)). Sure to ADF&G Anchorage stocking reports.
- **Landlocked coho salmon** (*Oncorhynchus kisutch*): hatchery silver salmon stocked into Anchorage-area lakes where they feed actively through summer and autumn at roughly 22 to 48 cm (smaller than 60 to 76 cm sea-run adults) ([ADF&G Coho Salmon](https://www.adfg.alaska.gov/index.cfm?adfg=cohosalmon.main)). Sure to ADF&G species and stocking profiles.
- **Dolly Varden** (*Salvelinus malma*): present year-round in Anchorage-area waters with peak feeding in late summer and autumn; cream-to-pink spots on olive flanks, ranging from 15 cm stream residents up to 55 cm in lakes and lower drainages ([ADF&G Dolly Varden](https://www.adfg.alaska.gov/index.cfm?adfg=dollyvarden.main)). Sure to published species profile.
- The house, tackle shop, wooden dock on the south shore of the Sand Lake basin, the road-side parking spots, the dog, the pretend currency, gear upgrades, wall mounts, and one-stick one-button casting and reeling feel are made up for gentle play. (invented)
- Weight-from-length estimates for each landed fish follow a standard isometric salmonid Fulton condition curve (`W = K * L^3`, with `K` near 1.0–1.2 g/cm³ by body shape), tuned so weights sit realistically beside published lengths. (judgement)

## Moon Rocks

- The descent integrates a constant 1.62 m/s² downward with no aerodynamic drag. See [NASA Glenn on lunar gravity and vacuum](https://www1.grc.nasa.gov/beginners-guide-to-aeronautics/moon/). The landing controller, engine limits, rover traction and time to extract a core are gameplay choices (judgement).
- The dark mare basalt, pale highland anorthosite and impact breccia follow [LRO lunar geology](https://science.nasa.gov/mission/lro/science-and-data/) and [NASA's Moon Rocks guide](https://science.nasa.gov/wp-content/uploads/2024/01/exploring-the-moon-teachers-guide.pdf#page=16).
- The crater field, sample locations, Earth view, lighting, lander and rovers are fictional (invented). Distances and speeds refer to the simulation. The terrain does not represent a surveyed landing site.

## Planetary training flights

- [NASA's planet comparison](https://solarsystem.nasa.gov/planet-compare/) gives standard Earth gravity of 9.80665 m/s², Mars 3.71 and Venus 8.87 at the surface. At the fictional Venus deck, 50 km up, use roughly 8.73 m/s² by inverse-square scaling with a 6,052 km radius. [NASA Langley's HAVOC concept](https://www.nasa.gov/general/havoc/) explored airships at that altitude. The deck, weather, settlements and crews are invented.
- [Cold gas](https://www.nasa.gov/smallsat-institute/sst-soa/in-space_propulsion/) expands through a nozzle without combustion. The rover draws inspiration from the [Roadster demonstration](https://electrek.co/2026/10/15/tesla-unveils-cyberfied-new-roadster-kickflip/). The four pulses per bottle, visible plume and automatic 1.5 s lander refill are fictional (judgement).
- The rover pack delivers a regulated 18 m/s² upwards for 0.25 s, giving 4.5 m/s of ideal velocity change (judgement). Gravity acts throughout. The model budgets complete pulses and ignores drag, gas mass change and pressure losses. Gameplay assumptions include the hopper, guided landing, engine sizing, deck grip and a short, level training range. No atmospheric entry or full vehicle aerodynamics are simulated.
- Mars combines volcanic rock, [gypsum left by water](https://www.jpl.nasa.gov/news/nasa-mars-rover-finds-mineral-vein-deposited-by-water/) and [hematite](https://science.nasa.gov/resource/hematite-in-capri-chasma/) in a fictional valley. The radio exchange is fiction and makes no claim about any real space program.
## Pilot station and free flight

- The exterior and flight model are the game’s F-16. The instrument panel follows the [F-16C front view](https://commons.wikimedia.org/wiki/File:F-16C_cockpit_m02006112700032.jpg).
- The curved exposed glass edge, clamps, inward pointers and relative weight of the strokes use an [in-flight F-16 photograph](https://www.f-16.net/g3/f-16-photos/album03/album72/aav) as a visual reference. The supports and optical bench are original geometry fitted to the existing eye position. (judgement)
- The C beside calibrated airspeed, the flight path marker, pitch bars and scales in steps of 10 knots and 100 feet follow [public F-16C display conventions, pp. 89–91](https://www.digitalcombatsimulator.com/upload/iblock/3dc/5p9ejw7gi488n9zd15csrxxs8os2dflk/DCS_F-16C_Early_Access_Guide_EN.pdf#page=91). Placement, field of view, metric conversion and the game's power and runway cues are display choices. (judgement)
- The [T-38C manual, F-16 display option, p. 1-150](https://usaf-sig.org/index.php/references/downloads/4-technical-orders/38-type-specific/127-t-38-talon-northrop?download=566%3At-o-1t-38c-1-flight-manual-t-38c-15-06-2008#page=169) describes the inner and outer end strokes, half-angle dive bars and dashed ghost horizon. The usable window, edge distance, collision clearances and automatic camera limits are choices for this game.
- The combiner's normal-incidence daylight filter comes from the [optical model and reference tables](hud-optics.md). Retaining one eighth of the colour shift and reserving display space for the green primary are game display choices. (judgement)
- The direction checks turn the [MediaPipe reference face](https://github.com/google-ai-edge/mediapipe/blob/master/mediapipe/modules/face_geometry/data/canonical_face_model.obj) by 20 degrees in yaw and 18 in pitch. These are synthetic test inputs chosen to exercise both camera adapters. (judgement)

- The [F-16 flight instruments workbook, figures 1 and 2](https://www.87th.org/sites/default/files/Downloads/Documents/FLIGHT_INSTRUMENTS.pdf#page=7) shows the altitude counter and thousand-foot hand, the 80–850 knot face and the moving 0.5–2.2 Mach scale. Dial angles are estimates from the drawing. Interpolation, the Mach tick spacing and the additional numeric speed readout are game choices (judgement). The speed source is the same calibrated airspeed used on the HUD. There is no adjustable reference marker or maximum speed pointer.
- The [F-16 flight instruments workbook, figures 6 and 14](https://www.87th.org/sites/default/files/Downloads/Documents/FLIGHT_INSTRUMENTS.pdf#page=20) informed the fixed aircraft, attitude indicator crossbars and bank-stabilised approach cues. The game supplies deviations from its own final approach rather than a radio signal.
- The vertical tapes beside the attitude indicator use [figure 4 of the F-16 flight instruments workbook](https://www.87th.org/sites/default/files/Downloads/Documents/FLIGHT_INSTRUMENTS.pdf#page=10) for vertical velocity and [figure 10](https://www.87th.org/sites/default/files/Downloads/Documents/FLIGHT_INSTRUMENTS.pdf#page=16) for angle of attack. The game uses its own wing’s on-speed angle for the colour bands.
- The [F-16C left auxiliary console guide, page 25](https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/1090850/manuals/DCS_F-16C_Early_Access_Guide_EN.pdf?t=1766159706#page=25) shows the three green down-lock lights and red handle indication. The game models one linked set of legs. It cannot show a single wheel failing to lock.

## F-16 circuit preview

The [20th Fighter Wing airspace guide](https://www.shaw.af.mil/Portals/98/Docs/Safety/20FW%20MACA%20Pamphlet%20Feb%202014.pdf?ver=2016-05-04-144609-993#page=19)
lists 300 KIAS for an overhead recovery. It describes Shaw. We use that speed with the game's Elmendorf 06 geometry, circuit altitude, left break and three-mile starting point. The game approximates indicated speed with calibrated speed. No claim of a local F-16 operating procedure follows from that combination.

The same research engine drives the roll on the runway. The air is still and the tower reports calm. The full-gear drag coefficient increment of 0.025, 155-knot approach cue, 11-degree incidence reference, 150-knot rotation and 400-knot corner references are provisional game choices. The gear travel, contact geometry, descent guidance, radio timing and touchdown grading are inherited game approximations. Mac circuit cues change only the view and prompts. The 95-degree heading change that starts the automatic glance is a game camera choice. The separate one-thumb assistance changes control demands. The research envelope still ends at Mach one. When it cannot integrate another valid step, the preview offers a restart.

### Fighter fight envelope

The F-16 clean research tables and control law are documented in
[flight scope](flight-scope.md) and [the flight card](../../work/f16-flight.md).
The fight uses the same model with a provisional extension. Above the
engine grid the last row is held. Outside the incidence and sideslip grid
the coefficients use the nearest boundary. A quadratic drag rise starts
at Mach 0.85 and reaches a coefficient of 0.09 at Mach 1. These are game
choices, not measured transonic data. The research replay retains its
strict limits. The start at 420 knots, the military-power setting and
the ten-kilometre display scale are game choices.

### Fighter exterior

The [Air Combat Command fact sheet, page 2](https://www.acc.af.mil/Portals/92/Docs/Fact%20Sheets%20-%202020%20Update/Facts%20Sheets%202022%20Final/F-16%20Fact%20Sheet_final.pdf#page=2)
gives the F-16C a length of 49 ft 5 in, span of 32 ft 8 in and height of 16 ft.
The model uses its rounded metric figures of 14.8 m, 9.8 m and 4.8 m.
Individual stations, hinge positions, wheel placement and the two paint schemes are estimates (judgement).

## Eagle exterior

The F-15EX artwork uses the brief's 63.8 ft length, 42.8 ft span and
18.5 ft height. The [NASA F-15 research aircraft](https://ntrs.nasa.gov/api/citations/19950026588/downloads/19950026588.pdf)
gives the 608 sq ft reference area, 45° leading edge and conical camber.
[F-15B dimensions, Appendix A, table V](https://zaretto.com/sites/zaretto.com/files/F-15-data/ADA230462.pdf#page=83)
give 0.25 taper and 38.6° quarter-chord sweep. These are family references.
The [Eglin arrival photograph](https://www.acc.af.mil/News/Article-Display/Article/2535140/afs-first-f-15ex-arrives-at-eglin/)
shows the two-seat canopy and stance. The mesh approximates the planform
with a 6.46 m extrapolated root and 1.63 m tip. The reference area is
a nominal figure. The mesh has no conformal tanks or stores.

Artwork coordinates in metres, right, up, forward from the game origin.
The 3.82 m fin spacing, 2.02 m exhaust spacing, 6.07 m wheelbase and
3.24 m track are modelling estimates. The ground plane and main axle
use the standing height and offset in guns-app/src/runway.rs.

| Point | Right | Up | Ahead | Basis |
|---|---:|---:|---:|---|
| Eye | 0 | 1.16 | 3.05 | guns-app/src/camera.rs |
| Gun | 1.58 | .65 | 2.82 | fairing mouth |
| Nose contact | 0 | -1.98 | 5.25 | nose leg |
| Main contacts | ±1.62 | -1.98 | -.82 | main legs |
| Vapour tips | ±6.52 | .16 | -5.26 | wing tips |
| Flame and heat | ±1.01 | 0 | -8.53 | exhaust exits |
| Tow | 0 | -1.49 | 5.39 | nose leg estimate |
| Front seat | 0 | .80 | 4.01 | tub layout |
| Rear seat | 0 | .80 | 2.64 | tub layout |

The seat, gun and tow positions are artwork estimates. The exterior
retains the simulation's existing camera and ground datum.

## The fighter's head-up glass

The [front cockpit photograph and test pilot discussion of the low-profile HUD](https://www.twz.com/sponsored-content/what-its-like-to-fly-the-f-15ex-according-to-a-boeing-test-pilot)
show a lower and narrower combiner than ours. The game keeps the wide glass
of the F-16 in both jets: at the width in the photograph, about 0.70 of ours,
speed and height came out too small to read across a room. (judgement)

The engine repeats show the game's shared command and delivered power
(1.00 dry, 2.00 full burner), start progress and Mach. They cannot show
independent left and right engine faults or measured turbine speeds.
The starter uses idle fuel flow while turning. The game models a single
display power state for the HUD and panel. An interrupted start cuts both.

The Eagle circuit keeps the same airspeed, altitude and heading positions
from initial through rollout when looking ahead. On rollout, ground speed
replaces threshold range while the airspeed pointer still reads calibrated
airspeed. The break adds load factor.
The gear indication follows the simulated gear state, and final adds the
runway deviation bars. These are game display choices. The runway cues
come from the simulated approach, without a model of a radio receiver.

### Fighter cockpit layout

- The fighter's panel is the game's own and copies no one aircraft: two square screens with keys round them, a keypad under the head-up display, and round dials between and beside them for speed, height, attitude, heading, commanded and actual power, and Mach number, with a tape for angle of attack and one for climb beside the attitude ball. What a needle or a figure shows is the aircraft's true state in the game; legends and lamps that belong to systems the game does not have are painted. Twin throttles are on the left, the stick is on the right, and the head-up glass stands between two thin arms. (judgement)
- Design eye sits at `(0.00, 1.16, 3.05)` m in body axes (`loc_eye` in `f15_lod0.glb`). (judgement)

### Trainer cockpit layout

- Tandem two-seat jet trainer with round flight and engine dials across the front instrument panel, an angle-of-attack indexer above the glare shield, twin throttles on the left console, a centre control stick, canopy bow and intermediate windscreen partition ahead of the rear instructor seat ([USAF T-38A museum cockpit](https://commons.wikimedia.org/wiki/File:T-38A_Talon_cockpit.JPG)).
- Front design eye sits at `(0.00, 0.93, 3.62)` m in body axes (`loc_eye` in `swift_lod0.glb`), with the attitude indicator centre 0.603 m ahead and 0.314 m below the eye (0.68 m eye-to-panel distance) and the instrument face tilted back 8°. (judgement)
- Glare shield lip sits 0.20 m below and 0.48 to 0.59 m ahead of the eye, giving about 18° to 22° of clear downward view over the nose (the default trainer camera looks 7° down to keep the top row of dials in sight). (judgement)
- Inner width between side sills is 0.74 to 0.81 m (`±0.37` to `±0.405` m), side consoles sit 0.42 to 0.58 m below the eye, floorboards and rudder pedals sit 1.08 to 1.14 m below the eye, and the front canopy bow arches 0.174 m above the eye at 0.43 m ahead while the rear partition bow rises 0.344 m above the eye at 0.90 m aft. (judgement)

## People in town (invented)

Street pedestrians are about 1.75 m tall and walk at 1.2 to 1.5 m/s.
The three-second warning for a car, queues, errands and the numbers out at
different hours are choices for the game. They describe no survey of Anchorage.

### Free Drive quarter mile

The strip is invented. It starts 540 m along the closed paved runway in the Alaska map
([runway survey](../../core/crates/guns-world/src/maps.rs)), with lane centres 5.5 m either side. A quarter mile is
402.336 m by definition (1,320 international feet at [0.3048 m per foot](../../core/crates/guns-core/src/units.rs)).
The lights, staging tolerance and reaction delay are game choices (judgement).

## Rough track in Free Drive

The bluff and wet meadow are sampled from the Alaska elevation and land cover pack. The loop, rock sizes, wheel ruts,
shallow ford, timber crossing and lookout are invented. The route and trip length are for play. The game makes no claim
that this drive exists or that the crossing is safe in a real vehicle.

Slow wheel placement over rocks, a controlled descent and steady progress through a ford follow the principles in
[Four-wheel driving](https://www.parks.vic.gov.au/things-to-do/four-wheel-driving) and
[Four-wheel drive with care](https://parks.qld.gov.au/experiences/safety/four-wheel-drive-with-care).
The speed limits used by the automatic assistance, tyre grip on the track, water resistance and five-second recovery
are play judgements. The tyre and suspension model is the one used on the road.

### Snow plough

Invented municipal four-wheel drive. Mass 11 tonnes, power 200 kW, governed speed 80 km/h.
Dimensions, gearing, suspension and tyre behaviour are judgement.

The winter job is invented. A 12 cm fall covers about 1.46 km of the game's street survey.
The blade spans 3.3 m. Packed wheel depth, drag and the height of the windrow are judgement.

## Apron karting

The Free Drive circuit and its three-lap race are invented. The centre line measures
about 553 m in the game from the closed spline in `wheels/karting.rs`. The start
lights follow the drag strip. The 15-second stop limit and the drivers’ pace are
judgement. Times are elapsed simulation steps at 120 Hz from green to the finish.

## Tandem helicopter

The [AH-64E specification](https://www.boeing.com/content/theboeingcompany/us/en/defense/military-rotorcraft/ah-64-apache.html)
gives two seats, 14.7 m length, 4.7 m height, 48 ft rotor diameter, 6,838 kg mission mass,
150+ knots level and 2,800+ ft/min climb. Those last two are lower bounds. Service ceiling is not hover ceiling.

[NASA CR-177455, p. 2](https://ntrs.nasa.gov/api/citations/19890008207/downloads/19890008207.pdf)
describes the earlier A rotor with four blades, 21 inch chord over the central span and
289 rpm. Using that speed and a uniform 0.533 m chord on the E is judgement.
The [performance planning exercise](https://rdl.train.army.mil/catalog-ws/view/100.ATSC/07227DCF-16BA-4A2B-8D5E-41BE7E875655-1619727230124/report.pdf)
calls for the applicable hover chart, gross weight and atmospheric conditions.

The rest of the fit is judgement. Empty 5,165 kg, crew 200 kg, 900 kg fuel and 573 kg other load.
Inertias in kg m² are 5,400, 41,000, 39,500 and cross term 1,550. Maximum collective
30 degrees, spin and flap inertias 8,200 and 1,550 kg m²,
first moment 340 kg m. Tail rotor radius 1.4 m, 147 rad/s, solidity 0.20, no cant, hub
(-0.42, 1.76, -8.7) m. Tailplane 3.2 m² at (0, -0.08, -8.1) m. Two 1,994 hp engines,
2,800 hp torque reference. Extra 11 square feet of drag. The other aerodynamic tables,
gear, mast, control mixing and limits are borrowed from the utility twin (judgement).

Standard day simulation at mission mass gives 1.535 MW hover out of ground effect at sea level,
122 degrees/s peak roll in the first second from hover and sustained hover at 3,700 m.
An Easy hover from 3,800 m lost height. The best of eight climbs starting at 30 to 100 knots
in 10 knot steps was 3,006 ft/min near 67 knots at rated torque. Asking for 152 knots
gave a mean of 150.6 knots level at a mean of 97 percent, which is where the controls
hold the torque. Above 145 knots the nose nods by up to 4 degrees with the stick at its
limit. Easy flying asks for 140 knots at most, where it is steady. These are sample points.
Hover power, ceiling and roll have no independent validation here.

Airframe sections, tail blade pairing, seat and eye positions, panel layout, map outline,
lamp strengths, sight field of view and zoom are judgement. The map is a local sketch
of the arm for orientation. The displays use simulated position and motion.

### Tandem helicopter cockpit layout

- The crew sits in tandem, pilot aft and co-pilot/gunner forward, separated by a transparent acrylic blast shield inside a flat-pane anti-glint canopy; both stations carry two square multi-purpose displays, an up-front display, a keyboard unit, standby flight instruments, dual power levers, collective and cyclic controls, and the forward station adds the central sensor display with dual handgrips ([Boeing AH-64E](https://www.boeing.com/content/theboeingcompany/us/en/defense/military-rotorcraft/ah-64-apache.html)).
- Rear pilot eye sits at `(0.00, 0.79, 1.47)` m in body axes and forward co-pilot/gunner eye at `(0.00, 0.37, 2.98)` m (0.42 m lower and 1.51 m forward), matching the flight model and exterior canopy step. (judgement)
- Rear eye to main display face is 0.72 m tilted back 12°; rear glare shield lip sits 0.255 m below and 0.68 to 0.86 m ahead of the eye, giving 16.5° to 20.5° of clear downward view over the nose and keeping the forward crew helmet below the waterline. (judgement)
- Forward eye to central sensor display is 0.56 m and to side displays 0.68 m; forward glare shield sits 0.295 m below and 0.62 to 0.78 m ahead of the forward eye, giving 20.7° to 25.4° downward view over the nose. (judgement)
- Inner width between side sills is 1.02 m in the rear station and 0.94 m in the front station; floorboards sit 0.88 m below each station's eye, consoles at 0.52 m below the eye (thigh height), and canopy roof 0.38 to 0.41 m above each eye. (judgement)
- Flight, tactical map, engine, up-front and sensor display pages show live game airspeed, radar altitude, heading, attitude, vertical speed, torque, rotor speed and local Turnagain Arm shoreline; page tabs, switch legends and standby scales are game artwork, not operational avionics software. (judgement)

### Attack helicopter raid

- Chin-mounted 30 mm single-barrel turret gun: slews to ±86 degrees in azimuth, +11 degrees up and -60 degrees down, fires at 10 rounds a second (600 rounds a minute) with a muzzle velocity of 900 m/s and a 1,200-round magazine, based on the class figures under Tandem helicopter above. Turret slew rates (120 degrees/s azimuth, 85 degrees/s elevation), 0.35-degree dispersion, overheat after 50 continuous rounds with a 2.2 s cooling pause, automatic 300-round emergency belt refill after 3.2 s so the gun is never empty for good, and separate view-jump (0.16–0.62 degrees, returning before the next round) plus gradual aim climb (up to 2.4 degrees, both halved under reduced view motion) are game choices. (judgement)
- Stub-wing unguided rockets: 38 rockets carried in two 19-tube pods (one pair on a press, a four-pair string at 0.20 s intervals while held, 520 m/s² motor acceleration over a 1.15 s burn with smoke trails curled by rotor downwash within 26 m and a 12 m blast radius). Standard 19-tube pod count is a public folding-fin rocket convention; launch cadence, blast radius, 5-second shore supply truck mend and refill (within 60 m and 28 m height), and slow automatic refill (one pair every 6 s) with Easy help are game choices. (judgement)
- Easy weapon assistance leads a moving target within 38 degrees of the sight out to 620 m when clear of terrain cover and bends fired rockets gently (up to 9.5 degrees/s) toward the locked machine; without Easy neither weapon has any guidance or lead assistance. A small expanding lead ring marks where to aim for moving targets and opens as the gun heats up. (invented)
- One-thumb remote and glass flight holds about 25 m above the terrain below and ducks to 8 m while Play/Pause (or a second finger) is held, climbing back on release; a middle-button tap fires one rocket pair and a hold (0.28 s) fires the chin gun. (invented)
- Five unmanned red machine types (`RaiderWalker`, `RaiderHull`, `RaiderDrone`, `RaiderTower`, and the 32 m four-legged `RaiderCrane` whose four knees must be shot) fight at 150–650 m along Turnagain Arm toward Girdwood Junction; each checks exact terrain, building roof, and treeline cover every step, reacts after 0.60 s (up to 1.25x for wide turret slew), opens fire 6.5 degrees beside the helicopter and walks shots in toward 0.5 degrees (time constant 0.35–0.90 s by kind, so first shots miss), fires bursts (0.85 continue near, 0.70 far; 0.35–0.80 s rests ±50%), blindly suppresses the helicopter's extrapolated last-seen position for 0.7–1.6 s when it ducks behind cover, and caps earnest shooters to 2 with Easy (3 without) while others miss nearby. (invented)
- Hit feedback pairs a short white sight mark, distinct armour knocks per class (light drone, medium walker, heavy hull/tower/crane), and sparks; destroying a machine shows a distinct kill mark, triggers a 0.06 s slow moment (0.22 s on the last machine of a group with extra tumbling parts), and steps kill-boom pitch upward for rapid kills within 4 s. Destructible shore helpers (fuel drums beside towers, enemy crate stacks, and an enemy bridge whose collapse slows ground units) reward tactical shots. (invented)
- Active enemy machines are capped at 24 on television and Mac and 12 on the web to stay within frame budgets; nothing in town is destroyed for good (a machine reaching town knocks down a fence). Losing twice at the same stage silently spawns one robot fewer without announcing it. After clearing the raid once, each of its four parts can be replayed alone from its Turnagain Arm pin on the map with best time saved. (judgement)
- Damage thresholds: three hits cause engine smoke and five hits stop both engines (six and ten with Easy), triggering an automatic autorotation glide to open ground and rollout with a shore pickup truck arriving for the crew and one-press retry from the last quiet stage; nobody is hurt. (invented)

## Mountain snowmobile in Free Drive

The machine and its performance are game judgements. With a rider it weighs 310 kg
and has 89 kW, a 36 m/s drive limit and a 6 m/s reverse limit. The belt settles
18 cm into loose snow at walking pace and rides 2.5 cm deep from 7 m/s
(about 25 km/h). Grip, drag, spring rates, steering and recovery are judgements.

The pull-out, route of the slide, crown, flags and trailer are invented.
The half-second delay, 27 m/s front speed and two seconds under powder
are game judgements.

## Free Drive ski stops

The roadside day lodges, their dimensions, the lower extensions to the lift lines, chair speeds, arrival gates, car park furniture and guests are invented. The land supplies the elevations. The two entrances still lead to the same playable mountain.

## Cockpit instruments and annunciators

- Needle inertia uses a critically damped second-order filter: 22 rad/s for airspeed, altitude and compass, 16 rad/s for climb rate, torque, rotor speed and engine tachometers, and 10 rad/s for fuel, oil pressure and flap indicators, clamped at each dial's printed mechanical stops. (judgement)
- Bush plane oil pressure reads 0 PSI with the engine stopped and 25 to 75 PSI across idle to full engine speed on its 0–120 PSI face; its panel radio stays tuned to the fixed Knik / emergency frequencies 122.90 and 121.50 MHz when powered and goes dark when switched off on the ground. (judgement)
- Rescue helicopter eyebrow and caution/advisory lamps light from live simulation state: rotor RPM caution outside 95–105 % of 27 rad/s, fuel low below 400 lb of the 2,340 lb tank, transmission temperature above 115 % torque, and generator, hydraulic and engine lamps directly from each engine and rotor state. (judgement)
- Attack helicopter rotor speed references 289 rpm (30.264 rad/s) from the flight model; eyebrow warnings light for engine out, rotor speed outside 95–105 %, torque above 100 %, fire, or fuel below 350 lb of the 1,984 lb tank, and its centre standby horizon, airspeed (0–200 kt, redline 150 kt), altimeter and wet compass follow live flight state. (judgement)
- Trainer caution lamps light for engine-out oil/generator/hydraulic loss, fuel below 400 lb, and master caution whenever any lamp is lit; its three landing-gear lenses light green only when gear is down and powered. (judgement)

## Firefighting drones

- The firefighting quadcopter is 1.1 m across and 14 kg loaded (8.6 kg empty after releasing a 20-litre water bag), built on the same `guns-flight/src/quad.rs` four-motor model as the hangar drone with heavier inertias, slower spool and wind-trim spot hold. (judgement)
- Cold-weather endurance is 90 seconds per battery, shown by the drone's lamp collar shifting from white to amber before a fresh reserve lifts off the roof in the same breath; radiant heat above 3.2 kW/m² builds thermal stress until the drone blinks, retreats home and sulks for 10 seconds on the roof. (judgement)
- The tethered hose drone pulls a 40 m light line (20 Verlet segments with catenary sag and end tension) and pours 4 litres a second through `Stream::Hose` from above, leaning against `Jet::push`. (judgement)
- Up to six bag carriers follow the leader's path 5 m apart like geese, drop 20 litres each (`Stream::Bag`) over a spot or along a front, peel off in banked return arcs and refill on the roof in 4 seconds. (judgement)
- The heat camera runs in the final develop pass from `Fire::cells` (heat, coals, flames) and `Life::warm_spots` (people, animals, running vehicles and drones) so snow reads black, warm bodies grey, and flames and hidden coals under a roof glow white through smoke. (judgement)

## Fighting a hillside fire from the air

- The hillside fire site is chosen from the Alaska map (`[-33_610, -2_260]`, 350 m by 224 m in 7 m squares, facing a 1,350 m clear-ended lake at `[-34_789, -2_168]` with a road beside the slope and cabins at the downwind edge). The wind (5 m/s toward the cabins), warm dry summer air and the easier child tuning (`spread` 0.68, `need` 0.72, `relight` 0.55) are ours. (judgement)
- The firefighting bucket hangs on a 30 m long line from the helicopter's belly hook, weighs 90 kg empty and holds 1,200 litres of water. It tips and fills in 3 seconds when lowered into water, drains runoff after lift-off and empties its full load in 3 seconds when opened. Drag area, dip buoyancy, cable damping under Easy and rotor wash carry are ours. (judgement)
- The amphibious scooping aeroplane weighs 17 tonnes empty with a 6,000 litre belly tank, 28.6 m wing span, 100.3 m² wing area, twin 3.97 m four-blade propellers and two 1,775 kW turboprop engines. It planes on the lake step at 70 to 90 knots, scooping 600 litres a second with intake momentum drag (`m_dot * V`) so it fills in 10 seconds, and drops the whole tank in 2 seconds so the sudden loss of six tonnes lifts the aeroplane cleanly. Aerodynamic curves, inertias, hull planing lift, step drag, touch limits and cockpit layout are ours. (judgement)

## The fire engine

The three-axle lime-yellow fire engine, its station, callout and water system are game judgements and inventions grounded in the shared vehicle and fire simulations.

- Mass is 12,000 kg empty and 21,000 kg full with a 4,000 L water tank (judgement). Braking force factor is 0.55 with tandem rear axles at -1.35 m and -2.70 m (judgement).
- Tank water slosh is modelled as a damped ~0.5 Hz oscillator peaking near half full, pushing forward on braking and leaning the cab in bends (judgement).
- The two-bay fire station with hose-drying tower and brass bell sits beside the street ~272 m from Free Drive departure on level open ground; hydrants along the street and station apron self-refill the tank at 400 L/s (invented).
- Traffic yields and pulls to the shoulder up to 180 m ahead of an active siren; roadside smoke encounters have a 600 s (10 minute) minimum cooldown (judgement).
- Within 45 m of a fire and below walking pace (1.4 m/s), throttle operates the 32 L/s roof deck cannon; Easy aim glides within 12 degrees to the foot of the nearest strong flame. On foot within 65 m of the fire and 72 m of the engine, a handheld 8 L/s hose throws up to 36 m and pushes the firefighter back, sliding on frozen yard ice (judgement).
- Easy fire tuning lowers `spread` (0.68), `need` (0.72), `relight` (0.48) and `embers` (0.50) using the same `guns_life::fire` rules (judgement).
- Frozen runoff grip comes directly from `Fire::slip`; sustained wheelspin chews through glaze over 1.8 to 5.6 s so a vehicle parked on an ice rink always breaks free within 10 s (judgement).

## Drone race in Free Drive

The property, its three-lap loop (about 575–600 m long, 16 m wide), the open-ended 5.5 m barn and bypass, the 2.32 m big ramp, the shed rivals, the four roof-mounted drone types, and the guided knocks are invented. The land supplies the elevations beside the road near South Anchorage. Swept pond ice grip (`0.56`), summer mud drag, pickup drone hover height (3.2 m), 2.5 m capture radius, 6 s respawn, 8 s remote auto-fire, 1.6× chaser speed, +8 m/s tow pull for 2.5 s, 12 s umbrella duration, 4–7 m/s knock launch with 60% speed kept and 4 s immunity, 8 s replay buffer, 5 s crowd-phone highlight clip, and the viral view counter are game judgements.
