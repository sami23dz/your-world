# Instructions for every coding agent

1. Read [CLAUDE.md](CLAUDE.md) before doing anything. It is the authoritative worker guide.
2. Read [tasks/README.md](tasks/README.md) and inspect every claim in tasks/active/ before starting. Sami runs multiple Claude workers in parallel; avoid overlapping files and shared systems.
3. Read the relevant design, architecture, system and testing documents before implementation.
4. Sami assigns tasks and resolves worker conflicts. Do not self-assign, take over another worker's work, or assume another worker has seen your changes.
5. ChatGPT is an independent read/review-only partner. See [docs/review-process.md](docs/review-process.md). It can review code, docs, plans, diffs and screenshots, and write Markdown review documents when Sami asks. It does not implement or approve work.
6. Sami is the final decision-maker. Reviews and worker recommendations are advisory until Sami accepts them.
