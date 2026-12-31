# Method credit

The physically based piston-engine synthesis method in `guns-engine` — per-cylinder gas pressure, temperature and mass
with crank-angle valve flow, Wiebe-style combustion heat release, and one-dimensional pressure-wave propagation through
headers, collectors, mufflers and tailpipes driven by vehicle load — was inspired by **Firing Order**:

- **Project:** Firing Order (<https://github.com/Meenic/firing-order>)
- **Copyright:** Copyright (c) 2026 Meenic
- **Licence:** MIT License (confirmed from `LICENSE` in the repository on 25 December 2026)
- **Date read:** 25 December 2026

Our implementation in Rust (`core/crates/guns-engine/`) and formal passivity / firing-order proofs in Lean 4
(`core/lean/EngineSound.lean`) were written from scratch for Guns Only without copying, running, or vendoring code
from Firing Order.
