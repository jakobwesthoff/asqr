---
title: "Review, submit and come back later"
tags: [guide/answer]
site:
  order: 3
---
Nothing goes to your agent until you submit. This page shows how to check
your answers and send them, how to turn a session down, and how to stop in
the middle and go on later. The last sections explain what you see when a
session changes or goes away without you.

## Check your answers

The last tab, `✔ Review`, shows all your answers in one list. You reach it
with `→` from the last question.

![The review tab of an answered session: every answer on a line, the counts and the submit button](../pictures/review.png)

Next to each question stands your answer, and some have a mark:

- Text in quotes is what you typed.
- `(default)` is the recommendation of your agent, which you left as it
  was.
- `-` is a question you skipped.
- `+note` means that you wrote a note on the question.

The line below counts the answered, skipped and defaulted questions. To
change an answer, move to it with `↑` and press `enter`, which takes you
back to the question.

## Submit

The cursor starts on `[ Submit ]`, so when the list looks right, `enter`
sends your answers. You can submit with skipped questions, as every
question is optional.

If you want to tell your agent something about the session as a whole, move
down to `Note to the asker` first and type it there. `enter` in this field
submits the session with your note.

The status line then confirms what asqr sent, and the next waiting session
takes the screen:

![The notice after submitting a session, over the session that comes next](../pictures/sent-notice.png)

> [!NOTE]
> If the session file changed right before you submit, asqr sends nothing.
> It loads the new version and keeps the answers that still fit, so you can
> check them and submit again.

## Reject a session

Sometimes the whole session is wrong: the questions are out of date, or
they rest on a misunderstanding. Skipping all of them would not tell your
agent that. Reject the session instead: on the review tab, move down to
`Reject`, type a reason if you like, and press `enter`.

![The review tab with a note to the asker and a reason for rejecting typed in](../pictures/review-rejected-note.png)

Your agent learns that you rejected the session, and gets your reason. It
also gets the answers and notes you entered before, so they are not lost.

## Leave and come back later

You do not have to finish a session in one go. Press `q` to quit asqr. In a
field `q` types, so press `esc` first. asqr saves your answers as a draft
with every change, and the session stays in the queue.

When you start asqr on the same queue again, the session is back with your
answers filled in. To put a session aside without quitting, press `L` and
pick another one from the list. Your answers are kept there too.

> [!TIP]
> Did you answer the questions in the chat instead? Tell your agent, and it
> can take the session back, so that it leaves your screen.

## When the asker takes a session back

A session can disappear from your screen before you submit it. This happens
when the asker, usually your agent, withdraws it, for example because you
answered in the chat. A notice in the status line tells you:

```
↩ withdrawn "Release 0.2.0" by the asker
```

If you had entered answers already, asqr tells your agent to check with you
first. When it withdraws the session anyway, the notice says what happened
to them:

- `with your answers so far`: your agent got them, marked as a draft you
  did not send.
- `your answers to it are dropped`: your agent did not get them.

A session you have not looked at yet leaves without a notice.

## When the asker replaces a session

Your agent can also rework a session while you answer it, for example after
you told it that a question is unclear. The new session then takes the
place of the old one, and your answers move over.

![A session that continues the draft of the one it replaced: the header note and the information notice](../pictures/continues-draft.png)

The line `continues your draft of` at the top shows you that this happened.
Go through the questions once more before you submit: an answer that no
longer fits is gone, and a question your agent added starts fresh.

## When a session is invalid

A dialog that says a session is invalid means that asqr could not accept
the session file your agent wrote. You have nothing to answer in it.

![The dialog of a session file asqr answered with an error](../pictures/invalid-dialog.png)

asqr has sent the listed problems back to your agent, so it can correct the
file and ask again. Press any key to close the dialog.
