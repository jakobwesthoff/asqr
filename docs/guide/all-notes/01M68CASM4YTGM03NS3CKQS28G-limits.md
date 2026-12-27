---
title: "Limits"
tags: [guide/reference]
site:
  order: 4
---
This page lists what asqr cannot do, and what you can do instead. Look here when
a file shows only in part, when you plan an unusual setup, or when you search
for a feature and don't find it.

## Where asqr runs

asqr runs on macOS and Linux, in a terminal of at least 60 columns by 15 rows.

asqr and the agent that asks you share a queue, which is a directory on your
machine. Only one asqr can watch a queue at a time, and asqr can check that
only on the same machine. So a queue on a network drive or in a synced folder,
such as Dropbox or iCloud Drive, is not supported.

If your agent works on another machine, for example over ssh, run asqr on that
machine too. Log in there in a second terminal and start `asqr`.

> [!NOTE]
> The automatic checks of asqr run on macOS and Linux. It may work on Windows,
> but the checks do not cover that.

## Large files and texts

asqr shows very large content in part, or without colours or formatting. A dim
line in the pane tells you about most of these cases:

| Content | Above | What you see |
|---|---|---|
| A text file | 8 MiB | The first 8 MiB. |
| Any text | 500,000 lines | The first 500,000 lines. |
| Markdown, or the caption of an image | 1 MiB | Plain text without formatting. |
| Code | 1 MiB | The text without colours, and no dim line. |
| A diff | 1 MiB for both sides together | The diff without colours for the code, and no dim line. |
| Code or a diff | 50,000 lines | No colours for the code after line 50,000. |
| An image | 64 MiB | A card in place of the image. |

To read all of a code or Markdown file asqr cut, press `o`. It opens the file in
another app.

`asqr ask` warns your agent about a text above 1 MiB. If you often get such
texts, ask your agent to show only the part the question is about.

## What your agent cannot ask

These limits help you when you tell your agent how to ask you:

- **No required questions.** You can skip any question, and your agent learns
  that you did.
- **One piece of context at a time.** A question can show one file, diff, image
  or text, and so can each of its options. To let you compare several, your agent
  gives each option its own.
- **Four kinds of questions.** You pick one option, pick several or write a
  text, and an info item shows you something without asking.

## What asqr does not have

- **Sending a part of a session.** You submit a session as a whole. To send what
  you have, skip the other questions and submit. Your agent can ask them again
  in a new session.
- **Answering a file without a queue.** A session always goes through a queue.
  To try a session file yourself, put it there with `asqr ask <file>` and answer
  it in asqr.
- **Working over a network or with several people.** A queue is for one person
  on one machine.
- **An MCP server.** Your agent does not need one, as [Common
  questions](01M690YKZXCMGCA31H3HTHFYJE-common-questions.md) explains.
