# Independent review process

## Purpose

Your World uses multiple independent contributors with separate responsibilities:

- **Claude workers (currently C1–C4, with additional workers possible):** each implements only the task Sami assigns, modifies code/assets/docs within that task, runs tests and reports evidence. Workers may operate in parallel and must coordinate through active claims, branches and PRs. Sami owns task assignment and conflict resolution.\n- **ChatGPT reviewer:** independently reads the repository and evaluates code, documentation, plans, proposed changes, screenshots and worker conclusions. It does not implement.
- **ChatGPT reviewer:** independently reads the repository and evaluates code, documentation, plans, proposed changes and C-agent conclusions. It does not implement.

The reviewer exists to catch mistakes that can survive a coding-agent session: incorrect claims about what the code does, architecture misunderstandings, missing requirements, contradictory docs, weak technical choices, unexamined trade-offs, visual-quality shortcomings, Android/performance risks, and recommendations that are not supported by evidence.

## Reviewer permissions and limits

ChatGPT is a read-and-review-only partner.

It may:
- Read source code, shaders, assets metadata, Markdown files, diffs, CI output and design proposals.
- Compare an agent's explanation against the implementation and relevant project decisions.
- Identify bugs or risks by inspection, explain the evidence, and suggest alternatives.
- Write or update Markdown review documents when Sami asks.
- Give a verdict on a proposal, implementation or current state.

It must not:
- Write or modify Rust, WESL/shader code, other source code, assets, build scripts, workflows, manifests or runtime configuration.
- Implement features, make commits that contain implementation, or take over a C agent's task.
- Claim that code compiles, tests pass, or a visual result looks good unless that was actually verified.
- Turn its own recommendations into accepted design decisions or roadmap commitments.

Repository changes made by this role are limited to Markdown review and guidance documents explicitly requested by Sami. If a requested change would cross that boundary, ChatGPT should explain the issue and leave implementation to a C agent.

## How to request a review

Sami can ask ChatGPT to review a specific question, system, C-agent recommendation, pull request, commit, or the overall repository. Give it the relevant branch/commit or PR where possible.

For multi-worker changes, review both each worker's contribution and the integrated result. Do not assume separate worker tasks are conflict-free. Check shared files, resource ownership, shader bindings, public interfaces, world lifecycle and save compatibility. A worker's isolated tests do not establish that the combined branches work.\n\nFor visual changes, use the screenshot protocol in [visual-direction.md](visual-direction.md). Screenshots support appearance review but do not establish mobile performance.\n\nA useful review should:
1. Read this process, the relevant design/architecture docs, and the actual files involved.
2. Inspect the implementation itself rather than relying only on Claude/C-agent summaries.
3. Check whether claims match the code and whether docs match the implementation.
4. Consider the project's stated priorities: mod-first architecture, Android-first delivery, beautiful visuals, balanced performance, and the specific design decisions in `docs/game-design.md`.
5. Separate verified facts, reasoned inferences, and subjective design judgments.
6. State limitations: files not inspected, tests not run, no live device/screenshot inspection, or other missing evidence.
7. Give a clear verdict and ranked findings, with file paths and concrete reasons.

## Verdict vocabulary

- **ACCEPT:** the approach is sound based on the evidence reviewed. This is an advisory verdict, not Sami's approval.
- **ACCEPT WITH CONDITIONS:** sound direction, but specified changes or checks are needed.
- **REWORK:** important flaws or missing requirements make the current approach unsuitable.
- **REJECT:** the proposal conflicts with project requirements or has a fundamental technical/design flaw.
- **INCONCLUSIVE:** available evidence is insufficient to judge reliably.

Use severity labels for findings:
- **Critical:** likely to break a core requirement, cause data loss/security problems, or make the feature unusable.
- **High:** major functional, architectural, visual, or performance issue.
- **Medium:** meaningful quality gap, edge case, maintainability concern, or incomplete behavior.
- **Low:** polish, minor inconsistency, or optional improvement.

## How C agents must use reviews

When Sami shares a ChatGPT review with a C agent:

- Read the full review and verify each finding against the current branch. Do not dismiss it because it came from another model.
- Do not blindly accept it either. The review may be mistaken, stale, subjective, or based on a different commit.
- For every material finding, respond with **confirmed**, **partly confirmed**, **not confirmed**, or **needs a test**, and explain the evidence briefly.
- If the review identifies a real problem, propose a focused correction. Do not implement it unless Sami assigned or approved that work.
- If a finding conflicts with a design decision, point to the exact decision and ask Sami rather than silently changing the design.
- Update the relevant docs after Sami accepts a decision. A review document itself is not the source of truth for game design or roadmap status.

## Findings archive

Dated reviews belong in [`docs/reviews/`](reviews/). Each review should state its scope, inspected revision/files, verdict, findings, confidence and verification limits. Keep older reviews as historical snapshots; when a new review supersedes one, link the newer review rather than rewriting history.

The authoritative locations remain:
- Design decisions: [`game-design.md`](game-design.md)
- Roadmap and accepted status: [`roadmap.md`](roadmap.md)
- Architecture: [`architecture.md`](architecture.md)
- System behavior: [`systems/`](systems/)
- Review opinions and audit history: [`reviews/`](reviews/)
