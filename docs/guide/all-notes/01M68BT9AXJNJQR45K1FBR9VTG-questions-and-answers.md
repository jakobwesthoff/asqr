---
title: "Questions and answers"
tags: [guide/answer]
site:
  order: 5
---
Your agent can ask in different ways: pick one option, pick several, or type
an answer. This page shows how to answer each kind, how to change your mind,
and how to work in the text fields.

The dim line under a question tells you which kind you have in front of you:

| The line reads | What you do |
|---|---|
| "pick one" | [Pick one option](#single-choice) |
| "pick any", "pick up to 3 items" and the like | [Pick several options](#multiple-choice) |
| "type your answer" | [Type a text](#typed-answer) |
| "nothing to answer" | [Read, and go on](#info-item) |

You can come back to any question until you submit. The cursor then stands on
the answer you gave, so `enter` keeps it and goes on.

## Single choice

Move to the option you want and press `enter`. asqr picks it and goes on to
the next question. Pressing the option's digit, `1` to `9`, does the same in
one step.

![A single choice with the second option picked, after going back to the question](../pictures/single-picked.png)

To change your answer, go back and pick another option. To give no answer
after all, press `backspace` on the picked option. This also clears a default
you do not want to send.

## Multiple choice

Check every option you want with `space` or its digit, and press `enter` when
you are done. `space` on a checked option clears it again.

![A multiple choice with its default option checked and a second option toggled](../pictures/multi-default.png)

Your agent can say how many options it hopes for, such as "pick up to 3
items". asqr then counts your picks next to it, green within that range and
yellow outside. This is only a hint: you can pick more or fewer, and your
agent gets what you picked.

## Your own answer

When none of the options fits, look for a last row marked `✎`. Not every
question has one. Move there and type.

![Typing an own answer on the last row of a multiple choice](../pictures/own-answer.png)

- In a multiple choice, your text goes to your agent along with the options you
  checked.
- In a single choice, it takes the place of an option. When an option is
  already picked, a default included, press `enter` in the field so that your
  text counts instead.

The mark in front of the row, `(•)` or `[x]`, shows that your text counts. To
take the answer back, delete the text.

> [!TIP]
> When the question has no such row, write what you want in a
> [note](#notes).

## Typed answer

Some questions ask for a text. The cursor is in the field already, so type and
press `enter` to go on.

![A text question whose length counter shows the answer is inside the target range](../pictures/text-counter.png)

When your agent hopes for a certain length, a counter shows how many
characters you have typed. `61/120` means 61 characters of the 120 it wants at
most. Above that the counter shows `!`, and `!!` once you pass a second, higher
limit your agent set. You can send a longer text all the same.

## Info item

Sometimes your agent wants you to know something before you go on, and asks
nothing. Read it and press `enter`.

![An info item, which shows a text and takes only a note](../pictures/info-item.png)

If you want to reply, write a note.

## Notes

A note tells your agent what the answer alone cannot: a condition, a doubt, or
why you skipped the question. Press `n`, type, and finish with `enter` or
`esc`. In a text field, press `esc` first, as `n` types a letter there.

![A note typed on a question](../pictures/note-open.png)

Every question and every info item takes one note. A note does not count as an
answer, so a question with only a note goes to your agent as skipped, together
with the note.

## Typing in fields

Own answers, typed answers and notes all work the same way while you type:

- `ctrl-j` starts a new line, as `enter` finishes the field.
- `esc` stops typing, so that keys such as `n` and `q` are commands again.
- `←` at the start of an answer goes to the previous question, and `→` at its
  end to the next one. A note stays open.
- Pasted text goes in as a whole. A line break in it does not submit anything.

For a longer text, press `ctrl-g` to write it in your editor. asqr waits until
you close the editor and then puts the text into the field.

> [!TIP]
> asqr opens the editor set in the variable `VISUAL`, or else in `EDITOR`. A
> graphical editor has to wait until you close the file. For VS Code, set
> `VISUAL="code -w"`.

asqr saves what you type as you go, so you can quit and continue later.
[Keys](01M68AZYKWFPJAHTFZ0JPNNAK7-keys.md#in-a-field) lists every key for
moving and deleting in a field.

## Callouts

Your agent can set off a part of its text that you should not miss, such as a
warning. Such a callout has a bar at its left, and its symbol and colour tell
you the kind:

| Kind | Symbol | Colour | Your agent writes |
|---|---|---|---|
| Note | `●` | blue | `> [!NOTE]` |
| Tip | `◆` | green | `> [!TIP]` |
| Important | `■` | magenta | `> [!IMPORTANT]` |
| Warning | `▲` | yellow | `> [!WARNING]` |
| Caution | `✕` | red | `> [!CAUTION]` |

Your agent can also give a callout a title of its own, which then stands in
place of the kind. [What your agent can ask
you](01M68C6WV57K25ZD05875QJY73-what-your-agent-can-ask-you.md#warnings-in-a-question)
shows a question with callouts.
