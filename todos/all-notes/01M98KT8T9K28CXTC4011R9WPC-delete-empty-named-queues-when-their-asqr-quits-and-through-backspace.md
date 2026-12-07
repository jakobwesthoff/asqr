---
title: "Delete empty named queues when their asqr quits and through backspace in the switcher"
kind: feature
component: tui
horizon: next
origin: discussion
tags: [ux]
---
# Delete empty named queues when their asqr quits and through backspace in the switcher

Decided with the user in asqr on 2026-12-07 (sessions
`01M98JZKNHRSBA7P7BT1MK1TH7` and `01M98KDDJXNE1265GB8EWPVHBH`). The lists
of queues grow with queues that never held anything: starting asqr in a
tmux session makes a queue of the session's name (ADR 0085), and
`asqr-todo` on the user's machine is such a queue, a directory with lock
files only. Only `asqr prune --yes` removes those today. The user also
did not know that `backspace` in the queue switcher removes a queue,
because its key bar hint is hidden where they look.

## Goal

An empty named queue goes away without a command, and the switcher shows
what `backspace` does on every queue row.

## Proposal

"Empty" is what `prune` counts as empty (spec 5.9): the four directories
are empty or missing and nothing else lies in the queue directory; `lock`,
`drafts.lock` and `active` do not count. Deleting such a queue loses no
data, so ADR 0097 ("delete only through prune") does not stand in the
way, but the new ADR amends it and ADR 0108.

1. **On quit.** When the asqr watching a named queue quits and the queue
   is empty, it deletes the queue's directory the way `prune --yes` does:
   it takes the drafts lock without waiting while it still holds the
   queue lock, checks emptiness under both, and skips the deletion when
   the drafts lock is taken or anything arrived. Never for the default
   queue, a queue given by `--dir`, or a directory that is a symbolic
   link. A tmux session's pin of the queue (`ASQR_SESSION_QUEUE`) stays.
2. **Backspace on an empty queue deletes it.** In the queue switcher and
   the start picker, `backspace` on an empty queue asks in the status
   line whether to delete it and, on `enter` or `y`, deletes its
   directory as in step 1. On a queue with data it removes the queue from
   the lists as today (ADR 0108). The question says which of the two
   happens.
3. **The key bar always shows backspace.** Today `queue_hints` in
   `src/tui/render/keys.rs` adds `backspace  remove` only where the
   cursor stands on a removable queue, and with `Rank::Note`, so it is
   the first hint a narrow bar drops. The switcher opens on the watched
   queue, which it never removes, so the hint is missing when the
   switcher opens. Instead it shows on every queue row: `backspace
   delete` on an empty queue, `backspace  remove` on one with data, dim
   on a row where it refuses (the watched queue, the default queue, a
   `--dir` queue, a queue with waiting sessions), where pressing it still
   says why in the status line. In a narrow bar, `esc/q  close` goes
   before it.

Spec sections 5.9, 5.11 and the switcher and start picker parts of
section 7, the CHANGELOG and `skills/asqr/` (where it names the
switcher or prune) follow the change.

## Open questions

- Does leaving a queue through the switcher delete it when empty, like a
  quit does? Leaning yes: leaving is the same event for the queue.

## Decisions

- 2026-12-07, user: empty queues are deleted when their asqr quits.
- 2026-12-07, user: `backspace` in the switcher deletes an empty queue
  and hides one with data, as one key.
- 2026-12-07, user: the backspace shortcut must be shown in the queue
  selector.
- 2026-12-07, user: a queue with history stays on disk in place; no
  export and no move to a central archive.
