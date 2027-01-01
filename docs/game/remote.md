# The television remote, the same in every game

One scheme for everything we make for the Apple TV, so that whoever has played one of them can play the next. It is how Asphalt 8
does it on the remote with the round click ring. The older remote with the glass top gets the same, with the thumb on its glass.
There is no tilting: the ring remote has nothing in it that feels how it is held.

## How it is held

- **In play: sideways,** the ring under the left thumb and Play/Pause under the right. A setting turns it round.
- **In menus: upright,** as everywhere else on the television.
- **Whenever the one gives way to the other** a drawing of the remote turns in the lower right corner for a second and a half, leaving the view ahead clear.

Apple's drawing of the remote (136 by 35 mm) says why it is this way. With the ring on the left, Play/Pause is on the edge nearest the player, 70 mm
from the right end, where a right thumb reaches. The button in the middle of the ring is 108 mm from that end, where it does not. So
**one thumb has the ring and the middle, and has to let go of the one to press the other.** The middle is therefore always worth a tap,
and never has to be held to keep something going.

## What the four controls do

| | |
|---|---|
| **Ring** | steers. A thumb resting on it is gentle, a press goes all the way |
| **Middle** | more: boost, faster, up, or the button on the screen |
| **Play/Pause** | less: brake, slower, down. Held, it goes on |
| **Back** | pause |

What nobody has a control for the game does by itself, and says so as it does it. Anything else is a line in the pause menu. If a
job needs a fifth control, change the job.

## What a game has to do by itself

1. **Go.** The accelerator is always on.
2. **Whatever has a right moment:** wheels up and down, the nose at take-off, the brakes on the runway, changing gear. Say each in two or
   three words as it happens, one at a time, with a sound.
3. **Look where it matters.** There is nothing to look round with.
4. **Hold what was let go:** level, straight on, or stopped.

## Boost depends on what you are doing

One press in a fight is everything there is. One press on the last mile must not be. So the middle has two meanings when flying, and
the screen always says which, by the number for the speed.

| | Middle | Play/Pause |
|---|---|---|
| **Free, and fighting** ("MIDDLE: FULL") | full power, and it stays | the first tap keeps the speed there is, each one after that is 50 knots less. Held: the brake |
| **Landing, or beside somebody** ("MIDDLE: +5") | 5 knots faster. Held for 0.7 s: go around | 5 knots slower. Held: slower still |

- It is the second from joining the circuit until the wheels are down or he has gone around; within a mile of a leader;
  and in the rejoin, the climb through cloud and the laps of the runway. Anywhere else it is the first.
- It never changes while a button is down, and it is said when it does.
- For a second and a half after it is free again a tap is still 5 knots, because the thumb was on its way before that.
- Going into the second takes full power off. An aircraft without a burner has full power in its place.

## In Guns Only

The table that the page of controls is drawn from is `card` in `core/crates/guns-app/src/remote.rs`. In short:

| | Ring | Middle | Play/Pause |
|---|---|---|---|
| Jet | lean; near side climb, far side dive | as above | as above |
| Jet, in a dogfight or flying about | roll, as fast as the thumb likes; the bank stays where it lifts. Near side pull, far side push | **the gun**: held, it fires. The engine is at full power by itself | held: slows down, brake and all. It does not step the speed |
| On the taxiway | steer | go | brake. Stopped, it stays |
| Starting the jet | | the next step | |
| Truck, tug | steer; it goes by itself | faster. With a jet behind: go | brake; held, backwards. Tug, standing: ten feet back |
| On foot | walk; pressed, run | what the screen says | the other view |
| Helicopter | go that way, let go to stop | up | down. Over somebody in the water: the hook |
| Small drone | go that way, let go to stop | up | down |
| Hoist | press: tell the pilot. Rest: push the cable | hook up, or the next call | hook down |
| Backing the C-17, driving | steer | let it roll, and stop | brake |
| Backing it, on the ramp | press: a word. Rest: look at a wing | stop | |
| No radio | press: a sign. Rest: stay on his wing | a finger; held, a fist | show me again |

