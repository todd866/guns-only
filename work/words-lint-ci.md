title: The gate in the public checks
area: testing
rank: 260
size: 1h
state: done
needs:
skills: yaml
files: .github/workflows/native.yml
---
## Why

A card can be broken from anywhere, and only the public checks see everything.

## Good looks like

`tools/gate` runs in the native workflow as a job of its own, so its answer comes in under a minute and a broken card hides no test.

## Prove it

`python3` runs it in a clean clone with nothing else installed.

## Done

The gate ran by itself in a fresh shallow clone with nothing but git and python3 on the path, in half a second. It has not run on GitHub yet.
