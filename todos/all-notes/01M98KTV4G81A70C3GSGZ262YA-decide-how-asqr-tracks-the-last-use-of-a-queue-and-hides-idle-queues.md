---
title: "Decide how asqr tracks the last use of a queue and hides idle queues"
kind: investigation
component: queue
status: needs-discussion
origin: discussion
tags: [ux]
---
# Decide how asqr tracks the last use of a queue and hides idle queues

Raised with the user in asqr on 2026-12-07 (session
`01M98JZKNHRSBA7P7BT1MK1TH7`). The goal of cleaning up queues is shorter
lists: the switcher, the start picker and `asqr queues` show 18 queues on
the user's machine, many not used for weeks. A queue with history leaves
the lists only through `asqr queues hide` or `backspace` in the switcher
and the start picker (ADR 0108), or through `asqr queues delete <name>`,
which deletes the history with it (ADR 0116).
The user put both questions below off and wants them kept open.

## Context

- asqr records no last-use time. The first use of a queue writes
  `active`, and later uses leave an existing one as it is (spec 5.11).
  Only the first use after `asqr queues hide` writes it again.
- History, results and kept files stay in every option; nothing here
  deletes data.
- An empty named queue is deleted when the asqr watching it quits, on
  `backspace` in the switcher and the start picker (ADR 0114) and by
  `asqr queues delete --empty` (ADR 0116); this todo covers the queues
  with history.

## Options

**Where the last use comes from**

- The newest session in the queue, from the ULIDs in the archive names,
  the months in the bundle names and the files in inbox and outbox. Those
  are named by session id, which an asker can choose freely, so there the
  modification time has to serve where the id is no ULID. No new file and
  right for every existing queue. A queue without sessions falls back to
  the time of `active`. Recommended in the session.
- Touch `active` on every use (`ask`, a start, a switch). Cheap to read,
  but queues from before the change all look equally old, and asqr 0.16
  and earlier never touch it.
- A `last-used` file written on every use, with the same migration gap.

**How idle queues leave the lists**

- The lists filter by last use (30 days in a setting): nothing is written
  or deleted, a queue comes back with its next session, and `asqr queues
  --all` shows the rest. Recommended in the session.
- The TUI deletes `active` of queues idle for 30 days when it starts,
  like the compaction.
- Only a command, `asqr queues hide --idle 30d`, a dry run unless
  `--yes`.

## Decisions

- 2026-12-07, user: the lists are what the cleanup should fix, not disk
  space or the directories.
- 2026-12-07, user: both questions above stay open for later.
