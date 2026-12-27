---
title: "Notifications, the terminal and tmux"
tags: [guide/queues]
site:
  order: 5
---
You don't have to keep an eye on asqr while your agent works. asqr tells you
through your terminal when a session arrives, how many wait and how far you are.
This page shows what to expect, how to switch it off and what tmux needs so that
notifications and images reach you.

## A new session

When a session arrives, asqr rings the terminal bell and sends a desktop
notification. Terminals such as Ghostty, iTerm2 and kitty show it. Sessions that
already wait when you start asqr trigger neither.

If you want less of it, start asqr with one flag or both:

```sh
asqr --no-notify --no-bell
```

`--no-notify` switches the notification off, and `--no-bell` the bell.

## The terminal title

When asqr runs in a tab you are not looking at, the title of the tab still tells
you whether something waits: `asqr · 2 waiting`. On a queue other than
`default` it names the queue too, such as `asqr · asqr-todos · 2 waiting`.

Inside tmux it is the title of asqr's pane. `--no-title` leaves the title alone.

## Progress

Some terminals also show how much of the current session you have answered.
Outside tmux you need no setting for it:

- Ghostty from 1.2.0 and iTerm2 from 3.6.6 show a bar in the window.
- Windows Terminal shows a ring on the tab.
- kitty from 0.39.0 shows the percentage in the tab's title, only inside tmux.

Other terminals show no progress. Inside tmux it needs the settings
[below](#inside-tmux).

The progress counts a question with a default as answered, even before you
touch it.

## Inside tmux

tmux stands between asqr and your terminal, and it holds back notifications and
images unless you allow them. Without that you get only the bell, and images
show as coarse blocks. Put these two lines into your tmux configuration, such as
`~/.tmux.conf`:

```
set -g allow-passthrough all
set -g focus-events on
```

Then make them take effect:

1. Load the file into the running tmux with `tmux source-file ~/.tmux.conf`.
2. Detach from tmux and attach again, as tmux applies `focus-events` only then.
3. Quit asqr and start it again, as it checks for images only at its start.

The first line lets asqr reach your terminal. With `on` instead of `all`, tmux
passes things on only while you see asqr's pane, so you can miss notifications
that arrive while you work in another window. tmux knows `all` from version
3.4. In tmux 3.3, write `on`.

The second line tells asqr when you come back to it. An image that arrives while
your terminal shows another tmux session gets lost. In terminals with the Kitty
graphics protocol, such as Ghostty and kitty, asqr sends it again once you are
back, but only when tmux reports that. If `focus-events` is off, the status line
warns you there at the start: `set tmux's focus-events on, or images may stay
blank`.

> [!TIP]
> If images still show as coarse blocks, quit asqr and start it again in a
> window you are looking at. In a tmux window nobody sees, asqr cannot find out
> which images your terminal can show.

## Size and colours

asqr needs a terminal of at least 60 columns by 15 rows. On a smaller one it
shows this message instead of the session. Make the window larger, and the
session is back.

![What asqr shows on a terminal under 60 by 15](../pictures/too-small.png)

If you prefer a terminal without colours, set the variable `NO_COLOR`:

```sh
NO_COLOR=1 asqr
```

Marks, pointers, bold and dim text stay, so the screen says the same as with
colours.
