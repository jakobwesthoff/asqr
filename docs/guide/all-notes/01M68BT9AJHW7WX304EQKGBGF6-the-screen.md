---
title: "The screen"
tags: [guide/answer]
site:
  order: 4
---
This page explains what you see while you answer a session, from the top of
the screen to the bottom. Look here when a symbol or a line is new to you. How
to answer is on [Answering a
session](01M6916HYT9Z4N422AX47A8JQH-answering-a-session.md).

![The first question of a session: title bar, header, tabs, options and key bar](../pictures/first-question.png)

## Who is asking, and about what

The first lines tell you which session you have in front of you:

- **The title** stands next to `asqr`. A session without a title shows its id.
- **The queue and the number of sessions waiting** stand at the right, such as
  `default · 1 waiting`. The session you see is one of them.
- **The sender** stands below the title, such as `from Claude Code, my-app`.
  When the session builds on an earlier one, `follows` names that one.
- **The intro** is your agent's introduction to the questions.

A line `continues your draft of "<title>"` means that your agent replaced a
session you had started on, and asqr took over your answers. [Review, submit
and come back
later](01M68BT9BMFVCVEAACWR03B827-review-submit-and-come-back-later.md) says
more about that.

## Read a long intro

Above the questions, the intro takes at most two lines. When there is more, it
ends in `… i: more`, and `i` opens all of it.

![The whole intro of a session, shown by i, in a frame that scrolls](../pictures/intro-overlay.png)

`↑`/`↓` scroll, and the number at the bottom edge shows how far you are.
`esc`, `q` or `i` close the intro.

## See what is left to answer

The tab bar has a tab for each question, and the symbol in front tells you
where it stands:

| Symbol | Meaning |
|---|---|
| `☐` | The question has no answer yet. |
| `☒` | The question has an answer. A default you left as it is counts. |
| `ℹ` | The tab only tells you something and asks nothing. |
| `✔` | The review, where you submit. |

The heavy line marks the tab you are on. When the tabs do not all fit, `←` or
`→` at the end of the bar shows that there are more.

## The question and its options

Below the question's text, a dim line says how to answer, such as "pick one".
The options follow, and the marks on them mean:

| Mark | Meaning |
|---|---|
| `❯` | The cursor. |
| `( )`, `(•)` | You can pick one option. `(•)` is the picked one. |
| `[ ]`, `[x]` | You can pick several options. `[x]` is a picked one. |
| `1.` | The digit that picks the option. |
| `✎` | A field for an answer in your own words. |
| `◀ default` | The option your agent recommends. |

`Notes:` under the options shows your note on the question. `n` writes one.

`↑ more` or `↓ more` at the edge of the question means that it is longer than
the screen. Keep pressing `↑` or `↓`, and asqr scrolls to the rest.

> [!TIP]
> On a wide terminal, the text of a question stops at 100 columns.
> [Settings](01M68C1XVEMX1D38GK6GY0V1NZ-settings.md) can make it narrower or
> wider.

## Messages and keys at the bottom

The last line, the key bar, names the keys that work where the cursor is, so
it changes when you start typing. On a narrow terminal it leaves some of them
out, and `?` shows them all.

The line above it is the status line, which is for messages. It tells you, for
example, that your answers were sent or why a key did nothing. A message stays
until you press the next key. When there is none, the line tells you about
sessions that wait in [another
queue](01M68C1XV58STWHBH179QYXPZR-queues-keep-your-projects-apart.md).
