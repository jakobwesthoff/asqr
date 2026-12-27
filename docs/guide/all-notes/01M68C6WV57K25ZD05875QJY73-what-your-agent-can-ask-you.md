---
title: "What your agent can ask you"
tags: [guide/agents]
site:
  index: true
  label: Your agent
  order: 3
---
Your agent can put a whole set of questions in front of you at once: the
open decisions before it starts, a list of review findings, drafts to
choose from. It can also walk you through something it prepared, such as a
report or a new text. This page shows what to ask your agent for, what you
then see in asqr, and how to go on from your answers.

## Ask for a session

Tell your agent what it should ask you about, and that it should use asqr.
Your own words are enough:

> Use asqr to ask me the open questions about the release.

Your agent writes the questions, and the session shows up in asqr. The
sections below show tasks this works well for, each with a sentence you
can start from. They follow patterns in the skill, the instructions that come
with asqr and teach your agent how to ask. Your agent adapts them to the task,
so your sessions can look different.

> [!NOTE]
> The skill tells your agent to use asqr only when you ask for it. Without
> that, it asks you the way it normally does.

## Decide before implementing

You want to settle the open points before your agent writes code:

> Before you implement this, use asqr to ask me the open decisions.

You get one question for each open point. The option your agent recommends
comes first and is already picked, and each option has a short description of
its trade-offs. An option can also show the change it would make, as a diff
beside the question:

![A decision before implementing: each option shows its own diff](../pictures/pattern-decide.png)

Move the cursor between the options, and the diff changes with it. That way
you compare the choices before you pick one.

## Review findings

Your agent has reviewed some code, and you want to decide what happens with
each finding:

> Go through the review findings and ask me through asqr what to do about
> each.

You get one question for each finding. It says what the code does now, what
it would do after the fix, and what the risk is. The fix stands beside it as
a diff, and you choose, for example, whether to post the finding as a review
comment, fix it or drop it.

![Review findings: the fix as a diff and three ways to answer](../pictures/pattern-review.png)

## Triage a backlog

Bug reports, todos or updates have piled up, and you want to go through them
quickly:

> Use asqr to triage the open bug reports with me.

You get one question for each item, written for someone who has not read the
item. It says what is wrong or missing and what your agent suggests. The
strongest evidence, such as a log or a screenshot, stands beside it. You
choose, for example, to pursue, defer or close the item, and your agent's
recommendation is already picked.

![Triage of a backlog item with its evidence beside the question](../pictures/pattern-triage.png)

## Compare visual variants

You have several drafts of an icon or another image and want to pick one, or
keep the best few:

> Use asqr to ask me which of the icon drafts to keep.

Each draft is an option with its image and a line on what sets it apart. As
you move between the options, asqr shows the image of the one under the
cursor.

![An image entry with its caption beside the question, as a terminal with graphics shows it](../pictures/context-image.png)

## Go through a text or a report

Sometimes your agent has no list of questions, but something you should look
at: a draft, a report, a set of images. In one long message it is hard to
follow, and hard to comment on. Ask for it in pieces:

> Show me the new documentation through asqr, section by section, so that I
> can approve each one or comment on it.

You get a tab for each section, with a line on what it is about and the text
beside it. You approve the section or write what should change, and go on to
the next. A piece that needs no answer from you, such as a summary, can come
as an info item: you read it and move on, or write a note.

Your comments reach your agent section by section, so it knows which part you
mean. After it has reworked them, ask it to show you only what changed.

> [!TIP]
> A text beside a question names its pictures but does not show them. Ask your
> agent to show each picture on its own, right after the section it belongs to.

## More patterns

The skill has patterns for more tasks, such as restructuring a document or
rating candidates. `asqr skill patterns` prints them all.

## Warnings in a question

Sometimes there is something you must not miss before you decide, such as a
step that cannot be undone. Your agent can set it apart from the rest of the
text as a callout, with a coloured bar and a title:

![A question whose text holds a warning and a note, and an option whose description holds a tip](../pictures/callouts.png)

The skill tells your agent how to write callouts. [Questions and
answers](01M68BT9AXJNJQR45K1FBR9VTG-questions-and-answers.md#callouts) lists the
kinds and what they look like.

## Go on from your answers

When you submit, your answers and notes go back to your agent. A session is
often one round of a longer exchange, and you steer it like this:

- **An answer has a condition.** Write it into a note on the question with
  `n`. A note is also the place to say why you skipped a question, or that
  the question itself is wrong. The skill tells your agent to read every
  note before it acts.
- **The whole session misses the point.** Reject it on the review tab and
  give a reason. Your agent gets the reason, together with the answers and
  notes you had entered.
- **You already answered in the chat.** Tell your agent to take the session
  back, so it leaves your screen. [Review, submit and come back
  later](01M68BT9BMFVCVEAACWR03B827-review-submit-and-come-back-later.md#when-the-asker-takes-a-session-back)
  shows what you see then.
- **Your answers raise new questions.** Your agent can ask a follow-up
  session. Its header names the session it follows.
- **There is too much for one sitting.** Ask your agent to split the
  questions into several sessions. asqr shows them one after another, and `L`
  lists those that wait.
- **You decided something in an earlier session.** Ask your agent to look it
  up. It can read your finished sessions with `asqr history` and `asqr
  replay`.

To see what your agent writes and reads behind all this, go on with [How an
agent asks](01M68C6WTNJGM2A5WY0C3EYKRT-how-an-agent-asks.md).
