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

## Flying

- F-22s never take off or land in formation ([V3](https://www.e-publishing.af.mil/) 3.6.8, 3.26.2). They go one at a time, at least 15 seconds apart, 20 with burner (3.6.4), and join in the air.
- To join, the leader levels off and slows to 300 knots ([V3](https://www.e-publishing.af.mil/) 3.7.2). Too fast is cured by saying "overshooting" and sliding outside. (judgement)
- On an "ops check" a wingman within 500 lb of the leader's fuel may say "same" ([V3](https://www.e-publishing.af.mil/) 3.13.3.1). Joker is the fuel at which you stop and do the next thing; bingo gets you home with normal reserves (3.19).
- The lowest height with the basic low-level qualification is 500 ft above the ground ([V3](https://www.e-publishing.af.mil/) 3.15.10), at 300 knots or more (3.15.8). When there is too much to do, climb (3.15.11).
- After the jet has pulled itself up to miss the ground, let it finish, call "knock it off", climb, go home and report it: no second pass ([V3](https://www.e-publishing.af.mil/) 7.10).
- Break over the touchdown point, the next jet at least 5 seconds later ([V3](https://www.e-publishing.af.mil/) 3.21). Say "gear down" on base (3.14.3). Wings level by a mile out and 250 ft (3.21.4).
- Touch down in the first 1,500 ft ([V3](https://www.e-publishing.af.mil/) 3.20.1), then move to the side you will turn off, so that the next jet has room (3.20.4).
- The pilot hands the jet back with a code: 1, nothing wrong; 2, something small, and it still flies; 3, not until it is mended ([V3](https://www.e-publishing.af.mil/) 3.29, [glossary](https://www.christianfighterpilot.com/fighterpilotspeak.htm)).
- Rotate at 136 knots and fly at 163 on full dry power: the line-up card printed in the US Air Force's report on an F-22 that settled back onto a runway in 2018. Used by the take-off on branch `native-landing`. (link wanted)
- How our F-22 flies is fitted to public figures, not to manufacturer's data. Each number in `guns-flight` is labelled. (judgement)
- How late our jet pulls itself up, and how it decides, are made for play. (invented)

## Radio

- Who you are calling, who you are, where, what you want ([AIM](https://www.faa.gov/air_traffic/publications/atpubs/aim_html/chap4_section_2.html) 4-2-3).
- A military callsign is a word of 3 to 6 letters and a number, and a controller may not shorten it ([65](https://www.faa.gov/air_traffic/publications/atpubs/atc_html/chap2_section_4.html) 2-4-9, 2-4-20).
- At an Air Force field the tower gives the runway, then the wind, then the clearance ([65](https://www.faa.gov/air_traffic/publications/atpubs/atc_html/chap3_section_9.html) 3-9-10).
- For the overhead the tower says "report initial" ([65](https://www.faa.gov/air_traffic/publications/atpubs/atc_html/chap3_section_10.html) 3-10-12). A military tower says "check wheels down" unless you already have.
- In a radar talk-down the controller speaks at least every five seconds and tells you not to answer ([65](https://www.faa.gov/air_traffic/publications/atpubs/atc_html/chap5_section_12.html) 5-12). JBER publishes one, down to 200 ft and half a mile.
- What the controller on the radar aircraft says at check-in, and what the tanker's boom operator says beyond the distances. (judgement)

## The radar aircraft

- A crew of twenty or so. The dish goes round once in ten seconds, so what the screen shows is up to ten seconds old ([Business Insider](https://www.yahoo.com/news/articles/inside-natos-eyes-sky-watching-110701608.html)).
- In an exercise it takes off before the fighters, checks them into the holding area, and hands them back to go home. Reported by a photography magazine that interviewed two of its pilots in 2015. (link wanted)
- After it leaves, its ground crew line up and walk the empty parking space, looking for dropped things ([DVIDS](https://www.dvidshub.net/news/61360/crew-chiefs-specialists-keep-aging-awacs-air)).

## Helicopters

- Lift only when both sides have been called: "Clear up left." "Clear up right." Anyone aboard may say "go around", and that ends it ([DVIDS](https://www.dvidshub.net/news/72379/clear-up-left-clear-up-right-corsair-door-gunners-crew-chiefs-take-off-rockies)).
- The operator in the door talks almost without stopping, counts each movement down, and ends it: "Forward three, two, one. Stop forward." Silence means something is wrong. From a public hoist manual of 2019 ([Orange County Sheriff](https://www.ocsheriff.gov/sites/ocsd/files/2021-02/ASB%20Search%20and%20Rescue%20Training%20Manual%202019-12-19.pdf), page 44).
- In the hoist for two, what is said, by whom and in which order is out of a sheriff's manual of 2019: the count in feet that ends in "stop your forward", the stop within ten feet of lifting off, "You have the load. How's your power?", "Power is good", the second signal before going on, and stopping the winch and pushing the cable against a swing, which can do damage past ten degrees ([Orange County Sheriff](https://www.ocsheriff.gov/sites/ocsd/files/2021-02/ASB%20Search%20and%20Rescue%20Training%20Manual%202019-12-19.pdf), pages 43 to 49 and 62). The Air Force's own manual says to hover as low as does the job (AFMAN 11-2HH-60G volume 3, 6.12.5) and leaves the words to books that are not public. "At the door" and "the load is swinging" are ours, because our helicopter has no skids.
- It counts what is really left, in feet, but the operator says stop before he is there, because the aircraft takes time. How much before is ours. (judgement)
- The running commentary has a name in Australia, patter, and a list of what it must include ([ACT Rural Fire Service](https://esa.act.gov.au/sites/default/files/2024-07/ACTRFS-Helicopter-Winching-Standards_Modified.pdf)).
- Ours flies like a medium twin of the Army's and Navy's kind. Size, weight, blades and control travel are from a NASA report of 1981, *UH-60A Black Hawk Engineering Simulation Program*, CR-166309, and its power in level flight is set against a paper of 2004 in the *Journal of the American Helicopter Society*, 49(3). It comes within about 8% of the measured power, tops out near 160 knots, and with both engines out glides best at 110 and comes down slowest at about 65. (link wanted)
- It floats for nine seconds on a lake before it fills. The real one has no floats and goes over in moments. (invented)
- In our winch the operator finishes one direction before she begins the next, and says "stop" to every one, as the manual asks. How near is near enough, how long she waits, and that a third try gets more help are ours. (invented)
- A hovering helicopter blows loose snow into a cloud that hides the ground, and snow going past can look like the aircraft sliding. The pilot picks something fixed to look at. How high ours begins, how thick it gets and that it thins as the snow blows away are guesses. (judgement)
- The ship's circle, its speed and how far it moves in a sea are ours. (judgement)
- On a moving deck: a green light means land or take off. Look at the middle of the ship, which moves least, and land at the top of the swell, never as it is coming up. After that, chocks and chains before anything else. From a public joint manual of 1997, old enough to be used for shape only. (link wanted)

## Backing a C-17

- From its operating manual, Air Force Manual 11-2C-17 Volume 3 of 19 August 2024, open to the public: a loadmaster on the ramp talks without a break, about turns, about the distance left and about where to stop; "stop" is obeyed at once, whatever was said before; if they cannot hear each other the pilot stops; and backwards nothing comes within 25 ft of anything ([AFMAN 11-2C-17V3](https://www.e-publishing.af.mil/) 5.12). It gives no script.
- "Number one", "more turn", "less turn" and the count from five to "stop" are from a loadmaster's reference card that we have only seen in extracts. So is the pace, 3 to 4 knots. (link wanted)
- "Clear to back", "backing", "straight back" and the ways of saying that a wing is good. (invented)
- 174 ft long and 169 ft 10 in across: the Air Force's fact sheet. (link wanted)
- Four seconds of silence before it stops, how hard it pushes and brakes, how much it rocks, where the wheels stand, and that a hard stop can put the ramp on the ground. (judgement)
- The cones, the numbers of the spots, who is parked there, and that people change places after each go. (invented)
- A light cart left since last time: another kind of transport, backing out of a spot in Australia that its crew had used for weeks, hit one that somebody had put there meanwhile. (link wanted)
