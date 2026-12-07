# Worker task coordination

Sami assigns work to the Claude workers (currently C1–C4, with additional workers possible). Workers may operate in parallel, so task ownership and file overlap must be explicit. Every worker currently doing repository work must have its own claim file in tasks/active/. If a worker has been assigned work but has not claimed it yet, it must claim before editing code.

## Before starting

1. Pull the latest main.
2. Read CLAUDE.md, relevant docs and every task in tasks/active/.
3. Create and commit a claim copied from TEMPLATE.md before implementation.
4. List exact files and shared systems likely to be touched.
5. If any active claim overlaps those files or a tightly coupled system, stop and ask Sami to resolve ownership.

## Parallel work rules

- A worker owns only the task and branch assigned to it.
- Different task names do not guarantee non-overlapping work; compare actual files and shared interfaces.
- Do not edit another worker's claim file.
- Shared hotspots (for example src/lib.rs, src/material.rs, shader bindings, world loading and save formats) require explicit coordination before concurrent edits.
- Keep branches based on main; do not stack feature PRs.
- Push progress and update the claim at milestones and before usage limits.
- A worker must not merge another worker's branch or silently absorb their changes.
- Sami resolves priority, ownership and integration conflicts.

## Claim lifecycle

A claim describes one bounded task. Keep Status and Next steps current. Delete the claim in the task's PR when the task is integrated. A stale claim can be taken over only under the rule in CLAUDE.md, with an explicit handoff recorded.

## Integration

The task owner checks their change against the latest main, runs required tests and opens a PR. Any worker integrating multiple branches must inspect the combined diff and rerun relevant tests. ChatGPT may review proposals, diffs, screenshots and integration evidence independently; it does not coordinate or implement worker tasks.
