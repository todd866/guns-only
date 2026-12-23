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
4. **Photographs.** One flies the jet, one stands on the hill with the long lens. (next)
5. **A formation of two to four,** each with a part of the screen. (after its cost has been measured)
6. **The trainer.** Student and instructor, and the controls really change hands. (when there is one)

Fighting each other is not designed here: that waits for the owner.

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

If only one person is there, the computer takes the other seat, whichever it is.

## Plumbing

- The shell reports every controller it has, each with a number of its own and what model it is. It decides nothing.
- `guns_app::couch` gives them places, 1 to 4. A place belongs to a person until the game ends: when a battery dies the
  computer takes over that job, and the same controller, or any spare one, takes the place back.
- **A second controller or a second person?** One person often has a pad and a remote. In something for one, a press on
  another controller while the first is in use is a second person; when the first has been left alone for six seconds it is the same
  person who has changed controllers. In something for two it is always a second person.
- Anybody can open the menu and choose in it. Help belongs to a person: one may fly with all of it and another with none.
- Everything reaches the simulation through its fixed steps, so the same presses give the same flight.

## What the machine allows

- An Apple TV takes up to four Bluetooth controllers, but **only one while a Bluetooth headset or speaker is connected**
  ([Apple](https://support.apple.com/en-us/111099)). The Siri Remote is a controller here too, so a remote and one pad are always enough for two.
- A "buddy controller" set up in tvOS makes two controllers into one before the game hears of it. They then count as one person.
