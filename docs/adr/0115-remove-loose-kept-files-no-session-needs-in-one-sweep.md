# 115. Remove loose kept files no session needs in one sweep

Date: 2026-12-07

## Status

Accepted

Amends [96. Bundle finished sessions and results per month in a zip](0096-bundle-finished-sessions-and-results-per-month-in-a-zip.md):
the compaction also deletes the loose kept files that no session
shows

Amends [100. Keep the files a finished session showed](0100-keep-the-files-a-finished-session-showed.md):
one sweep at the end of the compaction replaces the removal of loose
kept files after each month's rename, and a kept file nobody shows no
longer stays until `prune` ages it out

## Context

- The keep worker writes each copy as a temp file, then places the
  copies under their names and writes the recording that shows them
  under one hold of the drafts lock (ADR 100). A process that exits
  between the two leaves copies under their names that no session
  shows.
- When a file with the same bytes is already in place, placing a copy
  leaves that file as it is, with its old modification time.
- After each month's rename, the compaction removed a loose kept file
  that a session of that month showed and no loose session showed. A
  session in another month's bundle that showed the file without its
  bundle holding it lost the only copy, and its replay reported the
  copy missing. Any other loose kept file stayed until `asqr prune
  --older-than` deleted it by its age.
- A keep job that finds the drafts lock taken for about 2 seconds
  gives up, and that session keeps no copies.
- Of the 17 queues that keep files, none held a loose kept file that
  no loose session showed; the largest held 780 MB in 1,837 files, all
  shown by its 125 sessions.

## Decision

- A kept file that no session shows is no data any session can replay. A
  file a session shows stays, whatever its size, and finished sessions
  are still deleted only by `asqr history prune`, `asqr history delete`
  and `asqr queues delete`.
- At the end of the compaction, one sweep removes every loose kept file
  that no session needs. A loose session needs a file it names; a
  session in a month bundle needs it unless that bundle holds a copy
  that hashes to the name. A session names a file through the `path`
  asqr records, or anywhere in its bytes as `files/<name>`, so a place a
  later format adds and a session that is no JSON keep their files too.
  A longer name that starts with the same text matches as well, which
  only keeps more.
- The sweep replaces the removal after each month's rename, so one
  rule decides for every loose kept file. A copy written less than 24
  hours ago waits a day after its sessions are bundled, and a bundle
  that cannot be read keeps the copies of the month just bundled loose
  until it can.
- A file also has to be last modified more than 24 hours ago, the age
  after which the compaction removes temp files. The margin is for a
  file written outside the lock protocol. A copy tool that keeps the
  old modification time is not covered by it.
- Only regular files whose name has the form `<64 lowercase
  hex>.<1 to 8 of a-z0-9>` count. Temp files, other names, directories
  and links stay, and so do the `files/` entries of a bundle, which
  only `asqr history prune` and `asqr history delete` remove.
- The sweep reads the bundles before it takes the drafts lock, and no
  bundle read and no hashing happen under it, so no keep job waits long
  enough to give up. That is safe because what the bundles need only
  shrinks while the compaction holds the queue lock: no other compaction
  adds entries, and `asqr history prune` and `asqr history delete` drop
  only bundles, sessions and the files no other session of a bundle
  names through its recorded `path`; the search of the raw bytes only
  keeps more. A file that was never judged against the bundles is never
  removed.
- Under one hold of the drafts lock, the sweep lists `archive/files/`
  and reads the loose sessions again, then removes. The worker places
  copies and writes the recording that shows them under the same
  lock, so the sweep never sees a copy whose recording is still to
  come. The lock, not the age, keeps such a copy, as its modification
  time can be days old.
- The sweep takes the drafts lock only when it is about to remove a
  file. A loose session, a bundle or a bundled session that cannot be
  read, or that is a link to nothing, may name any file, so the sweep then removes nothing in that
  queue, and neither does it when the drafts lock stays taken. A
  bundle that is gone since the sweep listed it needs nothing.
- `asqr history compact` prints, after the bundles, `files: <n> loose
  copies removed, their bundles hold them` for the copies a bundle
  holds, and `files/<sha256>.<ext>: removed, no session shows it` for
  each copy no session shows, behind `<queue>: ` under `--all`. A sweep
  that stopped prints `skipped: loose kept files stay: <reason>` and
  makes the exit code 1, as a skipped month does. The asqr that watches
  a queue logs the same.
- `asqr history prune` keeps its rule for kept files no session
  shows.

Rejected: leaving files no session shows to `asqr history prune`;
deleting kept files that sessions show because of their size;
deleting old finished sessions without `asqr history prune`; keeping the
removal after each month's rename beside the sweep; counting a bundle
that cannot be read as needing nothing; reading the bundles under the
drafts lock; stopping the sweep at a session that is no JSON, as a
rejected invalid session is archived as it came; removing a file by
its age alone, without the drafts lock; naming each copy a bundle
holds on a line of its own.
