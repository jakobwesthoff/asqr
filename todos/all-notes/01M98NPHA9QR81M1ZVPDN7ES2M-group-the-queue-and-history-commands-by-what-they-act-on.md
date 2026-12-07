---
title: "Group the queue and history commands by what they act on"
kind: feature
component: cli
status: blocked
horizon: next
origin: discussion
tags: [ux]
---
# Group the queue and history commands by what they act on

Decided with the user in asqr on 2026-12-07 (sessions
`01M98NDJ1H6CXNAQPRTNED38QG` and `01M98NMF48TVRCR54KRMRPK3G3`). The
commands that tidy up queues do not say what they do: `queues remove`
keeps all data yet reads like deleting, `prune` deletes old months and on
the side removes empty queues, and deleting a whole queue with its
history has no command at all. The user wants to delete a queue such as
`photobook` (780 MB of history from 2026-12-01 to 12-04) without waiting
for `prune --older-than`'s 30-day floor.

## Goal

Commands grouped by the thing they act on: `queues` for the containers,
`history` for the finished sessions, results and kept files inside them.

## Proposal

```text
asqr queues                         list the queues in use
asqr queues --hidden                list the hidden queues
asqr queues hide <name>             out of the lists, history stays
asqr queues delete <name>           the queue with all its history
asqr queues delete --empty          every queue that holds nothing

asqr history [--all]                list finished sessions
asqr history compact [--all]        bundle what is older than 30 days
asqr history prune --older-than 90d delete months older than 90 days
asqr history delete <ref>           delete one finished session
asqr replay <ref>                   open one finished session
```

- `queues hide` is today's `queues remove` (ADR 0108) under a new name;
  `--hidden` replaces `--removed`. The queue switcher and the start
  picker say `hide` where they say `remove`: `backspace  hide` on a queue
  with history, `backspace  delete` on an empty one.
- `queues delete <name>` deletes the queue's whole directory: sessions,
  results, drafts, bundles and kept files. The name is an argument, never
  taken from `--queue`, `ASQR_QUEUE` or the tmux session, so it can only
  hit a queue the person typed. It lists what it would delete and deletes
  only with `--yes`, listing unread results apart. Waiting sessions
  refuse it unless `--force`, which first rejects them as `queues hide
  --force` does, so a waiting agent's `wait` ends with 10. Never: a queue
  an asqr watches, a `--dir` queue, a directory that is a symbolic link.
- `queues delete --empty` takes over the removal of empty queues from
  `prune`.
- `history compact`, `history prune --older-than` and `history delete
  <ref>` are today's `compact`, `prune --older-than` and `prune --session`.
  `history prune` no longer removes empty queues.
- The old forms (`queues remove`, `queues --removed`, top-level `compact`
  and `prune`, `prune --session`) get no special handling: asqr answers
  them as any unknown command or flag.
- Every text that names the old commands changes with them: spec, ADRs
  through a new ADR, README, CHANGELOG, `skills/asqr/`, hints and notices
  asqr prints.

## Decisions

- 2026-12-07, user: group by object as above (rejected: one verb per
  effect with `prune --everything --queue <name>`; everything under
  `queues`; keeping `remove` and adding `delete`).
- 2026-12-07, user: the word is `hide` (rejected: remove, archive).
- 2026-12-07, user: no special handling of old names; the skill and docs
  follow the new commands.
- 2026-12-07, user: lands in 0.20.0, after the empty-queues item.

## Relations

- Depends on: [Delete empty named queues when their asqr quits and through backspace in the switcher](01M98KT8T9K28CXTC4011R9WPC-delete-empty-named-queues-when-their-asqr-quits-and-through-backspace.md)
- Depends on: [Sweep kept files that no session shows during the compaction](01M98KTV08C0T5CV4Z6DDWE7J5-sweep-kept-files-that-no-session-shows-during-the-compaction.md)