In settings, under IN THIS GAME, for a remote, because other hands have a button for them: the view, the radio in the truck, changing seats, and
"go home and land". Asked to look at the photographer, the pilot looks by himself.

**Where the scheme does not quite fit:** on foot nothing is faster or slower, so Play/Pause is the other view there. And where the ring says words as well
as steering (the hoist, the ramp, no radio), a press is a word and only a resting thumb steers.

**The one thing that does not hold what was let go:** the F-22 in a dogfight, and flying about with nothing else to do, is flown by hand. There
the ring is the jet's own stick: left and right say how fast to roll, all the way round, and the bank stays where the thumb lifts; the near side pulls
and the far side pushes, as hard as the jet goes; let go, and it keeps the path it has, upside down or on a wingtip. Nothing levels the wings, caps the
bank or steers. Only the late ground pull-up is left. That is the owner's decision of 24 December 2026, after flying it: what there was felt
too much on rails, and he asked to be able to leave a fight and go any way he likes. Round the circuit, on the runway and in the lessons the jet is
looked after as everywhere else.

**The one exception to the middle being for speed:** the same aircraft, in the same places, has the middle for the gun. Held, it fires; let
go, it stops. So there the engine is at full power, with the burner, by itself, and by the number for the speed the screen says so. Play/Pause
slows the aircraft down for as long as it is held, brake and all, and letting go is everything again: it is not a tap for a step of speed. What
nobody has a control for is still done by itself and said as it happens: coming into the open air, "the middle is the gun". Round the circuit
and on the runway the middle is for speed as everywhere else.

## A controller does as well, for everything

Whatever we put on the television can be played from beginning to end with **the remote alone, or with an ordinary controller alone.** Neither may
need the other.

- **Take up either at any moment.** One person changes with a press, once the other has been still for half a second, and that press does nothing
  else in the air. The words on the screen follow at once. In something for two, one may have the remote and the other a controller.
- **Count on nothing beyond Apple's ordinary controller:** two sticks, a cross, four buttons, two shoulders, two triggers and Menu. No paddles,
  motion, rumble or touch. A click of a stick, Options, Share and Home may be missing, so what they do must be in the pause menu as well.
- **Triggers may be only on and off.** Nothing may need half of one: hold it for longer, or let the two of them move a lever.
- **The four buttons go by where they lie,** not by their letters. Where a maker prints them elsewhere, or nobody can tell, the screen draws the four with
  the right one full. The page of help has "swap A and B, X and Y", kept for that kind of controller, for when they arrive the wrong way about.
- **Sticks do not always come back to the middle.** Where one lies still is taken as its middle, when it is connected and in the menus, and never in
  the air, where somebody may be holding it there.

`core/crates/guns-app/src/pads.rs` does this, and `tests/pads.rs` plays a whole day and ten missions on the poorest controller we could think of, with a
remote lying beside it.

## Taking it to another game

- `apps/apple/Shared/SidewaysRemote.swift` stands alone. It finds the remote, turns it whichever way round it is held, and gives a stick and seven
  buttons. MIT, as everything here.
- The drawing is `core/crates/guns-app/src/remote_art.rs`: lines, circles and boxes from Apple's measurements.
- The two-way boost is `Boost` in `remote.rs`, with tests that tap all the way through the change.

## Trying it

`cargo test -p guns-app --test remote` plays a whole day, a whole flight and the taxiways with one scripted thumb that can be on
the ring or on the middle and not on both, held either way round. What a script cannot say is how it feels. On a real remote, look at
how far a resting thumb should steer (`RESTS`, 0.70), how large the middle is where it does nothing (`MIDDLE`, 0.35), whether a press on the ring slips onto the
middle, and whether the left hand finds the Siri button, which ends up on the top edge under the forefinger.

Sources: Apple's [drawing of the third Siri Remote](https://developer.apple.com/download/files/accessories/dimensional-drawings/siri-remote-3rd-generation.pdf) and
[GCMicroGamepad](https://developer.apple.com/documentation/gamecontroller/gcmicrogamepad). How Asphalt 8 is played on this remote is from somebody who plays it.
