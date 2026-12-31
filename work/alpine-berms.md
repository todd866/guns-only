title: Carry rider stance and outside ski pressure into the snow
area: world
rank: 90
size: 2h
state: done
needs: alpine-lines
skills: rust, web
files: core/crates/guns-app/src/wheels/winter/ core/crates/guns-render/src/alpine.rs core/crates/guns-render/src/shaders/alpine.wgsl
---
## Why

The grooves ignore binding width and always light the same lip through opposite turns.

## Good looks like

The outside ski cuts harder and snow builds on the side receiving the spray. Board tracks distinguish edge changes from flat running.

## Prove it

Test mirrored carves, skid and switch. Inspect both sports on hardware and build web and Mac.

## Done

Runtime 979dd910 passed 100 winter tests, 5 snow sound tests, web and signed Mac build checks, lints, demo and picture comparison. Silent hardware runs verified ski and board skids, both park recoveries and a three-gate slalom win at 59.96 fps. First board fall timing missed, passed unchanged rerun. Full test suite retains two existing dogfight failures.
