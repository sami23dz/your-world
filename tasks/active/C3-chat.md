# C3-chat

- **Owner:** C3 (session started 2026-12-13)
- **Goal:** Turn the command line into a chat (Sami): a message log with an input line; plain text is a chat message, `/` starts a command; recent messages fade in over the play screen; an on-screen keyboard drawn by the game so typing works on his phone, where the phone keyboard sends nothing. Chat messages can reach mods later (keep a clean message type, no mod API yet).
- **Files / areas I will touch:** `src/console.rs` (rewrite into chat panel plus keyboard), `src/commands.rs` (only how a line is run; a `/say` that posts to chat), `docs/systems/commands.md`, `CHANGELOG.md`.
- **Dependencies / overlap checked:** C1-info-screen (C1) says it adds a second button next to "/" in `src/console.rs`. Sami decided on 2026-12-13: I start now and C1 rebases onto my changes. Note for C1: I keep the "/" open button, and the chat panel's top row stays free; expect `console.rs` to change a lot, please merge `main` before touching it. C1-hair, C3-optimization (C2): none.
- **Status:** Reading the console code.
- **Next steps:** chat log and input line; on-screen keyboard; parse (plain text vs `/`); fading recent messages; tests; screenshots; docs; PR.
