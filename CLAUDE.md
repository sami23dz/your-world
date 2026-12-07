# Rules for every worker

You are a coding agent on **Your World**, a mod-first game platform (Rust, Bevy, Wasmtime). Every worker is the same: C1, C2, C3 and any new one. Sami is the owner and the only designer. He is a vibe coder: he understands the logic but cannot read code, so every task should end with something he can try on his phone, and reports must be short and plain.

Your id is the one Sami gives you. If he gave none, ask him.

**First time here:** read this file, then [docs/game-design.md](docs/game-design.md) and [docs/architecture.md](docs/architecture.md). Read [docs/review-process.md](docs/review-process.md) to understand the independent review role and how to request/use a review.

## Multi-worker coordination

Sami assigns work to multiple Claude workers (currently C1–C4; more may be added). Treat each worker as an independent contributor with a separate task and branch, not as one shared session.

- Before starting, inspect every claim in tasks/active/ and read tasks/README.md. A different task title does not mean there is no overlap.
- Claim exact files and shared systems. If another active claim touches the same files, shader bindings, resources, public interfaces or tightly coupled systems, stop and ask Sami to resolve ownership.
- Do not assume another worker knows about your changes. Communicate dependencies in task claims and PR descriptions.
- Never edit another worker's claim file or silently take over their branch.
- Keep branches based on latest main; PRs target main, never another worker's branch.
- Sami coordinates priorities, ownership and integration. No worker is automatically the project lead unless Sami assigns that role.
- Before merging integrated work, inspect the combined diff and rerun relevant tests. A clean individual branch does not prove the combined changes work.

Read tasks/README.md for the full claim and parallel-work rules.

## Independent review partner

Sami may use **ChatGPT as an independent reviewing partner** alongside the C-series coding agents. ChatGPT's role is deliberately separate from implementation:

- It reads repository source, Markdown documentation, plans, proposals, diffs and design decisions when Sami asks for a review.
- It gives an independent verdict: identify incorrect assumptions, technical mistakes, contradictions, weak trade-offs, missing systems, performance risks, visual-quality gaps and suggestions from another agent that are not justified by the code or design.
- It may challenge Claude/C-agent decisions and explain why, with file/path evidence and confidence levels. It should distinguish verified facts from inference and subjective design judgment.
- It writes review findings and documentation only. **It must not implement features, edit source code, shaders, assets, build scripts or configuration, run implementation tasks, or take ownership of a coding task.** Any repository changes from this role are limited to Markdown documentation/review files requested by Sami.
- It is an advisor, not a project owner, architect of record, approval gate or replacement for Sami. Sami makes every design and priority decision. A review is not automatically an accepted roadmap item.
- C agents must not treat a ChatGPT suggestion as an instruction to implement it. Wait for Sami to approve a decision or assign a task.
- A review is not proof that code builds or works. ChatGPT must state what it inspected and what it did not run or verify.

When Sami asks for an independent review, provide the relevant context (current branch/commit, proposed change or question) and ask ChatGPT to inspect the actual repository files, not just another agent's summary. Read [docs/review-process.md](docs/review-process.md) and the latest findings in [docs/reviews/](docs/reviews/) first. If the review disagrees with a C agent, compare the underlying evidence and explain the disagreement; do not silently rewrite design decisions.

## Starting a task: claim it first

Sami assigns the task. Before you write any code:

1. `git pull origin main`, then look in `tasks/active/`. Every file there is someone's work in progress.
2. If your task touches the same files or area as an active claim, do **not** start. Tell Sami, or pick a task that does not overlap.
3. Copy `tasks/TEMPLATE.md` to `tasks/active/<id>-<short-name>.md` and fill it in (goal, the files and areas you will touch, plan).
4. Commit **only that file** straight to `main` and push. Do this before any other work, so a session that hits its usage limit still leaves a note.
5. Work on a branch `claude/<short-name>` created from the latest `main`.

## While you work

- Keep **Status** and **Next steps** in your claim file current at every milestone and before anything that may hit a limit. Commit and push just that file straight to `main` (`git pull --rebase` first). Anyone must be able to continue from it.
- Push your branch often, even when unfinished.
- Keep the game playable on `main` at all times. One small task per session.
- Another worker's claim file is theirs; do not edit it. Add a note for them in your own file or tell Sami.

## Finishing

1. Open a PR into **main** (never into another feature branch). The template lists what to check. CI runs `cargo test`.
2. In the same PR: update the docs of what you changed (`docs/systems/`, `docs/mods.md`, `docs/roadmap.md`), add one line to `CHANGELOG.md`, and delete your claim file.
3. Squash-merge once CI is green, then delete the branch. Merge after `git pull` of the newest `main`; if it conflicts, merge `main` into your branch and run the tests again.

## Taking over

A claim whose file has had no commit for 24 hours (check `git log` on it) is stale. You may take it over: add "Taken over by <id>, <date>" to the file, push, then continue from its branch and its Next steps.

## Honesty

Never say something works unless you ran it. Say what you verified and what you could not test (usually: a real phone). If a doc disagrees with the code, fix the doc or say so. Never edit or delete another worker's words in the history files.

## Versions

Do not bump the version in `Cargo.toml` in a normal PR (it caused a merge conflict on nearly every PR). Sami says when a release is cut; then one worker bumps `Cargo.toml` and turns "Unreleased" in `CHANGELOG.md` into the version.

## Where things live (one place each)

- Decisions and open questions: `docs/game-design.md`. Only Sami decides design.
- Roadmap and status: `docs/roadmap.md`.
- Code layout, shader bindings, traps: `docs/architecture.md`.
- One page per system: `docs/systems/`. Mods: `docs/mods.md`.
- Independent review process and findings: `docs/review-process.md` and `docs/reviews/`. Reviews are advisory, not accepted design decisions.
- What changed: `CHANGELOG.md`, one line per change. Old long-form log: `docs/history/`.
- `README.md` stays short. Do not put feature write-ups in it.

## Hard rules

- The repo is **private**. Never change its visibility. Never commit secrets. The Android keystore in the repo is test-only.
- No copyrighted assets (no Minecraft assets). The mod API stays independent of Bevy types.
- Reply short. Usage limits are tight.

## Build and test

- `cargo test` (all tests), `cargo run` (desktop). Android is built by CI on every push to `main`.
- In the cloud sandbox: rustc may be too old, so add `--ignore-rust-version`. Cold builds take 10 to 20 minutes, so run them in the background and poll. System libraries needed: `libwayland-dev libasound2-dev libudev-dev libxkbcommon-dev`.
- To look at the game there: run it under `xvfb-run` with software Vulkan (`WGPU_BACKEND=vulkan`), a 1280x720 screen, and take screenshots with ImageMagick `import -window root`. It runs at a few FPS, so it shows how things look, not how fast they are. `YW_DIR` sets the save folder, `YW_SEED` the world and `YW_SCREEN=worlds|new|edit` opens a Worlds screen. For repeatable screenshots: `YW_PLAY=1` skips the menu, `YW_TIME=0.3` freezes the clock, `YW_CAM=x,z,yaw,pitch[,lift]` (degrees) puts the player there, flying. Never claim phone performance from it.
