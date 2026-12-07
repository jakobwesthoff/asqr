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
the user's machine, many not used for weeks. A queue leaves the lists only
through `asqr queues remove` or `backspace` in the switcher (ADR 0108).
The user put both questions below off and wants them kept open.

## Context

- asqr records no last-use time. `active` is written once when a queue is
  made and never touched again (spec 5.11).
- History, results and kept files stay in every option; nothing here
  deletes data.

## Options

**Where the last use comes from**

- The newest session in the queue, from the ULIDs in inbox, outbox,
  archive and the bundle names. No new file and right for every existing
  queue. A queue without sessions falls back to the time of `active`.
  Recommended in the session.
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
- Only a command, `asqr queues remove --idle 30d`, a dry run unless
  `--yes`.

## Decisions

- 2026-12-07, user: the lists are what the cleanup should fix, not disk
  space or the directories.
- 2026-12-07, user: both questions above stay open for later.

## Relations

- Relates to: [Delete empty named queues when their asqr quits and through backspace in the switcher](01M98KT8T9K28CXTC4011R9WPC-delete-empty-named-queues-when-their-asqr-quits-and-through-backspace.md), the other half of shorter queue lists
