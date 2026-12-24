# The board

One file a job. The file name is the job's name. `tools/work` reads them; `tools/work -h` explains the commands.

    title: What it is, in a few words
    area: missions | teaching | world | helicopters | awacs | sound | pages | people | remote | access | speed | web | testing | tools | decision
    rank: 120            lower comes first: order by what a player will notice first
    size: 1h | 2h | 3h   for one agent. Split anything larger
    state: open | underway | blocked | done
    needs: other-job     jobs whose results must be here first
    skills: rust, words
    files: core/crates/guns-app/src/hud.rs      what it will touch; the tool warns of others in the same place
    branch: native-x     only when underway outside the board
    because: ...         only when blocked
    ---
    ## Why
    What a player gets.
    ## Good looks like
    What is true when it is done. Decisions already made, and what is not wanted.
    ## Prove it
    The command, picture or reading that shows it.

**A good card can be done by somebody who has read only the card, AGENTS.md and the pages it names.** One result, no "and also". If two people could disagree about whether it is done, the last part is not finished.

**States.** `open`, `blocked` and `done` are written in the card and travel with the branch. Who holds a job is not in the card: it is a git ref, `refs/work/ID`, seen at once by every worktree of the clone. A claim lasts six hours unless renewed. A job that needs another is ready only when that other's card says `done` in *your* checkout, which is when its work is there too.

**For whoever leads.** AGENTS.md says how to land a branch. `tools/work list` shows finished branches waiting. Read the branch, run `tools/gate --full`, merge it. If you turn it down, `tools/work reopen ID`. When a branch marked underway lands, change its card to `done`. Agents in another clone cannot see claims: claim for them, and paste them the brief.
