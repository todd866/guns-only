# Guns Only: start here

**Apple TV first. A children's game about exploring Alaska together.** It opens in a dogfight over the winter country: whoever is shot down comes down by parachute, is picked up and drives on, and the main menu leads to everything else. On the air base either young adult can run across the ramp, take a vehicle or go flying. Keep the same two people and their places through every activity. The wider world comes later. Keep the opening grounded and leave the story in the background.

Keep one Guns Only icon on Apple TV. Use the existing tvOS bundle identity for approved installs. Keep experimental builds off the device until integrated.

Design and test the couch co-op journey first. Keep solo play with one remote, Mac and browser play working. Read [the plan for the television](docs/game/apple-tv.md) and [the couch rules](docs/game/couch.md) before choosing a job.

Keep Guns Only free and open source across Apple platforms. Preserve accurate physics at every quality level. Check cockpit, cabin and split-screen sightlines using [vehicle art](docs/game/vehicle-art.md). Follow the [release plan](docs/game/apple-release.md). Keep the name Guns Only for release. Read [what the game is](docs/game/README.md) once.

## Take a job

    tools/work                                # what is ready, what a player will notice first at the top
    tools/work brief ID                       # everything you need for one, and the commands to do it
    tools/work claim ID --as NAME             # or: claim next. NAME is any label; no personal or machine names
    cd "$(tools/work start ID --as NAME)"     # a worktree and a branch of your own; work only there
    tools/work finish ID --as NAME --proof "what you ran and what it showed"

No job fits? `tools/work new ID` makes a card. [work/README.md](work/README.md) says how to write one.

## Build, test, look, fly

From `core/`. The first build takes many minutes; `target/quick` is the one to use.

    cargo test --locked --workspace --profile quick
    cargo build --locked --profile quick -p guns-tools
    ./gpu-env target/quick/guns fly OUT 960x540             # flies the demo by script and keeps pictures
    ./gpu-env target/quick/guns world all OUT               # the jet over the land; also: land, sky, jets, shot
    ./gpu-env target/quick/guns player OUT                  # every activity as the player meets it, on a few sheets
    ../tools/gate                                           # what every job must pass; --full for changes in core/
    ../tools/gate --pictures before                         # before you change what is drawn; then: after

Do not run `cargo fmt`: no setting matches the code, and it rewrites more than half of the files. Lay new code out like the lines around it, up to about 125 across.

`gpu-env` draws in software where there is no graphics card. Leave it out on a Mac. Look at every picture you change; say on the card what you saw. The Mac, Apple TV and web shells build in `.github/workflows/native.yml` and `web.yml`.

## Rules that matter

1. **The repository is public.** No names of real people, keys, machine names, paths outside the repository, or copied text. Whoever leads keeps private notes: nothing from them goes into a card, a commit, a comment, a test or a file name. `tools/gate` looks for it.
2. **Combat is the owner's to decide.** He has decided these: the guns-only dogfight, one aircraft against another with the gun, is the game's standard mode; the attack helicopter fights machines without people in them, with its gun and with rockets; the race with captured drones is a party game where nobody is hurt. Any other weapon, and anything wider, waits for him. Leave the rest of the marked gap.
3. **Your worktree, your branch, your files.** Stage by name, never `git add -A`. Never `git stash`: it is shared. If the brief warns that somebody else is in a file, add a new file instead, or make your change small and late.
4. **Do not push, merge or deploy.** Whoever leads does, as below: a merge to `main` publishes the site.
5. **The simulation is exact.** Steps of 1/120 s, no clock, maths through `guns_core::math`. Pictures, words and sound never change it.
6. **Say how sure you are.** A number a player could take for true goes in [facts.md](docs/game/facts.md) with its source. A speed measured without a graphics card is not a measurement.
7. **Playable with one thumb on a television remote,** and in the [budgets](docs/game/budgets.md).
8. **Tests and browsers run with no window and no sound.** Close what you open.
9. Do not weaken a test or the gate to pass it. If one is wrong, that is a finding: write it on the card.

## Landing a branch: for whoever leads

`main` is protected. It takes a branch only by pull request, brought up to date with `main`, and with both required checks green on that exact commit: *Deterministic, content, and unit contracts* and *Published browser and HUD smoke*.

1. Read the branch. Look at its pictures. Before any install or release draw `guns player`, `guns opening` and `guns out` and look at every picture: is the view level where it should be, is anything huge, dead, empty or unreadable? What a rule can find goes into `tests/player_sees.rs`, so that it is found the next time without looking. `git log -p origin/main..BRANCH` must hold nothing private in **any** commit, not only the last: what is pushed cannot be taken back.
2. `git fetch`, merge `origin/main` into the branch, then `tools/gate --full`.
3. Push the branch and open a pull request. Branches called `native-…` also build the Mac, Apple TV and web apps: look at those too.
4. When the checks are green, merge. If `main` moved meanwhile, bring the branch up to date and wait again. Do not go round the protection.
5. The merge runs the checks on `main` and then publishes guns-only.com. Open the site and fly it.
6. Set the card of a branch that was `underway` to `done`, and remove the worktree. Turned down? `tools/work reopen ID`.

## Where things live

| | |
|---|---|
| `core/` | the game, in Rust: [core/README.md](core/README.md) has the crates, conventions and picture tools |
| `apps/` | thin shells for web, Mac and Apple TV |
| `docs/game/` | what the game is, voice, facts, budgets, [how to add content](docs/game/content.md) |
| `work/` | the board: one file a job |
| `tools/work`, `tools/gate` | the board's tool; the checks |
| everything else | the old browser game, still live at `/classic.html`, and RC Odyssey at `/rc/`. Do not touch it for a job on the new game. Its rules, and the release path: [docs/old-game/working-rules.md](docs/old-game/working-rules.md), [docs/release-pipeline.md](docs/release-pipeline.md) |
