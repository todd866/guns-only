# What is overheard

A truck has a radio in it. The stations go on whether or not anybody listens, so somebody who gets in hears what is being said by then. It stops nobody and asks for nothing. A bulletin that somebody has heard, which is three fifths of it or more, is never sent again. When a station has nothing left to say it hums.

Hold the control for the view (R3, PLAY / PAUSE or C) to turn the dial: each station, then off. A short press changes the view, as ever. On a phone it is a tap on the name of the station. There are no words from it while the game is paused or while somebody is on foot. HELP AND BUTTONS has a line that takes the words off the screen.

The same player will do for a television in a room: a station in a file called `tv-…` is on no dial, and waits for a room to put it in.

## A station

One text file, beside [the mail](inbox.md): `radio-harbor.txt` is the station `harbor`. The two that come with the game are in `core/crates/guns-app/tests/inbox/`.

```
name: HARBOR RADIO

[morning]
days: 1-3
needs: not opened:2/key
about: van-3

DEE: Good morning. It is forty one degrees.
... 2
DEE: Somebody has lost a dog.
```

A bulletin is `[a-name]`, its headings if it has any, a blank line, and what is said. A line begins with a NAME and a colon, or goes on with whoever spoke last. `...` is a gap, with its seconds after it. How long a line takes is worked out from its letters.

| Heading | |
|---|---|
| `days: 2-4` | The days of the campaign it is sent on. `2-` has no end, and `2` is one day. Without it, any day. |
| `needs`, `gives`, `about` | As for a message. `gives` are marks for having heard it. |

They share the marks of the mail. `heard:harbor/morning` is one, for whatever comes of it: a message, or another bulletin.

`guns inbox FOLDER` reads the stations over with the mail: a mark that nothing gives, a bulletin that is never sent, one of more than a minute, and letters that cannot be drawn.

## Voices

There are none yet. `Radio::speaking` in `core/crates/guns-app/src/radio/mod.rs` gives the name of the recording that belongs to the line being said, `harbor-morning-1` for the first, and how many seconds into it we are. The set they would come out of is `Dial` in guns-audio. A line then takes as long as its recording.

There is no music either. Nothing in guns-audio makes any that somebody would leave on.
