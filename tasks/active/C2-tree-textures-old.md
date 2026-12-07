# C2-tree-textures-old

- **Owner:** C2 (session started 2026-12-07)
- **Goal:** trunk and leaf textures go back to the old look (the original wood and leaves painting from before the review); everything else stays.
- **Areas / files I will touch:** `src/render.rs` (only the wood and leaves arms of `pixel`), `docs/systems/block-textures.md`, `CHANGELOG.md`.
- **Dependencies / overlap checked:** C3 lists `src/render.rs` (meshing); C1 horizon: no colour changes. No overlap with the painting code.
- **Branch:** `claude/tree-textures-old`

## Acceptance checks

- [ ] Wood and leaves painted exactly as in the original code
- [ ] `cargo test` passes (leaf hole share test)
- [ ] Not tested on a phone

## Plan

1. Restore the two arms, test, PR.

## Status

- Done: claimed.

## Next steps (so anyone can continue)

- Start from the plan.
