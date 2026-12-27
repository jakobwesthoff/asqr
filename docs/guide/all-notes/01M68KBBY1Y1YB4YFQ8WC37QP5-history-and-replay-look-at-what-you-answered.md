---
title: "History and replay: look at what you answered"
tags: [guide/queues]
site:
  order: 3
---
A finished session stays in the queue's archive, so you can look at what
you answered later. Most of the time two commands do it:

```sh
asqr history
asqr replay <REF>
```

`asqr history` lists the finished sessions, newest first, each with a reference,
and `asqr replay` opens one of them again, read-only, with your answers filled
in and the copies asqr kept of the files it showed. `q` leaves it.

## Details

### The list

`asqr history` lists the finished sessions of the queue, newest first:

```
queue: default
finished (10 of 52):
REF       WHEN          STATUS      FILES        TITLE
K7RT2M9C  29 Oct 17:05  sent        1 of 3 gone  Look at the fetcher change
H3WQ8N5X  29 Oct 16:41  sent        -            Release 0.2.0
D0M6Z4TB  29 Oct 11:20  withdrawn*  -            Release 0.2.0

* withdrawn by the asker; the answers you had entered are kept as a draft

Open one with: asqr replay <REF>
```

- `REF` is the last 8 characters of the ULID in the archive name of the
  session. Session ids repeat and the ULID does not, so the reference and
  not the id names an entry.
- `WHEN` is the time the result was finished, in your local time zone. A
  session without a result shows the time it was archived.
- `STATUS` is `sent` for a submitted session, `rejected`, `error`,
  `withdrawn` or `no result`. `withdrawn*` is a withdrawn session whose
  result carries an unsent draft of your answers.
- `FILES` counts the files the session recorded: `3 kept`, `1 of 2 gone`
  for files that were missing or unreadable when you finished the session,
  `2 not kept`, `1 of 3 not kept` where some files were kept and some not,
  and `-` for a session that shows or records none. A gone file takes
  precedence over a file not kept.
- `TITLE` is the session's title, or its id without one. A control
  character in a title is printed as U+FFFD, so a title cannot move the
  cursor or change the terminal.

`--limit <count>` lists at most that many sessions, 10 by default, and the
header reads `finished (10 of 52):` where the limit cut the list. With
`--since` it reads `finished (4 in 3d):`, and with both `finished (10 of 52
in 3d):`. The age shows in the largest unit that holds it exactly, so
`--since 24h` reads `1d`. `--since
<age>` keeps the sessions archived within an age such as `2d` or `3w`.
`--all` lists the finished sessions of every queue under the data directory, one
block for each queue, and `--limit` and `--since` then apply to each queue. Next
to `--queue` or `--dir`, `--all` lists every finished session of that queue,
without the limit of 10 unless you give `--limit`. `--json` prints the list as
JSON. A month bundle that cannot be read gives a `warning:` line on stderr, and
the other sessions are listed. `history` ends with 0, 1 or 2 only: how a session
ended shows in its row and never as an exit code from 10 to 14.

