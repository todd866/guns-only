title: Build chapters that are not yet public
area: tools
rank: 19
size: 2h
state: open
needs: pages-engine
skills: rust, tools
files: core/crates/guns-app/ .gitignore
---
## Why

The whole story is private until the owner approves it, this repository is public, and people must still be able to build and test it.

## Good looks like

The game builds with or without chapter files kept outside the repository, found by an environment variable at build time. A build without them knows nothing of them: no words, no gaps on screen. The public web build is made without them.

## Prove it

Build both ways; search the public web build for a line from a private chapter.
