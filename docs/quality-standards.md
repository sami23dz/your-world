# Quality standards

A feature is not complete because it compiles or because one agent says it works. Completion requires evidence appropriate to the feature.

## Required checks

- **Correctness:** behavior matches the approved task and stated acceptance criteria.
- **Integration:** works with existing systems and other workers' changes.
- **Architecture:** respects the mod-first design, keeps the mod API independent of Bevy types, and avoids unnecessary coupling.
- **Android:** does not assume desktop success means Android compatibility.
- **Performance:** measured against the current baseline and the budgets in performance-budget.md.
- **Visual quality:** visual changes follow visual-direction.md and include comparable screenshots.
- **Persistence:** save/load and world switching are checked when affected.
- **Documentation:** the owning system page, roadmap status and changelog are updated when appropriate.
- **Verification honesty:** reports distinguish tests run, tests passed, tests not run and assumptions.

## Acceptance evidence by change type

| Change | Minimum evidence |
|---|---|
| Logic or gameplay | Relevant automated tests and a reproducible in-game check |
| Rendering or UI | Build/test result and comparable screenshots; device check when available |
| Performance | Before/after measurements on the same device/configuration, plus correctness checks |
| Saving or world data | Save, reload, migration/failure-path checks as applicable |
| Mod API or package format | Compatibility tests, example mod check and failure/safe-mode check |
| Build or platform integration | CI result and target-platform build/install check |

## Severity

- **Blocker:** prevents safe integration or breaks a core requirement.
- **High:** major correctness, compatibility, architecture or quality issue.
- **Medium:** meaningful defect, regression risk or incomplete edge case.
- **Low:** polish or maintainability improvement.

## Release/merge rule

A PR should not be merged with a failing required check or an unresolved blocker. If a target device is unavailable, state that limitation explicitly; do not mark device verification as passed. Sami makes final acceptance decisions.
