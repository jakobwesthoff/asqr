# 114. Delete a named queue that holds nothing when its asqr quits and through backspace

Date: 2026-12-07

## Status

Accepted

Amends [4. Hand sessions over through watched queue directories](0004-hand-sessions-over-through-watched-queue-directories.md):
asqr deletes a named queue that holds nothing on its own, as the asqr
watching it quits

Amends [97. Delete only through prune --older-than with long units, after a dry run](0097-delete-only-through-prune-older-than-with-long-units-after-a-dry-run.md):
asqr deletes a named queue that holds nothing when the asqr watching it
quits, and on `backspace` in the queue switcher and the start picker

Amends [86. Show and switch the watched queue in the TUI](0086-show-and-switch-the-watched-queue-in-the-tui.md):
the key bar of the switcher and the start picker names `backspace` on
every queue row and leaves the way out first where it is narrow

Amends [108. Mark the queues in use and remove a queue from the lists](0108-mark-the-queues-in-use-and-remove-a-queue-from-the-lists.md):
`backspace` deletes a queue that holds nothing instead of taking it out
of the lists

## Context

- asqr makes a named queue on its first use, also on the start of an
  asqr inside a tmux session, which takes the session's name (ADR 85).
  Such a queue stays in `asqr queues`, the switcher and the start
  picker while it carries `active` (ADR 108), also when it never held a
  session.
- Until now only `asqr prune --yes` removed a queue that holds nothing
  (ADR 85, 97): its four directories empty or missing and nothing else
  in its directory but `lock`, `drafts.lock` and `active`. Such a queue
  holds no session, result, draft or archive entry.
- The key bar of the switcher named `backspace  remove` only on a
  row where `backspace` removes the queue, with the lowest rank of its
  hints. The switcher opens on the watched queue, which it never
  removes, so the hint did not show when the switcher opened.

## Decision

- An asqr that quits while it watches a named queue deletes the queue's
  directory when the queue holds nothing, as `asqr queues delete
  --empty` counts it. It stops watching the inbox, takes the drafts lock
  without waiting while it still holds the queue lock, looks at the
  queue again under both, removes it in the order of `asqr queues delete
  --empty` and lets go of the queue lock last. A queue whose drafts lock
  is taken, or where anything arrived, stays.
- This holds for `q`, `ctrl-c`, SIGTERM, SIGINT and SIGHUP and for the
  terminal's input ending, on the first-start screen as in the run. It
  does not hold for a panic or SIGKILL, nor where asqr fails to start,
  such as when it cannot set up the terminal or read the queue.
- An asqr deletes only a queue whose lock file is still the one it
  holds the lock of. A queue removed under it and made again may belong
  to another asqr by then.
- A queue the switcher leaves stays. It goes when an asqr quits while
  watching it, or through `backspace`.
- `backspace` in the switcher and the start picker deletes a queue
  that holds nothing, after the question `delete queue <name>? It holds
  nothing.`, and takes a queue with data out of the lists as before.
  The deletion takes the queue lock, trying as long as a start does and
  naming itself in the lock file, and the drafts lock without waiting,
  and looks and removes as on quitting. A queue where something arrived
  meanwhile stays, with a warning.
- The key bar of the switcher and the start picker names
  `backspace` on every queue row: `delete` where the queue held nothing,
  `hide` on a queue with data, the default queue and a queue given by
  `--dir`; dim on a row where the switcher refuses it, where pressing it
  still says why. A bar too narrow for every hint leaves out `esc/q
  close`, or the picker's `q  quit`, before `backspace`.
- Never deleted: the default queue, also by a name that differs in case
  where the filesystem ignores case; a queue given by `--dir`; a queue
  directory that is a symbolic link; a queue another asqr watches. A
  tmux session's pin of a deleted queue stays, and the next `ask` or
  start makes the queue again.
- A queue with history stays on disk where it is. asqr deletes no
  finished session, result, draft or bundle on its own; `asqr history
  prune` and `asqr history delete` stay the ways to delete those, and
  `asqr queues delete` deletes a queue with all of them.
- No command changes with this decision.

Rejected: deleting an empty queue when the switcher leaves it; moving a
queue with history into a central archive, or exporting it.
