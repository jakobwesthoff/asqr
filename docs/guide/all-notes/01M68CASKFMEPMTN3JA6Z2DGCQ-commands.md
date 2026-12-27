---
title: "Commands"
tags: [guide/reference]
site:
  order: 2
---
Every asqr command. `asqr --help` lists them too, and `asqr <command>
--help` describes the flags of one.

## Commands

| Command | What it does |
|---|---|
| `asqr`, `asqr watch` | Starts the TUI, in which you answer sessions. Takes `--no-notify`, `--no-bell`, `--no-title` and `--layout auto\|beside\|below`. |
| `asqr new` | Prints a session skeleton without an id, to start a session file from. |
| `asqr validate <file>` | Checks a session file and reports its errors and warnings. |
| `asqr schema [--result]` | Prints the JSON Schema of session files, or with `--result` of result files. |
| `asqr ask <file> [--wait] [--timeout <secs>] [--force] [--replaces <id>]` | Validates a session file, assigns a ULID when the id is missing, makes the paths of context entries absolute, drops the file into the queue and prints the id. `--wait` waits for the result and prints it instead of the id. `--timeout` bounds that wait and needs `--wait`. `--force` moves an unread result of the same id into the archive first. `--replaces` withdraws a waiting session and drops the new one in its place, with the draft of the person carried over. |
| `asqr wait <id> [--timeout <secs>]` | Waits for the result and prints it. Without `--timeout` it blocks. |
| `asqr result <id>` | Prints the result if it is there, like `wait --timeout 0`. |
| `asqr withdraw <id> [--force]` | Takes a waiting session back and prints its result, with the status `withdrawn`. `--force` takes one that you started answering. |
| `asqr status [--json] [--limit <count>\|--all] [--since <age>]` | Lists the waiting sessions, with or without a draft answer, the answered sessions and the asqr that watches the queue. A waiting session whose draft has answers reads `(draft with answers)` after its id. `--since` keeps the sessions answered within an age such as `2h`, `--limit` lists at most that many, 10 by default. |
| `asqr history [--json] [--all] [--limit <count>] [--since <age>]` | Lists the finished sessions of the queue, newest first, each with the reference `asqr replay` takes. `--all` lists every queue under the data directory, and next to `--queue` or `--dir` every finished session of that queue. `--limit` lists at most that many sessions for each queue, 10 by default except for `--all` next to a queue flag, and `--since` the sessions archived within an age such as `2d`. |
| `asqr history compact [--all]` | Bundles finished sessions and results older than 30 days into month bundles and removes kept files no session shows. `--all` does it for every named queue. |
| `asqr history prune --older-than <age> [--yes]` | Lists what it would delete: archive entries and bundles of months older than the age, with the kept files only they showed. With `--yes` it deletes them. |
| `asqr history delete <ref> [--yes]` | Lists what it would delete of one finished session, named by its reference, with the kept files only it showed. With `--yes` it deletes them. The result of the session stays. |
| `asqr replay <ref> [--json] [--extract <dir>]` | Opens a finished session read-only in the terminal UI, with your answers filled in and the copies asqr kept of the files it showed. With `--json` it prints the session, its result and the state of each file as one JSON object, and with `--extract` it writes them into a new or empty directory. Neither needs a terminal. |
| `asqr queues [--json] [--hidden]` | Lists the named queues in use with their waiting sessions, their results and the asqr that watches each. `--hidden` lists the others. |
| `asqr queues hide <name> [--force]` | Takes a named queue out of the lists and keeps its history. A queue with waiting sessions is refused unless `--force` rejects them first. The default queue and a queue an asqr watches are never hidden. |
| `asqr queues delete <name> [--force] [--yes]` | Lists what a named queue holds, and with `--yes` deletes it with all its history. A queue with waiting sessions is refused unless `--force` rejects them first, and a queue an asqr watches always. |
| `asqr queues delete --empty [--yes]` | Lists, and with `--yes` deletes, every named queue that no asqr watches and that holds nothing. |
| `asqr paths [--json]` | Prints where the queue and its files are. |
| `asqr skill [<part> \| --install <dir>]` | Prints the skill of this asqr, or one of its parts, or writes it to `<dir>/asqr/`. |

`asqr history prune` takes ages in days (`d`), weeks (`w`), months of 30 days
(`mo`) and years of 365 days (`y`), at least 30 days. `--yes` is what makes
`history prune`, `history delete` and `queues delete` delete anything. They are
the only commands that delete sessions or results.

[History and
replay](01M68KBBY1Y1YB4YFQ8WC37QP5-history-and-replay-look-at-what-you-answered.md)
explains `history` and `replay`, and [Keeping files, compact and
prune](01M68KBBYC1XNESEFMG0QW8GW1-keeping-files-compact-and-prune.md) explains
`history compact` and `history prune`.

## Messages

An error starts with `error: `, a warning with `warning: ` and a hint with
`hint: `. `asqr` without a terminal on stdin and stdout prints `error: asqr
needs a terminal; run it in a terminal of its own` and exits with 1. Where
another asqr already watches the queue it prints `error: another asqr is
watching this queue (pid <pid> on <host>)`, with the tmux session where
there is one, and exits with 1.

The refusals of `ask` for a session you are answering, and of `withdraw` and
`ask --replaces` for an answered session or an unread result, name the
command that reaches the queue, such as `asqr --dir <path> result <id>`.
Plain `asqr result <id>` does not reach a queue chosen by `--queue`,
`--dir` or a variable.

## Flags every command takes

`--queue <name>` works on the named queue under the platform's data directory,
and `--dir <path>` on the queue in a directory. The two do not combine. The
[page on queues](01M68C1XV58STWHBH179QYXPZR-queues-keep-your-projects-apart.md)
says how asqr chooses the queue without them. `asqr queues hide` and `asqr
queues delete` take the queue by its name, and these flags choose nothing there.

`--no-notify`, `--no-bell`, `--no-title` and `--layout` stand before
`watch` or alone. Next to any other command they are a usage error.

## Exit codes

The same for every command, except that `history` ends with 0, 1 or 2 only:
how a session ended shows in its row and never as 10 to 14.

| Code | Meaning |
|---|---|
| 0 | Success: the result is `submitted`, the file was dropped, `withdraw` withdrew the session, or the command did its job. |
| 1 | asqr itself failed: I/O, a refused `ask`, `withdraw`, `queues hide` or `queues delete`, a held lock, no terminal. |
| 2 | Usage error. |
| 10 | The result is `cancelled`: you rejected the session. |
| 11 | The result is `error`, or a file fails validation. |
| 12 | Timeout: no result yet. |
| 13 | No result will come: nothing in the queue has the id, or the session left without one. |
| 14 | The result is `withdrawn`: the asker took the session back. |
