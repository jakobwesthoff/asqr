---
title: "Pair asqr with its agents in terminal multiplexers other than tmux"
kind: feature
component: cli
status: needs-discussion
horizon: someday
origin: discussion
tags: [ux]
---
# Pair asqr with its agents in terminal multiplexers other than tmux

asqr pairs with the agents of the same tmux session without any setup
(ADR 0085, `src/pairing.rs`): a command with no queue chosen uses the
queue the tmux session's pin `ASQR_SESSION_QUEUE` names, else a queue
named after the session, and the TUI pins the queue it watches. Other
multiplexers get no such pairing; outside tmux the person tells the
agents `--queue <name>`, helped by the start picker and the switcher's
footer. While several asqr instances were designed (2026-10-29/30),
Jakob decided that automatic pairing only in tmux is fine for now, with
room left for other multiplexers later ("later, keep open").

## Context

- Another multiplexer would be a further variant of the `Multiplexer`
  enum in `src/pairing.rs`, which has `None` and `Tmux`. The `Tmux` trait
  only runs tmux commands, so tests can answer for tmux. Pairing takes
  three things from tmux: the session name, the pin read and written
  through the session's environment, and the pane of the asqr that holds
  a lock, which the lock file names (`Holder` in `src/queue/lock.rs`). A
  second multiplexer would need the same three things.
- Outside tmux everything keeps working; pairing is convenience on top
  (ADR 0085).

## Open questions

- Which multiplexers matter (zellij was named in the discussion), and
  does each expose a session name and an environment per session that
  every pane of it reads, as tmux does with `set-environment`?
- Detection: which variables tell asqr it runs inside which multiplexer.

## Re-checked (Jakob, 2026-10-31, in the chat)

Kept for later, tmux-only pairing stays (ADR 85). The lead's check that
day: zellij documents no per-session variable asqr could write, so a pin
as tmux has would have to live in a file under the data root; pairing
through `ZELLIJ_SESSION_NAME` alone would need no pin. Rejected for now:
zellij by session name, zellij with a pin, zellij and GNU screen.

## Zellij since then (checked 2026-12-27)

Zellij sets `ZELLIJ_SESSION_ID` in every pane since 0.46.1 (2026-11-24).
It identifies the session and stays the same when the session is renamed,
while `ZELLIJ_SESSION_NAME` keeps the old name in panes that were open
before the rename (https://zellij.dev/documentation/integration.html).
Pairing by name alone would therefore split a renamed session between two
queues; the id would not. The command line of zellij 0.46.2 still has no
command that sets a variable for a session. Read in zellij's
documentation and source, not tried.

## Revisit when

No trigger known; reconsider at the next sweep.