`asqr history delete <REF>` deletes one of the listed sessions, as [Keeping
files, compact and
prune](01M68KBBYC1XNESEFMG0QW8GW1-keeping-files-compact-and-prune.md#deleting-with-prune)
describes.

### Opening one

`asqr replay <REF>` opens the session with that reference. The reference
is the one `history` prints. Six or more of its characters are accepted,
in any case.

- asqr looks for the reference in the default queue and in every named
  queue under the data directory, and in the queue `--dir` names.
- A reference that ends several sessions exits with 1 and lists them, with
  their reference, queue, the time they were archived and their title, so
  that a longer reference can name one. A reference that ends none exits
  with 1 too. One of fewer than 6 or more than 8 characters, or with a
  letter no ULID holds (`I`, `L`, `O`, `U`), is a usage error, exit code 2.
  These errors start with `error: ` like those of every other command.
- A session file that does not parse or validate, and a bundle that
  cannot be read, end the replay with an error and exit code 1. Without a
  terminal the replay in the terminal UI fails as `asqr` does. `--json`
  and `--extract`, which print or write a finished session as data, need
  none; [How an agent
  asks](01M68C6WTNJGM2A5WY0C3EYKRT-how-an-agent-asks.md#a-finished-session-as-data)
  describes them.
- The replay takes no lock and writes nothing into the queue, so it runs
  beside the asqr that watches the queue. It rings no bell and sends no
  notification. It counts the sessions waiting in the queue in the title
  bar and says in the status line where to answer them. The terminal title
  is `asqr replay <REF>`.
- It exits with 0 when you quit.

### The screen

The replay is the screen you know, with your answers filled in and nothing
writable. It opens on the first question, and its last tab is `Result`. As in a
live session, a question opens with the cursor on its answer.
The title bar reads `asqr ◷ read-only` followed by the title, and shows
the queue and `replay <REF>` at the right end. The status line at rest,
in the warning colour, says how the session ended and when.

![A finished session shown again: read-only, its answers filled in](../pictures/replay-answered.png)

The options you did not pick are dim, and the pick keeps its mark. A
question you skipped shows no pick, also where it has a default.

`space`, the digits, `n`, `backspace`, `L`, `w`, `,` and `ctrl-g` do
nothing, no field takes the keys, and no key saves a draft or sends a
result. `enter` moves to the next question. Moving between questions and
rows, `tab`, `o`, `z`, `s`, `i`, `?`, `q` and `ctrl-c` work as they do
elsewhere.

#### The result tab

The last tab opens with one line on how the session ended, such as `Sent
Thu 29 Oct 16:41`. It lists every question with its answer, as the review
of a session does, the counts of answered, skipped and defaulted
questions, and the note to the asker. A rejected session adds the reason.
There is no submit button and no field.

![The Result tab of a replay: how the session ended and every answer](../pictures/replay-result.png)

#### A withdrawn session

The answers of a withdrawn session are the unsent draft that its result
carries. They show dim, the option the draft picked ends in `◀ draft`,
and the tab of the result carries `↩`. The status line ends in `dim is
your unsent draft`.

![A withdrawn session: the unsent draft shows dim, its pick marked as the draft](../pictures/replay-withdrawn.png)

An `error` result, or no result, leaves the session empty.

### The files a session showed

A session shows files by path, and the file at that path may be gone or
changed by now. A replay never draws the file at the original path. It
draws the kept copy, which asqr made when you finished the session, and
names it in the pane's header by the name it had. The pane's bottom rule
says what became of the file: `kept copy · 765 B · d details`.

![A replay draws a file from its kept copy](../pictures/replay-file.png)

`d`, from the question or from the pane, opens a frame with where the kept
copy lies and the bundle it is stored in, the original path, the size of
the original and of the copy, the modification time and the SHA-256 of
the original and of the copy. Any key closes it.

![The details of a kept file, which d opens](../pictures/replay-details.png)

Where the archive holds no copy to show, a card stands in the place of the
file, with the original path:

- A warning card for a file that was not kept. It shows the size, the
  modification time and the first and last digits of the SHA-256, and why
  where the file was too large. The bottom rule reads `fingerprint only`.

  ![A file the archive did not keep shows a card with what it recorded](../pictures/replay-not-kept.png)

- A red card for a file that was missing or unreadable when the session
  finished.

  ![A file that was missing when the session finished](../pictures/replay-missing.png)

- A warning card, `Not recorded: this session was archived without its
  files`, for a path the archived session names without any record.
- A red card for a kept copy that is gone from the archive or does not
  hash to its name. The bottom rule reads `damaged copy`.

A diff shows the card of its first side that has no good copy. `o` opens
an entry only when every file it names is a kept copy. Which files asqr
keeps is a setting, described on the page about
[keeping files](01M68KBBYC1XNESEFMG0QW8GW1-keeping-files-compact-and-prune.md).
