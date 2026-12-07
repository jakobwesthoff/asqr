# 116. Group the queue and history commands by what they act on

Date: 2026-12-07

## Status

Accepted

Amends [14. Lock a queue to one asqr instance](0014-lock-a-queue-to-one-asqr-instance.md):
`asqr history prune` takes no instance lock; `asqr queues delete` takes
it

Amends [85. Pair asqr and its agents through the tmux session](0085-pair-asqr-and-its-agents-through-the-tmux-session.md):
`asqr queues delete --empty` deletes the named queues that hold nothing,
in place of `asqr prune`

Amends [96. Bundle finished sessions and results per month in a zip](0096-bundle-finished-sessions-and-results-per-month-in-a-zip.md):
`asqr compact` is `asqr history compact`

Amends [97. Delete only through prune --older-than with long units, after a dry run](0097-delete-only-through-prune-older-than-with-long-units-after-a-dry-run.md):
`asqr prune --older-than` is `asqr history prune --older-than` and no
longer deletes empty queues

Amends [101. Replay finished sessions through asqr history and asqr replay](0101-replay-finished-sessions-through-history-and-replay.md):
`asqr prune --session <ref>` is `asqr history delete <ref>`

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
- `asqr history compact [--all]` is `asqr compact [--all]`, `asqr
  history prune --older-than <age>` is `asqr prune --older-than <age>`,
  and `asqr history delete <ref>` is `asqr prune --session <ref>`, each
  with its rules and output, but for two texts: the error says `cannot
  delete the session` where it said `cannot prune the session`, and a
  queue a command holds is named `running asqr history compact` where it
  was `running asqr compact`. `asqr history` without a subcommand lists
  as before; its listing flags before a subcommand are a usage error.
- `asqr history prune` deletes no queue. `asqr queues delete --empty`
  deletes the named queues that hold nothing, by the rules `prune` had:
  both locks without waiting, a queue where either is taken skipped, a
  dry run unless `--yes`.
- A queue name that starts with `-` follows `--` in a command asqr
  prints, as clap reads such a word as a flag.
- The old forms, `asqr queues remove`, `asqr queues --removed`, `asqr
  compact`, `asqr prune` and `asqr prune --session`, are unknown to
  asqr, as any other unknown command or flag.

Rejected: one verb per effect, with `prune --everything --queue <name>`
for deleting a queue; every command under `queues`; keeping `remove`
beside a new `delete`; `remove` or `archive` as the word for hiding;
naming the old forms in an error.
