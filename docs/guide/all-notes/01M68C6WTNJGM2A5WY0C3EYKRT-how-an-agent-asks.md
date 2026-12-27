---
title: "How an agent asks"
tags: [guide/agents]
site:
  order: 2
---
An agent asks you by handing asqr a file with questions, and gets a file
with your answers back. This page follows one session along that way. Read it
when you want to know what your agent does, or when you want a script of your
own to ask you something. To answer questions you need none of it.

## The path of a session

1. The agent writes its questions into a session file, in JSON.
2. `asqr ask <file>` checks the file, puts a copy into the queue, the
   directory your asqr watches, and prints the session's id. When no asqr is
   running for that queue, it warns the agent, which can then ask you to start
   one.
3. The session shows up in your asqr. You answer and submit it.
4. `asqr wait <id>` has been waiting for that. It prints your answers as JSON
   and ends, and the agent goes on.

An agent learns these steps and the file format from `asqr skill`. That
output is the full reference, also for you when you write a script. The
following sections show one session from start to end.

## The session file

You told your agent: "Use asqr to ask me the open questions about the
release." It could write this file, `questions.json`:

```json
{
  "asqr": 2,
  "title": "Release 0.2.0",
  "intro": "Three decisions before the release. Skip what you cannot decide yet.",
  "from": "Claude Code, my-app",
  "questions": [
    {
      "id": "go",
      "header": "Go?",
      "text": "All checks passed. Publish **0.2.0** now?",
      "kind": "single",
      "options": [
        { "id": "yes", "label": "Publish now" },
        { "id": "later", "label": "Later", "description": "Keep the tag, publish after the weekend." },
        { "id": "no", "label": "Do not publish", "description": "Delete the tag again." }
      ]
    },
    {
      "id": "channels",
      "header": "Channels",
      "text": "Where should the release be announced?",
      "kind": "multi",
      "max": 3,
      "options": [
        { "id": "changelog", "label": "Changelog", "default": true },
        { "id": "blog", "label": "Blog post" },
        { "id": "social", "label": "Social media" }
      ],
      "custom": { "label": "Somewhere else" }
    },
    {
      "id": "highlights",
      "header": "Highlights",
      "text": "One sentence for the release notes:",
      "kind": "text",
      "length": { "target": [40, 120], "warn": 140 }
    }
  ]
}
```

This is the session in the pictures of [Get
started](01M68ASRJ527YVE41S9V50YXQW-get-started.md). These are the fields to
know:

- `asqr` is the version of the file format, currently 2.
- `kind` is the kind of question: `single` to pick one option, `multi` to pick
  several, `text` for a typed answer, and `info` for an item that only tells
  you something.
- `default` marks the option the agent recommends, which is picked from the
  start.
- `custom` adds a row for an answer of your own.
- `length` sets the counter of a typed answer. It is a guide, and asqr refuses
  no text because of it.

A question or an option can also carry a `context`, the diff, file or image
you see beside the question. `asqr skill context` describes it.

> [!TIP]
> To write a session file yourself, start from the example session that `asqr
> new` prints. `asqr validate <file>` reports mistakes before you ask, and
> `asqr schema` prints the JSON Schema.

## Asking and waiting

With the file written, the agent asks and waits:

```sh
id=$(asqr ask questions.json)
asqr wait "$id" --timeout 540
```

An agent is often limited in how long one of its commands may run, and you
may take longer than that to answer. This is what `--timeout` is for: after 540
seconds without an answer, `asqr wait` ends with exit code 12, and the agent
starts it again. The session stays in your queue all the while.

## The result

You pick "Publish now", leave the channels as they are, type a sentence and
submit. `asqr wait` then prints the result:

