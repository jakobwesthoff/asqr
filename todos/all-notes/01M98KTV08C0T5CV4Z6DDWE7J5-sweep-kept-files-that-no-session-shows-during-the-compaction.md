---
title: "Sweep kept files that no session shows during the compaction"
kind: improvement
component: queue
horizon: next
origin: discussion
---
# Sweep kept files that no session shows during the compaction

Decided with the user in asqr on 2026-12-07 (session
`01M98KDDJXNE1265GB8EWPVHBH`): a kept file in `archive/files/` that no
archived session shows any more should go on its own. Today the
compaction keeps such a file ("Any other loose kept file stays", spec
5.9), and only `asqr prune --older-than` deletes it once its
modification time lies before the cutoff, at least 30 days back.

## Goal

The compaction deletes loose kept files that no session shows, so files
a crash, an interrupted finish or an older asqr left behind do not stay
for good.

## Proposal

When the compaction runs (the TUI's start and switch, `asqr compact`,
`asqr compact --all`), after bundling it deletes each
`archive/files/<sha256>.<ext>` that:

- no loose archived session shows through its `path`,
- no bundled session shows while its bundle lacks the file (the case
  where the compaction adds the loose copy to the bundle; see spec 5.9),
- was last modified more than 24 hours ago, the same grace the
  compaction gives temp files. Check in `src/keep/` in which order a
  finish writes its kept files and its archived session: the grace has
  to cover a finish that wrote the files and not yet the session.

The deletion holds the drafts lock, as the other deletions of the
compaction do, and the output names each deleted file like the other
lines of `compact`. A loose session that cannot be read stops the sweep
for that queue, as it may show any file (the rule `prune` follows).
Only names that `is_kept_name` accepts count; temp files and anything
else in `archive/files/` stay. `files/` entries inside a bundle are out
of scope: only `prune --session` rewrites a bundle.

This amends ADR 0096 (compaction never deletes data): a kept file that no
session shows is no data any session can replay. The new ADR says so;
spec 5.9, the CHANGELOG and `skills/asqr/` follow.

## Context

On 2026-12-07 a read-only count over the 17 queues that keep files found
no such file: every loose kept file was shown by a loose session.
photobook's 780 MB are 1,837 images shown by its 125 sessions, so this
sweep frees no space there; it guards against leftovers.

## Decisions

- 2026-12-07, user: kept files go once no session shows them; files a
  session shows stay, whatever their size.
- 2026-12-07, user: asqr never deletes finished sessions on its own;
  deleting them stays with `asqr prune`.
