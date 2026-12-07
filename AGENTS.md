# AI agent entry point — read this first

This file is the lightweight starting point for every AI agent working in Your World. Do not read the entire repository or every Markdown file by default. Follow the task-specific reading path below.

## Project in one minute

Your World is an Android-first, mod-first voxel sandbox built with Rust, Bevy and Wasmtime. The base game is designed around a void/core with a bundled default cube-world mod. Android is the first target; PC comes later. Sami owns product decisions, task assignment and final approval.

## Mandatory startup sequence

1. Read this file.
2. Read `CLAUDE.md` for worker rules, parallel-work rules and ChatGPT's independent reviewer role.
3. Read `tasks/README.md` and inspect **all filenames and contents** in `tasks/active/` to avoid overlapping work. This is mandatory before editing.
4. Read only the documents directly relevant to your assigned task, using the routing table below.
5. Inspect the actual code/files you need. Do not preload unrelated systems, history or review archives.

## Read only what the task needs

| Task area | Read these documents |
|---|---|
| Game vision, gameplay, features or scope | `docs/game-design.md`, relevant section of `docs/roadmap.md` |
| Architecture, dependencies, app lifecycle or cross-system design | `docs/architecture.md`, relevant system docs |
| Rendering, textures, lighting, water, terrain or UI appearance | `docs/visual-direction.md`, relevant `docs/systems/*.md`, relevant review(s) if the system has prior findings |
| Android performance or optimization | `docs/performance-budget.md`, relevant architecture/system docs, relevant active claims |
| Tests, regressions or feature acceptance | `docs/testing-strategy.md`, `docs/quality-standards.md` |
| Mod API, mod loading or mod compatibility | `docs/mods.md`, `docs/architecture.md`, relevant code/docs |
| Saving, world persistence or time | `docs/systems/saving-and-time.md`, relevant architecture docs |
| Horizon / distant terrain | `docs/systems/horizon.md`, `docs/visual-direction.md`, relevant review(s) |
| Architectural decision with long-term consequences | `docs/decisions/README.md` and directly relevant ADRs |
| Independent review requested | `docs/review-process.md`, relevant design/system docs, exact diff/commit and relevant review history |

**Do not read by default:** `ClaudeChat.md`, `docs/history/`, the full review archive, unrelated system documents, all roadmap phases, or every source file. Read historical material only when the current task depends on it or Sami asks.

## Multi-worker safety

- Sami assigns tasks to multiple Claude workers (currently C1–C4; more may be added).
- Before editing, inspect every active claim. A task name does not reveal all file overlap.
- Claim exact files and shared systems in your own task file before implementation.
- If files or tightly coupled interfaces overlap, stop and coordinate through Sami. Do not assume workers share context.
- Keep your branch based on `main`; do not silently take over another worker's task or edit their claim.
- Read `tasks/README.md` for the full coordination and claim lifecycle.

## Authority and role boundaries

- Sami is the final decision-maker. Do not turn an AI recommendation or review verdict into an approved design decision.
- Claude workers implement only the work Sami assigns or approves.
- ChatGPT is an independent read/review-only partner. It may inspect source, docs, diffs, screenshots and test evidence, and write Markdown reviews/guidance when Sami asks. It does not modify source code, shaders, assets, scripts, workflows, manifests or runtime configuration.
- Automated tests, CI and real-device measurements provide verification; never claim checks passed unless they were actually run.

## Completion report

Keep reports concise and evidence-based:
- Worker ID, task claim, branch and commit.
- What changed and which files/systems were touched.
- Commands/tests actually run and their results.
- Tests or device checks not run, with reason.
- Screenshots for visual changes, using comparable capture conditions.
- Known limitations, unresolved issues and dependencies on other workers.

Do not paste entire documents or large codebases into the context when a focused file/range/diff is enough. Prefer targeted inspection and link to source paths.
