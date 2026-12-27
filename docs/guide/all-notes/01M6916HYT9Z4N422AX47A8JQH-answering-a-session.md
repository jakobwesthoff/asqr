---
title: "Answering a session"
tags: [guide/answer]
site:
  index: true
  label: Answering
  order: 2
---
asqr shows one session at a time, with a tab for each question. You move
freely between the questions, answer them in any order and send all your
answers at the end. This page has what you need for most sessions, and the
pages after it have the details.

## The screen at a glance

![The first question of a session: title bar, header, tabs, options and key bar](../pictures/first-question.png)

- The title bar names the session and counts the sessions waiting.
- Under it stand who sent the session and its intro.
- The tab bar has a tab for each question, and the review as its last
  tab. A tab shows `☒` once its question is answered.
- The question and its options fill the middle.
- The key bar at the bottom names the keys that work where the cursor is.

[The screen](01M68BT9AJHW7WX304EQKGBGF6-the-screen.md) names every part.

## Pick, type and move on

- `↑`/`↓` (or `k`/`j`) move between the options.
- `enter` picks the option under the cursor and moves on to the next
  question. A digit from `1` to `9` picks that option, or toggles it in a
  multiple choice.
- In a multiple choice, `space` toggles an option and `enter` moves on.
- `←`/`→` (or `h`/`l`) go to the previous and the next question.
- In a text question, and on the last row of a question that takes your
  own answer, which starts with `✎`, what you type goes straight into the
  answer. `esc` leaves the field.
- `n` writes a note on the question.
- A question opens with the cursor on your answer, or on the default while
  you have not touched it, so `enter` keeps it.

Every question is optional. An option marked `◀ default` is the asker's
recommendation, and left as it is, it counts as your answer. [Questions
and answers](01M68BT9AXJNJQR45K1FBR9VTG-questions-and-answers.md) explains
each kind of question.

> [!TIP]
> Skip what you cannot decide yet, and say why in a note (`n`). Your
> agent gets the note with the skipped question.

> [!TIP]
> Where every question carries a `◀ default` you agree with, go to the
> review tab: it shows each answer and how many are skipped, and `enter`
> on `[ Submit ]` sends them.

## Context beside the question

When a question comes with a diff, a file or an image, asqr shows it in a
pane beside or below the question. `pgup`/`pgdn` scroll it while you stay
on the question. [Context: files, diffs and
images](01M68BT9B5R7ASMVGW9SHK8MB2-context-files-diffs-and-images.md) shows
the rest.

## More than one queue

Sessions wait in a queue, and each asqr watches one. Inside tmux, each
tmux session has a queue of its own; outside tmux, asqr and your agents
use the `default` queue unless you name another with `--queue <name>`.

- When sessions wait in a queue that no asqr watches, the status line says
  so, such as `2 sessions wait in asqr-todos   w  queues`.
- `w` opens the queue switcher. `↑`/`↓` and `enter` switch to another
  queue without a restart, and asqr saves your drafts in the old queue
  first. The switcher's footer says what your agents need to follow.
- `backspace` on a queue in the switcher deletes it when it holds nothing
  and hides it otherwise, after a question in the status line.
- `L` lists the sessions waiting in the queue you watch.

[Queues](01M68C1XV58STWHBH179QYXPZR-queues-keep-your-projects-apart.md) has the
details.

## Settings

`,` opens the settings pane. Its four settings decide how diffs open, how
wide a question's text gets, where the context shows and whether asqr
keeps copies of the files a session showed. `↑`/`↓` pick a setting and
`←`/`→` change it, saved at once.
[Settings](01M68C1XVEMX1D38GK6GY0V1NZ-settings.md) has the details.

## Help

`?` shows the keys that work where you are.

![The help over a session, with the screen behind it dimmed](../pictures/help.png)

## Send your answers

The last tab is the review, and `enter` on `[ Submit ]` sends your
answers. `q` quits and keeps them as a draft. [Review, submit and come
back later](01M68BT9BMFVCVEAACWR03B827-review-submit-and-come-back-later.md)
explains both.

> [!TIP]
> To look at what you answered earlier, `asqr history` lists the finished
> sessions and `asqr replay <REF>` opens one again, read-only, with your answers
> filled in. [History and
> replay](01M68KBBY1Y1YB4YFQ8WC37QP5-history-and-replay-look-at-what-you-answered.md)
> has the details.