```json
{
  "asqr": 2,
  "id": "01M6BXW3XA3WPGW8SZPCYJ02XJ",
  "status": "submitted",
  "submitted_at": "2026-11-01T17:08:12+01:00",
  "session_sha256": "bd9fa4ee202d5a219ba434cddd1020770af203e08bf18bea551c9bd928977bc9",
  "answers": [
    {
      "question": "go",
      "selected": [
        "yes"
      ]
    },
    {
      "question": "channels",
      "selected": [
        "changelog"
      ],
      "defaulted": true
    },
    {
      "question": "highlights",
      "custom": "Startup is twice as fast."
    }
  ]
}
```

`status` says how the session ended: `submitted`, `cancelled` when you
rejected it, `withdrawn` when the agent took it back, or `error` when the
file was invalid. A submitted result has an entry for every question, in the
order of the session:

- `selected` holds the ids of the options you picked.
- `defaulted` says that you left the agent's default as it was.
- `custom` holds the text you typed.
- `note` holds your note on the question. An info item is listed only when
  you wrote one on it.
- `skipped` marks a question you left without an answer.

Your note to the whole session is a `note` next to `status`, and the reason
for a rejection is a `reason` there.

## Asking from a script

A script can ask you too, for example before it publishes a release. It uses
the same file and the same commands. `asqr ask --wait` asks and waits in one
step, and [`jq`](https://jqlang.org) picks the answer out of the result:

```sh
#!/usr/bin/env bash
code=0
result=$(asqr ask questions.json --wait) || code=$?
if [ "$code" -ne 0 ]; then
  echo "no answers, asqr ended with exit code $code" >&2
  exit "$code"
fi
jq -r '.answers[] | select(.question == "go") | .selected[0] // "skipped"' <<< "$result"
```

With the answers above, the script prints `yes`. The exit code tells it how
the session ended. It is 0 when you submitted and 10 when you rejected the
session. Add `--timeout <seconds>` when the script should not wait forever,
and it is 12 when the time is up. [Commands](01M68CASKFMEPMTN3JA6Z2DGCQ-commands.md#exit-codes)
lists every code.

## Taking a session back or replacing it

Sometimes the questions are out of date before you get to them, because you
answered in the chat or the work has moved on. Then the agent has two ways
to clean up:

- `asqr withdraw <id>` takes the session out of your queue.
- `asqr ask <file> --replaces <id>` takes it out and puts a new version in
  its place.

Both refuse once you have started answering. The skill tells the agent to
check with you before it uses `--force`, which takes the session anyway. A
new version then keeps what you had entered, for every question and option
that still has the same id.

[Review, submit and come back
later](01M68BT9BMFVCVEAACWR03B827-review-submit-and-come-back-later.md#when-the-asker-takes-a-session-back)
shows what you see in each case, and `asqr skill withdrawing` has the rules
for the agent.

## A finished session as data

An earlier session can be useful again, for example when an agent should
build on what you decided last week. `asqr history --json` lists the finished
sessions, each with a reference, its `ref`. With that reference, `asqr
replay` hands out the whole session:

```sh
asqr replay <REF> --json
asqr replay <REF> --extract <dir>
```

`--json` prints one JSON object:

| Field | What it holds |
|---|---|
| `ref`, `id`, `finished_at`, `status`, `draft` | The same values as in `asqr history --json`. |
| `queue` | The queue the session was found in. |
| `session` | The session as asqr stored it. |
| `result` | The result, or `null` when there is none. |
| `files` | The files the session showed you, each with its `original_path` and its `state`. |
| `extracted_to` | The directory given to `--extract`, or `null`. |

The `state` of a file is `kept` when asqr has a copy of it, `gone` when the
file was missing or unreadable as the session finished, `not_kept` when asqr
made no copy, and `not_recorded` when the archive knows nothing about it.

`--extract` writes the session to `session.json`, the result to
`result.json`, and the kept copies, images included, into `files/`. The
directory must be new or empty. You can combine both flags, and neither needs
a terminal. To look at a finished session yourself, open it in asqr as
[History and replay](01M68KBBY1Y1YB4YFQ8WC37QP5-history-and-replay-look-at-what-you-answered.md)
shows.
