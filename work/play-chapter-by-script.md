title: Play a chapter from start to finish by script
area: testing
rank: 44
size: 3h
state: open
needs: pages-engine mission-engine
skills: rust, testing
files: core/crates/guns-tools/src/
---
## Why

With many hands in the story, somebody will break a page. We need to know in minutes.

## Good looks like

`guns play N FOLDER [well|badly|idle]` goes through every page and flown part with a scripted player, takes a picture of each, prints `end of chapter N`, and fails if it is stuck for two minutes of game time. `tools/gate --chapter N` already calls it. It says so plainly when the chapter's file is not there.

## Prove it

It passes on chapter 1 as it stands; break a page on purpose and it fails, saying where.
