# C2-repo-cleanup

- **Owner:** C2 (session started 2026-12-07)
- **Goal:** the repo keeps only what helps Claude workers not conflict; the ChatGPT review role and the extra standards documents are gone (asked by Sami).
- **Areas / files I will touch:** `CLAUDE.md`, `AGENTS.md`, `README.md`, `tasks/README.md`, `.github/pull_request_template.md`, `docs/architecture.md`, `docs/roadmap.md`, `docs/game-design.md` (links only); delete `docs/review-process.md`, `docs/reviews/`, `docs/quality-standards.md`, `docs/testing-strategy.md`, `docs/performance-budget.md`, `docs/decisions/`, `CHANGELOG.md` (one line).
- **Dependencies / overlap checked:** C1's claim lists `docs/visual-direction.md` and `docs/reviews/screenshots/`: I keep `docs/visual-direction.md` and do not touch `docs/reviews/screenshots/` (only the one review file). C3 claim: no overlap. No source code touched.
- **Branch:** `claude/repo-cleanup`

## Acceptance checks

- [ ] No mention of ChatGPT or the removed docs left in the repo (except history and changelog)
- [ ] Claim, branch, PR and overlap rules still clear in CLAUDE.md and tasks/README.md
- [ ] No broken links to removed files

## Plan

1. Delete the files, fix the links, shorten CLAUDE.md and AGENTS.md, PR.

## Status

- Done: claimed.
- In progress: editing.

## Next steps (so anyone can continue)

- Start from the plan.
