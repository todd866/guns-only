# Adding content without touching the core

What can be added today, what is agreed but not built, and how each is checked. **Built** means code reads it. Do not invent a second format for any of these.

| You want to add | Where | State |
|---|---|---|
| A line, and when it is said | `core/crates/guns-app/src/mission/words.txt` | built on `native-game` |
| A radio exchange | the same file, moments called `radio.` | format agreed; nothing plays a sequence yet: job radio-exchanges |
| A mission | an entry in `core/crates/guns-app/src/mission/list.rs`, and its words | built on `native-game` |
| A place | a constant beside the mission that uses it | built on `native-game` |
| An errand | one text file in `core/crates/guns-app/src/foot/errands`, and its places in `places.txt` there | built |
| Something that stands on the map on some days, or is missing | a `props-NAME.txt` beside the mail: [props.md](props.md) | built |
| A page of the story | one text file a chapter | direction agreed; not built: job pages-engine |

`tools/gate --words FILE` checks a words file. [examples/words.txt](examples/words.txt) is a small complete one.

## A line and its trigger

    [photo] DOT
    good top look | You looked. They don't always look.
     | It's a picture of a jet. I'll say that for it.

`[moment] WHO`, then `conditions | words`. A line may be said when all its conditions are true; `!top` means not. The line with the most conditions wins, unless it was said a moment ago. `once` keeps a line for one time in a player's life. The conditions are explained at the top of the file, and the gate refuses one that is not. `[photo]` must have a line with no conditions, and most moments should. **Rewording a `once` line makes it a new line** to a player who has heard it.

The teaching layer (`teach/words.txt`, branch `native-learn`) has a simpler file: `[moment] WHO`, then plain lines that take turns, with no conditions. The gate checks that too.

A new moment or a new condition needs a line of code that raises it. Say so on your card if the code is not there.

## A radio exchange

One moment a turn, numbered in the order they are spoken. Conditions work as above, so the answer can depend on what the player did.

    [radio.ops-check.1] HALO
     | Lodger, ops check. One's nine two.
    [radio.ops-check.2] YOU
    joker | Two's joker.
     | Two's same.

Keep it to six turns. Numbers change with the runway and the wind: write them in words, as they are spoken, and put any that must be true in [facts.md](facts.md).

## A mission

An entry in `list.rs`. Worked example, the photograph pass:

    Mission {
        id: "topside",                    // never shown, never changed: saved games know it by this
        title: "TOPSIDE",
        craft: Craft::Raptor,
        map: "west",
        sky: TimeOfDay::Evening,
        start: Start { at: [-43_251.0, -18_232.0], height: 868.0, heading: 126.0, knots: 420.0, damp: 1.0 },
        task: Task::Photographs(Spotter { at: DOT, eye: 1.25, other: SHEEP, asks: &[Ask::Top, Ask::Burner, Ask::Look] }),
        medals: [[45.0, 60.0, 74.0, 88.0]; 2],   // bronze, silver, gold, best; for hands, then for the remote
        company: &[Visitor { name: "spotter", at: DOT, heading: 1.15, room: 16.0 }],
    }

Then its words in `words.txt`: `[brief]`, `[arrive]`, one `[do.…]` for each thing you ask, `[done]`, `[crash]`. Places, runways and aircraft belong to the mission and never to the code that flies it. A mission of a kind that exists needs no other code; a new kind of `Task` is a job of its own. The fields of `Spotter`, the medal numbers and the kinds of task may still change before that branch lands.

Before you write one, answer on the card: what one new thing does it teach, who says so and what do they want, what is the joke, how does doing badly bend it, and how does somebody with only a television remote do it?

## A place

East and north in metres from the middle of the map; heights come from the ground, never typed. Name what it is for:

    /// On the lip of the meadow, where the valley bends round the hill. The evening sun is behind it.
    const DOT: Place = [-39_428.0, -22_322.0];

Check it by drawing it. Real places move when the real map of Alaska lands (branch `native-alaska`), so write down what must be true of the place (which side of the river, what it can see) and not only the numbers.

## An errand

**Built.** From somewhere to somewhere else, by truck and on foot, for somebody. One text file each:

    title: TO THE JET
    asks: THE DUTY DESK
    says: The truck's wanted at the ramp. Leave it by the road, and walk out to your jet.
    from: gate-road
    by: truck
    to: ramp-road
    by: foot
    to: own-jet
    gives: flight alaska-ramp-06

There may be any number of `by` and `to`. `gives` is `nothing`, or a flight by the word the address bar uses for it. Places are in `places.txt`, which says how to write one. Give the file its line in `ERRANDS`, in `errand.rs`, and run `guns errands`: it finds the way as a player would have to, and says what cannot be reached.

A gate stands wherever the way passes a place of the kind `gate`. **Nothing about a gate, a building or a routine may be taken from how a real base is run.**

## A page

**Agreed, not built; the words may change when the reader is written.** One plain text file a chapter, in the style of `words.txt`. This one is invented to show the shape:

    [page 1]
    panel wide CREW-ROOM-DAWN
    CAP | ~~The squadron commenced operations.~~ Somebody found the kettle.
    MARSH | It's not broken. It's resting.
    tap kettle
    [page 2]
    panel wide KETTLE-CLOSE
    choice wait | Give it a minute.
    choice kick | Help it.
    [page 3]
    fly start-and-taxi

`CAP` is the narrator; `~~struck~~` words are drawn struck out. Art is a **name**, looked up in code: behind it is a place, and people with a pose and an expression. Writers never name shaders or files.

**Real chapters do not go in this repository** until the owner approves them. The job private-content makes the game able to build with them from outside it.
