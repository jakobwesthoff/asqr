---
title: "Prune deletes a loose kept file a bundled session needs when its bundle cannot be read"
kind: bug
component: queue
origin: review
---
# Prune deletes a loose kept file a bundled session needs when its bundle cannot be read

Found in the 2026-12-07 code review of the kept-file sweep (ADR 0115).
`asqr history prune --older-than` keeps a loose kept file only while it knows a
session needs it. Whatever a bundle it cannot read says counts as
nothing, so prune can delete the only copy of a file that a session
bundled without it still shows.

## Problem

`unneeded_kept_files` in `src/queue/prune.rs` builds the set of names
that must stay from `strays_of_staying_bundles`, which calls
`bundled_strays` in `src/queue/compact.rs` for every bundle that stays.
`bundled_strays` returns an empty list when `list_entries` fails, and
skips a session entry whose `read_entry` fails. A loose file older than
the cutoff that only such a bundle's sessions show is then pushed to
`unneeded` and removed. So is a younger one that a loose session leaving
in the same prune shows. Reproduced on 2026-12-27 at `8170d08` in a test
that calls `prune` with a bundle of garbage bytes, one without read
permission and one with a corrupt session entry: the file was deleted
each time and `prune` reported success.

`asqr history delete` has the same gap through `prune_session`, which
also asks `strays_of_staying_bundles`. The command refuses to run while a
bundle cannot be listed (`run_session` in `src/cli/prune.rs`), so there
only a corrupt entry in a bundle that can be listed gets through (read in
the code; only `prune_session` itself was tested).

The loose copy is needed only where the bundle lacks the file, which
happens for sessions bundled by an asqr that knew no kept files, or
when a compaction found the loose copy missing or damaged. So it takes
an old bundle that is also damaged or unreadable (mode, I/O error,
corrupt entry).

## Impact

`asqr replay` of that session reports the kept copy missing. The file
is gone for good.

## Suggested fix

The compaction's sweep (`src/queue/compact/sweep.rs`) already judges
the same question strictly: an unreadable bundle, session entry or
loose session stops it, and a link to nothing is not counted as gone.
Have the kept-file removal of `prune` and `prune_session` use that
judgement instead of their own copy of the rule, so they cannot drift
apart again. It has to leave out the bundles and sessions that the same
call removes, which the sweep has no need for. If prune must
keep its own pass, it stops on an unreadable bundle and names it, as
the sweep does. `bundled_strays` is then only used by the bundling,
where an empty answer only means a file is not added.
