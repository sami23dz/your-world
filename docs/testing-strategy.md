# Testing strategy

## Verification layers

1. **Static checks:** formatting, linting and compilation checks supported by the repository's CI.
2. **Unit tests:** deterministic logic, serialization, generation rules and mod behavior.
3. **Integration tests:** systems working together, including world loading, saving, mods, streaming and rendering setup.
4. **Desktop smoke test:** launch the game and exercise the changed feature.
5. **Android validation:** build, install and test on a real device. This is required for claims about Android behavior or performance.
6. **Visual evidence:** comparable screenshots or short recordings for visual changes.

## Before implementation

- Read CLAUDE.md, AGENTS.md, relevant design/architecture/system docs and active task claims.
- Define observable acceptance criteria.
- Identify shared files and dependencies on other workers.
- Decide which tests and device checks are needed.

## Before reporting completion

Include task/worker ID and branch/commit; files and systems changed; commands actually run and their results; tests not run and why; device model and settings for Android tests; screenshots/video for visual changes with matching capture conditions; and known defects, limitations and integration dependencies.

## CI

CI is the repeatable minimum, not a substitute for feature-specific testing. Keep the workflow's required checks visible in the PR. Never claim a CI result based on a local run or assume a workflow passed without checking its result.

## Regression focus

When relevant, check that existing worlds still load and save; world switching cleans up and recreates world-owned resources; mods load in deterministic order and broken/conflicting mods fail safely; chunk streaming remains stable while moving; near terrain and horizon remain visually consistent; touch controls and Android text input remain usable; settings persist and invalid values are handled safely.

## Test limitations

A desktop/cloud screenshot can establish rough visual appearance only. Software rendering and low-FPS sandbox execution do not establish target-device performance. Clearly label untested Android behavior.
