# 117. Watch only the inbox under inotify, and ignore reads

Date: 2026-12-07

## Status

Accepted

Amends [113. Watch the inbox through kqueue on macOS, with a watch per file](0113-watch-the-inbox-through-kqueue-on-macos-with-a-watch-per-file.md):
the per-file watches run only under kqueue, and an access that writes
nothing is no change

## Context

- notify's inotify backend, the default on Linux, reports when a file
  in a watched directory, or the directory itself, is opened, read or
  closed. Each report of the inbox watcher starts a sync, which lists
  the inbox and reads its files. Those reads were reported in turn, so
  the watcher never went quiet: the tests that wait for a quiet watcher
  ran until the CI job was cancelled.
- A watch of its own on an inbox file breaks under inotify when a rename
  replaces that file, as `asqr ask` does when it drops a session again:
  inotify reports the removal of the replaced file under the name the
  new one carries, and the debouncer drops the new file's arrival
  together with that removal. Nothing is reported.
- An inotify watch on a directory reports a file in it that is rewritten
  in place. The per-file watches exist for kqueue, whose directory watch
  does not.

## Decision

- The inbox watcher watches each inbox file only when notify watches
  through kqueue. Under any other backend it watches the inbox alone.
- A burst of events that holds only accesses that write nothing (an
  open, a read, a close after reading) is not reported. A close after a
  write is reported, since it ends a rewrite in place.

## Consequences

- Under inotify asqr holds one watch for the inbox, not one per waiting
  session.
- Under kqueue nothing changes: it reports no accesses.
