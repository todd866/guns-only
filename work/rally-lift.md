title: Let a buggy lift two wheels without tipping its shadow
area: world
rank: 94
size: 1h
state: underway
needs: rally-heath
skills: graphics rust
files: core/crates/guns-app/src/wheels/mod.rs core/crates/guns-render/src/life/road.rs
branch: native-rally-couch
---

## Why

Leaving the gravel on two wheels tilts the whole shadow with the
buggy. Where it meets the bank the shadow ends in a sharp line.

## Good looks like

The chassis can roll freely. The shadow follows the supporting
slope. Only tyres under load darken their patches and press plants.

## Prove it

Lift each pair in turn. Compare the buggy on gravel, through the
bend and on the grass. Check both graphics budgets and the full gate.

## Review

At 18.9 m/s in the scrub both right tyres carried no load. On both
graphics settings the straight cut across the bank is gone and the
shadow continues downhill while the right wheel hangs clear. The
gravel and turn images matched their earlier copies byte for byte,
as did the five stage images. All three buggy wheel load samples
and speeds were unchanged.
