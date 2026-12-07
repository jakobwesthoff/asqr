# 116. Group the queue and history commands by what they act on

Date: 2026-12-07

## Status

Accepted

Amends [108. Mark the queues in use and remove a queue from the lists](0108-mark-the-queues-in-use-and-remove-a-queue-from-the-lists.md):
`asqr queues remove` is `asqr queues hide`, `--removed` is `--hidden`,
and the queue switcher and the start picker say `hide`

## Context

- `asqr queues remove` deletes only the `active` marker and keeps every
  finished session (ADR 108), while its name reads like deleting.
- `asqr prune --older-than` deletes the months older than an age and, in
  the same run, the named queues that hold nothing (ADR 85, 97).
- No command deletes a queue with its history. `prune --older-than`
  takes no age below 30 days (ADR 97), so a queue used for a few days
  stays whole for a month.
- `asqr compact`, `asqr prune` and `asqr history` all act on the
  finished sessions of a queue; `asqr queues` and its subcommand on the
  queues.

## Decision

- The commands are grouped by what they act on: `asqr queues` for the
  queues, `asqr history` for the finished sessions, results and kept
  files inside them.
- `asqr queues hide <name>` is what `asqr queues remove` was, under the
  new name, and `asqr queues --hidden` lists the hidden queues. The
  queue switcher and the start picker say `hide` where they said
  `remove`: `backspace  hide` on a queue with history. A session
  rejected by `--force` carries the reason `the person hid queue <name>
  while this session waited in it`, and the lock file names `asqr queues
  hide`.
- A queue name that starts with `-` follows `--` in a command asqr
  prints, as clap reads such a word as a flag.
- The old forms, `asqr queues remove` and `asqr queues --removed`, are
  unknown to asqr, as any other unknown command or flag.

Rejected: one verb per effect, with `prune --everything --queue <name>`
for deleting a queue; every command under `queues`; keeping `remove`
beside a new `delete`; `remove` or `archive` as the word for hiding;
naming the old forms in an error.
