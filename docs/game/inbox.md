# The mail

A day of a campaign can begin at a desk. MAIL is in settings, under IN THIS GAME, once the first flight is done.

## Where the game opens

The first time, it opens in the first flight. When that is over he can land, be put on the ground, or stay up. After that it opens with a line about today, over a picture of where he left off, and three things: FLY, which is lit and is one press, the day from where he is in it, and everything else. A day's flight ends the same way, with how it went and then the way home, the same again, or the next day. A mission has those under its results. Whoever flies about is never asked. `guns front OUT 1280x720 pad` draws it. Free flights have nothing to do with it.

FLY is lit when the page opens: one press and the day's flight begins, whatever has or has not been read. Mail is never thrown away. What was deleted leaves the list, and SEARCH still finds it. There are no scores, and nothing says that one message matters more than another.

## Where the days are

A first week of neutral days comes with the game, from `core/crates/guns-app/week/`. Each day is another sort of flight, and uses something from the one before. After Sunday it is Monday again, with nothing read and other things to fly. (`tests/inbox/` has three shorter days for tests.) A campaign's own are `core/assets/inbox/day-001.txt`, `day-002.txt` and so on, which take the place of those and have a record of their own in the save. That folder is not in this repository. The apps read it if it is among their files, and the web build sends it as one file, `mail`, fetched with what the game opens with.

**Anybody can read what is in a build.** So `tools/private-mail` stops the web, Mac and TV builds when that folder has anything but the sample in it. Set `GUNS_PRIVATE_DAYS=1` to let days and stations through. Questions, pieces and events never go through.

A day without steps is over once its flight has gone on for a minute. Somebody who goes to something else before that has the day still to come. The next time somebody opens the mail it is the next day there is a file for.

## A day

```
[fridge]
from: Squadron bar
to: All pilots
subject: Fridge
at: 08:05
replies: It is mine > claimed; Not mine

The fridge is cleaned out at noon.

[fridge/list]
name: WHAT IS IN IT

One blue box.
```

A message is `[a-name]`, its headings, a blank line and what it says. An attachment is `[a-name/another]` under its message, and has only `name:` and `about:`.

| Heading | |
|---|---|
| `from`, `to`, `subject`, `at` | Each message has all four. |
| `needs: claimed, not trained` | It comes only if all of these are so. |
| `gives: seen, flight alaska-low` | Marks for having opened it, and something to fly, by its name in `Go::WORDS` (menu.rs). |
| `replies: Yes > said-yes; No` | Buttons, each with the mark it gives, if any. A reply called Delete also deletes. |
| `must: yes` | A chore. FLY shows this first with its button lit, and the next press flies. |
| `about: a-question` | It says something about one of the questions. The player is not told. |

Marks are kept for good, each with the day it was given, so old mail stays as it was. `opened:fridge`, `answered:fridge` and `deleted:fridge` are marks as well, and `opened:3/fridge` is the one from day 3. `heard:harbor/morning` is a bulletin that somebody has heard: [radio.md](radio.md).

## Before the first message

| Line | |
|---|---|
| `when: FRIDAY 0930` | What the front page says of the day. Without it, the day's number. |
| `steps: …` | The day from door to door: below. |
| `later: alaska-trail, alaska-push` | What is flown instead the second time the week comes round, the third, and then the first of these again. Only the week that comes with the game does come round. |

`{flight}` in a message is the name of whatever the day's flight is.

## From door to door

A day may say how it goes, in a line before its first message:

```
steps: drive gate-road desk; mail; walk own-jet; fly; drive home
```

| Step | |
|---|---|
| `drive gate-road desk` | By truck to the last of these, and through the others. |
| `walk own-jet` | On foot. |
| `mail` | To the door called `door`, and the mail is behind it. `mail other-door` is another. There is no room inside yet. |
| `errand to-the-jet` | An errand from `core/crates/guns-app/src/foot/errands/`, which has to begin where he is. |
| `fly` | The flight that the mail gives. `fly alaska-low` is that one. |

The places are in `places.txt` there. A day begins at `home`. After the flight he is where the truck was left. One flight to a day.

THE DAY is under FLY AND MORE, on the ground, and begins the day or goes on with it. Once it has begun, IN THIS GAME in settings has it: at every step STRAIGHT TO THE FLIGHT and END THE DAY, and holding the button does the first of them. After the flight, or in the middle of it, ON WITH THE DAY is offered there, and under the results of a mission. Which step he is at is saved, and the next visit begins there. A day with steps is over when the last of them is done or somebody ends it. FLY in the mail leaves the way there out. A day without steps is mail and a flight.

## Reading it over

`guns inbox FOLDER` says what is wrong, with the day and the line, and fails if anything is:

- A day that does not read, two messages with one name, letters that the game cannot draw.
- A mark that is needed and never given. A message that would vanish while somebody looks at it.
- A day on which somebody could be left with nothing to fly. Every mixture of marks is tried, even some that nobody could have.
- A step that cannot be done from where the last one ended, on the real roads and round the real buildings. A flight more than two presses away, or a day that cannot be ended.
- Anything too long for one page of a phone, either way up.
- More than three days with a chore, more than one chore in a day, or a chore that is about a question.
- With `questions.tsv` in the folder (a line of headings, then a name, a tab and the question): a question with fewer than three pieces, or all of one kind. Mail, attachments and [stations](radio.md) say for themselves what they are about, and so count by themselves. So do the lines of `pieces.tsv`, if there is one.

`pieces.tsv` lists what there is outside the mail: a line of headings, then the question's name, the kind of place, where it is and what is there, with tabs between. The kinds are `board` (a noticeboard) and `sight` (seen from the air or the road), and `radio` and `tv` for what is not written yet.

```
question	kind	where	what
van-3	sight	Lake Hood, by the float planes	a van with a 3 on its door
```

`guns inbox pictures OUT 1920x1080 pad FOLDER` draws it. A phone is `780x1688 touch`.

## What happens, and who says so

`timeline.tsv`, beside the days, lists each event once: a line of headings, then the day it happens, its name, what is true, and the channels that show it, with tabs between.

```
day	event	what	channels
1	van-out	Van 3 is at Lake Hood	radio:road/roads, mail:1/van, mail:1/van/log, sight:2/van-3
```

A channel is `mail:DAY/message` or `mail:DAY/message/attachment`, `radio:station/bulletin` or `tv:station/bulletin`, and `sight:DAY/prop` or `board:DAY/where` with the day it is there from, which has to be a day with a file. What is seen has to be in a [props file](props.md), by its name, and be there on that day. The checker reports an event that is shown nowhere, a channel that does not exist or is never sent, and one that speaks before the event.

`guns day OUT 1280x720 pad` goes through the first day by script and keeps pictures.
