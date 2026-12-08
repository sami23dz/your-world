# C2-autocomplete

- **Owner:** C2 (session started 2026-12-09)
- **Goal:** while typing in the command line, tappable suggestions appear (command names, then block names, times, biomes); tapping one fills it in.
- **Areas / files I will touch:** `src/console.rs`, `src/commands.rs` (a suggestion function only), `docs/systems/commands.md`, `CHANGELOG.md`
- **Dependencies / overlap checked:** C1-break-cracks, C3-optimization, C3-waterfalls: none touch the console or commands.
- **Branch:** `claude/autocomplete`

## Acceptance checks

- [ ] Typing "ti" shows a "time" button; tapping it fills "time "
- [ ] After "setblock 0 0 0 " block names are suggested
- [ ] Tests pass; desktop screenshot; phone not tested

## Plan

1. `suggest(registry, blocks, line)` in commands.rs with tests. 2. Row of buttons in the console panel, refreshed when the text changes.

## Status

- Done: claimed
- Not tested: phone

## Next steps (so anyone can continue)

- Build the suggestion function, then the button row.
