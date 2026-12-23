# Two to four people, one television

**The rule:** pick up a second controller, press a button, and you are in. No lobby, no screen of settings, no picture cut
into pieces until a job really needs it.

## What people do together

1. **The helicopter, two people, one picture.** One flies and the other works the winch. Two people went into the sea from a
   boat and somebody is hurt on the ship. This is built.
2. **Photographs.** One flies the jet, one stands on the hill with the long lens. (next)
3. **A formation of two to four,** each with a part of the screen. (after its cost has been measured)
4. **The trainer.** Student and instructor, and the controls really change hands. (when there is one)

Fighting each other is not designed here: that waits for the owner.

## Why the winch needs two

Both see the same picture, so nobody can be given a secret. The jobs are tied together by the cable instead:

- The picture is what the operator sees, looking down from the door with the nose at the top. Pushing the stick up goes up
  the picture, so somebody who has never flown can fly it.
- The aircraft moves the top of the cable. The hook swings when the pilot is rough, and slowly when the cable is long.
- The operator lets out and winds in, and can push the cable a little at the door, which stops a swing or makes one.
- A low hover is quick and a high one is slow: the winch runs at four feet a second.
- Distance is hard to judge from above. When the operator calls "right", the game counts the real distance down.
- They change seats as crews do: "you have control", "I have control". It takes two presses, one from each.
- With more than two, the seats go round after each person is aboard.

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
