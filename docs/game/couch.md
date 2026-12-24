# Two to four people, one television

**The rule:** pick up a second controller, press a button, and you are in. No lobby, no screen of settings, no picture cut
into pieces until a job really needs it.

## What people do together

1. **The hoist, two people, one picture.** One flies and the other works the hoist, and together they pick their own rescuer
   up out of the water. A minute and a half, then they change seats and do it again. This is built.
2. **Backing a C-17, two people, one picture.** One drives and the other stands on the ramp and talks. The picture is what the
   talker sees, so the driver's left is on the right of it. They change places after each go. Two on one keyboard work too.
   This is built.
   **Towing a jet** is the same idea forwards: one drives the tug, the other walks at a wing tip and has one word, stop. Where he
   walks ten feet of room will do, and everywhere else it is twenty-five, so he has to run.
3. **One radio between two jets, two people, one picture.** Nobody may talk, on the sofa either. One signs with his hands and the
   other picks what he took it for; nobody can see which. At the end every hand is seen again with what it was taken for. They
   change places after each round. This is built.
4. **A rejoin for two,** half the screen each. One leads a turn, the other cuts the corner and comes up beside him. About a minute, then they
   change about. This is built. Three and four take turns at it; a jet each for four waits for a scene that needs it.
5. **Photographs.** One flies the jet, one stands on the hill with the long lens. (next)
6. **The trainer.** Student and instructor, and the controls really change hands. (when there is one)

Flying against each other is not built. The training fight with Halo is for one, but its rules take any two:
see `core/crates/guns-app/src/duel/OPPONENTS.md`.

## The rejoin for two

The leader's job and the other's are both out of the book that [facts.md](facts.md) names for joining in a turn. One leads: thirty degrees
of bank, 300 knots, and smooth. Two joins: about thirty knots faster, low, on the inside, and past behind the leader if that was too
fast. Every second go starts too fast. The end puts both of them beside the book.

- **The leader sees it and has to say it.** The book has him watch the other all the way in, and only he is shown how fast the other is
  coming and what the book allows. They sit beside each other, so he says it aloud, in his own words: there is no button for it, and
  the game puts no words in anybody's mouth. It begins when he turns. Say nothing, and the other finds out late. The end shows how
  fast he came at 3,000, 2,000, 1,000 and 500 feet. Keeping the figures from the other is ours. (judgement)
- Two jets, so anybody can spoil it for the other: a leader who rocks about is hard to join. Touch, and both go down and it begins again.
- The leader may turn the other way from the one he was told. The rules turn with him.
- Somebody new has easy flying: lean, and let go. Beside a leader who turns, letting go turns with him.
- We begin nearer than the mission for one does, and near enough counts as beside him, so that it stays short. (judgement)
- Alone, the computer has the other jet, there is one picture, and the figures are on it whichever jet it is.

## What a picture each costs

Measured on one Tesla T4 (a data-centre card) on 23 December 2026, two runs, the scene drawn at 1920x1080 in all. Milliseconds of the
card for 95 pictures in 100, over the canyon, low over forest, and in the cockpit:

| Pictures | Card | Against one | From one picture to the next |
|---|---|---|---|
| 1 | 3.8 to 6.2 | | 4.3 to 7.1 |
| 2 halves | 4.6 to 6.5 | 1.0 to 1.3 | 5.6 to 8.5 |
| 4 quarters | 4.4 to 6.9 | 1.1 to 1.4 | 6.9 to 10.3 |

At the Mac's setting, which has more in it: two cost 1.1 to 1.6 times one, and four 1.6 to 1.7. The processor does about three times the work
for four. **None of this was measured on an Apple TV or a MacBook Air,** and a T4 is several times as fast as either, so read the "against
one", not the milliseconds. If one picture takes such a machine 12 ms, two will take it 12 to 16 at the television's setting. That is inside
the 16.7 it has, with little to spare. A chip that makes its pictures in tiles may pay more for each extra one than a T4 does.

So: two halves are safe to offer. Four quarters should be flown on the device before anything is built on them. If a machine falls behind, the
scenes are drawn smaller, counted apart from the picture for one, which comes back at its own size.

## One procedure, and nothing else

The hoist is one short scene that goes by a real book, a public hoist manual; [facts.md](facts.md) names it. Where there is a
book we build from it, and what is not in it is not simulated.

| | Pilot | Hoist operator |
|---|---|---|
| Coming in | "We are on final approach." | "Copy final approach. I have the target area in sight." |
| Finding him | flies the way he is told | "Forward fifty, forty, thirty ... stop your forward. Right five, four ... stop your right." |
| Hook | keeps still over him, about 50 feet up | cable out; "Ten, five, four, three ... in the rescuer's hand." |
| Off the water | holds; "Power is good." | "Taking tension." Lifts him ten feet and **stops**. "You have the load. How's your power?" |
| Up | holds | waits for his second signal; winds in; stops for a swing and pushes the cable against it; "on safety" |

- The picture is what the operator sees, looking down from the door with the nose at the top. A pilot often cannot see the target and flies
  on the operator's words, so nobody is shown less than they would have.
- The operator's buttons are the real words. The stick says which way, and the count that follows is the real distance in feet.
  A makes the next call, for either seat, and shows what it is.
- The aircraft moves the top of the cable, and the cable pulls on the aircraft. A rough pilot starts a swing.
- Seats are changed by two people on a sofa: one asks and the other says yes. In the air an operator never takes the controls, so nobody
  says "I have control".
- With more than two, somebody new gets in each time round.
- At the end it says which calls were made, how far he swung and whether they stopped at ten feet. There is no clock to beat.

## The first time

Each person has two to four things to try, one at a time under their own heading, with their own button drawn. Doing one ticks it, in any
order. Nobody is stopped, and left alone it shrinks. It comes once for a seat: the first person's is kept, a guest's until they leave.

If only one person is there, the computer takes the other seat, whichever it is.

## Plumbing

- The shell reports every controller it has, each with a number of its own and what model it is. It decides nothing.
- `guns_app::couch` gives them places, 1 to 4. A place belongs to a person until the game ends: when a battery dies the
  computer takes over that job, and the same controller, or any spare one, takes the place back.
- **A second controller or a second person?** One person often has a pad and a remote. In something for one, a press on
  another controller while the first is in use is a second person. When the first has been left alone for six seconds, or for half a second
  if one is the remote and the other is not, it is the same person who has changed controllers. In something for two it is always a second person.
- Anybody can open the menu and choose in it. Help belongs to a person: one may fly with all of it and another with none.
- Everything reaches the simulation through its fixed steps, so the same presses give the same flight.

## What the machine allows

- An Apple TV takes up to four Bluetooth controllers, but **only one while a Bluetooth headset or speaker is connected**
  ([Apple](https://support.apple.com/en-us/111099)). The Siri Remote is a controller here too, so a remote and one pad are always enough for two.
- A "buddy controller" set up in tvOS makes two controllers into one before the game hears of it. They then count as one person.
