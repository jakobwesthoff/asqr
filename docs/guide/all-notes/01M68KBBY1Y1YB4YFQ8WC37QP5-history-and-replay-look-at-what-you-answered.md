---
title: "History and replay: look at what you answered"
tags: [guide/queues]
site:
  order: 3
---
Sometimes you want to know later what you decided, and what the diff or image
looked like when you did. asqr keeps every session you finish. `asqr history`
lists them, and `asqr replay` shows one again with your answers filled in.

## Find a session

`asqr history` lists the last 10 finished sessions of your queue, the newest
first. With `--limit` you choose how many you see:

```
$ asqr history --limit 3
queue: default
finished (3 of 52):
REF       WHEN          STATUS      FILES        TITLE
K7RT2M9C  29 Oct 17:05  sent        1 of 3 gone  Look at the fetcher change
H3WQ8N5X  29 Oct 16:41  sent        -            Release 0.2.0
D0M6Z4TB  29 Oct 11:20  withdrawn*  -            Release 0.2.0

* withdrawn by the asker; the answers you had entered are kept as a draft

Open one with: asqr replay <REF>
```

Look for the title and the time, and note the `REF` in front. You open the
session with it. Two more columns tell you what to expect:

- `STATUS` says how the session ended. `sent` means you submitted it, `rejected`
  that you turned it down, and `withdrawn` that your agent took it back. `error`
  marks a session file that was invalid.
- `FILES` says whether asqr has the files the session showed, such as `3 kept`.
  `gone` files were missing or unreadable when you finished, and `not kept` means
  that asqr made no copy. A `-` stands for a session without files.

If the session is not in the list, look further back or in your other queues:

```sh
asqr history --since 2w --limit 50
asqr history --all
```

The first command lists up to 50 sessions of the last two weeks. The second
lists the last 10 of every queue.

## Open a session again

Give `asqr replay` the reference from the list:

```sh
asqr replay K7RT2M9C
```

You don't need to name the queue, as asqr looks in all of them. Only a queue you
chose with `--dir` needs that flag here too.

The session opens on its first question, on the screen you know from answering.
Your pick stands out, and the other options are dim.

![A finished session shown again: read-only, its answers filled in](../pictures/replay-answered.png)

A replay is read-only, so you cannot change an answer by accident. `←`/`→` move
between the questions, `tab` goes to the context and `q` closes the replay. The
asqr you answer in can keep running meanwhile.

The last tab, `Result`, has everything on one page: when you sent the session,
each answer, and your note to the asker. For a session you rejected, it also
shows your reason.

![The Result tab of a replay: how the session ended and every answer](../pictures/replay-result.png)

## Find answers you never sent

Your agent can take a session back while you are still answering it. asqr keeps
what you had entered. The list marks such a session `withdrawn*`, and its replay
shows your unsent answers.

They are dim, and your pick ends in `◀ draft`, so you can tell them from answers
you sent.

![A withdrawn session: the unsent draft shows dim, its pick marked as the draft](../pictures/replay-withdrawn.png)

## See the files as they were

A file may have changed or gone since you answered. A replay therefore shows the
copy asqr made when you finished the session, never the file as it is today.

![A replay draws a file from its kept copy](../pictures/replay-file.png)

`o` opens the copy in another app. `d` shows where the copy lies, where the
original was, and the size, date and checksum.

![The details of a kept file, which d opens](../pictures/replay-details.png)

If asqr has no copy, a card takes the place of the file. A yellow card means
that the file was there and asqr did not keep it, for example because you chose
`no copies` in the settings or the file was too large. The card still names the
file, its size and its date.

![A file the archive did not keep shows a card with what it recorded](../pictures/replay-not-kept.png)

A red card most often means that the file was already missing when you finished
the session. The card names the reason.

![A file that was missing when the session finished](../pictures/replay-missing.png)

[Keeping files, compact and prune](01M68KBBYC1XNESEFMG0QW8GW1-keeping-files-compact-and-prune.md)
explains which files asqr keeps and how you change that.

## Take a session out of asqr

To keep the answers with your project, or to work on them with a script, write
the session into a new directory:

```sh
asqr replay K7RT2M9C --extract fetcher-review
```

You get the questions as `session.json`, your answers as `result.json` and the
kept files in `files/`. [How an agent
asks](01M68C6WTNJGM2A5WY0C3EYKRT-how-an-agent-asks.md#a-finished-session-as-data)
describes these files.

If you want a session gone from the list instead, see [Delete a single
session](01M68KBBYC1XNESEFMG0QW8GW1-keeping-files-compact-and-prune.md#delete-a-single-session).
