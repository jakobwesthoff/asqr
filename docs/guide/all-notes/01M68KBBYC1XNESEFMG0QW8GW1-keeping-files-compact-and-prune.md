---
title: "Keeping files, compact and prune"
tags: [guide/reference]
site:
  order: 4
---
The files your agent shows you are often temporary. asqr keeps a copy of them
when you finish a session, so that [a
replay](01M68KBBY1Y1YB4YFQ8WC37QP5-history-and-replay-look-at-what-you-answered.md)
can show them later. This page helps you choose what asqr keeps, and make room
when its archive of finished sessions gets too large.

## Choose what asqr keeps

The setting `Keep files` decides which copies asqr makes. Press `,` in asqr to
open the settings, and change it with `←`/`→`:

| Value | What asqr keeps |
|---|---|
| `compact copies` (default) | Images as WebP copies, about a fifth of their size. Every other file as it is. |
| `exact copies` | Every file byte for byte, images included. |
| `no copies` | No file, only its size, date and checksum. |

With the default, a replay shows your images again, but the copy is not the
original file. Choose `exact copies` if you may need the originals, and `no
copies` if asqr should not store the files a second time.

![The settings pane on its Keep files row](../pictures/settings-keep-files.png)

The change applies from the next session you finish.
[Settings](01M68C1XVEMX1D38GK6GY0V1NZ-settings.md) explains the pane, and how to
set this in a file or a variable instead.

Some files get no copy, whatever you choose:

- images over 64 MiB and other files over 8 MiB,
- files that were already gone when you finished the session,
- the files of a session your agent took back or replaced.

> [!NOTE]
> asqr makes the copies in the background after you submit. If you quit before
> it is done, it waits up to 10 seconds for them. `ctrl-c` ends the wait, and
> the sessions not done yet get no copies. Your answers are saved either way.

## How asqr packs old sessions

You don't have to tidy up regularly, as asqr packs its archive itself. When you
start it, it moves the sessions and results older than 30 days into one zip file
for each month, together with their kept files. `asqr history` and `asqr replay`
still find these sessions.

For a queue you rarely open in asqr, you can do the same by hand:

```sh
asqr history compact
asqr history compact --all
```

The first command packs your current queue, the second every named queue. Both
leave out a queue that another asqr is watching.

## Making room

asqr never deletes a session or a result on its own, so the archive grows. When
it takes too much space, delete the old months. First look at what would go:

```sh
asqr history prune --older-than 90d
```

This only lists the files:

```
would remove <queue>/archive/2026-06.zip
nothing was removed; run again with --yes to remove these
```

If you agree with the list, run the command again with `--yes`:

```sh
asqr history prune --older-than 90d --yes
```

The sessions of these months are then gone for good, with the files kept for
them and the results packed with them. Two rules decide what goes:

- **Only whole months go.** On 15 December, `--older-than 60d` reaches back to
  the middle of October. It deletes September and everything before, and October
  stays.
- **The age is at least 30 days.** You can give it in days, weeks, months or
  years: `90d`, `8w`, `6mo` or `1y`.

`prune` works on one queue. If you are done with a project, you can delete its
whole queue instead, as
[Queues](01M68C1XV58STWHBH179QYXPZR-queues-keep-your-projects-apart.md) explains.

## Delete a single session

When one session should go, for example because it showed something private, look
up its `REF` with `asqr history` and delete it by that:

```sh
asqr history delete K7RT2M9C
asqr history delete K7RT2M9C --yes
```

As with `prune`, the first command only lists what would go and the second
deletes it. The copies of its files go too, except those that another session
also showed.

> [!IMPORTANT]
> The result with your answers stays. To remove it too, delete the file named
> after the session's id in the `outbox` directory, which `asqr paths` prints.
> Once the result is older than 30 days, asqr has packed it into the zip of
> its month, and it goes with `asqr history prune`.
