---
title: "Get started"
tags: [guide/start]
site:
  order: 2
---
This page takes you from installing asqr to your first answered session.
You start asqr, tell your agent to ask you something through it, answer,
and see your agent go on with your answers.

## What you need

- macOS or Linux.
  [Limits](01M68CASM4YTGM03NS3CKQS28G-limits.md#where-asqr-runs) says what to
  expect on Windows.
- A terminal of at least 60 columns by 15 rows.
- An agent that can run shell commands and write files. This page uses Claude
  Code as the example.

## Install

Homebrew installs asqr on macOS and Linux:

```sh
brew install jakobwesthoff/tap/asqr
```

If you do not use Homebrew, download a prebuilt binary from the [latest
release](https://github.com/jakobwesthoff/asqr/releases/latest), or build
asqr with Rust 1.97 or newer:

```sh
cargo install asqr
```

> [!NOTE]
> The build with `cargo` also needs a C compiler: Xcode's command line
> tools on macOS, `cc` or `gcc` on Linux.

## Start asqr

asqr runs in a terminal of its own, next to the one your agent works in.
Open both the same way: either as two plain terminals, or as two panes or
windows of one tmux session. Then asqr sees what your agent asks without
any setup.

In the terminal for asqr, run:

```sh
asqr
```

The first time, asqr asks whether to keep copies of the files a session
shows you, so that you can look at them again later. Press `enter` twice to
take the default. You can change it later in the
[settings](01M68C1XVEMX1D38GK6GY0V1NZ-settings.md#the-first-start).

![The first-start screen, which asks whether asqr keeps the files a session showed](../pictures/first-start.png)

Now asqr waits for questions. Leave it running.

![The empty queue with Talqi, waiting for a session](../pictures/empty-queue.png)

> [!TIP]
> If you use tmux, add these two lines to your tmux configuration, so that
> desktop notifications and images reach your terminal:
>
> ```
> set -g allow-passthrough all
> set -g focus-events on
> ```
>
> Then load the configuration, detach from tmux and attach again, and restart
> asqr. [Notifications, the terminal and
> tmux](01M68C1XVP8WV9Z6NWRJ1BEWT8-notifications-the-terminal-and-tmux.md#inside-tmux)
> shows each step.

## Ask your agent

With asqr waiting, start your agent in the other terminal, `claude` for
Claude Code. Give it something to ask about and tell it to use asqr:

> Use asqr to ask me the open questions about the release.

Your agent learns from asqr itself how to ask, so you do not have to
install anything into it. It writes its questions into a file, hands the
file to asqr and waits for your answers.

> [!TIP]
> If your agent does not know what to do with asqr, tell it to run `asqr
> skill` and read the output.

## Answer

When the questions arrive, asqr rings the terminal bell, and terminals
that support it show a desktop notification. The session opens on its first
question. Yours will differ from the one in the picture, a checklist before
a release:

![The first question of a session: title bar, header, tabs, options and key bar](../pictures/first-question.png)

Each question has a tab at the top, and the bar at the bottom names the
keys you can use. For a first session you need these:

- `↑`/`↓` move between the options.
- `enter` picks an option and moves on to the next question.
- `space` picks options where you can choose several, and `enter` then moves
  on.
- `←`/`→` go to the previous or the next question. A question you leave
  without an answer is skipped, but an option marked `◀ default` counts as
  your answer.
- Where a question wants text, type your answer and press `enter`.
- `?` shows the keys. In a text field, press `esc` first.

After the last question comes the review tab, which lists your answers.
Press `enter` on `[ Submit ]` to send them.

![The review tab of an answered session: every answer on a line, the counts and the submit button](../pictures/review.png)

## Your agent goes on

The status line, the line above the keys at the bottom, confirms that asqr
sent your answers. Your agent was waiting for them: it reads your answers and
notes and goes on with its work. asqr keeps running and shows the next session
when your agent has more to ask.

## Next

You have answered your first session. [Answering a
session](01M6916HYT9Z4N422AX47A8JQH-answering-a-session.md) goes on from
here with notes, context beside a question and coming back later. If
something did not work, look under [When something does not
work](01M690YKZXCMGCA31H3HTHFYJE-common-questions.md#when-something-does-not-work).
