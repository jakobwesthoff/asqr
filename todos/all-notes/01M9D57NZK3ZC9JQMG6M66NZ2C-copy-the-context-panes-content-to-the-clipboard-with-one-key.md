---
title: "Copy the context pane's content to the clipboard with one key"
kind: feature
component: tui
status: needs-discussion
origin: request
tags: [ux]
---
# Copy the context pane's content to the clipboard with one key

Jakob, 2026-12-09: a session's context pane (the material beside a
question: code, Markdown, ANSI output, a diff) should be copyable to the
clipboard with one key, for example to paste a command or a snippet an
agent showed. First step: one key that copies the whole content. Marking
a part of it to copy only that is a possible phase 2, not part of this.

## Open before it starts

- **Where the key works.** Jakob left it open: only in the full-screen
  view (`z`), whenever the pane has focus, or everywhere a pane shows.
- **Which key.** Jakob suggested `y` (yank) if it is free. Read in the
  code on 2026-12-09: in the session view `y` is unbound; it is "yes" only
  in confirmation dialogs (`src/tui/switcher.rs:278`, the hide-queue
  dialog in `src/tui/app.rs`). The pane's keys are in `pane_key`
  (`src/tui/session.rs:1243`) and the full-screen keys next to `z`
  (`src/tui/session.rs:1249-1252`, `:1507`).
- **What is copied per entry type.** `code` and `ansi`: the text, for
  `ansi` without its escape sequences. `markdown`: the source, not the
  rendering. `diff`: the new side, the old side, or a unified diff.
  `image`: its path, or nothing.
- **How it reaches the clipboard.** asqr has no clipboard dependency
  today. OSC 52 writes through the terminal, so it also works when asqr
  runs over ssh, which is how it is often used; terminals differ in
  whether they allow it and in size limits. A native crate (such as
  `arboard`) works only on the machine asqr runs on. The key should show
  a short confirmation either way, since nothing else shows that it
  worked.
- The help overlay (`?`) and the user guide todo list every key, so both
  name the new one.
