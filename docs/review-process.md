# Independent review process

## Purpose and team

Your World uses several Claude workers in parallel, one independent reviewer and automated verification.

- **Claude workers (currently C1–C4; more may be added):** each implements only the task Sami assigns, modifies the files in its claim, runs tests and reports evidence. Workers may work concurrently but must coordinate through active claims, branches and PRs.
- **ChatGPT reviewer:** independently reads source, documentation, plans, diffs, screenshots and worker conclusions. It identifies errors and records Markdown reviews when Sami asks. It does not implement.
- **Automated checks:** CI, tests, formatting, linting and target-device measurements provide evidence that neither AI can replace.
- **Sami:** assigns work, resolves worker conflicts, accepts design decisions and makes final project decisions.

## Reviewer permissions and limits

ChatGPT may:
- Read source code, shaders, assets metadata, Markdown, diffs, CI output, screenshots and design proposals.
- Compare a worker's explanation with the implementation and accepted project decisions.
- Identify defects and risks, explain evidence, suggest alternatives and give a verdict.
- Write or update Markdown review/guidance documents when Sami asks.

ChatGPT must not:
- Write or modify Rust, WESL/shader code, assets, build scripts, workflows, manifests or runtime configuration.
- Implement features, take over a worker's task or make implementation commits.
- Claim code compiles, tests pass, performance is good or a visual result is verified unless the relevant check was actually performed.
- Turn recommendations into accepted design decisions or roadmap commitments.

Repository changes by ChatGPT are limited to Markdown review and guidance documents explicitly requested by Sami. Sami remains the final decision-maker.

## How to request a review

Sami can request a review of a proposal, system, worker recommendation, PR, commit, screenshots or the overall repository. Provide the branch/commit or PR where possible.

A useful review should:
1. Read this process and the relevant design, architecture, system and quality documents.
2. Inspect actual files and diffs, not just a worker's summary.
3. Check whether claims match code and documentation matches current behavior.
4. Consider the project's priorities: mod-first architecture, Android-first delivery, visual quality and balanced Android performance.
5. Separate verified facts, reasoned inferences and subjective design judgments.
6. State what was not inspected, built, tested or viewed on a real device.
7. Give a clear verdict and ranked findings with paths and concrete reasons.

For multi-worker work, inspect each contribution and the integrated result. Check shared files, resource ownership, shader bindings, public interfaces, world lifecycle, save compatibility and cross-branch interactions. Separate branch tests do not prove that combined changes work.

For visual changes, use the capture guidance in visual-direction.md. Screenshots support appearance review; they do not prove frame rate, memory use or thermal behavior.

## Verdict vocabulary

- **ACCEPT:** sound based on the evidence reviewed. Advisory only; not Sami's approval.
- **ACCEPT WITH CONDITIONS:** sound direction, but specified changes or checks are needed.
- **REWORK:** important flaws or missing requirements make the current approach unsuitable.
- **REJECT:** conflicts with project requirements or has a fundamental flaw.
- **INCONCLUSIVE:** available evidence is insufficient for a reliable judgment.

Finding severity:
- **Blocker:** prevents safe integration or breaks a core requirement.
- **High:** major correctness, compatibility, architecture, visual or performance issue.
- **Medium:** meaningful defect, regression risk or incomplete edge case.
- **Low:** polish or maintainability improvement.

## How Claude workers must use reviews

When Sami shares a review with a worker:
- Verify each finding against the current branch and commit. Do not dismiss it because it came from another model.
- Do not blindly accept it; it may be mistaken, stale, subjective or based on different code.
- For each material finding, respond with **confirmed**, **partly confirmed**, **not confirmed** or **needs a test**, with brief evidence.
- Propose a focused correction for confirmed issues. Implement only when Sami assigned or approved that work.
- If a finding conflicts with a design decision, point to the decision and ask Sami.
- Update authoritative docs only after Sami accepts a decision. A review is not the source of truth for design or roadmap status.

## Findings archive

Dated reviews belong in docs/reviews/. Each review states its scope, inspected revision/files, verdict, findings, confidence and verification limits. Keep reviews as historical snapshots; link a newer review when it supersedes an older one rather than rewriting history.

Authoritative locations:
- Design decisions: game-design.md
- Roadmap and accepted status: roadmap.md
- Architecture: architecture.md
- System behavior: systems/
- Visual target: visual-direction.md
- Quality and testing: quality-standards.md and testing-strategy.md
- Performance measurement: performance-budget.md
- Review opinions and audit history: reviews/
