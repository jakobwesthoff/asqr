---
title: "A FIFO named like a session in the inbox freezes the TUI"
kind: bug
component: tui
impact: low
origin: implementation
---
# A FIFO named like a session in the inbox freezes the TUI

asqr reads every `<id>.json` in the inbox without checking that it is a
regular file. Reading a FIFO blocks until a writer appears, so a FIFO
with such a name stops the whole TUI: it shows no new session and reacts
to no key. Found on 2026-12-27 while checking an older bug, in which
notify's kqueue backend blocked on any FIFO in the inbox. The move to
notify 9 (`b10af7d`, released in 0.21.0) fixed that one.

## Problem

`src/tui/inbox.rs`, `load`, reads the waiting file with `std::fs::read`,
and `scan_inbox` in `src/queue/inbox.rs` picks sessions by name alone.
Reproduced on macOS on 2026-12-27 at `8170d08` with asqr in a
pseudo-terminal: after `mkfifo inbox/stray.json` a dropped session did
not show and a key press changed nothing. With `mkfifo inbox/stray.fifo`
the session showed and the keys worked.

## Impact

Nothing in asqr creates FIFOs in the inbox; it takes a stray `mkfifo` or
another tool writing there. The TUI then hangs until a writer opens the
FIFO or asqr is killed.

## Suggested fix

Open the file in `load` through `regular_file::open`
(`src/regular_file.rs`), which does not wait for a writer and refuses
what is no regular file. An error from `load` already shows as the
notice `cannot read <path>: <error>`. Check the other reads of inbox
files in `src/queue/finish.rs` and `src/queue/withdraw.rs` for the same
problem. Tests: with a FIFO `stray.json` in the inbox, a dropped session
appears. With a FIFO of another name, the watcher in `src/tui/watch.rs`
still reports later drops; no test covers that yet.
