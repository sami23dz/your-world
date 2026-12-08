# C3-rivers

- **Owner:** C3 (session started 2026-12-08)
- **Goal:** In a new-land world, rivers start in the mountains, run downhill with waterfalls, widen, and reach the sea.
- **Areas / files I will touch:** src/generate.rs, src/generate/land.rs, new src/generate/rivers.rs, docs/, CHANGELOG.md
- **Dependencies / overlap checked:** only C3-optimization.md active (claims no files)
- **Branch:** `claude/rivers`
- **Sami decided:** real planned rivers (not faked); existing new-land worlds may change; a current that pushes the player can come later.

## Plan

1. Trace rivers downhill from mountain springs on a coarse grid; cache paths per spring so chunk order never matters.
2. Carve beds, banks and waterfalls in land_column; classic worlds untouched.
3. Tests (water never runs uphill), screenshots, timing, PR.

## Status

- Starting.

## Next steps (so anyone can continue)

- Follow the plan on the branch.
