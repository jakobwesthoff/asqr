---
title: asqr specification
format: 2
---

# asqr specification

This file describes asqr as it is now, with version 2 of the session and
result format.

The decisions behind this specification are recorded as ADRs in
`docs/adr/`.

## 1. Purpose

asqr (pronounced "asker") puts questions from another program in front
of a person and hands the answers back. Its main use is AI coding agents
that have prepared questions for the person working with them. The agent
writes the questions down, and the person answers them at their own pace
in a terminal that runs asqr. Scripts and builds can ask the same way.

The asqr file format is the part other tools build on. The TUI is one
way to answer those files, and the CLI and the agent integration are
ways to ask.

Design goals:

- Any number of questions per session, and any number of options per
  question.
- Answering is fast: keyboard only, no dialogs to click through, and the
  person can move freely between questions before submitting.
- The asking side needs nothing but files. Wrappers (CLI, skill, MCP)
  are conveniences on top.
- Works for anyone: macOS and Linux, any terminal, no account, no
  network.

## 2. Concepts

- **Session**: one question file. It has an id, an optional title and
  intro, and a list of questions. It is answered and submitted as a
  whole.
- **Question**: one thing to decide, or, of kind `info`, something to
  read. It has a kind (section 3.2), text,
  optional options (each with optional context), optional context, an
  optional custom entry, and a note the person may write.
- **Context**: material shown next to a question that helps to answer
  it: an image, code, Markdown, text in ANSI colours or a diff (section
  3.3).
- **Result**: the answer file for one session.
- **Draft**: the answers to a session while it is being answered.
- **Queue**: a directory with an inbox, an outbox, drafts and an archive,
  watched by at most one asqr instance. The default queue serves
  everything, and named queues keep projects apart.

## 3. Session file (version 2)

### 3.1 Example and session fields

```json
{
  "asqr": 2,
  "id": "alt-rework-3-batch-01",
  "title": "Alt rework 3, batch 1",
  "intro": "Pick the best line per mascot. 'More' sends it back with new variations.",
  "from": "claude-code, torchsnap mascots",
  "follows": "alt-rework-3-batch-00",
  "questions": [
    {
      "id": "301-holly-crown-green-robe-feast-ghost",
      "header": "301",
      "text": "holly-crown-green-robe-feast-ghost: Ghost of Christmas Present (A Christmas Carol)",
      "context": [
        { "type": "image", "path": "/Users/someone/mascots/301-holly-crown-green-robe-feast-ghost.png" }
      ],
      "kind": "single",
      "options": [
        { "id": "old",  "label": "Old",   "description": "Snappy ... -- ..." },
        { "id": "new1", "label": "New 1", "description": "Snappy ... -- ..." },
        { "id": "new2", "label": "New 2", "description": "Snappy ... -- ..." },
        { "id": "more", "label": "More",  "description": "None of these; new variations next batch." }
      ],
      "custom": { "label": "Own line", "length": { "target": [80, 125], "warn": 145 } }
    }
  ]
}
```

Session fields:

- `asqr` (required): the format version, `2`. Format version 1 is a
  validation error of its own (section 3.6). Any other value is the
  validation error "unsupported format version", followed by the value
  as the file writes it, which covers values that are no unsigned
  integer, such as `2.0`, `"2"`, `-1` or `true`. The version is checked
  before the rest of the file, so a file of another version gets only
  this error, even when its shape does not parse under version 2.
- `id` (optional): a valid id (section 5.3). In the inbox it must equal
  the file stem, ignoring case. Without it, `asqr ask` assigns a fresh
  ULID and names the dropped file after it. A file dropped by hand
  without `id` has its stem as the id. The name of the file given to
  `asqr ask` or `asqr validate` does not matter.
- `title` (optional): shown in the title bar, which shows the id when
  there is none. `intro`, `from` (optional): shown in the session header.
- `follows` (optional): the id of an earlier session this one continues.
  asqr itself has no loop: a follow-up round is a new session that names
  the previous one here. The header shows that session's title, or the
  id (section 7.2). asqr does not count or match carried-over questions.
- `questions` (required, at least one).
- `archived` is reserved for the object asqr writes into an archived
  session (section 5.1). `asqr ask` removes it from a session before it
  enters the inbox, and the warning about unknown fields names it.

Text fields (`intro`, question `text`, option `label` and option
`description`) are Markdown, rendered in full (section 7.10).

### 3.2 Question fields

- `id` (required, unique within the session), `text` (required),
  `header` (optional, a short label for the question's tab).
- `kind` (required): `single` (pick one), `multi` (pick several, with optional `min`
  and `max`), `text` (typed answer, no options) or `info` (shows its text
  and context and takes no answer). New kinds are added within format
  version 2, so an asqr can meet a kind a newer asqr knows (section 3.4).
- `options` (required for `single` and `multi`, not allowed for `text`
  and `info`):
  each option has an `id` (unique within the question), a `label` (required), the
  short handle the person picks the option by, shown in full and
  wrapped, an optional `description` of any length shown in full and
  wrapped, an
  optional `default: true`, which preselects the option and marks it as
  the asker's recommendation (section 7.2), and optional `context`,
  shown in place of the question's context while the cursor is on the
  option (section 8.1).
- `custom` (optional, only on `single` and `multi`): allows a typed
  answer, which may span several lines like every typed field (ADR 36).
  `true`, or an object with `label` and `length`.
- `length` (optional, on `custom` and on `text` questions): `target` (a
  range) and `warn` (above it the counter warns). Both are optional, and
  `warn` must not be below the end of `target`. There is no hard limit:
  the counter guides, and input is never refused (section 7.7).
- `context` (optional): material that helps to answer the question,
  shown next to it (section 8). Most questions have none. A list of at
  most one entry (section 3.3).

Every question and info item takes a note, one per question (ADR 68).
The format has no `note` field on a question: a file that sets one stays
valid, asqr ignores it and `validate` and `ask` warn about it (section
3.4).

Every question is optional (section 4.2, ADR 28): there is no way to
force an answer, and a skipped question comes back as `skipped: true`.

An info item, a question of kind `info` (ADR 62), shows its `text` and
`context` like any question and takes no answer: it has no `options`,
`custom` or `length`, and takes a note like every question. A result lists
it only when the person wrote a note on it (section 4.1). A session may
consist of info items only, as a report the person can answer with
notes. asqr 0.13.1 and earlier know no `info` kind and refuse a session
with an info item as not shaped like a session, with
``questions[0].kind: unknown variant `info`, expected one of `single`, `multi`, `text` ``;
a queue such an asqr watches answers the session with an error result
(section 5.8).

### 3.3 Context entries

`context`, on a question or an option, is a list limited to one entry
(ADR 28). An empty list and `null` are the same as none, on a question
and on an option.

Every entry has a `type` and an optional `title`, a name for the entry
such as a file name:

- `image`: `path` (required), an image file. `enlarge` (optional,
  default `true`): `false` keeps the image at its natural size where it
  fits, in the pane and full screen, instead of scaling it up; a larger
  image still shrinks to fit (ADR 32). `caption` (optional): Markdown
  shown under the image in the context pane, rendered like the content
  of a `markdown` entry, inline only; a caption that is empty or only
  whitespace is none (section 8.8, ADR 69). Other entry types take no
  caption.
- `code`: text shown exactly as written and highlighted, like a fenced
  code block: source code, a log, terminal output, a configuration file
  or the source of a Markdown file. From the file at `path` or inline in
  `content`, exactly one of the two. `language` (optional), such as
  `rust`, names the language; without it the extension of `path`, then
  of `title`, decides, and failing that it is plain text.
- `markdown`: Markdown, rendered, from the file at `path` or inline in
  `content`, exactly one of the two. Above 1 MiB it shows as plain text
  (section 8.7).
- `diff`: a change between two versions of a text, which asqr diffs
  itself. `old` and `new` are each `{ "path": ... }` or
  `{ "content": ... }`, exactly one of the two. A missing `old` is a new
  file, a missing `new` a deleted one. `name` (optional) is the file
  name the diff is about, shown in the header. `language` (optional),
  such as `tsx`, names the language the diff's unchanged lines are
  highlighted in; without it the extension of `name` decides, or the
  whole name when it has none, and failing that they show plain
  (section 8.5). A unified diff written
  by the asker is not understood: asqr diffs it like any other text and
  shows a diff of the diff. asqr shows the change as a unified diff,
  or side by side on a key (section 8.5).
- `ansi`: text whose SGR escape sequences (`ESC [ … m`) set its colours
  and attributes, such as the output of a command run with its colours
  or a mockup of a terminal screen, from the file at `path` or inline in
  `content`, exactly one of the two. asqr draws it cell by cell and drops
  every other escape sequence (section 8.10).

`shown` is reserved on every entry and on both sides of a diff for the
record asqr writes into an archived session (section 5.1). `asqr ask`
removes it, as it removes `archived` from the session.

New entry types are added within format version 2, so an asqr can meet
an entry whose type a newer asqr knows (section 3.4).

For "exactly one of `path` and `content`", an empty `content` counts as
given, and a `null` counts as missing.

Paths, for every type:

- A path is absolute. `asqr ask` resolves relative paths against the
  file it was given and leaves absolute ones as they are. It joins the
  path to the file's directory and does not canonicalise it, so `..` and
  symlinks stay. A file dropped by hand must
  not use relative paths (section 3.4 lists the warning).
- asqr reads a file when it first shows it, not when the session
  arrives.

### 3.4 Validation

A file that fails validation is invalid. Besides missing or mistyped
fields, these are validation errors:

- a format version other than 2 (section 3.6), or an `id` that is no
  valid id
- no questions
- a duplicate question id or option id
- `options` on `text`, or missing or empty on `single` or `multi`
- `options` (an empty list too), an enabled `custom` or `length` on
  `info`: the error says that an info item takes no answer and names the
  field to remove
- `custom` on `text` (`custom: false` is allowed, since it
  switches the entry off)
- `min` or `max` on anything but `multi`
- a question-level `length` on anything but `text` (a custom entry sets
  its length inside `custom`)
- more than one `default` in a `single`, or more defaults than `max` in a
  `multi`
- `min` greater than `max`, or either outside `0..=options`
- a reversed `target` range, or `warn` below the end of `target`
- more than one context entry on a question or an option
- a `code`, `markdown` or `ansi` entry or a side of a `diff` with
  neither or both of `path` and `content`
- a `diff` with neither `old` nor `new`, or with `path` or `content` on
  the entry itself: one error per entry, saying that a diff takes `old`
  and/or `new`, each `{"path": ...}` or `{"content": ...}`, the text
  before and after the change, and that asqr computes the diff itself
  and does not read a unified diff. Such a `path` or `content` gets no
  unknown-field warning on top.
- an entry whose `type` is a string other than `image`, `code`,
  `markdown`, `diff` and `ansi`: the error names the type as not
  supported by this asqr and its version, lists the five types, and says
  that a newer asqr may support it. An entry of type `text` gets an error of
  its own that names `code` and `markdown`. Like the version, both are
  checked before the rest of the file, and every such entry is listed.
  A missing `type`, or one that is no string, leaves the file not shaped
  like a session.
- a question whose `kind` is a string other than `single`, `multi`,
  `text` and `info`: the error names the kind as not supported by this asqr and its
  version, lists the kinds, and says that a newer asqr may support it.
  Like the version and the entry types, it is checked before the rest of
  the file, and every such question is listed, its kind before the
  entries of its context. A missing `kind`, or one that is no string,
  leaves the file not shaped like a session.
- in the inbox: an `id` that differs from the file stem

A file that is not JSON, or not shaped like a session, gets the message
"not a session file: " followed by the parser's message. A shape error
names the path of its field first, as in `questions[1].context: invalid
type: map, expected a sequence`, and a `context` that is no list adds
`context is a list with one entry: wrap the entry in [ ]`. For a field
inside a context entry, the path ends at the entry, as in
`questions[0].context[0]: invalid type: null, expected a string` for a
`path` of `null`. Several problems are joined with `; `. A file whose top
level is no object, and a file without `asqr`, are shape errors too, not
the version error.

Unknown fields are ignored when parsing, so later format versions can
add optional fields.

`asqr validate` and `asqr ask` warn, on stderr and without failing:

- about unknown fields, comparing the keys against the schema, so a typo
  like `requred` is reported. Context entries are compared against the
  fields of their `type`.
- about relative paths in context entries (`asqr validate`; `asqr ask`
  resolves them).
- about files that do not exist ("file not found"), about paths that
  exist but are no regular file, such as a directory ("not a file"), and
  about the files the terminal UI shows a card for (section 8.3):
  `cannot be shown:` and the card's reason. These are an image file it
  cannot decode (section 8.8), an image file larger than 64 MiB ("image
  file larger than 64 MiB"), a `code`, `markdown`, `ansi` or `diff` file
  that holds a NUL byte in its first 8 MiB ("binary file"), and a text
  file asqr may not read (the system's message). The decode check reads
  only the image file's header, and the size check does not read the
  image. For an unsupported format the warning lists the formats that
  work. All check a relative path
  against the absolute directory of the session file, so the warning
  names the file by an absolute path even when the session file was
  given by its bare name. A file that turns into a FIFO or another
  non-regular file between the check of its type and its opening is
  reported as "not a file": opening it would wait for a writer, so the
  checks open each file once, without waiting, and check the type of the
  opened file.
- when a side of a `diff`, inline or in a file of at most 1 MiB, looks
  like a unified diff: a line that is a full hunk header, `@@ -N[,N]
  +N[,N] @@` with optional text after a blank, so a hunk copied without
  its file headers counts, or a line starting with `@@ -` after a line
  starting with `--- `, `+++ ` or `diff --git`. A hunk header inside a
  line, as in prose about diffs, does not count. The warning says to
  give the text before and after the change as `old` and `new`, since
  asqr computes the diff.
- about a `code`, `markdown`, `ansi` or `diff` entry above 1 MiB, from
  its file or inline; for a diff, both sides count together, and for an
  `ansi` entry its escape sequences count. asqr still shows it; the
  warning for a `markdown` entry, and for an image entry's `caption`,
  says asqr shows it as plain text (section 8.7).
  Image files get no such warning; an image entry's `caption` above
  1 MiB does.
- about a `code`, `markdown` or `ansi` entry or a side of a `diff` of
  more than 500,000 lines, inline or in the first 8 MiB of its file, or
  an image entry's `caption` of more than 500,000 lines, which asqr cuts
  (section 8.3). A file that holds a NUL byte, which asqr does not show,
  gets the warning above and no such warning. An entry can get both this and the 1 MiB
  warning.
- about fields of earlier format versions (section 3.6).
- about a `note` of any value, `null` included, on a question or an info
  item, which is ignored, as every question takes a note (section 3.2).

`asqr validate <file>` prints `<file>: valid` and exits with 0, or lists
every error and exits with 11. It prints each problem on stderr, warnings
first, as `warning: <path>: <problem>` or `error: <path>: <problem>`. A
version error carries the path `asqr`, as in `error: asqr: unsupported
format version 2.0`; a shape error without a field path reads `error: not
a session file: ...`. Warnings never fail it. A file that is
not JSON, or not shaped like a session, exits with 11 as well; a file
that cannot be read exits with 1.

What happens to an invalid file in a queue is in section 5.8.

### 3.5 JSON Schema

The repo ships the JSON Schema (`schema/session.v2.json`,
`schema/result.v2.json`). `asqr schema` prints the session schema and
`asqr schema --result` the result schema. Besides the shape, the schemas
state the rules a schema can state directly: `asqr` is the constant `2`
in both, a session holds at least one question, `context` holds at most
one entry (an empty list and `null` are valid), a `code`, `markdown` or
`ansi` entry or a side of a `diff` takes exactly one of `path` and
`content`
(an empty `content` counts as given, a `null` as missing), and a `diff`
takes `old`, `new` or both. The descriptions of `intro`, question `text`,
option `label` and option `description` say that they are Markdown, that
a single newline breaks the line and that raw HTML shows as written. The
description of `label` also calls it the short handle the person picks
the option by and sends longer text to `description` or `context`. The
other
rules are validation's alone.

### 3.6 Earlier format versions

- A session of format version 1 is the validation error "this asqr no
  longer supports format version 1; `asqr skill` describes the current
  format (version 2)". Like any other version, it is checked before the
  rest of the file (section 3.1).
- A version 1 session that still waits in a queue when asqr is upgraded
  gets an error result (section 5.8) that names the version and points
  to `asqr skill`, so the asker waiting for it sees exit code 11 and
  what to write instead.
- The `image` field of format version 1 on a question or an option gets
  a warning of its own, saying that an image is a context entry of type
  `image`.
- A `required` field on a question does not make the file invalid: it
  is ignored and reported as unknown.
- asqr writes results in format version 2 (section 4.1). `wait` and
  `result` print a result of version 1 that an earlier asqr left in the
  outbox as it is, so an asker waiting across an upgrade still gets its
  answers.
- The status `withdrawn` and the result's `draft` field were added
  within format version 2 (ADR 64). An asqr from before them refuses a
  withdrawn result: its `wait` and `result` print "<path> is not a
  result file" and exit with 1, its `status` lists the result's status
  as `null`, and its TUI takes the result for one of another session
  (section 5.7).

## 4. Results and drafts

### 4.1 Result file

```json
{
  "asqr": 2,
  "id": "alt-rework-3-batch-01",
  "status": "submitted",
  "submitted_at": "2026-09-27T17:05:12+02:00",
  "session_sha256": "9f2c...",
  "note": "fine as long as the old line stays available",
  "answers": [
    { "question": "301-...", "selected": ["new1"], "note": "maybe shorter setup" },
    { "question": "302-...", "selected": ["old"], "defaulted": true },
    { "question": "303-...", "skipped": true, "note": "skip, the image is wrong" },
    { "question": "304-...", "custom": "Snappy ... -- ..." }
  ]
}
```

- One result per session, written when the session is finished. There
  are no partial submits.
- `status`:
  - `submitted`: the person submitted, possibly with skipped questions,
    with an optional `note` to the whole session (trimmed; absent when
    empty; ADR 29)
  - `cancelled`: the person rejected the session, with an optional
    `reason` (trimmed; absent when empty) and an optional `note` as for
    `submitted` (ADR 53)
  - `error`: the file was invalid, and `error` holds the message
  - `withdrawn`: the asker withdrew the session (section 5.10). What the
    person had entered and not sent is in `draft`: `note`, the session
    note trimmed and absent when blank, and `answers`, the questions the
    person answered or noted, in the shape of a cancelled result but
    without an untouched default, which is the asker's preset and
    nothing the person entered (section 4.3). These
    are no decisions: the person never sent them. `ask --replaces`
    carries what fits over into the replacement itself (section 4.3). A
    question the
    person only cleared (`cleared` in the draft, section 4.3) is skipped
    without a note and so is not in `answers`. `draft` is absent when the
    person had entered nothing it can carry, such as only a cleared
    default.
- `submitted_at` holds the time of finishing, as RFC 3339 with the
  offset. It is present for every status.
- `session_sha256` is the SHA-256 of the session file's bytes as read
  from the inbox (section 5.7).
- For `submitted`, every question appears exactly once, in session
  order, apart from an info item, which appears only when the person
  wrote a note on it that is not blank, as `{"question": ..., "note":
  ...}`. For `cancelled`, `answers` holds only the questions with an
  answer or with a note that is not blank, in session order and in the
  same shape; an untouched default counts as an answer and carries
  `"defaulted": true` (section 4.2). The person did not submit any of
  it. For `error` and `withdrawn`, `answers` is empty.
- The fields are those of format version 1 plus `note` and `draft`, and
  the statuses those of version 1 plus `withdrawn` (section 3.6).

### 4.2 Answer state

A question is **answered** when:

- `single`: an option is selected, or, on a question that takes an own
  answer (`custom`), the custom text is not empty after trimming and is
  the pick (see the answer shape below)
- `multi`: on a question that takes an own answer (`custom`), the custom
  text is not empty after trimming, or at least one option is selected,
  however many `min` and `max` ask for
- `text`: the typed text is not empty after trimming

Otherwise it is **skipped**. An info item takes no answer and is
neither: nothing answers it, and it never counts as skipped.

- A default counts as answered, and the review tab marks it as a
  default. The answer carries `"defaulted": true` only when the person
  never edited the question. Any edit removes the flag, even one that
  restores the default, and so does writing a note.
- `backspace` on the picked option's row clears the pick of a
  `single`, a default included (section 7.6), so the question is
  skipped.
- A note never answers a question. A skipped question keeps its note.
- `min` and `max` are a target range for the number of picked options,
  not a limit (ADR 112). The TUI shows the count against them and never
  refuses a pick, and a selection below `min` or above `max` answers the
  question and comes back in `selected`. A `multi` with `min: 2` can
  still be skipped. They count the picked options only; the own answer
  of a `multi` comes on top of them, so on a question that takes an own
  answer (`custom`), custom text answers the question whatever is
  selected (ADR 28).
- Nothing blocks a submit: every question is optional.
- Typed text and notes go into the result as typed; only the check
  whether they are empty trims them. Every typed field takes line
  breaks, so `custom`, `note` and `reason` may contain `\n` (ADR 36).

Answer shape per kind:

- `single`: `selected` with exactly one option id, or `custom`, never
  both. While answering, a chosen option and typed own-answer text can
  both exist; the option counts while it is chosen, and the typed text
  counts once no option is chosen (`enter` on the own-answer row
  deselects the options). Typed text that is not selected is not the
  answer: when the person picked an option after typing own text and
  `backspace` clears that option, the question is skipped and the text
  stays in its field, unpicked. `enter` on the own-answer row picks it
  again, and so does editing it while no option is chosen, as typing
  does on a fresh question. The result keeps only what counts.
- `multi`: `selected` with the chosen option ids, and `custom` as one
  more entry next to them when present.
- `custom` appears only on a question that takes an own answer; a
  result leaves out own text on one that does not.
- `text`: `custom` holds the answer, and there is no `selected`.
- `info`: only `note`, as typed, and only when it is not blank.
- Every kind may carry `note`. A skipped question has `skipped: true` and
  may carry `note`.

### 4.3 Draft file

A draft has the result format with `"status": "draft"`, no
`submitted_at` and no `session_sha256`, plus `current`, the id of the
question the cursor is on (the last question while the review tab is
shown), `note`, the session note typed so far, and `reason`, the reject
reason typed so far, each when there is one and as typed.
A `single`'s own text the person unpicked (section 4.2) is `custom`
with `custom_unpicked: true` on its answer. The field appears only in
drafts, and the result schema leaves it out. It is new within format
version 2: asqr 0.13.1 and earlier ignore it, so the text counts there
again.
A question the person changed and left without a selection, without
typed text that is not blank and without a note that is not blank, as
when they cleared its default, has `cleared: true` on its answer. The field appears only in
drafts, and the result schema leaves it out. It is new within format
version 2: asqr 0.14.0 and earlier ignore it (ADR 77).
A draft that continues the draft of an earlier session has `carried_from`
with the `id` and, where that session had one, the `title` of the session
it continues. The TUI shows it as a note in the header (section 7.2) and
writes it into every draft it saves for the session. The field appears
only in drafts, and the result schema leaves it out. It is new within
format version 2: asqr 0.15.0 and earlier ignore it.

`asqr ask --replaces` writes the draft of the new session out of the
draft of the session it withdraws (section 5.5). The answers are matched
by question id and option id, under the rules of a restore (below), with
one difference: an answer whose picked option or own-text field the new
file has no place for is dropped, so that question takes the defaults of
the new file, in place of coming back `cleared`. A `cleared` mark the
person made stays. The session note, the reject reason and the current
question are carried with the answers. What the draft of a session
withdrawn before can give is what the `draft` of its result holds
(section 4.1): no `cleared` mark, no own text that was unpicked and no
own text next to a pick. No
draft is written where nothing fits, and a reject reason alone does not
count, as for a draft that "has an answer" (below).
It is written on every change while the session waits in the inbox; a
change to a session whose file has left the inbox writes no draft. The
look at the inbox and the write run under the drafts lock (section 5.6).
On restore, answers are matched by
question id and option id, and anything that no longer fits is dropped:
a question or option that is gone, and typed text on a question that
has no field for it any more, such as a `single` or `multi` whose
`custom` is off now. A question the person never touched, whose answer
is an untouched default (`"defaulted": true`) or has nothing at all,
restores as the defaults the question sets in the file as it is now, so
a default the asker moved, added or removed since shows as the file
sets it. A pick or own text the file removed from a `single` or `multi`
keeps the question touched: it stays skipped and is marked `cleared`,
since the person moved off any default there and a default coming back
with `"defaulted": true` would tell the asker they left it. A `text`
question or an info item has no options and so no default that could
come back; there only what it can hold, its text or note, keeps it
touched. A draft written by asqr 0.14.0 or earlier holds a cleared
default as an answer with nothing in it, so that default comes back
selected. A draft that cannot be read is logged and ignored, and the
session starts fresh, with only its defaults selected.

A draft "has an answer" (section 5.5) when any question has a selection
the person made, typed text that is not blank, a note that is not blank
or the `cleared` mark, when the session note is not blank, or when the
draft cannot be read. The reject reason does not count. A selection counts even where
it does not answer the question yet, since it is still work a
replacement would throw away. An untouched default (`"defaulted":
true`) is the asker's preset and does not count, so the draft of a
session the person only moved through, saved as they went from one
question to the next, has no answer. A default the person picked again, a toggle or a note on the
question removes the flag (section 4.2) and counts. So does a question
marked `cleared`, info items included: a cleared default, a pick cleared
on a question without a default, or own text or a note typed and erased
again. It is still work the person did on the question, and a
replacement would throw it away. The mark cannot tell a cleared default
from a question with nothing left to lose, as the draft does not know
the session's defaults, so it counts both. An asker can still withdraw
with `--force`, and the person is then told (section 7.9). `enter` on
the own-answer row of a `single` without a pick and without unpicked
text changes nothing and leaves the question untouched.

## 5. Queues and files

### 5.1 Layout

```
<queue>/
  inbox/<id>.json                     sessions waiting, written by askers
  outbox/<id>.json                    results, written by asqr, owned by the asker
  drafts/<id>.json                    answers in progress
  archive/<id>.<ulid>.json            finished sessions (submitted, cancelled, error, withdrawn)
  archive/<id>.<ulid>.result.json     results moved aside by `ask --force` (section 5.5)
  archive/invalid.<ulid>.json         files whose stem is no valid id (section 5.8)
  archive/<YYYY-MM>.zip               the month bundle of older entries (below)
  archive/files/<sha256>.<ext>        files a finished session showed, kept by asqr (below)
  lock                                the instance lock (section 5.6)
  drafts.lock                         the drafts lock (section 5.6)
  active                              a named queue is in use (section 5.11)
```

The four directories are created on first use, and with them `active` in a
named queue.

**Month bundles.** `archive/<YYYY-MM>.zip` is one zip per queue and UTC
calendar month, such as `archive/2026-10.zip`. Its entries are
compressed with Deflate and named by what they hold:

| Entry | Holds |
|---|---|
| `sessions/<id>.<ulid>.json` | a finished session, the file `archive/<id>.<ulid>.json` held |
| `results/<id>.<ulid>.json` | a result that left the outbox |
| `replaced/<id>.<ulid>.json` | a result `ask --force` moved aside, the file `archive/<id>.<ulid>.result.json` held |
| `files/<sha256>.<ext>` | a file kept with a session (below) |

The month of an entry is the month of the ULID in its name. For a
result, the ULID is built from the time the result was finished and the
SHA-256 of its bytes: the finish time is its `submitted_at`, else the
modification time of its file. A result therefore lies in the month it
was finished in, and its session in the month it was archived, which can
be a later one. Entries of other names are listed and left alone. A file whose name has a
year above 9998 is no bundle.

Every entry records the time it was bundled in an extra field with the
id `0xA5C1`: four bytes of Unix seconds in UTC, little endian. An entry
without the field is never hidden by a later session (section 6.4).

Section 5.9 describes who writes the bundles and when.

Readers list the loose files (the outbox, then `archive/`) before they
open a bundle, so an entry that moves into a bundle at that moment is
found twice at worst and never missed.

**Kept files.** A session shows files by path, and many of them lie in
temporary folders. `archive/files/<sha256>.<ext>` holds a copy of a file
a session showed, and `files/<sha256>.<ext>` the same in a month bundle.
`<sha256>` is the SHA-256 of the kept bytes in lowercase hex, so
`shasum -a 256` on a kept file prints its name. `<ext>` is `webp` for an
image asqr re-encoded. Otherwise it is the original's extension in
lowercase when it is one to eight characters of `a-z0-9` and an image
format, a syntax the code viewer highlights or one of `txt md log diff
patch ansi`, else `dat`. A reader accepts only names of exactly this
form, so a path edited by hand, `files/../x` for one, is never opened. A
file shown by several sessions is stored once per place: once loose and
once in each month bundle that holds a session showing it. Under
`compact` an image is re-encoded as lossy WebP at quality 90 with its Exif
orientation applied to the pixels and the original's ICC profile
embedded. A WebP, a GIF, an animated PNG, a TIFF with several pages,
an ICO with several images and a picture of more than 32 × 1024 × 1024
pixels are kept as they are, as is a picture with a side over 16383 or
one whose decoded form would need more than 512 MiB, an image with a
profile for another colour space than RGB, and any image whose re-encoding is not smaller or does not
show the same picture.

The archived session is the JSON the person saw, with one object added
at the top and one per shown file. `path` names the copy only where
`state` is `kept`; `shown.original_path` always holds the original:

```json
{
  "asqr": 2,
  "id": "hero-2",
  "archived": { "session_sha256": "<sha256 of the inbox bytes>", "keep": "compact" },
  "questions": [ { "context": [ {
      "type": "image",
      "path": "files/9f2c...e1.webp",
      "shown": {
        "original_path": "/tmp/x/hero-b.png",
        "state": "kept",
        "sha256": "<sha256 of the original bytes>",
        "size": 213456,
        "modified": "2026-10-29T16:40:11Z",
        "kept_size": 41207
      } } ] } ]
}
```

- `archived.session_sha256` is the hash a result's `session_sha256`
  names. `archived.keep` is the mode in force: `compact`, `exact` or
  `off`.
- `state` is one of `kept`; `not_kept` (the file was read and
  fingerprinted but no copy exists because `keep` was `off`, or the file
  is over the viewer's limit, 64 MiB for an image and 8 MiB for any other
  file, which `reason` then says as "larger than 64 MiB" and which has no
  `sha256`); `missing` (no such file); `unreadable` (a relative path,
  something that is no regular file, or a read that failed; `reason`
  holds the text). `missing` and `unreadable` have neither `sha256` nor
  `size`.
- `sha256` and `size` are those of the original bytes, `kept_size` those
  of the copy. `modified` is the original's modification time in UTC and
  is left out when unknown.
- Entries with inline `content` have no `shown`. A session that shows no
  file by path is archived as it is, without `archived`.
- Unknown fields of the session survive. Nothing validates an archived
  session.

A file is read the way the viewers read it: through a regular-file open
that never waits for a FIFO or a device, within the same limits.

### 5.2 Location

The default root is the platform's data directory:
`~/Library/Application Support/asqr/` on macOS, `$XDG_DATA_HOME/asqr/`
(usually `~/.local/share/asqr/`) on Linux. Named queues live in
`<root>/queues/<name>/`, and the default queue is `default`.

- `--queue <name>` or `ASQR_QUEUE` picks a named queue under the root. A
  queue name follows the id syntax (section 5.3).
- `--dir <path>` or `ASQR_DIR` is the queue directory itself, the one
  with `inbox/` inside.
- `--queue` together with `--dir` is a usage error, and so are
  `ASQR_QUEUE` and `ASQR_DIR` together. Empty variables count as unset,
  and so do values that are not UTF-8.
- Flags win over environment variables as a whole (`--dir` with
  `ASQR_QUEUE` set is fine), environment variables win over the tmux
  session (below), and the tmux session wins over the default. A
  platform without a data directory is a usage error unless `--dir` or
  `ASQR_DIR` names the queue.
- The queue is resolved for every command, so a bad `ASQR_QUEUE` is a
  usage error even for commands that do not touch a queue.

Inside tmux, asqr pairs with the agents of the same tmux session (ADR
85). When neither a flag nor a variable chose the queue, a command that
works on a queue (every one but `new`, `validate`, `schema`, `skill` and
`queues`)
asks tmux about the pane it runs in, `TMUX_PANE`, with one call:
`display-message -p -t <pane> '#{session_name}'` and `show-environment
-t <pane>`. Then:

- The tmux session variable `ASQR_SESSION_QUEUE`, the queue the
  session's asqr pinned (section 7.1), picks a named queue. It is read
  from tmux only, never from the process environment. A value that is
  no valid queue name is a usage error naming the variable.
- Without it, the queue is named after the session: each run of
  characters a queue name cannot hold becomes one `-`, a leading `.`
  becomes `_`, and the name is cut at 200 bytes, so session `my work`
  uses queue `my-work`.
- asqr counts as inside tmux when `TMUX` is set and not empty. Without
  `TMUX_PANE`, an empty session name (tmux prints one for a pane that
  is gone), a failing tmux, or one that does not answer within 500 ms,
  asqr uses the default queue without a word, as outside tmux: outside
  tmux, and in other multiplexers, everything works through the default
  queue and the flags and variables, and the pairing is convenience on
  top of them. The reason goes into the log.

Two names are one queue when they are one directory: on a filesystem
that ignores case, as macOS's does by default, sessions `Work` and
`work` share a queue, and a session named `Default` uses the default
queue's directory.

`asqr paths [--json]` prints the root (`none` with `--dir`, `null` in
JSON), the queue directory, its four directories, the lock file, the
log file and the settings file, so agents and scripts find them without
knowing the platform rules. The JSON keys are `root`, `queue`, `inbox`,
`outbox`, `drafts`, `archive`, `lock`, `log` and `settings`.

Commands log the sessions they drop, finish, archive or prune into
`asqr.log` in the platform's cache directory (ADR 15). Draft saves are
not logged. A log that cannot be written never stops a command.

`asqr.log` rotates at 1 MiB (ADR 91). The process that rotates holds a
lock on `asqr.rotate.lock` in the same directory, so two processes never
move a log from the same size check. A process that opens the log and
finds it at or above that size moves it to `asqr-<UTC timestamp>.log`
in the same directory, such as `asqr-20261030T120348Z.log`, and starts a
new `asqr.log`. A later rotation compresses a moved log as gzip into
`asqr-<timestamp>.log.gz` when no process holds a lock on it and it
was last written to at least 24 hours before that rotation. Compressed
logs are never removed. A rotation or compression that fails leaves the
files as they are and never stops a command. A TUI that runs long can
grow its log past 1 MiB until the next process starts. Once another
process has moved the log, a TUI that has it open keeps writing into
the moved `asqr-<timestamp>.log` until it exits, and those lines are
not in the file `asqr paths` names. `asqr paths` prints the current
`asqr.log`.

The log holds no text the person typed (ADR 90). A line about a session
or its result names ids, status and counts, never answers, notes, custom
text or draft content. Logs written by earlier versions may hold such
text.

`ASQR_LOG` sets which events reach the log (ADR 83). A level, such as
`ASQR_LOG=debug`, applies to every event, those of the libraries asqr
uses included. Comma-separated `target=level` directives set the level
per target, and `asqr` is the target of asqr's own events:
`info,asqr=debug` adds asqr's debug events and keeps the rest at
`info`. A value with any directive drops the `info` default, so
`ASQR_LOG=asqr=debug` lets nothing else through. A bare word that is no
level is a target too, so a misspelled level such as `degub` leaves
nothing of asqr in the log. Spaces around a directive do not count.
Without `ASQR_LOG`, the log takes `info` and above; an empty value, or
one that is not UTF-8, counts as unset. A value that does not parse
never stops a command and prints nothing. The log then takes `info`
and above and warns about the value with the parse error. asqr does not
read `RUST_LOG`.

The TUI reads settings from `settings.toml` in the platform's config
directory (ADR 92): `~/Library/Application Support/asqr/settings.toml`
on macOS, `$XDG_CONFIG_HOME/asqr/settings.toml` (usually
`~/.config/asqr/settings.toml`) on Linux. Only `asqr`, `asqr watch` and
the terminal form of `asqr replay` read it; every other command leaves
it alone. It is a TOML file with
four keys, each of which may be left out:

| Key | Values | Default | Setting |
| :- | :- | :- | :- |
| `diff_layout` | `"unified"`, `"side-by-side"` | `"unified"` | how a diff shows when it comes into view (section 8.5) |
| `max_question_width` | `80`, `100`, `120`, `"full"` | `100` | the widest a question's text gets (section 7.4) |
| `context` | `"auto"`, `"beside"`, `"below"` | `"auto"` | where the context goes (section 7.4) |
| `keep_files` | `"compact"`, `"exact"`, `"off"` | `"compact"` | what asqr keeps of the files a finished session showed (section 5.1) |

- A flag wins over an environment variable, an environment variable over
  the file, and the file over the default. `context` has a flag and a
  variable, `--layout` and `ASQR_LAYOUT`; `keep_files` has a variable,
  `ASQR_KEEP_FILES` (section 6.2).
- The settings pane (section 7.6) writes only the key it changes. It
  reads the file again before each write, so what the person or another
  asqr changed meanwhile stays, and the file keeps every comment, every
  key it does not know and their order. A value it replaces keeps the
  comment on its line, a new key gets a comment naming its values, a file
  of comments gets the key under them, and a file with `\r\n` line ends
  keeps them. A file that is a symbolic link stays one: the file at the
  end of the chain of links is written, and made, with its directory,
  where it is not there. Links that lead round in a circle are an
  error, and the save fails. The file is written whole to a temporary file in
  its directory and renamed over the old one, with the old one's
  permissions, so a reader never sees half of it. A file that does not
  parse is never written over, nor is one without write permission for
  anyone, and a missing one is created with its directory and a comment
  above the key.
- A file that is not there gives every default and says nothing; at the
  start of `asqr` and `asqr watch` it also has the first-start screen ask
  `keep_files` and write the file (section 7.1, ADR 106). A file that cannot
  be read or does not parse gives every default. A key whose
  value is none of those in the table gives that setting's default and
  leaves the other settings as the file has them. A key asqr does not
  know, a table included, is ignored, and the warning names it. Each case
  is a warning in the log. The status line
  shows it when the TUI starts, unless a notice is showing already; for
  several problems it reads `settings.toml: N problems, the defaults
  apply (see the log)`. A settings file never stops a command.

Queues on network or synced filesystems (NFS, Dropbox, iCloud Drive)
are not supported: the lock is per host (section 5.6).

### 5.3 Ids and file names

- The file stem is the session id: `inbox/batch-01.json` is session
  `batch-01`.
- Id syntax: letters, digits, `-`, `_` and `.`, not starting with `.`, at
  most 200 bytes.
- Ids are compared case-insensitively on every platform: `Batch-01` and
  `batch-01` are the same session for every rule in section 5. A file
  keeps the spelling it was given, and so does its draft. Lookups search
  directory listings case-insensitively instead of building a path from
  the id.
- Ids asqr creates are ULIDs: the ids `asqr ask` assigns and the suffix
  of archive names.

### 5.4 What the watcher considers

asqr only considers files named `inbox/<stem>.json` whose stem is a
valid id. A `.json` file with an invalid stem is archived (section 5.8).
Every other name is ignored and logged once per run: `*.tmp`, dotfiles,
editor swap and backup files, `.DS_Store`, a `.JSON` file and a file
named just `.json`.

- Waiting sessions are ordered by file modification time (the drop
  time), with the id as the tie-break.
- On start, the watcher is registered first and the inbox scanned
  second. A file dropped in between then shows up twice, which is
  harmless because the state is keyed by id.
- Every change in the inbox leads to a scan of the whole inbox, which
  works out what arrived, changed or left.
- A changed inbox file is reloaded, and the answers given so far are
  matched to it by question id and option id (section 4.3). What the TUI
  keeps of a replaced session is in section 7.9.
- A file that leaves the inbox without a result (taken back by hand)
  leaves the TUI. Its draft stays, and applies again if the session is
  dropped once more.
- A session withdrawn with `asqr withdraw` leaves the inbox with a
  result (section 5.10) and leaves the TUI the same way, with a notice
  (section 7.9).

### 5.5 Writing into the inbox

`asqr ask` writes the session into a temp file in the inbox, whose
`.tmp` suffix the watcher ignores, and renames it into place.

What `ask` drops is a copy of the asker's file: pretty-printed, with the
`id` filled in, the paths of context entries made absolute and any
`note` removed from its questions and info items (section 3.2). Its keys
are in sorted order, it ends with a newline, and `archived` and `shown`
are removed (section 3). A
released asqr that watches the queue reads `note` as a boolean: asqr
0.13.1 and earlier turn the note off for `"note": false`, and any
released asqr refuses a `note` that is no boolean. The asker's own file
is never changed. `session_sha256` in the result
(section 5.7) is the hash of that copy.

- No session with that id is waiting: the rename only succeeds while no
  file of that name exists, so two parallel `ask` calls with the same id
  cannot both win. The loser exits with 1.
- A session with that id is waiting and its draft has no answer: `ask`
  replaces it and says so on stderr: "asqr: replaced the waiting session
  <id>, in which the person had entered no answer yet; they see the new
  file in its place".
- A session with that id is waiting and its draft has an answer
  (section 4.3): `ask` refuses with "session "<id>" is being answered;
  wait for its result, or ask the person and withdraw it with `<asqr>
  withdraw --force <id>`" (`<asqr>` as in section 6.7). Another id would
  leave the old session in the person's queue.
- A result with that id is still in the outbox: `ask` refuses, so an
  unread result is never lost. `ask --force` moves the old result into
  the archive (section 5.7) and then drops the new session. Reading the
  result leaves it in the outbox, so the refusal names the ways past it:
  "an unread result for "<id>" is in the outbox; read it first with
  `<asqr> result <id>`, then ask again with --force, which archives that
  result, or leave `id` out of the file to get a fresh id" (`<asqr>` as
  in section 6.7).

A refused `ask` exits with 1 and names the reason on stderr. A session
being answered and an unread result are refused before anything moves,
even with `--force`. Only the loser of a race under `--force` has
already archived the old result.

The checks and the writes of `ask` run under the drafts lock (section
5.6), so a draft the TUI saves between the look at the draft and the
replacement cannot slip past the check. When the lock stays taken, `ask`
refuses with "the queue is busy".

`ask --replaces <old-id>` withdraws the waiting session `<old-id>`
(section 5.10) and drops the new session in its place, for a session
rebuilt under another id (ADR 64). It holds the drafts lock once for
both: first the refusals of the new session above, then those of the
withdrawal, and only then the withdrawal and the drop, so a refusal of
either leaves the queue as it was. A queue directory that does not exist
holds no session to replace, and `ask --replaces` creates nothing for it.
Without `--force`, the old session is
withdrawn only while nobody has started answering it, and the refusal
reads "session "<old-id>" is being answered; check with the person
first, then run this command again with --force, which withdraws it,
and the `draft` of its result holds what they entered so far".
`--force` withdraws it also while the person is answering it, and moves
an unread result of the new id aside as above. Its refusal for an
unread result of the new id names `--force` only as a warning, since
there it also withdraws the old session: "an unread result for "<id>"
is in the outbox; read it first with `<asqr> result <id>`, then leave
`id` out of the file to get a fresh id; --force would archive that
result and also withdraw <old-id> even if the person is answering it".
The new session's own id is a usage error, since `ask` replaces a
waiting session of the same id by itself.

`--replaces` also carries the draft of the old session over into the new
one (section 4.3), so what the person entered is not lost when the asker
reworks a session, and the asker writes no text into the person's
fields. A question kept under its id keeps the person's input; a
question under a new id starts fresh. The draft of the new session is
written under the same hold of the drafts lock, after the withdrawal and
before the session file, so the TUI finds it when the session arrives.
It carries `carried_from`, which the TUI shows in the header (section
7.2). Its entries are the person's input, so the new session counts as
started: a further `--replaces` of it needs `--force`, and `ask` of its
id is refused, also with `--force` (above). A draft is written only for
a new session that does not wait already, since a running TUI rebuilds a
waiting session from its own state, and not where `drafts/<new-id>.json`
holds an answer already, which stays as it is (section 5.4). Then, and
where nothing of the draft fits, the old draft is only in the `draft` of
the old result. A draft that cannot be written costs the carry and
nothing else. A crash between the draft and the session file leaves a
draft without a session, as a session taken back by hand does (section
5.4); the same command run again keeps that draft, which names the old
session in `carried_from`, and reports it as carried. A withdrawn
session is replaced once: a later `--replaces` of it carries nothing
while a draft that continues it exists, since the `draft` of its result
may be stale by then. Exit
codes are those of `ask` and `withdraw`: 13 for an old id the queue does
not know or whose result is gone. An old id found in one other named
queue (section 5.10) drops nothing and exits with 13: "session
"<old-id>" is in queue <found>, not in <queue>; withdraw it with `asqr
--queue <found> withdraw <old-id>`, then ask without --replaces". A drop that fails after the
withdrawal, which only a file dropped by hand under the new id at that
moment can cause, says so: "<reason>; <old-id> was withdrawn already, so
the same command again drops the new one", and exits with 1.

These are rules of `asqr ask`, not of the queue. A file someone drops
into the inbox by hand replaces whatever is there, draft or not. A
replacement is never an error in itself; a replacing file that fails
validation gets its error result like any invalid file (section 5.8),
and the session it replaced leaves the TUI.

When no asqr holds the queue lock, `ask` still drops the file and warns
on stderr. The warning names the named queues other asqr instances
watch, each with the tmux session that asqr runs in where its lock names
a pane (section 5.6), and ends with what the person can start, since
only the person starts asqr. Where the queue came from the tmux session
(section 5.2):

    warning: no asqr is watching queue playground; asqr watches asqr-todos (tmux session asqr) and ntropy; the session waits in playground: ask the person to start `asqr` in a window of tmux session playground, or `asqr --queue playground` in a terminal of their own; do not start it yourself

Otherwise, outside tmux, or where a flag or a variable chose the queue:

    warning: no asqr is watching queue <queue>; asqr watches asqr-todos; the session waits in <queue>: ask the person to start `<asqr>` in a terminal of their own; do not start it yourself

`<queue>` is the queue's name, or its absolute directory for a queue
given by directory, and `<asqr>` the command that reaches the queue
(section 6.7). Several watched queues are listed with commas and a last
"and"; with none, the part "asqr watches …; " is left out.

Where the queue came from the tmux session and the asqr watching it runs
in another tmux session of the same tmux server, `ask` warns that the
session went there: two session names can turn into one queue name
(section 5.2), and a pin left by an asqr that has quit can name a queue
another session's asqr watches now. Such a pin is stale state, not a
choice to share a queue, and two tmux sessions mixed in one queue are
what the pairing prevents (ADR 85):

    warning: queue my-work is watched by the asqr of tmux session "my work", not of this session ("my-work"); the session waits there: ask the person whether to answer it there, or to start `asqr --queue <another name>` in a window of this session; do not start it yourself

### 5.6 The instance lock and the drafts lock

One asqr instance per queue. On start the TUI opens `<queue>/lock` and
takes an exclusive advisory lock on it (flock on Unix).

- A lock that stays held for about 200 ms means another instance runs.
  asqr prints "error: another asqr is watching this queue (pid <pid> on
  <host>)" and exits with 1, "(pid <pid> on <host>, tmux session
  <session>)" where the holder's tmux pane still belongs to a session.
  Any other error is a plain failure.
- The file holds the pid and host name of the holder, `pid <pid> on
  <host>`, and for a holder in a tmux pane a second line `tmux <socket>
  <pane>` (ADR 85). The session is looked up from the pane when it is
  shown, with one `list-panes` call on that socket, so a renamed session
  or a moved window reads right. `status` and the refusal show the first
  line. The file stays after exit, unless the queue goes with it (sections
  5.11 and 7.1), and its text may be stale. The lock
  itself is released by the kernel when the process ends, so there is no
  stale-lock handling.
- The TUI holds the lock for its whole run. `asqr history compact`
  (section 5.9), `asqr queues hide` and `asqr queues delete` (section
  5.11) hold it for their work and write `pid <pid> on <host>, running
  asqr history compact`, `..., running asqr queues hide` or `..., running
  asqr queues delete` into the file; `asqr queues delete
  --empty` holds it for the few file operations of deleting an empty
  queue and writes nothing; the queue
  switcher and the start picker hold it to delete an empty queue
  (section 7.6) and write `..., running asqr to delete an empty queue`.
  `ask` and `status` only test it for a moment to see whether an asqr is
  watching. A starting TUI, and the switcher's deletion, try for those
  200 ms, so such a test never makes them refuse.

The drafts lock, `<queue>/drafts.lock`, is a second exclusive advisory
lock, apart from the instance lock (ADR 63). The TUI and the commands
that change a waiting session are separate processes, and each of them
looks at the queue's files and then writes. Each such look and the
writes after it run under the drafts lock, held for those few file
operations:

- the TUI's draft save, which writes only while the session's file is
  still in the inbox (section 4.3);
- the TUI's finish of a session, from reading the session file again to
  deleting the draft (section 5.7);
- recovery, for each waiting session on its own (section 5.7);
- the error result of an invalid session (section 5.8);
- `ask`, from its look at the draft to its write into the inbox
  (section 5.5);
- `asqr queues hide`, from its look at the inbox to the deletion of
  `active` (section 5.11);
- `asqr queues delete`, from its look at the inbox until the queue has
  left its path (section 5.11).

The lock is tried for about 2 seconds, by `asqr queues hide` and `asqr
queues delete` for 200 ms, as it holds the queue lock meanwhile and a starting asqr tries that
one for 200 ms. When it stays taken, the
operation does nothing and says "the queue is busy": `ask` refuses, the
TUI keeps the answers and shows the error as a notice, and recovery
leaves the session to its next run. The file stays after use, like
`lock`, until the queue goes (sections 5.11 and 7.1). A TUI of an asqr
from before the drafts lock does not take it.

Both locks follow their path (ADR 85). `flock` locks the open file, and
`asqr queues delete --empty`, an asqr that quits on an empty queue and
the switcher's deletion remove the lock files of a queue they remove
while they hold both locks (section 5.11). A process that took a lock checks that the
file it holds is still the one the path names, by device and inode;
when the path names another file or none, it lets go, opens the path
again, creating the queue's directory, and tries at once. So a process
that waited on a removed file never holds a lock nobody else can see.
Taking either lock creates the queue's directory, and `ask` creates the
four directories only once it holds the drafts lock.

### 5.7 Finishing a session

Submit, reject (both on the review tab), an error result and a
withdrawal (section 5.10) take one path. Each step can be repeated
safely:

1. Write the result into `outbox/<id>.json` (atomically). Every result
   carries `session_sha256`, the SHA-256 of the session file's bytes as
   read from the inbox.
2. Move the session file to `archive/<id>.<ulid>.json`. (A result that
   `ask --force` moves out of the way is archived as
   `<id>.<ulid>.result.json`.)
3. Delete the draft. Section 5.9 says what else asqr deletes on its own.

Step 1 never overwrites a result: an existing result with the same bytes
means the step already ran, any other result belongs to another session
and stops the finish with a conflict, which the TUI shows as a notice.

Before step 1 the TUI reads the session file again. When it changed
since it was shown, nothing is written: the new version is loaded, and a
notice says the session changed on disk and was not sent. A result
therefore always answers the bytes the person saw. A file that left the
inbox counts as changed. The reading and steps 1 to 3 run under the
drafts lock (section 5.6); when it stays taken, nothing is written, the
session stays, and a notice says "cannot finish <id>: the queue is
busy".

**Keeping the files.** Before step 1, and outside the drafts lock, the
TUI reads the files the session shows into memory (section 5.1): an
asker that removes its temporary files as soon as it sees the result must
not take away what the person saw. A file past the viewer's limit is not
read, and at most 256 MiB of file content is held across all sessions
that wait for the worker; a file that does not fit what is left is left
for the worker below, which reads it from its path (an asker that removes
it first leaves it `missing`). Under `off` no content is held:
each file is hashed while it is read and only its size, modification time
and SHA-256 remain.

After step 3 the TUI hands the archived session, what it read and the
mode in force to the worker, a thread of its own that serves every queue
the asqr shows. For each job the worker, without any lock, processes the
files (an image is encoded, section 5.1) and writes each copy as a synced
temp file `archive/files/.asqr-*.tmp`, never under its final name. It
handles one file at a time: a file it still has to read from its path is
read only when its turn comes, and its copy is written before the next
file is read. Then it
takes the drafts lock for a moment and checks that the archived file still
holds exactly the bytes it was archived with. If it does, each copy takes
its name (a file of that name with the same bytes is left as it is) and
the recording replaces the archived file by one rename. If the lock stays
taken, or the archived file changed or went, the plain archived session
stays and the job ends with a warning in the log. So the archived file
has two states, plain and recorded, and a crash or a failing copy at any
point leaves the plain session. What is lost then are the copies and the
fingerprints of that session. A failing step removes the copies it
placed; a process that exits between placing them and the rename leaves
them as orphans, which the compaction removes once they are more than
24 hours old (section 5.9). Quitting, or a SIGTERM, gives the
terminal back first. Where jobs are still running it prints `keeping the
files of <n> finished sessions, ctrl-c lets go of them...` on stderr (`1
finished session, ctrl-c lets go of it` for one; a stderr that cannot be
written to loses the line and nothing else) and waits for the worker
to run its queue empty for up to 10 seconds. Ctrl-c ends the wait, and
what is left is let go of.

A session completed by recovery gets a job too; the worker reads its
files, which may be gone by then. `asqr withdraw` and `asqr ask
--replaces` archive the session under their lock as before and keep no
copies, since only the asqr that shows the queue reads the settings.
After the lock is let go of they read the files and record each as
`not_kept`, with `keep` recorded as `off`, then replace the archived file
under the lock as the worker does. `asqr queues hide --force` records
the sessions it rejects the same way (section 5.11). `asqr queues delete
--force` records them where the queue stays, because a session could not
be rejected or the queue could not leave its path; otherwise their files
go with the queue. A session that was rejected as invalid
is archived as it is.

Recovery runs whenever asqr reads the inbox, on start and after every
change. For an inbox session whose outbox result has the same
`session_sha256`, the finish was interrupted, so steps 2 and 3 are
completed and the session is not shown again. With a different hash, the
file is a new session colliding with an unread result. It is moved to
the archive and logged, the TUI shows a notice, and no result is
written. A file that cannot be read is left for the scan to report.
Each session is recovered under the drafts lock of its own. A session
whose lock stays taken is logged and left for the next recovery, which
the next change of the inbox starts; until then the TUI shows it like a
waiting session.

Apart from this recovery, the TUI does not read the outbox or the
archive back after a submit. It reads the outbox result of a session
that left the inbox, to tell whether the asker withdrew it (section
7.9), and the archive and the month bundles only for the title that
`follows` names (section 7.2).

### 5.8 Invalid sessions

A file that fails validation (section 3.4) gets a result with
`"status": "error"` whose `error` names the field and the problem
(several problems joined with `; `), and is then archived, so it is
handled once. The TUI shows the file in a dialog (section 7.9).

An error result never overwrites an existing `outbox/<id>.json`: in that
case the file is archived without a result and the conflict is logged
and shown. The error result answers the bytes that failed validation, so
it is written under the drafts lock (section 5.6) and only while the
file still holds them; a file that left the inbox or changed in between
gets nothing, and the next scan handles what is there. A file whose stem is not a valid id gets no result at all,
since no asker can be waiting on that name. It is logged with its
original name and archived as `invalid.<ulid>.json`, without a notice.

A session file that cannot be read (permissions) stays in the inbox and
is reported with a notice.

A session of an earlier format version is invalid in the same way
(section 3.6).

So is a session with a context entry of a type, or a question of a kind,
this asqr does not know. The asqr that shows a queue runs as a
long-lived process: when asqr is updated while it runs, the new `asqr
ask` accepts a session with a type or a kind the running asqr does not
know, and its error result says that a newer asqr may support it.

### 5.9 Cleaning up

No session or result is deleted automatically. Drafts go in step 3 of
section 5.7, and a named queue other than the default queue that holds
nothing goes when the asqr watching it quits (section 7.1). The
compaction below removes loose files whose content a bundle holds, temp
files a writer left behind and kept files no session needs. Drafts of
sessions that left the inbox stay (section 5.4).

**Compaction.** Finished sessions and results older than 30 days are
compressed into the month bundles of section 5.1. Nothing is deleted
for it but the loose file of an entry that is inside its bundle and, in
a sweep at the end, the loose kept files no session needs (below). What
is due:

- Loose archive entries (`archive/<id>.<ulid>.json`, `.result.json` and
  `invalid.<ulid>.json`) whose ULID is more than 30 days old. They go
  into the bundle of the month of their ULID, as `sessions/` or
  `replaced/` entries.
- Results in the outbox that were finished more than 30 days ago, by
  `submitted_at`, else the modification time of the file. They move into
  the bundle of the month they were finished in, as `results/` entries.
  A result stays in the outbox while a session of its id waits in the
  inbox, as recovery (section 5.7) decides what happens to that pair.
  Once a result has left the outbox, it no longer stops a new `ask` of
  its id (section 5.5); `asqr result <id>` still prints it from the
  archive until a new session of that id is asked, and then reports
  that session as waiting.

An entry that comes due after its month's bundle exists joins that
bundle, so a month never has two. A bundle is never changed in place:
asqr writes a new file beside it from the entries it holds, copying the
ones it has compressed already, writes it to disk, and then renames it
over the old one. The loose file goes after the rename. The bundle is
built without any lock. The drafts lock (section 5.6) covers the check
that no bundle or loose file changed in the meantime, the rename and the
removal, and a month where the check fails, a bundle that cannot be read
or a lock that stays taken is left for the next run and named in the
output. An entry already in the bundle under the same name with other
content keeps its loose file. Temp files that a writer left in
`archive/` or `archive/files/` and that were last written more than 24
hours ago are removed. Temp files in other directories stay.

The kept files (section 5.1) of the sessions it bundles go into the bundle
with them, as `files/<sha256>.<ext>` entries. They are read from
`archive/files/` while the bundle is written, never held in memory, and
each is hashed on the way: a file that does not hash to its name is not
bundled. A file shown by several sessions of a month is bundled once.
Before the bundle is built, a file that the bundle holds already with
other content (the entry does not hash to its name) leaves the sessions
that show it loose, named in the output; the other sessions of the month
go on. A file that is missing or damaged on disk does not stop its
sessions from being bundled; the output names it. Files that sessions
already in the bundle show and the bundle lacks, such as those of
sessions an asqr that kept no files bundled, are added to it.

After the months are bundled, a sweep removes the loose kept files no
session needs: each `archive/files/<sha256>.<ext>` that was last
modified more than 24 hours ago, that no loose archived session names,
and that no session in a month bundle names unless that bundle holds a
copy that hashes to the name. A session names a file through its
recorded `path`, or anywhere in its bytes as `files/<sha256>.<ext>`.
Only regular files with a kept file's name count: temp files, other
names, directories and links stay, and so do the `files/` entries of the
bundles. The bundles are read before the drafts lock is taken, and the
lock is taken only when a file is about to go. Under it the loose
sessions are read again and the files removed. The worker places copies
and writes the recording that shows them under the same lock (section
5.7), so the sweep never sees a copy whose recording is still to come.
The 24 hours are a margin for a file written outside the lock protocol;
a copy tool that keeps the old modification time is not covered by it. A
loose session, a bundle or a session in a bundle that cannot be read, or
that is a link to nothing, may name any file, so nothing is removed
then, nor while the drafts lock stays taken. A bundle that is gone since
it was listed needs nothing.

The asqr that starts watching a queue runs the compaction for it, at the
start and after a switch to the queue, with the queue lock it holds.
`asqr history compact` runs it for the chosen queue; `asqr history
compact --all` runs it
for every named queue under the root (section 5.2), whatever `--queue` or
`--dir` say. It takes the queue lock, trying as long as a start
does (section 5.6) and writing `pid <pid> on <host>, running asqr history compact`
into the lock file, so an asqr that is refused says who holds the queue,
and skips a queue another asqr watches: for the
chosen queue it says so on stderr and exits with 1, under `--all` it
names the queue and goes on. A queue that has no directory is not
created and counts as nothing to compact. Each bundle that took in
entries prints as `<month>.zip: <n> sessions, <n> results, <n> replaced
results`, with only the nonzero parts and the singular for 1, as in
`2024-05.zip: 2 sessions, 1 result, 1 replaced result`; under `--all`
each line starts with `<queue>: `. The sweep then prints `files: <n>
loose copies removed, their bundles hold them` (`files: 1 loose copy
removed, its bundle holds it`) for the copies a bundle holds, if any,
and `files/<sha256>.<ext>: removed, no session shows it` for each copy
no session names, with the same prefix. Without a bundle or a removed
file, `nothing to compact` is printed. What was left as it was goes to
stderr as `skipped <month>: <reason>` for a month and `skipped:
<reason>` otherwise, such as `skipped: loose kept files stay: cannot
read <path>: <error>`. A skipped month, a stopped sweep or a kept file
that could not be removed makes the exit code 1. The asqr that watches
a queue writes what it bundled, removed or left into its log instead.

- `asqr history prune --older-than <age>` and `asqr history delete <ref>`
  (below) are the only ways asqr deletes sessions and results. A queue
  that holds none is deleted by `asqr queues delete --empty`, by the asqr
  that watches it when it quits and by `backspace` in the queue switcher,
  and `asqr queues delete <name>` deletes a queue with all of them
  (section 5.11). An age is a whole number with one unit, `d` (days), `w`
  (weeks), `mo` (months of 30 days) or `y` (years of 365 days), such as
  `90d`, and at least 30 days. The units `s`, `m` and `h` are refused as
  a usage error that names `d`, `w`, `mo` and `y`, and so is an age
  below 30 days. A month bundle (section 5.1) is deleted once all of its
  month is older than the age, so an entry goes with its month. A loose
  archive entry is judged the same way by the month of the ULID in its
  name, which is parsed from the end, since the ULID is a fixed 26
  characters and ids may contain `.`; what goes does not depend on
  whether the compaction has run. Results in the outbox are never
  deleted, and files in `archive/` that are no entries or bundles stay.
  The kept files (section 5.1) go with the loose sessions that showed
  them: each `archive/files/<sha256>.<ext>` that a removed loose session
  showed and no loose session that stays shows is deleted, and so is each
  one whose own modification time lies before the cutoff and that no
  loose session shows, which a session removed earlier left behind. A
  bundle holds its own copy of every file its sessions show, so a bundled
  session is no reason to keep a loose copy, unless the bundle lacks the
  file (an asqr that knew no kept files bundled the session): then the
  loose copy stays. Only files named as kept
  files count: the temp files of a copy being written and anything else
  in `archive/files/` stay. A loose session that cannot be read is an
  error naming its file, exit code 1, and nothing is removed, as it may
  show any kept file; this holds for the dry run as well. `archive/files/` is removed with
  its last file. The kept files print like the entries do.
- Without `--yes`, `history prune` and `history delete` delete nothing:
  each prints `would remove <path>` for each file it would delete, then
  `nothing was removed; run again with --yes to remove these`, or
  `nothing to remove`. It never asks. With `--yes` it deletes and prints
  each as `removed <path>`. Deleting takes the drafts lock (section 5.6), which the
  compaction holds while it renames a bundle, so a deleted bundle does
  not come back.
- `asqr history delete <ref> [--yes]` removes one finished session, named
  by the REF `asqr history` prints (section 6.5) and searched as
  `asqr replay` searches it.
  Session ids repeat and a delete must hit exactly one entry, so the
  reference names the entry, never the id. A session can lie in two
  places, as a loose file and as an entry of the bundle of its month; both
  go. Kept files go that no other session of the same place shows: loose
  copies that no other loose session shows and no bundled session shows
  without its bundle holding the file, and the `files/` entries of
  the bundle that no other session of that bundle shows. The bundle is
  written anew without them under the drafts lock, and removed when
  nothing is left in it. The result of the session stays. It prints and
  asks as `--older-than` does, a bundle entry as `<bundle>: <name>`. A
  bundle or a loose session that cannot be read is an error, exit code 1,
  and nothing is removed. So is any bundle of the queues searched for the
  reference that cannot be read, since it may hold a second session with
  the same reference: each is named in `error: cannot delete the session
  while a bundle cannot be read: <error>`, for the dry run as well.
- `history prune` and `history delete` never delete drafts.
- `history prune` and `history delete` leave every queue where it is, also
  one that holds nothing afterwards (section 5.11).
- `--json`, `--all`, `--limit` and `--since` belong to the listing and are a
  usage error before `compact`, `prune` or `delete`: `error: --json,
  --all, --limit and --since only apply to listing the history`.

### 5.10 Withdrawing a session

`asqr withdraw <id>` takes back a session the asker dropped, so the
person no longer sees it (ADR 64). The session leaves the inbox on the
path of section 5.7 with a result of the status `withdrawn` (section
4.1): the result into the outbox, the session into the archive, then
the draft is deleted. Every `asqr wait` for the session then ends, and
`asqr result` returns the same result later (section 6.4).

- A session whose draft has an answer (section 4.3) is refused: "session
  "<id>" is being answered; check with the person first, then `<asqr>
  withdraw --force <id>` withdraws it, and the result's `draft` holds
  what they entered so far" (`<asqr>` as in section 6.7). With
  `--force` it is withdrawn anyway, and the result's `draft` carries
  what the person had entered. A draft that cannot be read counts as
  one with an answer and gives no `draft`. Nor does a draft whose only
  answers are questions marked `cleared` (section 4.3): the result's
  `draft` has nothing to carry for them.
- A session answered already, whose result is in the outbox, is refused:
  "session "<id>" is answered already; read the result with `<asqr>
  result <id>`". So is a session whose finish was interrupted after its result
  was written, which recovery completes. An error result counts as an
  answer here.
- A session next to an unread result of an earlier session under its id,
  which only a file dropped by hand can be, is refused: "an unread
  result of an earlier session "<id>" is in the outbox; the asqr
  watching the queue archives this session unanswered (`<asqr> result
  <id>` shows that result)". The TUI's recovery does that (section 5.7).
- A session withdrawn before gives the same result again and says
  "asqr: <id> was withdrawn already" on stderr. A withdrawal interrupted
  after its result was written is completed: by the next `withdraw`, or
  by recovery.
- An id that only the archive knows is "the result of <id> is gone; its
  session is archived", unless a bundled result answers it (section
  6.4): then `withdraw` refuses as it does for an id answered in the
  outbox, and for a withdrawn session it prints that result and exits
  with 0. An id the queue has no trace of, no waiting
  file, no result and no archive entry, is looked for in the other named
  queues under the root (section 5.2); queue directories are not
  searched. In one of them, `withdraw` takes nothing back and exits with
  13: an id there may be another agent's session. It says "session
  "<id>" is in queue <found>, not in <queue>; if it is yours, withdraw
  it with `asqr --queue <found> withdraw <id>`". In several, it fails
  with "session "<id>" is in several queues: <a>, <b>; run this command
  again with --queue and one of them" and exits with 1. In none, the id
  is "no session "<id>" in queue <queue> or any other named queue;
  check the id with `<asqr> status --since 1d`, and if you asked in a
  queue directory (--dir or ASQR_DIR), run this command again with that
  directory" (`<queue>` and `<asqr>` as in section 5.5), exit 13. A
  queue directory that does not exist holds no session, and `withdraw`
  creates nothing for it.
- The look at the files and every write run under the drafts lock
  (section 5.6). So a withdrawal without `--force` never takes a session
  whose draft holds an answer, also while the person is typing in it:
  either the withdrawal sees the answer and refuses, or the TUI finds
  the session gone and writes no draft. When the lock stays taken,
  `withdraw` fails with "cannot withdraw <id>: the queue is busy".
- The withdrawn result stays in the outbox like any result, so `ask` of
  the same id afterwards needs `--force` (section 5.5).

### 5.11 Queues in use, hiding a queue and deleting one

A named queue is in use while its directory holds the file `active`,
while a session waits in its inbox, or while an asqr watches it; the
default queue is always in use. The lists for new work show the named
queues in use: `asqr queues`, the queue switcher, the start picker and the
count of sessions waiting in other queues (section 7). Every other
command takes every queue under the root: `history --all`, the search of
`replay`, the search of `wait`, `result` and `withdraw` in other queues,
`history compact --all` and `queues delete`.

Every use of a named queue for new work writes `active` as it makes the
queue's directories: `ask`, also with `--replaces`, under the drafts lock,
and an asqr that starts on the queue or switches to it, from the new-queue
row and the start picker too, under the queue lock. An `active` that is
there already stays as it is. Read-only commands write nothing. A queue
given by `--dir` gets no `active`.

`asqr queues hide <name>` takes a named queue out of the lists for new
work. It deletes `active` and nothing else: the finished sessions, the
results, the drafts and the month bundles stay, and `asqr history` and
`asqr replay` show them as before. The next use writes `active` again. It
prints what it did:

    hid queue old-work; its finished sessions stay in asqr history
    queue old-work is hidden already

The second is the answer for a queue that is not in use, exit code 0.

- A queue in which a session waits is refused, exit code 1: `error: 3
  sessions wait in queue weekly; `asqr queues hide --force weekly`
  hides it anyway and rejects them`. With `--force`, each waiting
  session is rejected first, on the path of section 5.7, with the reason
  `the person hid queue <name> while this session waited in it` and
  the note and answers of its draft as a rejected result carries them
  (section 4.1), an untouched default with `"defaulted": true`; a session
  without a draft, and a file that is no valid session, get none. `wait`
  for such a session ends with 10. A session whose result is in the
  outbox already, or that waits next to an unread result of an earlier
  session, also one written meanwhile, is archived as recovery archives it
  (section 5.7) and named on stderr, as `asqr: <id> was answered already;
  its result stays in the outbox` or `asqr: <id> waited next to an unread
  result of an earlier session; archived without a result`. The output
  then reads `hid queue weekly and rejected its 3 waiting sessions; its
  finished sessions stay in asqr history`. A session
  that cannot be rejected, as its file cannot be read or its result
  written or archived, stops the hiding: the queue stays in use, each
  session rejected before it is named as `asqr: rejected <id> before
  stopping`, and the error reads `error: cannot reject session <id> of
  queue <name>: <reason>; queue <name> stays in the lists`, with `; its
  rejected result is in the outbox` before `; queue` where the result was
  written before the failure. A marker that cannot be deleted keeps the
  queue in the lists: `error: cannot take queue <name> out of the lists:
  <reason>`, after `--force` with `; its waiting sessions are rejected,
  queue <name> stays in the lists` and each of them named before it as
  `asqr: rejected <id>`. The sessions rejected before either error have
  their files recorded as on success. A file whose
  name is no session id waits for nobody and stays in the inbox for the
  next asqr that watches the queue (section 5.8).
- A queue an asqr watches is refused: `error: queue <name> is watched by
  <holder>, tmux session <session>; switch that asqr to another queue or
  quit it first`, the tmux part where tmux still knows the holder's pane
  (section 5.6). A queue a command holds, `asqr history compact` or
  another hiding, is busy: `error: cannot hide queue <name>: it is busy
  (<holder>); try again in a moment`.
- The default queue is refused: `error: the default queue cannot be
  hidden`. A name that is no queue name is a usage error with the
  message of `--queue`. A queue without a directory is `error: no queue
  <name> under <root>`, and a queue directory that is a symbolic link,
  also one that leads to another queue or to the default queue, is
  `error: queue <name> is a symbolic link; asqr hides only queue
  directories`. The name is looked at as given, so a link whose name
  differs from its queue's only in case, which a filesystem that keeps
  case apart allows, is refused the same way. Where the filesystem
  ignores case, the output names the queue as its directory spells it.
- `--queue` and `--dir` choose nothing here; a bad one is a usage error as
  for every command (section 5.2). `--json` and `--hidden` belong to the
  listing and are a usage error with `hide`. A name that starts with `-`
  follows `--`, as in `asqr queues hide -- -x`, and asqr prints it so in
  every command it names.

The hiding takes the queue lock, trying as long as a start does
(section 5.6), and writes `pid <pid> on <host>, running asqr queues
hide` into the lock file. Then it takes the drafts lock, trying as long,
and holds both from its look at the inbox to the deletion of `active`. A
drafts lock that stays taken is `error: cannot hide queue <name>: the
queue is busy`, and nothing changes. So an `ask` or a start on the queue
at that moment comes either before the look, and the queue is refused,
or after the deletion, and writes `active` again. A start refused in that
moment names the holder as it does for `asqr history compact`, and a switch or
the start picker says `cannot switch to queue <name>: it is busy; try
again in a moment` (section 7.9).
Taking a lock makes the queue's directory (section 5.6): a queue that
`asqr queues delete --empty` or a quitting asqr deletes at the moment
the hiding takes its locks comes back as a directory that holds only
its lock files, is answered as hidden already, and is listed by `asqr
queues --hidden` until `asqr queues delete --empty` or a quitting asqr
deletes it.

`asqr queues delete --empty` deletes every named queue under the root
(section 5.2) that no asqr watches and that holds no file: its four
directories are empty or missing and nothing else lies in it. An empty
`archive/files/` directory counts as empty and goes with `archive/`.
`lock`, `drafts.lock` and `active` hold no session data and do not
count. It takes both locks without waiting and skips a queue where
either is taken, removes the four directories, then `active` where it
is there, then the lock files while it holds them, and the queue's
directory last. Without `--yes` it deletes nothing: it prints `would
delete queue <name>` for each queue, then `nothing was deleted; run
again with --yes to delete these`, or `no queue holds nothing`. It
never asks. With `--yes` it deletes and prints each as `deleted queue
<name>`. The default queue goes too when it holds nothing, and is made
again on its next use. Which queues go does not depend on `--queue` or
`--dir`. The asqr that quits on a named queue (section 7.1) and
`backspace` in the queue switcher and the start picker (section 7.6)
delete a queue that holds nothing by the same test and in the same
order, and never the default queue, a queue given by `--dir` or a
queue directory that is a symbolic link. An error in listing or
listing is `error: cannot delete the empty queues: <error>`. A queue
that cannot be deleted does not stop the others: every queue deleted is
named first, then each failure as `error: cannot delete queue <name>:
<error>`, and any failure makes the exit code 1. A queue directory that
is a symbolic link is skipped, the default queue's too, and what it leads
to stays. `--json` and `--hidden` before `delete` are a usage error as
before `hide`: `error: --json and --hidden only apply to listing the
queues`.

`asqr queues delete <name>` deletes a named queue's directory with
everything in it: the waiting sessions, the results, the drafts, the
finished sessions, the month bundles and the kept files. The name is the
only way to choose the queue; `--queue`, `--dir`, `ASQR_QUEUE`,
`ASQR_DIR` and the tmux session's pin choose nothing here, and a bad
`--queue` or `--dir` is a usage error as for every command (section
5.2). A hidden queue is deleted like one in use. A tmux session's pin of
a deleted queue stays (section 7.1); the next `ask` or start there makes
the queue again, empty. Without `--yes` it deletes nothing and lists
what the queue holds:

```
queue photobook, 780 MB, in <root>/queues/photobook:
  2 waiting sessions: <id>, <id>
  3 results in the outbox, which an agent may not have fetched yet: <id>, <id>, <id>
  41 archive files, 3 month bundles, 1837 kept files, 2 drafts, 1 other file
nothing was deleted; run again with --yes to delete the queue
```

A line with nothing to count is left out; where nothing at all is in the
queue the second line reads `nothing in it`, and `nothing else` ends the
list where no archive file, bundle, kept file, draft or other file
exists. The results in the outbox are listed apart, as asqr cannot tell
whether an agent fetched them (section 5.7). The size counts every
regular file but `lock`, `drafts.lock` and `active`, and a symbolic link
adds nothing. With `--yes` it prints `deleted queue photobook, 780 MB`.
The default queue before its first use, which `asqr queues` lists, is
answered `queue default holds nothing yet; nothing was deleted`, exit
code 0.

- A queue in which a session waits is refused, exit code 1: `error: 2
  sessions wait in queue photobook; `asqr queues delete --force --yes
  photobook` deletes it anyway and rejects them`. The dry run lists the
  queue and ends with `nothing was deleted; 2 sessions wait in it:
  `asqr queues delete --force --yes photobook` rejects them and deletes
  the queue`, or with `--force` with `nothing was deleted; run again
  with --yes to reject the 2 waiting sessions and delete the queue`.
  With `--force` and `--yes` each waiting session is rejected first as
  `asqr queues hide --force` rejects it, with the reason `the person
  deleted queue <name> while this session waited in it`. The queue then
  stays for 1 second, with both locks held, so that a `wait` for such a
  session, which looks every 200 ms, reads the rejected result and ends
  with 10; a `wait` started after the deletion finds nothing with the id
  and ends with 13. The output then reads `deleted queue photobook, 780
  MB and rejected its 2 waiting sessions`. A session that cannot be
  rejected stops it before anything is deleted: `error: cannot reject
  session <id> of queue <name>: <reason>; nothing was deleted`, with `;
  its rejected result is in the outbox` before `; nothing` where it was
  written. The sessions rejected before it are named as hiding names
  them and have their files recorded as hiding records them. A session
  whose result was in the outbox already is named `asqr: <id> was
  answered already; its result went with the queue`, and one that waited
  next to an unread result of an earlier session `asqr: <id> waited next
  to an unread result of an earlier session; both went with the queue`.
- A queue an asqr watches is refused with the error of `asqr queues
  hide`; a queue a command holds is busy: `error: cannot delete queue
  <name>: it is busy (<holder>); try again in a moment`.
- The default queue is deleted like any other and made again on its next
  use. A name that is no queue name is a usage error with the message of
  `--queue`. A queue without a directory is `error: no queue <name>
  under <root>`, and a queue directory that is a symbolic link is
  `error: queue <name> is a symbolic link; asqr deletes only queue
  directories`, by the same look as hiding takes. A link inside the
  queue is deleted, not what it leads to.
- `--empty` and a name together are a usage error; so are `--force` with
  `--empty` and `--json` or `--hidden` with `delete`. A name that starts
  with `-` follows `--`, as in `asqr queues delete --yes -- -x`, and asqr
  prints it so.

The deletion takes the queue lock, trying as long as a start does
(section 5.6), and writes `pid <pid> on <host>, running asqr queues
delete` into the lock file. With `--yes` it counts what the queue holds
under that lock alone. Then it takes the drafts lock, trying as long,
and holds both from its look at the inbox until the queue has left its
path: it renames the queue's directory to
`queues/.deleting-<name>-<ULID>`, a name no list shows, lets go of both
locks, and deletes that directory with everything in it. A rename that
fails is `error: cannot delete queue <name>: <reason>; nothing was
deleted`, and after `--force` rejected sessions `error: cannot delete
queue <name>: <reason>; its waiting sessions are rejected, queue <name>
stays`, with the sessions named and their files recorded as for a
session that cannot be rejected. A file in the renamed directory that
cannot be deleted stops there: `error: queue <name> is gone, but <path>
is left: <reason>; delete it by hand`, with `; its waiting sessions are
rejected` before `; delete` after `--force`. The dry run takes both
locks too and counts under them. A drafts lock that stays taken is
`error: cannot delete queue <name>: the queue is busy`. An `ask` on the
queue at that moment comes either before the look, and the queue is
refused or listed, or after the rename, and makes the queue again,
empty. A start tries the queue lock for 200 ms and is refused with the
holder's text, as for `asqr history compact`, for as long as the survey,
the rejections and the pause take. An `ask` waits about 2 seconds for
the drafts lock; where rejecting the waiting sessions and the pause
after it take longer, it fails with `error: ... the queue is busy` (exit
code 1) and asks nothing.

A deletion that was interrupted, by `ctrl-c` or a crash, leaves its
`.deleting-` directory. Both forms of `asqr queues delete` look for such
directories first: with `--yes` they delete the ones whose ULID is more
than an hour old, without locks, and name one they cannot delete on
stderr as `asqr: cannot remove <path>, left over from an interrupted
deletion: <reason>`, which does not change the exit code; the dry run
lists each as `left over from an interrupted deletion: <path>, <size>`, a
younger one with ` (still being deleted?)`. A `queues/` that cannot be
read for this is a `warning:` line on stderr.

The queue switcher and the start picker take a queue out of the lists
on `backspace` after a question (section 7.6), as `asqr queues hide`
without `--force` does, and delete a queue that holds nothing instead
(above); they never hide or delete a queue in which sessions wait.

A tmux session's pin of a hidden queue stays (section 7.1); the next
`ask` or start there writes `active`.

asqr 0.16.0 and earlier know no `active`. Their `ask`, start and switch do
not write it, they list every queue, and their `prune` counts `active` as
a file, so it keeps an empty queue that carries one. Nothing writes
`active` into a queue made before it existed until the queue's next use;
until then such a queue is listed while a session waits in it or an asqr
watches it, and the default queue always.

## 6. The command line

### 6.1 Commands

| Command | What it does |
|---|---|
| `asqr` / `asqr watch [--no-notify] [--no-bell] [--no-title] [--layout auto\|beside\|below]` | the TUI (section 7) |
| `asqr new` | prints a session skeleton without an id, which `asqr ask` assigns |
| `asqr ask <file> [--wait] [--timeout <secs>] [--force] [--replaces <id>]` | validates, assigns a ULID when the id is missing, makes the paths of context entries absolute, drops the file (section 5.5), with `--replaces` in place of a session it withdraws, prints the id |
| `asqr wait <id> [--timeout <secs>]` | waits for the result and prints it; blocks without `--timeout` |
| `asqr result <id>` | prints the result if it is there, like `wait --timeout 0` |
| `asqr withdraw <id> [--force]` | takes a waiting session back and prints its result, status `withdrawn` (section 5.10) |
| `asqr status [--json] [--limit <count> \| --all] [--since <age>]` | waiting sessions (with or without a draft answer), answered sessions (results in the outbox), and the lock holder |
| `asqr history [--json] [--all] [--limit <count>] [--since <age>]` | the finished sessions of the queue, newest first, each with the reference `asqr replay` takes (section 6.5) |
| `asqr history compact [--all]` | bundles sessions and results older than 30 days into month bundles (section 5.9) |
| `asqr history prune --older-than <age> [--yes]` | lists, and with `--yes` deletes, archive entries and bundles of months older than the age, with the kept files only they showed (section 5.9) |
| `asqr history delete <ref> [--yes]` | lists, and with `--yes` deletes, one finished session by its REF, with the kept files only it showed (section 5.9) |
| `asqr replay <ref> [--json] [--extract <dir>]` | opens a finished session read-only in the terminal UI, or with `--json` or `--extract` prints or writes it as data (section 6.5, 7.11) |
| `asqr queues [--json] [--hidden]` | the named queues in use, or with `--hidden` the others, the sessions waiting in each and its results, and the asqr watching it (section 6.5) |
| `asqr queues hide <name> [--force]` | takes a named queue out of the lists for new work, keeping its finished sessions; `--force` rejects the sessions waiting in it first (section 5.11) |
| `asqr queues delete <name> [--force] [--yes]` | lists, and with `--yes` deletes, a named queue with all its history; `--force` rejects the sessions waiting in it first (section 5.11) |
| `asqr queues delete --empty [--yes]` | lists, and with `--yes` deletes, every named queue that no asqr watches and that holds nothing (section 5.11) |
| `asqr paths [--json]` | section 5.2 |
| `asqr validate <file>`, `asqr schema [--result]` | sections 3.4 and 3.5 |
| `asqr skill [<part> \| --install <dir>]` | prints the skill's core or one of its parts, or writes the skill to `<dir>/asqr/` (section 9) |

`asqr --version` and `asqr -V` print the version, `asqr -h` and `asqr
--help` print the usage, and `asqr help` prints it as a command.

### 6.2 Flags and environment

Every command takes `--queue` or `--dir` (section 5.2). `--no-notify`,
`--no-bell`, `--no-title` and `--layout` may also stand before `watch` or
alone (`asqr --no-bell`); next to any other command they are a usage
error. `--no-notify` and `--no-bell` switch off the desktop notification
and the bell, and `--no-title` leaves the terminal title alone (section
7.9).

`--layout` places the context pane (section 7.4). Without it,
`ASQR_LAYOUT` sets the layout, without either the `context` setting of
the settings file does (section 5.2), and without that it is `auto`. A
`--layout` after `watch` wins over one before it. An empty
`ASQR_LAYOUT` counts as unset. Any other value than `auto`, `beside` or
`below` is a usage error when asqr watches the queue; the other
commands ignore the variable. The settings `diff_layout` and
`max_question_width` have no flag and no variable.

`ASQR_KEEP_FILES` sets the `keep_files` setting (section 5.2) to
`compact`, `exact` or `off`, and wins over the settings file. An empty
`ASQR_KEEP_FILES` counts as unset. Any other value is a usage error when
asqr watches the queue, printed as `error: ASQR_KEEP_FILES must be
compact, exact or off, not "<value>"`; the other commands ignore the
variable.

`NO_COLOR` (<https://no-color.org>) set to any value but the empty one
makes the TUI draw without colours (section 7.3), a value that is not
UTF-8 included. An empty `NO_COLOR` counts as unset.

The TUI shows the home folder, `HOME`, as `~` at the start of the paths
it shows of context entries it cannot show (section 8.3), a value that
is not UTF-8 included. An empty `HOME`, or `/`, counts as unset, and
paths then show whole.

Every variable asqr reads:

- `ASQR_QUEUE`, `ASQR_DIR` and `ASQR_LOG` (section 5.2), and
  `ASQR_LAYOUT` and `ASQR_KEEP_FILES` (above). The tmux session variable `ASQR_SESSION_QUEUE`
  is read through tmux (section 5.2).
- `NO_COLOR` and `HOME` (above).
- `TMUX` and `TMUX_PANE` (sections 5.2 and 8.9), `TERM` (sections 7.9
  and 8.9) and `TERM_PROGRAM` (section 8.9). To recognise the terminal
  (sections 7.5 and 8.9) asqr also reads `TERM_PROGRAM_VERSION`,
  `LC_TERMINAL`, `LC_TERMINAL_VERSION`, `VTE_VERSION`,
  `KONSOLE_VERSION`, `TERMINAL_NAME`, `KITTY_WINDOW_ID`,
  `ALACRITTY_WINDOW_ID`, `ZELLIJ` and `WT_SESSION`.
- `VISUAL` and `EDITOR` for the editor of `ctrl-g` (section 7.7).
- `TMPDIR`, the temp directory where that variable names it (section
  7.7).
- `XDG_DATA_HOME`, `XDG_CACHE_HOME` and `XDG_CONFIG_HOME`, which place
  the data, cache and config directories on Linux (section 5.2).
- `GEMINI_CLI_HOME`, `CLAUDE_CONFIG_DIR`, `COPILOT_HOME` and
  `CODEX_HOME`, which move the global skills directories (section 9).

Debug builds read four more. `ASQR_TEST_KEEP_GATE` names a file: the
worker that keeps files holds each job until that file exists, for at most
a minute, so a test can quit while a job runs. `ASQR_TEST_PANIC_ON_LOAD` and
`ASQR_TEST_PANIC_ON_OPEN` are what the tests of the TUI use to make
loading or opening an entry panic. `ASQR_TEST_TMUX_TIMEOUT_MS` is the
number of milliseconds tmux gets to answer in place of the 500 of
section 5.2, up to ten minutes; a value that is not a positive number
of milliseconds counts as unset. The tests set it so that their stand-in
`tmux`, a script, is not given up on while the machine is busy.

### 6.3 `ask`

- `--timeout` needs `--wait`.
- With `--wait`, the id goes to stderr and stdout carries only the
  result JSON, so the output can be piped into `jq`.
- Without a watching asqr, `ask` warns (section 5.5), and `--timeout`
  bounds the wait.
- With `--replaces <id>` (section 5.5), `--wait` waits for the new
  session.
- Without `--wait`, `ask` reminds the agent on stderr to wait for the
  result (section 6.7).

### 6.4 `wait` and `result`

`wait` and `result` print the result file as it is, and exit by its
status. `wait` checks the queue every 200 ms. When the timeout passes
first, it prints "asqr: no result for <id> yet (timeout); the person has
not answered yet, so wait again with `<asqr> wait <id> --timeout
<secs>`" on stderr and exits with 12 (`<asqr>` as in section 6.7).
`<secs>` repeats the caller's timeout, which fit its command limit; a
timeout of 0 gives 540, followed by ", or a lower timeout if your
command limit is shorter". `ask --wait` prints the same, since a new
`ask` would replace the session or be refused. While the session waits,
`result` exits with 12 at once and prints "asqr: no result for <id> yet;
the person has not answered yet, so wait for it with `<asqr> wait <id>
--timeout 540`, or a lower timeout if your command limit is shorter".
When the queue has no trace of the id, `wait` and `result` look for it
in the other named queues as `withdraw` does (section 5.10). In one of
them, they go on there and say so first: "warning: session <id> is in
queue <found>, not in <queue>; using queue <found>", and their later
advice names `asqr --queue <found>`. In several, they fail as
`withdraw` does. Both end with 13 when no queue has the id
("no session "<id>" in queue <queue> or any other named queue; …",
the message of section 5.10), which includes a session taken out of
the inbox without a result, or when only its archive entry is left,
since its result was removed and none will come ("the result of <id>
is gone"). The archive includes the month bundles (section 5.1). A
result that left the outbox is printed from its bundle as it was
written. The newest bundled result of an id answers, unless a session of
that id was archived after the result was bundled: that session has no
result, so the answer is gone. A session that was archived unanswered
next to an unread result (section 5.10) was archived before the result
was bundled, so `result` still prints that result. A result moved aside
by `ask --force` answers nothing.
So while an asqr watches the queue, the asker never waits for a result
that will not come. A withdrawn result ends both with 14.

`withdraw` prints the result it wrote, with the bytes the outbox holds,
as `wait` and `result` print a result, and exits with 0; for a session
withdrawn before it prints that result, the file's bytes with any field
this asqr does not know, and exits with 0 too. Its
refusals exit with 1, and an id that only the archive or nothing in the
queue knows with 13, with the messages of section 5.10.

### 6.5 `status`, `queues`, `history` and `replay`

`status --json` prints an object with `queue`, `watched_by` (the lock
holder, or `null`), `waiting` (a list of `{id, draft_has_answers}`),
`answered` (a list of `{id, status}`, with `status` `null` for a result
that cannot be read; a withdrawn session is listed here with `status`
`withdrawn`) and `answered_total`. The text form shows the same,
with "watched by: nobody" when no asqr watches. A waiting session whose
draft has answers reads `(draft with answers)` after its id, and an
answered row whose result cannot be read shows `unreadable` where the
JSON has `null`.

Results stay in the outbox or, once they left it, in the month bundles
(section 5.1) until they are pruned, so `status` lists only part of
them:

- `answered` is ordered by the time each session was finished, the
  newest first. That time is `submitted_at`; a result without a readable
  `submitted_at` goes by its file's modification time. Results finished
  at the same time are ordered by id.
- `--since <age>` keeps the results finished within that age. The age
  is a whole number with one unit, `s`, `m`, `h`, `d` or `w`, such as `2h`.
- `--limit <count>` lists at most that many, 10 when it is not given.
  `--all` lists every result and cannot be combined with `--limit`.
- `answered_total` counts the results `--since` keeps, before the limit
  cuts the list. The text form writes "answered (10 of 57):" when the
  list is cut and "answered (3):" when it is not.
- `waiting` always lists every waiting session.

`asqr queues` lists the named queues in use under the root (sections
5.2 and 5.11), sorted by name, the default queue also before its first
use: the sessions waiting in its inbox, the results in its outbox and in its
month bundles and the asqr watching it, with the tmux session of that asqr where its lock names a
pane (section 5.6) and tmux still knows it. A queue whose files cannot
be read counts as empty and unwatched; the rows of the TUI's switcher
and picker count the outbox alone; a root whose queues cannot be
listed is a failure. On a platform without a data directory, `queues`,
`queues delete`, `history --all` and `history compact --all` fail with exit code 1 and `error: no
platform data directory found, so there are no named queues`, and the
search of `replay` for a reference with `error: no platform data
directory found, so there are no queues to search`. `--queue` and
`--dir` change nothing here. The text form:

```
QUEUE       WAITING  ANSWERED  WATCHED BY
asqr-todos        1        14  pid 48926 on imperius.local, tmux session asqr
default           0       516  nobody
```

`--json` prints an array of objects with `queue`, `waiting_total`,
`answered_total`, `watched_by` (the first line of the lock, or `null`)
and `tmux_session` (or `null`).

`--hidden` lists the named queues that are not in use instead, the ones
`asqr queues hide` hid and those not used since `active` came to be
(section 5.11), in the same forms. `asqr queues hide` and `asqr queues
delete` are in section 5.11.

`asqr history` lists the finished sessions of the queue: the loose
files `archive/<id>.<ulid>.json` and the `sessions/` entries of the month
bundles (section 5.1), newest first by the ULID in the name. A session
that is both loose and bundled, because a compaction was interrupted
between the two steps, is listed once. Files named `invalid.<ulid>.json`
and the results moved aside by `ask --force` are no sessions and are not
listed. The text form:

```
queue: default
finished (10 of 52):
REF       WHEN          STATUS      FILES        TITLE
H3WQ8N5X  30 Oct 09:14  sent        -            Release 0.2.0
D0M6Z4TB  29 Oct 11:20  withdrawn*  1 of 2 gone  Migration plan: drop legacy tables

* withdrawn by the asker; the answers you had entered are kept as a draft

Open one with: asqr replay <REF>
```

- REF is the last 8 characters of the archive ULID, the random part, so
  two sessions finished in the same second differ. Ids repeat and the
  ULID does not, which is why the reference and not the id names an
  entry.
- WHEN is the time the result was finished, in the local time zone; a
  session without a result shows the time it was archived.
- STATUS is `sent` (a `submitted` result), `rejected` (`cancelled`),
  `error`, `withdrawn` or `no result`. `withdrawn*` is a withdrawn
  session whose result carries an unsent `draft`.
- FILES counts the files the archived session recorded (section 5.1):
  `3 kept`, `1 of 2 gone` (missing or unreadable when it was finished),
  `2 not kept`, `1 of 3 not kept` where some files were kept and some
  not, and `-` for a session that shows none or records none. A gone
  file takes precedence over a file not kept.
- TITLE is the session's `title`, its id without one. Each control
  character in it, an escape or a newline included, is printed as U+FFFD
  so that an agent's title cannot move the cursor or change the terminal.
  It is cut to the terminal width when stdout is a terminal. The titles
  that `replay` lists for an ambiguous reference are printed the same way.
  `--json` carries the title as it is, in JSON escapes.
- A session is paired with its result by hash: a result answers a session
  when its `session_sha256` equals `archived.session_sha256` or the hash
  of the file's own bytes. Among several results that match, a session
  takes the latest one finished at or before it was archived, each result
  answers one session, the oldest session chooses first. The results are
  those in the outbox, those moved aside by `ask --force` and those of
  the bundles, so a result in another month than its session is found.
- `--limit <count>` lists at most that many sessions per queue, 10 when it
  is not given (all of them for `--all` with `--queue` or `--dir`), and
  must be at least 1. `--since <age>` keeps the sessions
  archived within that age, in the units of `status --since`. The header
  reads `finished (10 of 52):` when the limit cut the list, `finished
  (4 in 3d):` with `--since` and `finished (3):` otherwise; both
  together read `finished (10 of 52 in 3d):`. The age is shown in the
  largest unit that holds it exactly, so `--since 24h` reads `1d` and
  `--since 7d` reads `1w`.
- `--all` without `--queue` and `--dir` lists every queue under the root
  (section 5.2), the queue in use first and the others by name, one block
  each; `--limit` and `--since` apply per queue. A queue chosen by
  `ASQR_QUEUE`, `ASQR_DIR` or the tmux session counts as the queue in use
  here, since a variable stays set for every command while a flag is
  typed together with `--all`. With `--queue` or `--dir` on the command
  line, `--all` keeps to that queue and lists every finished session of
  it, unless `--limit` is given too. A queue given by `--dir` is
  listed first and the hint to open an entry names it with `--dir`.
- `--json` prints an array of objects, one per queue (one without
  `--all` or next to a queue flag), each with `queue`, `total` (the sessions `--since` keeps,
  before the limit cuts the list) and `entries`, a list of `ref`,
  `id`, `finished_at` (UTC, whole seconds), `status` (`sent`,
  `rejected`, `error`, `withdrawn` or `none`), `files` (`kept`, `gone`
  and `not_kept` counts), `title` (or `null`) and `draft`.
- A bundle that cannot be read is a `warning:` line on stderr naming it;
  the other sessions are listed and the exit code stays 0, as it does for
  `status`.
- `asqr history compact`, `asqr history prune` and `asqr history delete`
  clean up the finished sessions (section 5.9). `--json`, `--all`,
  `--limit` and `--since` shape the listing alone; before one of them
  they are a usage error.

`asqr replay <ref>` opens one finished session in the screen of section
7.11. `<ref>` is the REF `history` prints: the last 8 characters of the
entry's archive ULID, of which 6 or more are accepted, in any case.

- The reference is searched in the default queue and every named queue
  under the root (section 5.2), and in the queue `--dir` names, which is
  searched only when it is named. The search reads file and bundle entry
  names, not their content.
- A reference of fewer than 6 or more than 8 characters, or with a letter
  no ULID holds (`I`, `L`, `O`, `U`), is a usage error (exit code 2). A
  reference that ends no session, or whose bundle cannot be read, ends
  with exit code 1 and names the bundle where one could not be read. A
  reference that ends exactly one session while a bundle cannot be read
  opens it, after a `warning: <error>; its sessions could not be searched
  for this REF` line on stderr for each such bundle. A
  reference that ends several sessions ends with exit code 1 and lists
  them, each with its REF, queue, the time it was archived and its title,
  newest first, so a longer reference can name one. The errors read
  `error: "<ref>" is too short; give at least 6 characters of the REF`,
  `error: "<ref>" is too long; a REF has at most 8 characters`, `error:
  "<ref>" is no REF: no REF holds the letter <x>`, `error: no finished
  session ends in "<ref>" in any queue under the data directory; a
  queue given with --dir is only searched when named` and `error:
  "<ref>" ends <n> finished sessions; give more of the REF:`, the last
  followed by the list.
- A session file that does not parse or validate, and a bundle that
  cannot be read, end the replay with `error: ` naming the file or bundle
  and exit code 1. Without a terminal, the terminal UI of `replay` fails as
  `asqr` does; `--json` and `--extract` need none.
- The replay takes no lock and writes nothing into the queue, so it runs
  beside the asqr that watches the queue. It rings no bell, sends no
  notification and has no key that answers a session waiting in the
  queue; it counts those sessions in the title bar and says in the status
  line where to answer them. A session that the watching asqr archives
  while they are counted is not counted and no error. The terminal title
  is `asqr replay <REF>` and no progress is reported.
- It ends with exit code 0 when the person quits, never with 10 to 14.
- `--json` prints the session, its result and the files it showed as one
  JSON object on a line of its own, and `--extract <dir>` writes them
  into a directory. Both start no terminal UI, combine, and resolve and
  refuse the reference as above, with the same messages and exit codes.
  Neither creates the directory for the files `o` opens or writes into the
  queue. They end with exit code 0, 1 or 2 only. On exit code 1 or 2
  stdout is empty and the reason is on stderr, with `--json` too. The
  `warning:` lines for a bundle that could not be read go to stderr, once
  for each bundle, and cover the bundles that hold the session's result
  too. `--extract ""` is a usage error.
  - `ref`, `id`, `finished_at`, `status` and `draft` are the values
    `history --json` gives the entry. `queue` is the name of the queue
    the session was found in, for a queue given by `--dir` the absolute
    path of its directory.
  - `session` is the archived session as stored, with the fields this
    asqr does not know. The `path` of every file it shows is the path the
    asker wrote; the names asqr kept the files under do not appear.
  - `result` is the result that answers the session, as asqr reads it:
    fields asqr does not know and options without a value are left out.
    A withdrawn result carries its `draft`. Without a result it is `null`
    and `status` is `none`.
  - `files` has one object for each distinct pair of original path and
    SHA-256, sorted by that pair, with `original_path`, `state`, `sha256`,
    `size`, `modified`, `kept_size`, `reason`, `problem` and `extracted`.
    `state` is `kept`, `gone` (missing or unreadable when the session was
    finished, `reason` carries the recorded text), `not_kept` or
    `not_recorded` (a path the archive has no record of). `problem` says
    why the copy of a kept file cannot be handed out: it is missing from
    the archive or damaged. `extracted` is the path of the kept copy
    relative to `extracted_to`, only with `--extract` and a good copy;
    when the same original path and SHA-256 are shown at two places with
    two different kept copies it names the first. The values a state does
    not have are `null`.
  - `extracted_to` is the absolute directory given to `--extract`,
    without a trailing separator and with the links above it as they are
    named, else `null`. No file's bytes are printed.
- `--extract <dir>` writes `session.json`, the archived session as
  stored with its kept `path`s as `files/<sha256>.<extension>`, which
  resolve below `<dir>` for a good copy only;
  `result.json`, the result as `--json` gives it, absent without a
  result; and `files/<sha256>.<extension>`, each good kept copy once. The
  names come from content only, and the original paths are in
  `session.json` and in the `files` of `--json`.
  - The session is loaded and validated and the copies are read and
    checked before anything is written, so a session that cannot be shown
    leaves an absent `<dir>` absent and an empty one empty.
  - `<dir>` must be absent or empty, hidden files counting. A symbolic
    link at `<dir>` (also with a trailing separator), a path that is not a
    directory, the current directory or one of its parents (the rename
    would leave the shell in a directory that is gone), and a `<dir>` inside
    the data directory, the selected queue's directory or the directory
    of the queue the session was found in (judged by where the path really
    lies) are refused with `error: ` and exit code 1. There is no
    `--force`.
  - The files are written into a staging directory next to `<dir>` (mode
    0700, files 0600) that is renamed onto `<dir>` at the end. A write
    error removes the staging directory and the parents the command
    created, and ends with exit code 1. A command that is killed leaves
    its staging directory `.<name>.asqr-<ulid>` next to `<dir>`.
  - Without `--json`, stdout lists `extracted to <dir>`, `session.json`,
    `result.json` or `no result`, the number of files in `files/`, and
    for each shown file without a good copy a line `<original path>:
    <state or problem>`, control characters in the path printed as U+FFFD.
    Such files leave the exit code at 0. With `--json`, stdout is the
    object only.

### 6.6 Exit codes

The same for every command. `history` ends with 0, 1 or 2 only: how a
session ended shows in its row and never as 10 to 14.

| Code | Meaning |
|---|---|
| 0 | success: the result is `submitted`, or the file was dropped (`ask` without `--wait`), or `withdraw` withdrew the session, or the command did its job |
| 1 | failure of asqr itself (I/O, a refused `ask`, `withdraw`, `queues hide` or `queues delete`, a held lock, no terminal) |
| 2 | usage error |
| 10 | the result is `cancelled` |
| 11 | the result is `error`, or a file fails validation |
| 12 | timeout: no result yet |
| 13 | no result will come: nothing in the queue has the id, or the session left without one; for `ask --replaces`, the old id is such an id, and nothing was dropped |
| 14 | the result is `withdrawn`: the asker took the session back |

### 6.7 Hints

Where agents tend to go wrong, asqr adds advice for the next step on
stderr. A line of advice of its own starts with `hint: `. A hint prints
every time its situation occurs, and nothing turns hints off. stdout is
unchanged; a caller that merges stderr into stdout (`2>&1`) receives
the hints too, also after a successful `ask`. A hint that cannot be
written, as into a closed pipe, is dropped, and the command ends as it
would without it.

A command in advice starts with `<asqr>`: `asqr` when neither a flag
nor `ASQR_QUEUE` or `ASQR_DIR` chose the queue, otherwise `asqr --queue
<name>` (`--queue=<name>` for a name that starts with `-`), or `asqr
--dir <path>` with the directory made absolute. A queue a variable
chose is named by the flag, since the agent's next shell, or the
person's terminal, may not have the variable. A queue from the tmux
session (section 5.2) is reached by plain `asqr` from the same pane;
the default queue taken because tmux did not answer is named `asqr
--queue default`, since plain `asqr` reaches the session's queue once
tmux answers again. A path in a command
stands as it is when it holds only ASCII letters and digits, `_`, `.`,
`/` and `-`, and otherwise in single quotes, each `'` written as
`'\''`. A relative path that starts with `-` gets `./` in front, and a
path that is not UTF-8 or holds a control character shows as `<file>`
or `<dir>`. A directory below the home directory in the hint about an
older installed skill (section 9) starts with `~/` outside any quotes, so
a shell expands it. A session file's path is the one given to `ask`, since the
agent runs the command where it ran `ask`. An id that starts with `-`
has to stand last, after `--`, with the options before it (`asqr wait
--timeout 540 -- -v2`), or as `--replaces=<id>`; hints print ids as
they are. A wait that advice names on its own uses `--timeout 540`, the
timeout of the skill's example (section 9).

A result's JSON ends without a newline. When a hint follows a printed
result, stderr gets an empty line first, so the hint starts a line of
its own where the two streams are shown together.

Order: after a drop, the notice that it replaced the waiting session
(section 5.5) comes right after the drop, then the warning about who
watches (section 5.5), then the line for a variable beside the session's pin, then the
line for a withdrawn `draft`, then the one for warnings or the reminder
to wait. Under `--wait`, the first
comes before the id, and the one for warnings only when the wait ends
with 12, before the timeout line of section 6.4. After a printed result,
the line for a rejection, an error or a `draft` comes first, then the
one for notes. The hint about an older installed skill is the first line
`ask` and `validate` print, before every line above and, under `--wait`,
before the id.

- `ask` inside tmux whose queue `ASQR_QUEUE` or `ASQR_DIR` chose, while
  the tmux session pins another queue (section 7.1): the variable
  exists in the agent's environment only, so the agent passes the line
  on. With an asqr watching the pinned queue, and without one:

      hint: ASQR_QUEUE chose queue work, but the asqr of this tmux session watches asqr-todos; tell the person, who decides where you ask
      hint: ASQR_QUEUE chose queue work, but this tmux session's queue is asqr-todos; tell the person, who decides where you ask

  For `ASQR_DIR` the line names the variable and the absolute
  directory. A tmux that does not answer gives no line.

- `ask --replaces <old>` after the person had started on `<old>`, with
  the draft carried over into the new session `<id>` (section 5.5), the
  result of `<old>` holding a `draft`:

      hint: the person had started on <old>; asqr carried what fits over into <id> as their draft; the `draft` of its result still holds their answers and notes: `<asqr> result <old>`; <id> counts as started now, so asking it again under the same id is refused, and replacing it takes `--replaces <id>` with `--force`

  Where the result holds no `draft` (the person only cleared questions),
  the line reads "asqr carried what they changed over into <id> as their
  draft; <id> counts as started now, ..." with the same ending. Where
  nothing was carried and the result holds a `draft`:

      hint: the person had started on <old>; asqr carried nothing of it over into <id>; what they entered is in the `draft` of its result: `<asqr> result <old>`

- `ask` without `--wait`, after it dropped the session, as the last
  line, when the session file drew no warning (section 3.4; the warning
  that nobody watches does not count):

      hint: the person can answer any item with a note; wait for the result and read all of it: `<asqr> wait <id> --timeout 540`, or a lower timeout if your command limit is shorter

- `ask` dropped the session after <n> warnings about the session file,
  in place of the line above; "1 warning above; if it matters to the
  person" for one. For a file without `id`:

      hint: <n> warnings above; if one matters to the person, fix the file and replace this session: `<asqr> ask <file> --replaces <id>`; otherwise wait for its result: `<asqr> wait <id> --timeout 540`

  For a file with `id`:

      hint: <n> warnings above; if one matters to the person, fix the file, keep its `id`, and ask again: `<asqr> ask <file>`, which replaces this session while the person has not started on it; otherwise wait for its result: `<asqr> wait <id> --timeout 540`

  Under `--wait`, only when the wait ends with 12, before the timeout
  line of section 6.4, since a finished session can no longer be
  replaced; without and with `id`:

      hint: <n> warnings above; the session still waits; if one matters to the person, fix the file and replace it: `<asqr> ask <file> --replaces <id>`
      hint: <n> warnings above; the session still waits; if one matters to the person, fix the file, keep its `id`, and ask again: `<asqr> ask <file>`, which replaces it

- A printed result, from `wait`, `result`, `ask --wait` or `withdraw`,
  after the JSON. A rejected result (exit 10) with a `reason`, and one
  without:

      hint: the person rejected the session; read `reason` for why, and treat the answers in it as never submitted, not as decisions
      hint: the person rejected the session without a reason; treat the answers in it as never submitted, not as decisions

  An error result (exit 11):

      hint: the asqr watching the queue refused the session file; `error` says why; fix the file and ask again, or, if `error` names a kind or type that `asqr skill` describes, that asqr is older than this one: tell the person, and ask again once they updated or restarted it

  A withdrawn result with a `draft`:

      hint: `draft` holds what the person entered and never sent; these are not decisions, so ignore them; `ask --replaces` carries what fits over into a replacement session by itself (`asqr skill withdrawing` says how)

  After the line above, a submitted or rejected result with a note that
  is not blank, on the session or on any question. The question ids
  come in session order, the first five and "and <n> more" past five;
  one note reads "a note … read it", and a rejected result, whose
  answers were never submitted, ends "before you go on" in place of
  "before you act on the answers":

      hint: the person wrote notes on the session and on `go`, `highlight`; read them before you act on the answers

- `ask` and `validate`, first of all their lines, when an installed copy
  of the skill is older than this asqr (section 9). For one copy
  installed by asqr 0.14.0 under `.claude/skills` of the current
  directory, and for one without an `asqr-version`, where `<version>`
  stands for the running asqr's version:

      hint: the asqr skill in .claude/skills/asqr is from asqr 0.14.0, this asqr is <version>; read the current one with `asqr skill`, and ask the person whether to update the copy with `asqr skill --install .claude/skills`
      hint: the asqr skill in .claude/skills/asqr is from an older asqr, this asqr is <version>; read the current one with `asqr skill`, and ask the person whether to update the copy with `asqr skill --install .claude/skills`

  For several copies, each named with "(from asqr <v>)" or "(from an
  older asqr)", the last two joined by "and" and the others by commas:

      hint: the asqr skill copies in .claude/skills/asqr (from asqr 0.14.0) and ~/.agents/skills/asqr (from an older asqr) are older than this asqr, <version>; read the current skill with `asqr skill`, and ask the person whether to update them with `asqr skill --install .claude/skills` and `asqr skill --install ~/.agents/skills`

## 7. The TUI

### 7.1 Starting and quitting

`asqr` (or `asqr watch`) starts on the queue chosen by section 5.2. It
needs a terminal on stdin and stdout; otherwise it prints "error: asqr
needs a terminal; run it in a terminal of its own" and exits with 1. It
takes the queue lock (section 5.6), creates the queue's directories and
compacts the queue (section 5.9) before it looks for the terminal, so a
start without one has done all three.

Outside tmux, with no queue chosen by a flag or a variable, and with a
queue in use (section 5.11) besides `default` under the data directory
that no other asqr watches, asqr shows the start picker (ADR 86), after the first-start
screen where that shows, before it takes a lock. It is the queue switcher's frame of section 7.6 under a title
line that reads `asqr`, without `◀ this asqr`, with the key bar of the
switcher's queue rows, `enter  watch` and `q  quit` in place of `enter
switch` and `esc/q  close`, and asqr's version at its right end. The
cursor starts on `default` where no other asqr watches it, else on the
first queue it may watch, else on the new-queue row. The footer follows
the cursor as outside tmux in the switcher. `enter` takes the queue
under the cursor, or the one named on the new-queue row, as a switch
takes it (compacting that queue), and asqr runs on it; a queue another asqr took meanwhile, or
one that cannot be watched or read, leaves the picker open with the
switch's notice in its status line (section 7.9). `q` and `ctrl-c` quit,
and so do SIGTERM, SIGINT and SIGHUP; on the new-queue row `q` types,
and `esc` stops typing there and does nothing elsewhere. While the
new-queue row has the keys, the key bar is the switcher's typing bar,
`enter  create   esc  stop typing`, with the version at its right end.
`backspace` deletes the queue under the cursor where it holds nothing,
or hides it, as in the switcher (section 7.6), with the same questions,
keys and notices; the key bar reads `↑/↓  move   enter  watch
backspace  hide   q  quit`, with `delete` for a queue that holds
nothing. The picker stays open on the queues left, the cursor
where the switcher puts it.

The first time `asqr` or `asqr watch` starts with no settings file (section
5.2), it shows the first-start screen (ADR 106), with the terminal set up
and before the start picker and before the first read of the inbox. A
settings file that is there never triggers it, whatever it holds. Neither
does a set `ASQR_KEEP_FILES`, which decides `keep_files` already: then
nothing is asked and nothing is written. Neither does a platform without a
config directory (no home), `asqr replay`, which finishes no session and
keeps no files, nor any other command. Sessions that arrive while the
screen is up show after the answer, without an alert.

- The screen is the queue switcher's frame of section 7.6 under a title line
  that reads `asqr`, titled `First start`, 72 columns wide, or as wide as the
  footer needs up to the screen. The footer on the bottom edge reads `writes
  <path>`, the settings file's path with `~` for the home folder; a path that
  does not fit loses its start behind `…`.
- Inside, from the top: the lead `Before your first session, one setting
  needs your answer. Press , later to change it.`, a blank row, the question
  `Keep copies of the files a session showed you?` in bold, and the dim line
  `Files a session shows are often temporary. Replay can show them later only
  if a copy was kept.` Then the three values of `Keep files` (section 7.6) as
  rows, `(•)` before the one picked and `( )` before the others, each followed
  by its text from the footer table of section 7.6, dim, and `◀ default` at
  the right end of the row of `compact copies`, which is picked at the start.
  Then a blank row, the button `[ Save and start ]`, a blank row and the dim
  line `q quits without writing; the next start asks again.`
- The cursor starts on the picked value. The row under the cursor has the
  pointer and the focus fill, and the button, which has a fill of its own,
  has the pointer. A frame taller than the rows between the title line and
  the status line shows the rows that keep the cursor's row with its text in
  view, or the button down to the last line.
- `↑`/`↓` and `k`/`j` move, `enter` or `space` on a value picks it, and
  `enter` then moves the cursor to the button. `enter` on the button writes
  `keep_files` only, as the pane does (section 5.2), and asqr starts on the
  queue. `q` and `ctrl-c`, SIGTERM, SIGINT and SIGHUP quit and write nothing,
  so the next start asks again. Every other key does nothing, and a paste
  goes nowhere. The key bar reads `↑/↓  move   enter  pick   q  quit`, on the
  button `enter  save`, with asqr's version at its right end.
- After the save the status line shows `✔ saved keep files: <value>` as the
  pane does, unless another notice shows already. A save that fails shows the
  red notice the pane shows (section 7.9) and always shows; the chosen value
  holds for this run, no file is written, and the next start asks again.

Inside tmux, on a named queue, asqr pins its queue in its tmux session
once it runs: `tmux set-environment -t <pane> ASQR_SESSION_QUEUE
<queue>` (ADR 85), once the queue is read, or when the first-start
screen is quit. It does so on every start, also for a queue that
came from the session's name, and `asqr --queue default` pins the
default queue. A queue given by `--dir` or `ASQR_DIR` is not pinned,
and neither is the default queue taken because tmux did not answer. A
start that fails before the TUI runs, as without a terminal, leaves the
pin as it was. A pin tmux refuses leaves asqr as outside tmux, without
a word. The pin stays when asqr quits, so a restarted asqr and the
agents keep the queue; a restarted tmux server has no pins. Two asqr in
one tmux session on different queues: the later start holds the pin.

`q` quits with exit code 0 and gives the terminal back as it was, also
after a panic. On Unix, SIGTERM, SIGINT and SIGHUP quit as `q` does.
While the person's editor has the terminal (section 7.7), SIGINT, which
ctrl-c sends there, does not quit asqr, and SIGTERM and SIGHUP quit once
the editor has exited. SIGKILL ends asqr at once and leaves the terminal
as asqr had set it up. When asqr can no longer read the terminal's
input, it gives the terminal back, prints "error: reading the terminal's
input: <reason>" and exits with 1.

When asqr quits while it watches a named queue that holds nothing, as
`asqr queues delete --empty` counts it (section 5.11), it deletes the queue's directory. It
stops watching the inbox, takes the drafts lock without waiting while it
still holds the queue lock, looks at the queue again under both, removes
it as `asqr queues delete --empty` does and lets go of the queue lock last. A queue whose
drafts lock is taken, or where anything arrived, stays, and so does a
queue that was removed while asqr ran and made again, which another
asqr may watch by then. This holds for `q`, `ctrl-c`, SIGTERM, SIGINT
and SIGHUP and for the terminal's input ending, on the first-start
screen as in the run. It does not hold for a panic or SIGKILL, nor
where asqr fails to start, such as when it cannot set up the terminal
or read the queue. The default queue, also by a name that differs in
case where the filesystem ignores case, a queue given by `--dir` or
`ASQR_DIR` and a queue directory that is a symbolic link are never
deleted. A queue left through the queue switcher (section 7.6) stays
until an asqr quits while watching it, or `backspace` deletes it. The tmux
session's pin stays, and the next `ask` or start there makes the queue
again.

asqr asks the terminal for bracketed paste (section 7.7) and for focus
reports (section 8.8). It turns both off again when it quits or panics,
not when SIGKILL ends it. A terminal that refuses either runs asqr
without it. On quitting it also removes the progress it shows and
resets the terminal title (section 7.9), deletes the Kitty images it
sent (section 8.8) and restores the
pane's passthrough setting inside tmux (section 8.9).

### 7.2 The screen

A stack of rows over the full width, with the question kept to a
reading width and a context pane beside or below it when the question
has context (section 7.4, ADRs 30 and 31):

```
 asqr  Alt rework 3, batch 1                          default · 2 waiting
       from claude-code, torchsnap mascots · follows alt-rework-3-batch-00
       Pick the best line per mascot. More sends it back with new variations.

 ← ☒ 300  ☐ 301  ☐ 302  ☐ 303  ✔ Review
 ─━━━━━━━──────────────────────────────────────────────────
 holly-crown-green-robe-feast-ghost: Ghost of Christmas
 Present (A Christmas Carol)
 pick one, or type your own

 ❯ ( ) 1. Old     Snappy in holly -- the old line.
   ( ) 2. New 1   Snappy in holly -- the first new line.
   ( ) 3. New 2   Snappy in holly -- the second new line.
   ( ) 4. More    None of these; new variations next batch.
   (•) ✎ Own line: Snappy in holly -- my own line, which
                   wraps under its start.

 Notes: —

 [context pane below, or beside the question on a landscape terminal]
 [notices and messages]
 ↑/↓ move  enter pick  ←/→ question  n note  ? help  q quit
```

- The title bar has no fill: `asqr` is bold in the primary colour. With
  nothing waiting it reads `asqr · queue: <queue> · N sessions waiting`,
  the queue and the count dim, as beside a session. A queue given by
  `--dir` is named by its absolute path, with `~` for the home folder,
  here and wherever else the queue is named (section 7.5, 7.6, 7.9). A
  queue name too long for the line is cut from the left with `…`, at a
  `/` where possible, so the count stays visible.
- With a session shown, the session's title (or its id) follows `asqr`
  after two blanks, bold, in one line that ends where the reading width
  ends. The queue and `N waiting` stand dim at the right end. Where the
  whole title and the queue do not both fit, the queue goes, then the
  title is cut and ends in `…`. The count always shows.
- Under the title, from its first column: `from` and `follows` in one
  dim line, `from <from> · follows <follows>`, cut with `…`; then, for a
  session that continues another's draft, a dim line `continues your
  draft of "<title>"` (the id in place of the quoted title where the
  earlier session had none), cut with `…` (section 4.3); then the
  intro in the text colour, wrapped at the reading width, at most two
  lines; then a blank line before the tab bar. A cut intro ends in
  `… i: more`, and `i` shows the whole intro (section 7.6). While a
  field, a note or the context pane has the keys, where `i` would be
  typed or taken by the pane, it ends in `… esc, i: more`. The tab bar
  keeps the full width.
- `follows` shows the title of the session it names, in quotes, when
  asqr finds that session with a title: a waiting session, else the
  newest finished session of that id in the archive
  (`archive/<id>.<ulid>.json` or `sessions/<id>.<ulid>.json` in a month
  bundle, not a result and not an `invalid.*` entry), the id compared
  ignoring case. A session that names its own id
  finds only the archive. A waiting session without a title, and
  anything else, shows the value as written. asqr looks the title up
  when it loads or reloads the session.
- On a low terminal the header gives way while the tab's area would
  have fewer than 15 rows, the rows a context pane below the question
  needs: first the blank line, then intro lines down to one. The `from`
  and `follows` line and the `continues your draft` line stay.
- The tab bar lists every question by its `header` (or id) with `☒`
  once it is answered or its default would be sent and a dim `☐` while
  it is not, an info item with a
  dim `ℹ`, and `✔ Review` last. The current tab is bold in the primary colour, and the line under
  the bar is heavy (`━`) and in the primary colour under it, thin and dim
  elsewhere. When the tabs do not fit, the bar scrolls around the current
  one and shows `←`/`→` where more follow.
- Under the question text a hint says how to answer: "pick one", "pick
  between 2 and 3 items", "pick at least 2 items", "pick up to 3 items",
  "pick 2 items", "pick any" or "type your answer", and on an info item
  "nothing to answer". A `single` with
  `custom` adds ", or type your own"; a `multi` does not mention its own
  answer (ADR 8). A `multi` with `min` or `max` adds the count of picked
  options once one is picked, as in "pick up to 3 items · 4 picked": the
  count is green within `min` and `max` and yellow outside them, like the
  length counter (section 7.7), and nothing is refused (ADR 112).
- Options show `( )`/`(•)` in a `single` and `[ ]`/`[x]` in a `multi`,
  a chosen mark bold in the primary colour and the option's number dim.
  The label follows the number in bold and wraps under its own start; it
  is never cut across the width, and a word wider than its room
  continues behind a dim `↪` (section 7.10). In a pane so narrow that
  the number leaves the label less than 20 columns, the whole label goes
  on the lines below the option's row, from column 6, or from column 0
  in a pane narrower than 8 columns. Under the cursor, the focus fill
  covers the pointer, the mark, the number and the label's text on every
  line, not the blanks before the label's lines below the option's row.
  Option descriptions start after the widest label and wrap under
  themselves; where that leaves less than 30 columns, or a label takes
  more than one line, every description of the question goes below its
  label, from column 6. An option whose label and description do not fit
  the question's area scrolls through their lines with `↑`/`↓` (section
  7.4).
- An option with `default: true` shows `◀ default` bold in the primary
  colour at the right end of its first line, at least 2 columns after the
  text before it, whatever is picked (ADR 76). A label, or a description
  beside it, whose first line would come closer wraps that line 11
  columns earlier, and the lines below take the full width; a table that
  starts such a text is 11 columns narrower on all its rows (ADR 79).
  Where that leaves such a label less than 20
  columns beside its number, the whole label goes on the lines below and
  the marker stands alone on the option's row; a pane narrower than 19
  columns, or 20 from option 10 on, shows no marker. Descriptions stand
  beside the labels only while the default's keeps 30 columns beside the
  marker. Under the focus fill the marker takes the fill, and so do the
  blanks before it where no description stands beside.
- The own-answer row is the last row of a question with `custom`; its
  mark shows whether the typed text counts, and when it counts it is
  bold in the primary colour like a chosen option's mark (ADR 37). Own
  text left unpicked (section 4.2) shows an empty mark. A
  `text` question consists of its answer field only.
- An info item has one row, `next`, below the hint, with the pointer and
  under the focus fill like an option row; `enter` on it moves on (section
  7.6). As on every question, the row under the cursor stays in view, so
  a text taller than the question's area is cut at the top.
- The notes line sits under the options (section 7.7).
- The line above the key bar, the status line, shows notices (about the
  queue) and messages (about the last key) until the next key or paste,
  a notice over a message. Each has a kind that gives it its colour
  (section 7.9).
- While the status line has no notice and no message, it says how many
  sessions wait in named queues no asqr watches, this asqr's queue left
  out (ADR 86): `2 sessions wait in asqr-todos   w  queues`, `1 session
  waits in asqr-todos   w  queues`, or for several queues `5 sessions
  wait in 3 other queues   w  queues`. The number is bold, the words dim
  and `w` in the key style; it never takes a warning colour, rings or
  notifies, since several queues can be fine. Where `w` does not open
  the queue switcher (section 7.6), in a field, in the focused pane, in
  the full-screen view, under an overlay and over the empty queue, whose
  key bar names `w`, the line shows without `w  queues`. Nothing shows
  while no session waits elsewhere. A session counts, however old, until
  it is answered or withdrawn; outside tmux that includes the sessions
  of agents never told a queue, in `default`, while this asqr watches
  another queue. asqr looks at the queues when it starts, when the queue
  switcher closes and every 5 seconds; a queue that cannot be read
  counts as empty. The look every 5 seconds also scans the inbox while a
  withdrawal notice is held back and the drafts lock is free (section
  7.9). Where the line does not fit, a single queue's name is
  cut from its start down to 12 columns, then the queues read `other
  queues`, then the line reads `N wait elsewhere` (`1 waits elsewhere`
  for one session); `w  queues` stays.
- The key bar shows the keys that work where the cursor is; they change
  inside a field. Each key is bold in the primary colour and its
  description dim, without a fill. A key that only says why it does
  nothing where the cursor is, as `backspace` on some rows of the queue
  switcher (section 7.6), is dim like its description. Hints that do not
  fit its width are
  left out whole, never cut: first `ctrl-u/ctrl-d`, then `backspace`,
  then `n`, then `tab`, then `←`/`→`, then the others from the right.
  On the picked option's row of a `single` it names `backspace  clear`
  after `n  note`. `?` and `q` stay
  longest, as the help lists every key (ADR 31, ADR 58). The queue
  switcher and the start picker leave out their way out, `esc/q  close`
  or `q  quit`, first and `backspace` after it (section 7.6, ADR 114). On the empty
  queue its right end shows asqr's version in the space the hints leave
  (section 7.5, ADR 59).

### 7.3 Colours

- The colours (ADR 37) are the terminal's named colours, so its theme
  decides how they look: cyan as the primary colour, yellow for the
  focus, green, yellow and red for the length counter, green and red
  for the fills of changed diff lines, yellow,
  red and green for notices and messages by their kind, dim for
  secondary text.
- The row under the cursor, a field's head under it while the field
  does not have the keys, the current entry of the session list, the
  queue under the switcher's cursor and the
  focused context pane's name show the focus fill: yellow reversed, in
  one colour. On the question and the review it ends where a row's text
  ends: the blanks after the text, and those before a label's lines
  below the option's row, stay unfilled, except, where no description
  stands beside, the blanks before a default option's `◀ default`
  (section 7.2). An option's description takes no fill, and a field
  shows the fill on its head alone, not on the text typed after it. The
  session list fills its current entry across the list, and the pane's
  header rule the name and its blanks. One focus fill shows at a time. The focused
  context pane's rules and edge turn yellow (section 8.1). The submit
  button (section 7.8) and the changed lines of a diff (section 8.5) are
  the only other fills.
- The help, the whole intro, the session list, the queue switcher and
  the settings pane show in a frame with rounded corners in the primary colour, a bold title, a dim footer and
  a blank column inside each side; the help's keys are bold in the
  primary colour.
- Behind an overlay and behind the dialog of an invalid session, every
  row above the status line is dim, and the focus fill there goes, so
  the overlay's own fill is the one on the screen (ADR 84). The status
  line and the key bar keep their styles; an overlay that reaches the
  status line, as a long intro does, covers it. The cells of a Kitty
  image keep theirs, since a placeholder's colour names its image. The
  other fills of asqr's own, the submit button and a diff's changed
  lines, lose their reversal and show as dim text, in their colour where
  colours are on; the reversed cells of an `ansi` entry and the text
  cursor keep theirs (ADR 88).
- Code, Markdown and a diff's unchanged lines keep their highlighting
  colours, and an `ansi` entry
  the colours its text sets. Marks, pointers, text and the fills carry
  every meaning, so nothing depends on colour alone.
- Under `NO_COLOR` (section 6.2) the TUI draws without colours. Text,
  marks, pointers, bold, dim and reversed stay, so the screen says the
  same as with colours. The bar of a Markdown quote is dim instead of
  blue, and the bars of a Markdown callout are dim instead of in the
  colour of its kind, with its symbol and title bold in the text colour.
  Images keep their colours. An `ansi` entry shows without any
  colour, RGB colours included; its attributes stay. Talqi on the empty
  queue is the outline of asqr's emblem in the same glyphs, without any
  colour; cells between its lines keep the background (section 7.5).
  Behind an overlay Talqi is that outline as well.

### 7.4 Size and layout

- **Reading width:** the question and the review take at most the
  reading width and start at the left, with or without a context pane.
  The reading width is the `max_question_width` setting (section 5.2):
  100 columns, or 80, 120 or the whole width of the tab's area. It never
  decides between beside and below. The intro overlay and the dialog of
  an invalid session keep 100 columns of text whatever it says. The
  tab's area, W×H, is the area under the tab bar inside a margin of one
  column on each side.
- **Context pane:** a question that has context, or has an option with
  context, shares the tab's area with a context pane (section 8):
  - Beside: the question takes half of W after the blank separator
    column, at least 60 columns and at most the reading width, and the
    context pane takes the rest. Its body is two columns narrower than the pane, 38
    at the narrowest (section 8.1). Beside fits from W = 101, a terminal
    of 103 columns.
  - Below: the question keeps its width and takes the rows the tallest
    question with context in the session needs, at most half of H, and
    the context pane takes the rest over the whole of W. So the pane
    keeps its place while the person moves between questions. A
    question's rows are counted at that width without a
    cursor: every field unfocused with the text typed so far, the own
    answer's label highlighted as under the cursor, a row for the
    counter of a field with a length, and no row for the cursor after a
    full line. The blank after a highlighted label shows, so a label
    ending at the edge moves the answer's text one column right, which
    can take a row more. Counted highlighted, the question keeps its
    rows as the cursor moves onto the own answer and off it. While a
    field or a question's note has the keys, the current question
    counts as drawn, its text cursor included, so
    a text that fills its line exactly gives the cursor's blank its own
    row at once. Typing moves the pane only when the tallest question
    gains a row, and it moves back up only once no field or note has the
    keys. A resize, another session or a replaced session
    file count afresh. Below fits when the context pane gets at least 8
    rows with the question at half of H, that is from H = 15.
  - `--layout auto`, the default: when both fit, the context goes
    beside on a landscape area, where W ÷ 2H is at least 1 (cells are
    about twice as tall as wide), and below on a portrait one. After a
    resize, beside stays until W ÷ 2H drops under 0.9 and below stays
    until it reaches 1.1, so a redraw at the same size keeps what is
    shown. When only one fits, that one is used. A 120×40 or 230×60
    terminal gets beside, 110×70 and 90×50 get below.
  - `--layout beside` or `--layout below` (or `ASQR_LAYOUT`, section
    6.2) is used when it fits, and the other one when only that fits.
  - When neither fits, the context pane shrinks to one line at the
    bottom of the tab that names the entry shown and adds
    `z: full screen`, or `esc, z: full screen` while a field or a note
    has the keys.
  - A question without context takes the width it can get up to the
    reading width, so its text reflows when moving to a question with
    context beside.
- Everything adapts to the terminal: the question scrolls so the row
  under the cursor stays visible, unless the person scrolled the lines
  above the first row or below the last row into view (below), dialogs
  never exceed the screen, and
  below 60×15 asqr shows "asqr needs at least 60×15; this terminal is
  W×H." instead of the layout, the start picker's included. Back at a
  larger size, the context
  pane's focus and the full-screen view are as they were.
- When the question or the review does not show all its rows, a dim
  `↑ more` on its first row says that rows are cut off above, and a dim
  `↓ more` on its last row that rows are cut off below. The marker
  takes no row of its own: it goes over the right end of that row where
  it is blank, else over the start where that is blank, else over the
  right end anyway, so the pointer and the option's number stay
  visible. On a line that ends in a default's `◀ default`, the marker
  covers it whole. A marker never covers the text cursor: where the end chosen
  holds it, the marker goes over the other end, and where both do, that
  row shows no marker.
- Every line of the question's area can be read with the keys that move
  the cursor. They first scroll the area by a line while it has lines in
  that direction for the row under the cursor, and only then move the
  cursor as before: on the first row, `↑` and `k` scroll up through the
  question text until its start shows, and `↓` and `j` scroll back before
  the cursor moves on; on the last row, `↓` and `j` scroll down to the
  last line below it, such as the end of the note, and `↑` and `k` scroll
  back first. A field on such a row scrolls the same way with `↑` and `↓`
  (and `ctrl-p`/`ctrl-n`) at its first and last row; while the area is
  scrolled away from it, they scroll back toward it, and any other key or
  paste the field takes shows the field again at once. Every other key
  that acts on the question, such as `n`, `space`, a digit, `enter` or
  `backspace`, and a paste first scroll the area back to where the row
  under the cursor shows. `?`, `L`, `i`, `o`, `z`, `s` and `q` act on no
  row and leave the area where it is, as do the keys the context pane
  takes. While a question's note has the keys, the area keeps the note's
  text cursor in view.
- A row other than a field that does not fit the area together with the
  line above it and the line below it, such as an option with a long
  label or description, shows part of them at a time. Moving up onto it
  shows its last lines and the line below it, and any other way onto it,
  such as moving down, a switch between questions or a digit, the line
  above it and its first lines. On it, `↓` and `j` scroll down by a line
  until the line below it shows, and `↑` and `k` scroll up until the line
  above it shows, before the cursor moves. So every line of a tall
  option can be read, the last option's included, also where `↑ more`
  and `↓ more` cover the end of a line.
- A field or a note taller than the question's area shows its text
  cursor's line instead of its start: the cursor's line stays on the
  area's last row while the field's start lies further up, so `↑` scrolls
  back to the start row by row. On the text's last line, the counter of a
  field with a length takes the area's last row and the cursor's line the
  row above it; where the area has no room for both, the cursor's line
  shows. A field on the first or last row leaves its text cursor out of
  view only while `↑`/`↓` (or `ctrl-p`/`ctrl-n`) at its first or last row
  scrolled the area into the lines above or below it; any other key or
  paste the field takes shows it again.

### 7.5 The empty queue

- With nothing waiting, the screen says "Nothing to answer. New sessions
  show up here as soon as they arrive." For any queue but the default
  one (section 5.2) it names the queue in two lines instead: "Nothing to
  answer in queue <queue>." and below it "New sessions show up here as
  soon as they arrive." `<queue>` is the name or the `--dir` directory, absolute with `~` for
  the home folder, bold in the primary colour. Where the first line does not fit,
  the name takes a line of its own, whole; only a name too long for that
  line shows its end behind `…`, cut at a `/` where possible (ADR 81).
  Either way the sentence takes at most the 3 rows kept for it. Notices
  still show. While the dialog of an invalid session shows (section
  7.9), the sentence stands alone. Otherwise, above the sentence, with a blank row between them,
  Talqi, asqr's mascot, shows as asqr's terminal emblem drawn in text
  cells (ADR 43): a fixed block of 44 columns by 22 rows, each cell a
  glyph with its own 24-bit foreground and background. Cells outside
  the figure keep the terminal's background. Talqi is centred across,
  and Talqi and sentence together are centred down the screen. Talqi is
  text built into asqr and uses no image protocol. Behind an overlay,
  Talqi is the outline in the same glyphs, without colour (section 7.3,
  ADR 88).
- Talqi shows on terminals of at least 32 rows and 44 columns, with
  colours and without (section 7.3), for every queue. On smaller ones,
  80×24 included, the sentence stands alone, still naming a queue other
  than the default one.
- Terminals asqr recognises as drawing sextant characters themselves
  (kitty, Ghostty, WezTerm, iTerm2 from 3.6.7, foot, terminals built on
  VTE, Konsole, Alacritty, Rio and Contour, from the versions ADR 43
  names) get Talqi in sextants, every other terminal in quadrant
  blocks. Inside tmux, the terminal of the client tmux draws for
  decides, and Talqi is drawn in quadrant blocks where tmux gives no
  answer; inside GNU screen or Zellij, Talqi is drawn in quadrant
  blocks. There is no setting for it.
- The key bar names `w  queues`, which opens the queue switcher, `,
  settings`, which opens the settings pane (both section 7.6), and `q
  quit`.
- The key bar's right end shows asqr's version, such as `asqr 0.13.1`,
  dim and one blank from the edge, also while the dialog of an invalid
  session shows. It takes only the room the hints leave and does not
  show where they leave none (ADR 59).

### 7.6 Keys

On an option row (vim style plus arrows):

| Key | Action |
|---|---|
| `↑`/`↓`, `k`/`j` | move between the rows; first scroll through an option that does not fit the question's area, and on the first and last row through the lines above or below it (section 7.4) |
| `←`/`→`, `h`/`l` | previous and next question; the review tab is the last one |
| `enter` | `single`: pick the option and move on to the next question. `multi` and an info item: move on |
| `space` | `multi`: toggle the option |
| `1`-`9` | `single`: pick that option and move on. `multi`: toggle it |
| `backspace` | `single`, on the picked option's row: clear the pick, a default included; the cursor stays, and typed own text stays in its field, unpicked |
| `n` | edit the note in its line |
| `L` | the list of waiting sessions |
| `w` | the queue switcher (ADR 86) |
| `,` | the settings pane (ADR 92) |
| `i` | the whole intro |
| `o`, `z`, `s` | open the entry shown in the app for its file type; show the context shown full screen; show a diff side by side or unified (section 8.5) |
| `tab`, `shift-tab` | move into the context pane; `tab`, `shift-tab`, `esc` or `q` move back |
| `pgup`/`pgdn` | scroll the context pane by a page less 2 lines, also while typing in a field |
| `ctrl-u`/`ctrl-d` | scroll the context pane by half a page, also while typing in a field |
| `q`, `ctrl-c` | quit, keeping the draft; in the context pane `q` goes back |
| `?` | help |

- A question opens with the cursor on its answer (ADR 118): on the
  selected option, an untouched default included, and on the first one in
  option order where a `multi` has several; else on the own answer where
  it is the pick, whose field then has the keys; else on the first row.
  This holds when a session opens, from its draft too, on every way to
  the question from another tab, and in a replay (section 7.11). `enter`
  right away so keeps a default or an earlier pick.
- A pick beyond `max` in a `multi` goes through; the count beside the
  hint turns yellow (section 7.2).
- `enter` on the last question moves on to the review tab.
- `enter` on the option already picked keeps it picked. `backspace` on
  any other row does nothing, so moving around never clears a pick; in a
  field, the own answer included, it deletes (section 7.7), and emptying
  the own text is how a picked own answer goes.
- Inside a field every key that produces text types, so `n`, `q` and
  the others work again after `esc` (section 7.7). `ctrl-c` quits
  everywhere, except over the help and over the dialog of an invalid
  session, which it closes like any other key.
- `o` opens the entry shown with the system's opener (`open` on macOS,
  `xdg-open` elsewhere), so the app the system has for its file type
  shows it, and asqr stays on screen (ADR 78). An image, and a code or
  Markdown entry with a `path`, opens that file. A path that is
  relative, names no file or is no regular file opens nothing, and the
  notice "cannot open <path>: <reason>" gives the reason the pane's card
  gives (section 8.3).
- A code or Markdown entry with `content`, and every diff, is written to
  a file first, which the opener gets:
  - Code is named after its `title`. A title whose extension, or whole
    name such as `Makefile`, the highlighting knows stays as written,
    where it fits the entry's `language`. Otherwise the file gets the
    extension of the `language` as the highlighting knows it, such as
    `rust` as `.rs`, or `.txt` where the highlighting knows neither, so
    `notes.webloc` becomes `notes.webloc.txt`. Without a title the file
    is `code` with that extension.
  - Markdown is named after its `title`, with `.md` added unless it ends
    in `.md` or `.markdown`, or `markdown.md` without one.
  - A diff is written as a unified diff with 3 lines of context to a file
    named after the last part of its `name`, or else its `title`, with
    `.diff` added, or `diff.diff`. Its sides are read and compared as the
    pane reads and compares them (section 8.5). The header names the file
    as `a/<name>` and `b/<name>`, a side the entry leaves out as
    `/dev/null`. `<name>` is the whole `name` or `title`, each `\` and
    control character turned into `_` and a leading `/` removed, or
    `file` where the entry has neither. Each note the pane shows about a side cut by a limit or
    about line endings comes first, as a line of its own above the
    header. A side that cannot be read writes nothing, and the notice
    "cannot open <file>: old side: <reason>" names the side.
  - A title or name keeps only its last part after a `/`, without leading
    dots, at most 60 characters, with control characters and `\` turned
    into `_`.
  - Each file goes into a directory of its own, inside a directory for
    the run of asqr, inside one directory per user in the system's temp
    directory: `asqr-<uid>`, which only that user may enter. An `asqr-<uid>`
    there that is a link, belongs to another user or lets others in is
    not written into, and the notice says "cannot write <file> to open
    it: <directory> is not asqr's own directory". `o` on the same entry
    again in the same run opens the file written for it before, while it
    is there.
  - The files stay after asqr quits, so the app that shows one keeps its
    file. Each run holds a lock on its directory while it goes on. When
    asqr starts its TUI, it removes the directory of a run whose lock is
    free and whose last file, or its end, is more than a day ago.
  - A file that cannot be written opens nothing, and the notice says
    "cannot write <file> to open it: <reason>".
- When the opener cannot be started, the notice "cannot open <name>:
  <reason>" says why, `<name>` being the path of an entry's own file or
  the name of a written one. asqr waits for the opener on a thread, so
  no finished opener stays behind as a process, and starts it in a
  process group of its own, so a program it starts in the terminal does
  not take asqr's keys. An opener that exits with an error shows the
  notice "cannot open <name>: the opener exited with <code>", one ended
  by a signal "cannot open <name>: the opener was ended by a signal".
- On an ANSI entry `o` opens nothing and says "o does not open ANSI text;
  z shows this entry full screen", in the full-screen view only "o does
  not open ANSI text". Where no entry shows it says "nothing to open
  here". While the pane or the full-screen view has the focus, the key
  bar names `o  open` where `o` opens the entry shown.

The context pane:

- `tab` and `shift-tab` move the focus into the context pane (section
  8.1) wherever one shows, also from a field, and do nothing otherwise,
  such as next to the one-line hint. They never type into a field.
- The focused pane takes every key: `↑`/`↓` and `k`/`j` scroll by line,
  `←`/`→` and `h`/`l` by 4 columns sideways where the entry's lines are
  cut at the pane's edge, `pgup`/`pgdn` by a page less 2 lines,
  `ctrl-u`/`ctrl-d` by half a page, `g`/`G` and `home`/`end` to the ends.
  `z`, `o`, `s` and `?` act as on the question's rows and `ctrl-c` quits. `tab`, `shift-tab`, `esc` and `q` give the
  focus back to where it was, a field being typed in included, so a word
  typed after `tab` never quits asqr. Every other key does nothing.
- While the pane has the focus, its name shows the focus fill and its
  rules turn yellow (section 8.1), the question's current row keeps its
  pointer and bold text but loses its fill, a field's text cursor hides,
  and the key bar and the help show the pane's keys, with `? help` and
  `tab/esc/q back`. A pane that goes away, as after a resize down to the
  hint, gives the focus back.
- `pgup`/`pgdn` scroll the context pane by a page less 2 lines and
  `ctrl-u`/`ctrl-d` by half a page from anywhere, also from inside a
  field, while a pane shows. A page is the height the pane, the
  full-screen view or the intro shows. `pgup` and `pgdn` move by that
  height less 2 lines, so the 2 lines at the edge show again at the
  other end, and by 1 line where it shows 3 rows or fewer (ADR 72). Half
  a page is half the height, rounded down, and at least one line
  (ADR 52). Without a pane, `pgup`/`pgdn` do nothing inside a
  field, and `ctrl-u` and `ctrl-d` undo and delete there (section 7.7,
  ADR 31). Where the key bar has room for them (section 7.2), it names
  `ctrl-u/ctrl-d  half page` after `pgup/pgdn  page` while the pane or
  the full-screen view has the focus, and after `tab  context` while a
  pane shows without it. The general help's line reads
  `pgup/pgdn, ctrl-u/ctrl-d  scroll by page; by half a page` (ADR 58).
- `z` shows the context pane of the entry shown over the question's
  area, its ledge included. It acts on every kind of entry (ADR 31). The
  full-screen view reads like the focused pane: it takes every key, so
  `enter`, the digits, `n` and the others cannot act on the question
  hidden behind it. It scrolls with the pane's keys, `o`, `s` and `?`
  act as in the pane, and `z`, `esc`, `tab` and `q` leave it for where the
  focus was before: the question, a field being typed in, or the
  focused pane. The key bar shows the pane's keys with `z/esc/q back`.
  The help is titled "Keys of the full-screen view" and lists the
  pane's scroll keys, `o`, `s`, `ctrl-c`, `?` and `z/tab/esc/q  leave the
  full screen`. An image entry with a caption shows its image alone
  there when `z` came from a pane, which showed the caption. Where only
  the one-line hint shows (section 7.4), `z` shows image and caption by
  the rule of section 8.8 at the full-screen size, the next `z` the image
  alone and the one after that leaves; the key bar then names `z  image`
  and `esc/q  back`, which a bar too narrow for every hint keeps
  longest after `?  help`, and the help `z  the image alone` and
  `tab/esc/q  leave the full screen`.

Overlays and dialogs:

- Help closes on any key. Its bottom edge shows asqr's version at the
  left, such as `asqr 0.13.1`, dim, opposite `any key closes` (ADR 59).
- `i` shows the session's whole intro in a frame over the question,
  rendered as in the header (section 7.10), with the key bar left free.
  An intro longer than the frame scrolls: `↑`/`↓` and `k`/`j` by line,
  `pgup`/`pgdn` by a page less 2 lines, `ctrl-u`/`ctrl-d` by half a
  page, `g`/`G` and `home`/`end` to the ends. The frame's bottom edge then shows which
  lines are visible, such as `4–15 of 16`. While the intro is longer than
  the frame, the key bar names `ctrl-u/ctrl-d  half page` after
  `pgup/pgdn  page` where it has room (section 7.2, ADR 58). `esc`, `q`
  and `i` close it and
  `ctrl-c` quits; every other key does nothing, so a key meant to
  scroll never closes it. On a session without an intro, `i` does
  nothing.
- The session list (`L`) lists every waiting session in queue order
  (section 5.4) and switches between them: `↑`/`↓` or `k`/`j` move,
  `enter` switches to the session, `esc` or `L` close the list, and `q`
  quits asqr. Its key bar reads `↑/↓  move   enter  open   esc  close`.
- The queue switcher (`w`, ADR 86) opens where `L` opens the session
  list and over the empty queue; in a field `w` types, and the focused
  pane and the full-screen view take it. The general help names it on
  the line of `L`: `L, w, backspace  the sessions; the queues; clear the
  pick`. Its frame, titled `Queues`, lists the queues in use (section
  5.11) that asqr can switch to, sorted by name with `default` among them: each with `N waiting`
  where sessions wait, the watched one with `◀ this asqr` at its row's
  end, bold in the primary colour. A queue this run was given by `--dir`
  stands first, by its absolute path with `~` for the home folder, for the
  whole run. The last row the cursor reaches is `✎ New queue: —`. The queues
  another asqr watches follow below a blank row, dim, with `watched in
  tmux <session>`, or `watched by another asqr` where tmux names no
  session; the cursor never reaches them. The cursor opens on the
  watched queue.
  - `↑`/`↓` and `k`/`j` move, `enter` switches to the queue under the
    cursor and closes, on the watched queue it only closes. `esc`, `q`
    and `w` close, `ctrl-c` quits. The key bar reads `↑/↓  move   enter
    switch   backspace  hide   esc/q  close`, with `backspace` as the
    next bullet says.
  - `backspace` on a queue's row deletes the queue where it held nothing
    when the switcher looked, as `asqr queues delete --empty` counts it (section 5.11, ADR
    114), and otherwise hides it, takes it out of the lists for new work
    (section 5.11, ADR 108), after a question. The status line asks `!
    delete queue <name>? It holds nothing.` or `! hide queue <name>? Its
    history stays.`, in the warning colour and before any other notice,
    and the key bar reads `enter/y  delete   any other key  keep` or
    `enter/y  hide   any other key  keep`. `enter` or `y` deletes or
    hides the queue; any other key keeps it and does
    nothing else, `ctrl-c` quits, and a paste goes nowhere. The deletion
    looks at the queue again under both locks, as on quitting (section
    7.1), and keeps a queue where something arrived meanwhile. The dialog
    of an invalid session that shows meanwhile takes the next key first,
    and the question shows again after it. The switcher stays open on
    the queues looked at again, with the cursor on the same row or the
    last queue's, never on the new-queue row.
  - The key bar names `backspace` on every queue row: `backspace
    delete` where the queue held nothing, `backspace  hide` on a queue
    with data, the default queue and a queue given by `--dir`. The
    switcher does not delete or hide the queue this asqr watches, a
    queue given by `--dir`, the default queue, or a queue in which
    sessions wait, which `asqr queues hide --force` hides; on
    those rows the key and its description are dim, and `backspace` says
    why in the status line (section 7.9). A bar too narrow for every
    hint leaves out `esc/q  close` first, then `backspace`. On the
    new-queue row `backspace` removes the last character typed, the bar
    names no `backspace`, and it does nothing once `esc` stopped the
    typing.
  - The new-queue row is a field as soon as the cursor stands on it:
    letters, digits, `-`, `_` and `.` type there, `q` and `w` too,
    `backspace` removes the last character, `↑` leaves the row and
    `esc` stops typing, after which the keys act as on the other rows
    and `↓` there types again. Any other character is refused with the
    warning `a queue name has letters, digits, -, _ and . and does not
    start with .`, as is a `.` first; a character past the 200th with
    `a queue name has at most 200 characters`. `enter` with a name
    switches to a new queue of that name, or to the existing queue whose
    directory the name names, which on a filesystem that ignores case
    includes one that differs in case; `enter` with no name does
    nothing. While the row has the keys the key bar reads `enter  create
    esc  stop typing`.
  - A paste goes into the name whole where the name can hold all of
    it, and gives the row the keys, and is refused whole with the same
    warnings otherwise. On the other rows a paste goes nowhere, never
    into the session behind the switcher.
  - The footer on the frame's bottom edge says what `enter` on the row
    under the cursor does to the agents. Inside tmux, where tmux names
    asqr's session: `agents in tmux session <s> follow this asqr`, and
    on a `--dir` row `agents in tmux session <s> follow only a named
    queue`. Outside tmux, or where tmux does not answer: `tell your
    agents: --queue <name>`, no footer on `default` and on the new-queue
    row while no name is typed, and on a `--dir` row `tell your agents:
    --dir <path>`, where `<path>` is the absolute path as a shell reads
    it back: `~/` followed by the rest, quoted where the rest needs
    quotes, for a path inside the home folder, the quoted absolute path
    otherwise, and `<dir>` for a path that is not UTF-8 or holds a control
    character. A path or a name too long for the footer is never
    shortened there: the footer reads `tell your agents --dir with this
    path` or `tell your agents --queue with this name`, and the row
    shows as much of it as fits. The frame keeps one width while it is
    open, as wide as its rows and every row's footer; a long new name
    widens it up to the screen.
  - The switch takes the new queue's lock, makes its directories,
    compacts it (section 5.9), watches its inbox and reads it, saves the draft of every session of
    the old queue that holds an answer, and only then lets go of the old
    queue. Inside tmux it pins a named queue in the session of asqr's
    pane last (ADR 85). The status line says what came of it (section
    7.9).
- The settings pane (`,`, ADR 92) opens where `w` opens the queue
  switcher, over a session and over the empty queue; in a field `,`
  types, and the focused pane and the full-screen view take it. The
  general help names it on a line of its own, `,  the settings`. Its
  frame, titled `Settings`, is the queue switcher's, drawn in the middle
  of the rows above the status line, so the status line and the key bar
  stay free for the notices of section 7.9. It is 72 columns wide, or as
  wide as the screen allows. The settings file's path stands on the
  frame's bottom edge with `~` for the home folder; the frame grows to
  hold the path whole up to the screen, and a path that still does not
  fit loses its start behind `…`. Where asqr has no place for the file,
  the edge names none.
  - One row per setting: `Diffs open as` with `one column` or `side by
    side`, `Max question width` with `80 columns`, `100 columns`, `120
    columns` or `full width`, `Context` with `beside or below`,
    `always beside` or `always below`, and `Keep files` with `compact
    copies`, `exact copies` or `no copies`. The row under the cursor has a
    pointer, the focus fill and its value between `‹` and `›`; the other
    rows show their value in bold.
  - `↑`/`↓` and `k`/`j` move, `←`/`→` and `h`/`l` change the value of
    the row under the cursor and save it at once, wrapping around at the
    ends, `esc`, `q` and `,` close, and `ctrl-c` quits. Every other key
    does nothing, and a paste goes nowhere. The key bar reads `↑/↓  move
    ←/→  change   esc  close`.
  - A dotted rule and a footer follow the rows. The footer always
    explains the row under the cursor: what the setting does, a blank
    line, and what its value means, with `(default)` after the
    default's:

    | Setting | What it does | Values and what they mean |
    | :- | :- | :- |
    | `Diffs open as` | How a diff shows when you come to it. The s key still switches the diff you look at. | `One column: removed and added lines one below the other.` (default); `Side by side: the old version on the left, the new one on the right.` |
    | `Max question width` | The widest a question's text may get; on a narrower terminal it gets narrower. | `80 columns: lines wrap after at most 80 characters.`, the same for 100 (default) and 120; `Full width: lines use the whole width of the terminal.` |
    | `Context` | Where the files, images and diffs that come with a question show. | `Beside or below: beside the question when the terminal is wide enough, otherwise below it.` (default); `Always beside: next to the question whenever it fits, even on a tall terminal.`; `Always below: under the question whenever it fits, even on a wide terminal.` |
    | `Keep files` | Whether asqr copies the files a session showed into its archive when you finish it, so asqr replay can show them later. | `Compact copies: images are kept as WebP copies, about a fifth of their size; every other file is kept as it is.` (default); `Exact copies: every file is kept byte for byte, images included.`; `No copies: no file is kept. asqr still records each file's size and checksum, so a replay can tell the file is gone.` |

    The frame is as tall as the tallest footer any row can show in this
    run, so it keeps its height as the cursor moves.
  - A setting a flag or a variable holds is locked. Only `Context` and
    `Keep files` can be. `--layout` and `ASQR_LAYOUT` hold `Context`
    (section 6.2), the flag first; `ASQR_KEEP_FILES` holds `Keep files`.
    A locked row shows the value in effect dim, without `‹ ›`, and
    beside it, dim, `set by --layout` or `set by ASQR_LAYOUT`. `←`/`→`
    do nothing there and no notice shows, and the key bar leaves out
    `←/→  change`. The footer says what holds the row and what to do. For
    the variable set to `below`: `Your shell sets ASQR_LAYOUT=below, so
    asqr always shows context below the question, whatever you choose
    here. To choose here, remove ASQR_LAYOUT from your shell setup (for
    example ~/.zshrc) and start asqr again.` For the flag set to
    `below`: `You started asqr with --layout below, so this run shows
    context below the question. Without the flag, the next start uses
    your choice here.` With `beside` the two read `asqr shows context
    beside the question when it fits` and `this run shows context beside
    the question when it fits`, with `auto` `asqr picks beside or below
    by the terminal's shape` and `this run picks beside or below by the
    terminal's shape`. For `ASQR_KEEP_FILES=exact`: `Your shell sets
    ASQR_KEEP_FILES=exact, so asqr keeps every file byte for byte,
    whatever you choose here. To choose here, remove ASQR_KEEP_FILES from
    your shell setup (for example ~/.zshrc) and start asqr again.` With
    `compact` the middle reads `asqr keeps images as WebP copies and
    every other file as it is`, with `off` `asqr keeps no files`.
  - A change applies at once: the question's width and the place of the
    context from the next draw, and the layout diffs open in for every
    session, the one shown included, except a diff switched with `s`,
    which keeps its layout (section 8.5). A change of `Keep files`
    applies to the next session the person finishes. The saved notice
    reads `✔ saved keep files: compact copies`.
- A key pressed while the dialog of an invalid session shows (section
  7.9) closes it and does nothing else. While it shows, the key bar says
  `any key  close`.

### 7.7 Fields and counters

Typed text is entered in place, in the line where it is shown, without
a frame. Every field and the note take several lines: `ctrl-j` adds a
line (ADR 36).

- **The own-answer row** is a field as soon as the cursor lands on it:
  every key that produces text types into it. `←`/`→` and `↑`/`↓` move
  the text cursor (see below), and `esc` leaves the field while the
  cursor stays. `←` with the text cursor at the start of the text goes
  to the previous question, `→` at its end to the next one (ADR 36).
  After `esc`, `↑`/`↓` move on as usual; where the move cannot leave the
  row (the single row of a `text` question, `↓` on the last row), they
  focus the field again. `enter` picks the own answer and moves on, like
  an option, and on a `single` it picks own text left unpicked (section
  4.2). A text longer than the line wraps onto further lines under
  its start, after the row's head, focused or not, and is never cut with
  `…`. Every line after the first starts there too. When the head leaves
  the text less than 20 columns, the further lines start 4 columns in
  (ADR 36). On a `multi` question the own answer counts once it has
  text.
- **A `text` question's answer** is a field that is active when the
  question is shown. It grows with its lines, and `enter` moves on.
  `←`/`→` at the start or end of its text switch questions as on the
  own-answer row.
- **The note** is edited in its line under the options after `n`;
  `enter` or `esc` leave it.
- **The session note** and **the reject reason** on the review tab are
  fields like the own answer: `enter` submits or rejects, and they wrap
  the same way.
- **Moving in a field:** in every field and the note, `↑`/`↓` move the
  text cursor to the row above or below as the field shows it, that is
  the wrapped rows, not the text's lines, at the same display column or
  the end of a shorter row. While `↑` and `↓` follow each other they
  keep the column they started from. A field is left with `↑` only from
  its first row and with `↓` only from its last row, as with `←` and `→`
  at the start and end of its text; the note stays where it is (ADR 36).
  `↓` from the last row of a line whose end shows on a row of its own,
  as after a text that fills its row, goes to that end first.
- **Entering a field:** the cursor that moves down onto a field's row
  puts the text cursor at the end of the field's first row, as drawn;
  everywhere else, as moving up onto it, switching questions or after
  `esc`, the text cursor goes to the end of the text, which is the end
  of its last row. In a field of one row the two are the same.
- Every edit is saved to the draft continuously, the session note and
  the reject reason included; there is no discard.
- Pasted text goes in at the text cursor of the focused field or note
  as a whole. asqr asks the terminal for bracketed paste (section 7.1),
  so a line break in a paste is never an `enter` that picks, submits or
  rejects. Every field keeps the pasted line breaks; `\r` and `\r\n`
  become `\n` (ADR 36). A tab becomes blanks up to the next multiple of
  4 columns, counted from the start of its line, and other control
  characters are dropped, as a field shows neither. Text restored from
  a draft is cleaned the same way.
- On a row with a field left with `esc` (the own answer, a `text`
  answer, the session note, the reject reason), a paste gives the field
  the keys again, with the text cursor at the end of its text, and goes
  in there. On any other row it puts nothing in and says "a paste goes
  into a field; press n for a note" on a question, and "a paste goes
  into a field" on the review. In the focused context pane
  the message is "a paste goes into a field; esc leaves the pane", in
  the full-screen view "a paste goes into a field; z/esc leave the full
  screen". Over the help and over the dialog of an invalid session, a
  paste closes it and does nothing else; over the intro and the session
  list it does nothing.
- **Keys in a field,** besides `enter`, `esc`, `ctrl-j` and the
  `tab`, `pgup`/`pgdn` and `ctrl-u`/`ctrl-d` rules of section 7.6:
  - `←`/`→` and `ctrl-b`/`ctrl-f` move by a character, `ctrl-←`/`ctrl-→`
    and `alt-b`/`alt-f` by a word, `home`/`end` and `ctrl-a`/`ctrl-e` to
    the start and end of the line.
  - `↑`/`↓`, with any modifier, and `ctrl-p`/`ctrl-n` move by a row as
    described above, leaving the field from its first or last row.
  - `alt-[`/`alt-]` and `alt-p`/`alt-n` move to the previous and next
    paragraph, `alt-<`/`alt->` and `ctrl-alt-p`/`ctrl-alt-n` to the first
    and last line.
  - `backspace` and `ctrl-h` delete the character before the text
    cursor, `delete` and `ctrl-d` the one under it; `ctrl-w`, `alt-h`
    and `alt-backspace` delete the word before it, `alt-d` and
    `alt-delete` the word after it, and `ctrl-k` the rest of the line.
    `ctrl-y` puts back what the last of these word or line deletes took.
  - `ctrl-u` undoes and `ctrl-r` redoes an edit.
  - There is no selection: `shift` with a move only moves, and `ctrl-x`
    cuts nothing.
  - `ctrl-v` and `alt-v` do nothing, as `pgup`/`pgdn` without a pane.
  - `ctrl-g` opens the field in the person's editor (below). On a row
    with a field left with `esc` it gives the field the keys again, as a
    paste does, and opens it. Elsewhere it does nothing. The key bar of a
    field and of a note names `ctrl-g  editor` last of their keys, so a
    bar too narrow for every hint leaves it out before them (section
    7.2), and the general help names it on the line of `esc`: `esc,
    ctrl-g  stop typing; edit the field in your editor`.
- **The editor** (ADR 74) is the program `VISUAL` names, else `EDITOR`;
  either may carry arguments and quotes. A value that names no program
  asqr finds is skipped for the next, and without one asqr takes the
  first of a list of common editors it finds. asqr writes the field into
  `asqr-XXXXXX.md` in the system's temp directory, gives the terminal to
  the editor (it leaves the alternate screen and raw mode, and stops
  reading the terminal's keys), and takes it back when the editor exits,
  drawing the screen afresh and sending its images, the title and the
  progress again. On Unix, before it reads keys again, it drops what the
  terminal sends until 150 ms pass without input, at most for a second,
  as an answer to a query the editor sent the terminal would reach asqr
  as keys; keys typed then are dropped too. While the editor runs asqr
  does nothing else: what happens in the queue meanwhile shows after it,
  and SIGINT is ignored. SIGTERM and SIGHUP quit asqr after the editor
  has ended.
  The file holds the field's text, then:

  ```
  # ------------------------ >8 ------------------------
  # Do not change or remove the line above. Everything below it is ignored.
  #
  # Session: <title> (<id>)
  # Question <n> of <count>: <header or id>
  # Field: <own answer|answer|note|note to the asker|reason for rejecting>
  #
  # <the question's text, a line at a time>
  ```

  A blank line stands between the text and the cut line. A session
  without a title is named by its id alone; the review's fields name no
  question. When the editor exits, everything above the first line that
  is exactly the cut line goes into the field, without the line breaks
  at its end and cleaned as a paste; `#` lines above it stay. A text that
  differs only by the line breaks at its end leaves the field as it was,
  and the status line says "the field is unchanged". A field whose text
  holds the cut line is not opened: "the field holds the >8 line; remove
  it to edit in the editor". The field stays as it was, and the status
  line says why, when
  - no editor is found: "no editor found: set VISUAL or EDITOR";
  - asqr's key reader does not stop within a second: "the editor did not
    start: the terminal's input is busy; press ctrl-g again";
  - the editor exits with an error: "the field is unchanged: the editor
    exited with an error";
  - it cannot run: "the field is unchanged: cannot run the editor:
    <reason>";
  - the file cannot be written, or read back: "cannot write the file for
    the editor: <reason>", "the field is unchanged: cannot read the
    editor's file: <reason>";
  - the cut line is gone: "your text is in <path>: the >8 line is gone,
    field unchanged", a warning.

  A session that left while the editor ran does not take the text, and
  the status line warns "your text is in <path>: "<title>" left while
  the editor ran". When the asker withdrew it, the notice of the
  withdrawal (section 7.9), which takes the place of that warning, names
  the file first: "your text is in <path>: "<title>" withdrawn by the
  asker". In these warnings asqr keeps the file; `<path>` names the
  temp directory `$TMPDIR` where that variable names it, and the log has
  the whole path. An editor that returns at once, as `code` without
  `-w`, leaves the field unchanged.

Where the question sets `length`, a counter on a line of its own after
the focused field's text, at the right edge, shows the length as text,
and colour is only added on top:

- `112/125` within the target
- `140/125 !` above the target, up to `warn`
- `182/125 !!` above `warn`

The length counts characters, a line break as one. The number after the
slash is the end of the target range, or `warn` without a target. A
`length` with neither shows a bare count, always at the within-target
level. Green within the target, yellow above it, red above `warn`.
Input is never refused.

### 7.8 The review tab

The last tab lists every question with its answer on one line, dim: the
chosen options by label, own text and a text answer in quotes (line
breaks shown as `⏎`), `(default)` after an untouched default, `-`
for a skipped question and `+note` for a note. A `single` shows its own
text only where it is the answer: not next to a chosen option, and own
text left unpicked (section 4.2) shows as `-`. A label shows its
Markdown styles over the dim, not bold, its lines joined by a blank. A
line longer than the screen is cut with `…`. An info item shows its dim
`ℹ` and only `+note`, for a note that is not blank. Below the list, the
counts of answered, skipped and defaulted questions, which leave info
items out, the numbers bold and the words dim, then:

- **Submit**: `[ Submit ]`, always filled in the primary colour and
  bold, brackets included (ADR 37). With the cursor on it, the pointer
  before it is bold yellow. `enter` submits. The review tab opens with
  the cursor here (ADR 8), and the keys stay commands on this row.
- **Note to the asker**: a live field for an optional note to the whole
  session; `enter` submits with it (ADR 29). There is no `n` on the
  review tab.
- **Reject**: a live field for the optional reason; `enter` rejects the
  session with it. The result keeps the session note and the questions
  with an answer or a note (section 4.1).

`enter` on a question in the list moves to that question. The review
shows no context.

After a submit or reject the session after it in the queue takes over,
or the one before when it was the last, or the empty screen when none
is left. A notice confirms what was written, with the session's title,
or its id for a session without a title:

    ✔ sent "Release 0.2.0" · 1 answered, 2 skipped
    ✗ rejected "Release 0.2.0"

The counts are those the review showed, a default counted as answered.
A name too long for the status line is cut to the columns the rest of
the line leaves and ends in `…`, so the counts and the closing quote
show whole. The line for a sent session is a success, the one for a
rejected session information (section 7.9). Like every notice, it stays
until the next key or paste, also over the next session and over the
empty screen. A submit or reject that does not finish (section 5.7)
keeps the session and shows its own notice instead.

### 7.9 Sessions, notices and notifications

- A new session triggers a desktop notification (OSC 9 or 777, which
  terminals such as Ghostty, iTerm2 and kitty show) and a terminal bell.
  `--no-notify` and `--no-bell` switch them off. The notification is
  OSC 777 when `TERM` starts with `rxvt` or `foot`, and OSC 9 otherwise.
  It names the session ("new session <id>"), or counts them ("N new
  sessions") when several arrive at once; OSC 9 puts "asqr: " in front,
  OSC 777 uses "asqr" as the title. Inside tmux it goes out in tmux's
  passthrough wrapper (section 8.9). Sessions waiting when asqr starts,
  and replaced files, trigger nothing.
- The terminal title counts the waiting sessions, "asqr · N waiting",
  and changes with the count (OSC 0, the window and the icon title).
  For any queue but the default one (section 5.2) it names the queue
  too, "asqr · <queue> · N waiting", by its name or its `--dir`
  directory, absolute with `~` for the home folder, with control characters shown as in text entries
  (section 8.4). The queue takes at most 40 columns there: a longer one
  shows its end behind `…`, cut at a `/` where possible, and gives up
  more from its start where the title would reach 256 bytes, which
  Ghostty drops (ADR 81).
  Before the first title asqr pushes the terminal's title (`CSI 22;0 t`).
  On quitting, also after a panic, it writes an empty title and then
  pops the pushed one (`CSI 23;0 t`), both before it leaves the
  alternate screen: a terminal with a title stack shows its title from
  before asqr again, one without keeps the empty title, which some show
  as a title of their own (ADR 40). Inside tmux these go to tmux
  plainly; tmux shows the title as the pane's. `--no-title` switches the
  title off, and asqr then writes none of these sequences.
- The terminal shows how much of the session being answered has an
  answer, through OSC 9;4 (ADR 73): the share of its questions with an
  answer, in percent and rounded down, an untouched default counted as
  answered and info items counted neither way. The review tab keeps the
  share, so it reads 100 % once every question is answered. There is no
  progress while no session waits, or for a session of info items only.
  asqr writes `ESC ] 9 ; 4 ; 1 ; <percent> ESC \` when the share
  changes, `ESC ] 9 ; 4 ; 0 ESC \` when the progress goes, and both
  again after a focus gain.
  - Only terminals known to show it get it: Ghostty from 1.2.0 and
    iTerm2 from 3.6.6, which show a bar in the window (iTerm2 from 3.7.0
    also on the tab), Windows Terminal (`WT_SESSION`), which shows a
    ring on the tab and a bar in the taskbar, and inside tmux kitty from
    0.39.0, which shows the percentage in the tab's title. Windows
    Terminal names no version, so one before 1.6 is not told apart.
    Every other terminal, and one whose version cannot be read, gets
    nothing: several show any OSC 9 as a desktop notification. GNU screen
    (`TERM` starting with `screen`) and Zellij get nothing whatever else
    is set. A terminal that sets `TERM_PROGRAM` is judged by it alone.
    Where `TERM_PROGRAM` is unset, `LC_TERMINAL=iTerm2` counts as iTerm2
    with the version of `LC_TERMINAL_VERSION`, as over ssh, and
    `WT_SESSION` counts as Windows Terminal.
  - Ghostty clears the bar after a while without an update, so it gets
    the progress again every second while one shows.
  - Inside tmux the client's terminal decides, from its answer to
    XTVERSION, and only while one client is attached; asqr asks tmux
    again before every write and writes nothing where the check fails.
    The sequence goes out in tmux's passthrough wrapper (section 8.9).
  - When asqr quits, also after a panic, it removes a progress it
    shows, before it leaves the alternate screen.
- After a change in the settings pane (section 7.6) the status line
  says what came of the save, until the next key:

      ✔ saved diffs open as: side by side
      ✗ cannot save the setting: <reason>; the choice holds until asqr quits

  The first is news in green, the setting's name in lower case and its
  value as the pane names it. The second is an error: the choice stays
  in effect for this run, and the file does not have it. The reason is
  one of: asqr has no config directory to keep settings.toml in; the
  system's error for reading, creating the directory of or writing
  settings.toml; `settings.toml does not parse (line N), so it is left as
  it is`, as asqr never writes over a file it cannot parse; `settings.toml
  is read-only`, as asqr never writes over a file nobody may write; or
  `<key> in settings.toml is a table, so the file is left as it is`.
- After a switch of the queue switcher (section 7.6) the screen shows
  the new queue's sessions, and the title bar, the terminal title and
  the empty queue name it as they name a queue given at the start (ADR
  81). The status line says what came of the
  switch, naming a queue by its name or its absolute `--dir` directory, with `~` for the home folder:

      watching default · 2 sessions wait in asqr-todos
      watching default
      ! watching default · tmux kept the old pin, agents stay on asqr-todos
      ✗ another asqr is watching queue default
      ✗ cannot switch to queue default: it is busy; try again in a moment
      ✗ cannot watch queue default: <reason>
      ✗ cannot save the draft of <id>; still watching asqr-todos

  The first two are information, the second where no session of the
  old queue is left behind. The third, a warning, shows where tmux
  refused the pin. The last four are errors, and asqr stays on the
  queue it watched: another asqr took the queue first; a command such as
  `asqr history compact`, `asqr queues hide` or `asqr queues delete` held it,
  which names itself in
  the lock file (section 5.6); its directories,
  its inbox watcher or its first read failed; or the draft of a session
  of the old queue could not be saved, whose answers stay on screen.
  Where such a notice does not fit, a second name in the text before the
  queue's name (the queue switched to, a session's id) is cut first, at
  its end with `…`, down to the `…` alone; then the text after the
  queue's name, at its end with `…`; and the queue's name only where it
  does not fit alone, without that text. The words around the names stay
  whole (ADR 86).
- After `backspace` in the queue switcher or the start picker (section
  7.6) the status line says what came of it, naming a queue by its
  name:

      ✔ deleted queue scratch
      ✔ hid queue old-work
      queue scratch is deleted already
      queue old-work is hidden already
      ! queue scratch is no longer empty; it stays
      ! 3 sessions wait in weekly; asqr queues hide --force weekly hides it
      ! asqr watches asqr-todos itself; switch to another queue to hide it
      ! asqr watches scratch itself; switch to another queue to delete it
      ! a queue given by --dir is your own directory; asqr hides only named queues
      ! the default queue cannot be hidden
      ✗ another asqr is watching queue weekly
      ✗ cannot hide queue weekly: it is busy; try again in a moment
      ✗ cannot delete queue scratch: it is busy; try again in a moment
      ✗ cannot hide queue weekly: <reason>
      ✗ cannot delete queue scratch: <reason>

  The first four are news, the third and fourth for a queue that was
  gone or out of the lists already. The warnings say why `backspace`
  deleted or hid nothing: something arrived in a queue that held
  nothing when the switcher looked; a session arrived in a queue after
  the switcher listed it; or the switcher refuses the queue, where the
  watched queue's warning says `delete it` for a queue that holds
  nothing. The errors say that another asqr took the queue, a command
  such as `asqr history compact` held it, or the deletion or the hiding failed
  (section 5.11), `<reason>` being `the queue is busy` where
  the drafts lock was taken.
- A replaced session file keeps the answers that still fit (section
  5.4), while a question the person has not touched takes the new
  file's defaults, and keeps where the person was: the question shown,
  found again by its id, or the review; the row with its focus, so a field left with `esc`
  stays without the keys, a field typed in keeps its text cursor, and an
  open note stays open with its text cursor while its question shows,
  also where its row is gone; the part of the question's area scrolled
  to for that row (section 7.4); the context pane's focus
  and the full-screen view while the same entry shows; and the scroll
  position of every entry that reads as before (section 8.1). A row
  that is gone, such as an own answer turned off, gives way to the row
  in its place, or the last one when fewer are left, which is entered as
  if the cursor moved there. In a session not on screen yet, a cursor
  still on the row its question opened on goes to the row the question
  opens on in the new file (section 7.6). For a session the person has
  had on screen, the message "<title> changed on disk and was reloaded" says so, with the
  id for a session without a title. A session counts as on screen from the
  first frame that shows it without an overlay or the dialog of an invalid
  session over it. A session not on screen yet, such as one waiting behind
  the session being answered, is reloaded without the message, as the
  person never had it on screen and "was reloaded" tells them nothing. A
  session reloaded after it showed, while the confirmation of a finished
  session still covers its message, loses the message with the next key,
  which clears both. An
  open intro overlay closes when the new file has no intro. A session
  list open while a session leaves keeps its cursor on a waiting
  session, and closes when none is left.
- A session the asker withdrew (section 5.10) leaves like any session
  that leaves the inbox, and a notice names it with its title, or its id
  for a session without a title, cut like the confirmation of section
  7.8:

      ↩ withdrawn "Release 0.2.0" by the asker
      ! ↩ withdrawn "Release 0.2.0" by the asker, with your answers so far
      ! ↩ withdrawn "Release 0.2.0" by the asker; your answers to it are dropped

  The first is information. The second, a warning, shows when the
  result carries a `draft`, so what the person entered went to the
  asker. The third, a warning, shows when the TUI held answers the
  result does not carry, as when the person typed while the withdrawal
  ran, or when the person had only cleared questions (section 4.3),
  which `draft` does not carry. An untouched default is no answer here (section 4.3). A session
  withdrawn while the person wrote one of its fields in their editor
  gets the form of section 7.7, a warning that names the kept file
  first, with the same endings. Only a session the person has had on
  screen, in the sense of the reload message above, one they entered
  answers into, or one whose result carries a `draft` gets a notice.
  One that only waited in the queue leaves without a word, as one
  withdrawn while asqr was not running does, so the status line keeps
  what it shows. When several leave at once, the last one's notice
  shows. A session replaced by `ask --replaces` whose draft was carried
  over (section 5.5) gets an information notice in place of the first
  three, as the new session shows the answers:

      ↩ "Release 0.2.0" was replaced by "Release 0.2.1"; your answers carried over

  The notice names a session that arrived in the same scan of the inbox
  and continues the draft of the one that left. A notice stays the
  warning when it names a kept file, and when the session held changes
  that no saved draft had, as after keys that failed to save while the
  queue was busy (section 5.6). A scan that sees the session gone while
  the drafts lock is held and no session has arrived leaves the notice
  for the next scan, which the new file's arrival triggers or, once the
  lock is free, the look at the other queues every 5 seconds (ADR 107).
- A session colliding with an unread result (section 5.7) and a failure
  to write a draft or a result trigger a notice. A failure never ends
  asqr; answers stay in the TUI.
- An invalid session file answered with an error (section 5.8) shows in
  a dialog framed in the warning colour, also when no session is
  waiting (ADR 49): its title names the session, and each error of the
  file stands on a line of its own behind a `•`, wrapped under its
  start. Errors that do not fit the screen are left out whole, and a
  last line counts them. The dialog leaves the status line and the key
  bar free; the status line says "<id> is invalid and was answered with
  an error" while the dialog shows. When several files fail in one
  scan, their dialogs show one after another, each closed by a key
  (section 7.6). A key pressed while the dialog waits but no frame
  showed it, as under the message of a terminal too small for asqr,
  acts on the session as it would without the dialog, and the dialog
  shows on the next frame with room for it.
- Every notice and message has a kind, which gives it its colour in the
  status line (ADR 38):
  - error, red, after a `✗`: an operation failed and nothing was done,
    such as an inbox or a session file that cannot be read, a draft or a
    result that cannot be written, also while the queue is busy (section
    5.6), or an image that cannot be opened;
  - warning, yellow, after a `!`: asqr refused an action or set
    something aside on purpose, such as a refused key or paste, a
    session archived next to an unread result, an invalid session
    answered with an error, a submit not sent because the file
    changed on disk, or a withdrawn session the person had entered
    answers into;
  - information, the text colour: plain news, such as a session file
    reloaded after it changed, a session rejected, or a session
    withdrawn;
  - success, green: a session was sent (section 7.8).

### 7.10 Markdown

The intro, question texts, option labels and option descriptions
(section 3.1) and Markdown entries (section 8.7) render the same way
(ADRs 34, 35, 55 and 57); a Markdown entry above 1 MiB shows as plain
text instead (section 8.7):
headings bold
(level one also italic and underlined, level two underlined), emphasis,
inline code in yellow, lists with bullets, task lists with `☐` for an
open task and `☑` for a done one, which is dim apart from the items
nested under it, quotes in the style of the text around them behind a
blue bar, callouts (see below), links underlined with their URL dimmed, tables whose cells
keep the styles of running text, rules, and code blocks highlighted
when the fence names a language. A link written as a reference
(`[text][ref]`) shows like an inline one. A footnote definition shows at
the end of the text, in the order the footnotes are referenced, and one
that nothing references does not show. A footnote that only footnotes
that do not show refer to, or only the alt text of an image, does not
show either, and such a reference draws no note. A footnote reference
shows its number dimmed in square brackets after the text it follows,
and the footnote at the end starts with the same number. Numbers count
from 1 in the order of the first reference that shows, whatever the
labels are. A task item
with no text shows its box alone. Quotes, callouts and lists nested so
deep that a line would keep little room for its text stop indenting
further.

- Each text renders at the width it gets: a question text at the
  question's width, which stops at the reading width; the intro at the
  header's width; an option label in the columns after its number, or
  below it in a very narrow pane (section 7.2), and in the review for
  the room its line leaves, on one line (section 7.8); an option
  description in the columns from where it starts to the end of the
  line, beside its label or below it (section 7.2); a Markdown entry at
  the pane's width.
- Should the Markdown parser panic on a text (ADR 99), the text shows
  as written: its lines unstyled, wrapped to the width it gets, with no
  note. The log gets one warning for the text. A Markdown entry shows as
  plain text below a note instead (section 8.7).
- A quote whose first line starts with a marker, `[!` and a type up to
  the first `]` right after the `>` and at most one blank, shows as a
  callout: a heavy bar `┃` on every line, and as its first line a symbol
  and a bold title. The five kinds of GitHub's alerts have a symbol and
  a colour for the bar, the symbol and the title:

  | Marker         | Symbol | Colour  | Title     |
  |----------------|--------|---------|-----------|
  | `[!NOTE]`      | `●`    | blue    | Note      |
  | `[!TIP]`       | `◆`    | green   | Tip       |
  | `[!IMPORTANT]` | `■`    | magenta | Important |
  | `[!WARNING]`   | `▲`    | yellow  | Warning   |
  | `[!CAUTION]`   | `✕`    | red     | Caution   |

  Any other type, such as `[!FOO]`, is a neutral callout: `○` and the
  type as its title (`Foo`), in the text colour. The letter case of the
  type does not matter. Text after the marker is the title in place of
  the kind's name, as inline Markdown. The body follows on the next line,
  without a blank line between, in the style of the text around the
  callout. A callout nests in quotes, callouts and list items, its bar in
  the order of the nesting. Quotes whose marker has text glued to it
  (`> [!NOTE]text`, `> [!NOTE](url)`), has more than one blank or a tab
  after the `>`, or is not on the first line stay quotes.
- A table that fits the width it gets shows in a box whose columns
  follow the alignment of the delimiter row, a column without one with
  its header centred and its data left-aligned. No word breaks inside
  the box. A table that would have to break a word to fit, a long URL
  included, or that does not fit at all, shows as records instead: one
  for each data row, or one of the names alone for a table without any,
  with a line for each column that holds the column's name from the
  header row in bold and dim and then the row's cell, and a rule across
  the width between two records. The values stand beside the names,
  padded to the widest name, a long value wrapping with its further
  lines under its first; where that would break a word that fits under
  a name, every value of the table stands under its name instead, two
  columns in. A word wider than its room breaks between characters, a
  character and the marks on it, such as `ﾞ`, kept together, and each
  piece keeps its style, so a link's URL stays dim.
- A line wider than the width the text gets, such as a line of a code
  block, a long URL in running text, or a line of a record where a
  single wide character gets less room than it takes, wraps: each
  further row repeats the blanks and the bars of quotes and callouts the
  line starts with, then blanks in
  place of a list item's `•`, `☐` or `☑`, or its number with the box
  after it, or a callout's symbol, then a dim `↪`, then the rest. Where
  that leaves no room for
  a wide character after the `↪`, the further rows start with the `↪`
  alone, and where not even that fits, the line breaks without one. A
  number counts as an item's
  only at the start of the line, after the bars of quotes and callouts,
  so a line of code
  such as `1. x` in a code block stays code. A wide character that would
  cross the end of a row starts the next one. Nothing is cut, and
  nothing scrolls sideways. Tabs in code blocks expand to stops of 4
  columns.
The text fields and Markdown entries differ in two rules:

- In the text fields, a single newline breaks the line, and a blank line
  starts a new paragraph. Inside a list item the next line starts under
  the item's text, inside a quote behind its bar. Code blocks keep their
  lines, and inline code shows a newline as a blank. Raw HTML shows as written, in the style of the
  text around it, so `Vec<String>` stays as it is. An HTML block keeps
  its lines as they are, comments included. An autolink such as
  `<https://example.com>` is a link.
- Markdown entries are documents and keep CommonMark's rules: a single
  newline joins the lines, and raw HTML is left out.

The intro under the title shows these styles in the text colour, as
the `i` frame does.

### 7.11 A finished session shown again

A finished session of the archive (section 5.1) opens in the screen of
section 7.2 with its answers filled in and nothing writable. It opens on
the first question and its last tab is `Result`, where the review of a
live session has `Review`.

- `space`, `1` to `9`, `n`, `backspace`, `L`, `w`, `,`, `ctrl-g`, typing
  and paste do nothing, no field takes the keys, and no key saves a draft
  or sends a result. `enter` moves to the next question and, from the
  last, to `Result`, where it does nothing; on the `Result` tab it still
  opens a question from the list. Moving between questions and rows,
  `tab`, `o`, `z`, `s`, `i`, `?`, `q` and `ctrl-c` keep their meaning.
- The answers are those of the result that answers the session: a
  `submitted` or `cancelled` result's, or the unsent `draft` of a
  `withdrawn` one. A question the person skipped shows no pick, also where
  it has a default. An `error` result, or no result, leaves the session
  empty.
- The title bar reads `asqr ◷ read-only` followed by the title, the mark
  in the warning colour without a fill. It is part of the bar, so every
  state of the screen shows it. At the right end, dim, stand `<queue> ·
  replay <REF>` and, while sessions wait in the queue, ` · <n> waiting`;
  where the bar is too narrow the queue and the reference go before the
  title is cut, and the count stays.
- The status line at rest is in the warning colour: `◷ replay · sent Thu
  29 Oct 16:41 · read-only · only your answers stand out`. `rejected` and
  `error` replace `sent` for those results, `withdrawn` ends in `dim is
  your unsent draft`, and a session without a result reads `no result,
  archived <time>`. While sessions wait it ends in `<n> waiting, answer in
  the asqr that watches the queue` instead. A notice replaces the line for
  as long as it lasts.
- The options the person did not pick are dim and the pick keeps its
  `(•)` or `[x]` in the primary colour. The cursor still moves over every
  option, so the context of each shows, and the row under it keeps the
  focus fill. For a withdrawn session everything the draft picked is dim
  too, and the picked option ends in `◀ draft`, as a default ends in `◀
  default`.
- The tab of the result carries `✔`, or `↩` for a withdrawn session. It
  opens with one line on how the session ended (`Sent <time>`, `Rejected
  <time>`, `Ended in an error <time>`, `Withdrawn <time>, the answers
  below were never sent`, or `No result answers this session`), then
  lists every question with its answer as the review of section 7.8
  does, the tally of answered, skipped and defaulted questions, and the
  session's note, a dash where there is none. A rejected session adds the
  reason. There is no Submit button and no field.
- A file the session showed is drawn from its kept copy and named in the
  pane's header by the name it had. Where the archive holds no copy to
  show, a card stands in its place, with the original path: a red card for
  a file that was missing or unreadable when the session finished (`no
  copy, no fingerprint`, or the reason), a warning card for a file that
  was not kept (size, modification time and the first and last digits of
  the SHA-256, and why where it was too large), a warning card for a path
  the archived session names without any record (`Not recorded: this
  session was archived without its files`), and a red card for a kept
  copy that is gone from the archive or does not hash to its name. A
  replay never draws the file at the original path in place of these.
  A diff shows the card of its first side that has no good copy.
  `o` opens an entry only when every file it names is a kept copy;
  otherwise it says that the archive kept no copy.
- The pane's bottom rule says what became of the file after the lines
  shown: `kept copy · 213 KB · d details`, `no copy · d details`,
  `fingerprint only · d details` or `damaged copy · d details`.
- `d`, from the question or from the pane, opens a frame with where the
  kept copy lies and the bundle it is stored in, the original path, the
  size of the original and of the copy in bytes, the modification time and
  the SHA-256 of the original and of the copy. Any key closes it. It opens
  only for an entry that names a file the archive recorded; for a diff it
  describes the first side that has no good copy and does not open when
  both sides are kept.
- The key bar names `↑/↓ move`, `←/→ question`, `d details` where the entry
  shown has a recorded file, `tab context` where a pane shows, `? help` and
  `q quit`. The help lists the keys of a replay.

## 8. Context

### 8.1 The context pane

Context appears only when a question or one of its options has some
(section 3.3).

- The option under the cursor shows its own context, so the person can
  browse the options before picking; this holds for `single` and
  `multi`. Every other row, and an option without context, shows the
  question's context, or nothing when the question has none.
- The room for the context stays while the cursor moves, also when the
  current row shows none, so the layout does not jump.
- The context pane goes beside or below the question, or shrinks to a
  one-line hint, by the terminal's size and `--layout` (section 7.4).
  Its keys are in section 7.6.
- The pane stands on a ledge (ADR 54). Its first line is a dim rule
  with the entry's name set into it in bold: its `title`, or the file
  name of its `path` (a diff's `name`), or its kind, `code`, `markdown`,
  `ansi` or `diff`, when it has neither. Beside the question the rule reads
  `╭─ name ─────` and turns down into a dim `│` along the pane's left
  edge, and the content starts two columns right of it. Below the
  question it reads `── name ─────`, without an edge, after a blank row.
  Either way the rule runs on to the pane's right edge, and a name
  longer than it leaves room for is cut with `…`.
- The pane's last line is a dim bottom rule: `╰──── 1–31 of 58 · tab ─`
  beside the question, `──── 1–31 of 58 · tab ──` below it. When the
  entry is taller than the pane, it says which lines show, such as
  `4–15 of 120`. When the entry is taller or wider than the pane and the
  pane does not have the focus, it also names `tab`, as in
  `1–10 of 31 · tab`, or `tab` alone for an entry that is only wider:
  on a narrow terminal the key bar leaves out its `tab` hint early
  (section 7.2). Where the rule has no room for it, the `tab` goes
  first. When the entry fits, the rule carries no text and runs solid to
  the pane's right edge. A row without context leaves the pane empty,
  its ledge included (ADR 31).
- While the pane has the focus, its name shows the focus fill, its
  blanks included, and its rules and edge turn yellow; the position
  stays dim.
- The full-screen view (`z`) shows the pane with the ledge it has beside
  the question: `╭`, left edge and `╰`. An image with a caption shows
  alone there, apart from the first step from the one-line hint
  (section 7.6).
- Below the header, a viewer shows the entry (sections 8.4 to 8.8).
- Every entry keeps its scroll position while its session waits: moving
  to an option with another entry shows that entry where the person
  left it, or at its top the first time, and coming back restores the
  first one's. Rows that show the question's entry share its position.
  A replaced session file keeps the positions of the entries it leaves
  as they were and starts the others at their top (section 7.9).

### 8.2 Loading

- asqr reads, highlights, renders, decodes and scales an entry apart
  from drawing the screen, so keys keep working while it loads (ADR
  46). The pane waits up to 100 ms for the entry it shows; one that
  takes longer shows
  a dim `loading…` in the middle of the pane, below the header that
  names it, until it is ready. A new size of the pane, also the `z` view,
  lays the entry out again the same way, and so does switching a diff
  between unified and side by side. While a key, a paste, a resize
  or a quit waits to be handled, the pane does not wait and shows
  `loading…` at once, so holding a key moves over slow entries without
  stopping on each. While the pane shows `loading…`, its scroll keys
  move nothing, and the entry keeps where the person left it.
- asqr keeps what it loaded for three questions: the previous, the
  current and the next one, with the question's entry and every
  option's. While a question shows with its pane, asqr loads the
  entries of that window ahead: the one shown first, then those of the
  question's other rows, starting below the cursor, then those of the
  next question and of the one before. Everything else goes, also an
  entry that was shown, and coming back to it loads it again. Nothing
  loads ahead for the `z` view, the one-line hint or a question without
  context. An entry loaded ahead before the pane changed its size may
  show `loading…` when it is shown.
- A load that is no longer shown runs to its end, and what it loaded is
  kept while it is inside the window. Coming back to an entry whose load
  still runs waits for that load instead of starting another.
- An entry's files are read when the entry is loaded; both sides of a
  diff are.

### 8.3 Entries asqr cannot show

An entry asqr cannot show draws a card in place of its content (ADR
49): a frame with rounded corners in red, inside it `✗` and the reason
in bold red, a blank row, the file name, and the folder on the rows
after it, dim. The reason is worded as the system or the image decoder
gives it, or as asqr's own checks say it: "relative path", "not a
regular file", "binary file", "image file larger than 64 MiB". The
folder shows the home folder as `~` (section 6.2) and breaks after a
`/`, a part longer than a row where the row ends; the path is never
shortened. The card is as wide as its text, at most 60 columns, and
centred in the pane; a card taller than the pane starts at its top and
scrolls. The pane's header shows a red `✗` before the entry's name; the
one-line hint shows no mark.

Which files get a card:

- Every kind: a relative path (a path is never resolved against the
  working directory, section 3.3), a missing or unreadable file, and a
  path that is not a regular file, such as a directory or a FIFO. A file
  that turns into a FIFO between asqr's check of its path and its
  opening shows the card of a path that is not a regular file.
- Code, Markdown, ANSI entries and diffs: a binary file (one with a NUL
  byte). For a diff, the card shows for the first side that fails, its
  reason after `old side: ` or `new side: `.
- Images: a file that cannot be decoded, and an image file larger than
  64 MiB, which is not read; a file that grows past that while asqr
  reads it is refused the same way. A broken image never becomes an
  error result.

For code, Markdown, ANSI entries and diffs:

- Bytes that are not UTF-8 show as `�`. A code, Markdown or ANSI entry
  without any text shows a dim "empty".
- Of a file longer than 8 MiB, only the first 8 MiB are read. A dim
  "first 8 MiB shown" heads the content and a dim "… the rest is cut
  after 8 MiB" ends it, so the end of what shows does not pass for the
  end of the file. In a diff, the rest of the other side then shows as
  removed or added. When the 8 MiB limit falls between the `\r` and the
  `\n` of a line end, the read stops before the `\r`, so the note on
  line endings names no `CR` end the file does not use.
- A text of more than 500,000 lines, inline or in what is read of a
  file, shows its first 500,000 lines. A dim "first 500,000 lines
  shown" heads the content and a dim "… the rest is cut after 500,000
  lines" ends it. A line ends at `\n`, `\r\n` or a lone `\r`; in an ANSI
  entry only at `\n`. An image's caption is cut the same way. Each side
  of a diff counts on its own. The notes do not name the side; a diff
  whose sides are cut by different limits shows the notes of both,
  those of 8 MiB first. A Markdown text or a caption whose first 500,000
  lines are blank shows only the two notes.

### 8.4 Lines of source

Code entries, ANSI entries and diffs show lines of source:

- Lines do not wrap. A line wider than the pane ends in a dim `›`, and
  the pane scrolls sideways (section 7.6) while the gutter (and in a
  diff the sign) stays in place. Scrolled sideways, a line whose hidden
  start holds more than blanks begins with a dim `‹`. Each marker takes
  a column of the line, and a wide character that would cross into it
  shows as blanks.
- Tabs expand to the next stop of 4 columns, counted from the start of
  the line. Any other control character shows as its picture from
  Unicode's Control Pictures block, such as `␛` for escape; the C1
  controls, which have none, show as `�`.

### 8.5 Diffs

- asqr computes the diff from the old and the new text, line by line
  (ADR 33), and shows it unified by default: hunks with 3 unchanged lines of context around
  each change, and a dim line of `┈` between two hunks. A dim gutter
  holds the old and the new line number, followed by the sign: `-` for
  a removed line, `+` for an added one, a blank for an unchanged one.
- A removed line shows in a red fill and an added line in a green fill,
  across the pane's width with its numbers and sign, side by side
  across its column: reversed video of
  the terminal's red and green, so its theme decides the shades. A
  changed line shows as its old version removed and its new version
  added, each whole in its fill, with nothing marked inside the line and
  without syntax colours.
- A diff without `old` starts with a dim "new file", one without `new`
  with "deleted file"; when that file is empty, "empty file" follows.
  Two sides with the same text show "no changes".
- A last line without a newline gets a dim "no newline at end of file"
  below it, but only when the other side ends with one: the removed and
  the added line would look the same otherwise.
- Lines compare without their line ends: `\r\n` and a lone `\r` count
  as `\n`. When the two sides use different line ends, a dim note says
  so once and names the ends of both sides, as `line endings differ:
  old CRLF, new LF`, above the hunks or below "no changes". `CRLF` is
  `\r\n`, `LF` is `\n` and `CR` a lone `\r`. A side with ends of several
  kinds is `mixed` with each kind, as `old mixed CRLF and LF`. Like
  every note, it is cut at the pane's edge. A side of a single line
  without a line end differs from neither.
- Unchanged lines are highlighted in the diff's language (section 3.3)
  with the 8 colours of the terminal's palette, like a code entry. They
  take their colours from the new text, highlighted from its first line
  on, so a hunk that starts inside a comment or a string shows it as
  one. A new or deleted file, all of whose lines are changed, shows no
  syntax colours. A diff whose two sides together are longer than 1 MiB
  shows without highlighting. Highlighting covers the first 50,000 lines
  of the new text (ADR 95): an unchanged line after line 50,000 shows
  plain, and a dim "no highlighting after line 50,000" stands before the
  first such line. The note shows only when highlighting coloured lines
  before the limit, and it never comes between the removed and the added
  lines of a change.
- `s` shows the diff in the other layout than the one it shows: side by
  side where it shows unified, unified where it shows side by side (ADR
  70). It works in the focused pane, in the full-screen view and on the
  question's rows, not while a field or a note takes the keys, where it
  types. A diff shows first in the layout the `diff_layout` setting
  names, unified by default (section 5.2). The switch holds for that
  entry while it shows, as the full-screen view does: once another entry
  shows, it ends, and the diff shows in the layout of the setting when
  it comes back. A change of the setting does not move a diff that was
  switched. A replaced session file keeps the switch while the same
  entry shows. asqr does not keep it when it quits.
- Side by side, the old text shows in the left column and the new text
  in the right one, with a dim `│` and a blank between them, so a line
  number of the new column never touches the line; the left column
  takes the smaller half of what they leave. Each column has its own
  gutter:
  its side's line number and the sign. An unchanged line shows on both
  sides, its old number left and its new number right, highlighted on
  both as in the unified diff. In a run of changed lines, the first
  removed line faces the first added one, the second the second, and
  where one side has more lines, blank rows face the rest. "no newline
  at end of file" takes a row of its own under its line, in that line's
  column, facing a blank. The separator between hunks and every other
  note run across both columns.
- Both columns scroll sideways together, as far as the line that runs
  furthest past its column needs, and each column marks its cut lines
  with its own `‹` and `›`.
- Switching keeps the line at the top of the pane at the top: a removed
  or added line that faces another shows from the row of the two, and
  switching back before scrolling shows the line the switch started
  from.
- Side by side needs room for two columns, each with its gutter and at
  least 8 columns of text, and the divider with its blank. In a narrower
  body the diff shows unified, and `s` says "too narrow for side by
  side; z shows it full screen", in the full-screen view "too narrow for
  side by side". A diff switched side by side whose body becomes too
  narrow, such as on a smaller terminal, shows unified and keeps the
  switch, so it shows side by side again once two columns fit. `s` there
  turns the switch off and says "too narrow for side by side, switched
  to unified; z shows it full screen", in the full-screen view "too
  narrow for side by side, switched to unified". `s` back to unified
  always works. On an entry that is no diff, `s` says "only a diff shows
  side by side", on a diff that cannot be read "this diff cannot be
  shown side by side", and where no entry shows "nothing to show side by
  side here". Beside the one-line hint (section 7.4), `s` switches the
  diff and says "side by side shows with z".
- While the focused pane or the full-screen view shows a diff that `s`
  can switch, the key bar names `s  side by side`, or `s  unified`
  while it shows side by side, before `?  help`. A diff that shows
  unified because two columns do not fit names no `s`, also while the
  switch is on. The help of the pane and of the full-screen view lists
  `s  a diff side by side or unified`.
- The pane shows the hunks only, never the whole file.
- Computing a diff may take up to a second. Past that, asqr shows a
  diff that is still correct but may mark more lines as changed than
  needed.

### 8.6 Code

- A code entry (ADR 34) shows its text exactly as written, highlighted
  in its language (section 3.3) with the 8 colours of the terminal's palette,
  so its theme decides the shades. Without a language, or with one asqr
  does not know, the text is plain. A file name without an extension,
  such as `Makefile`, counts as a whole, and a `.md` file shows its
  source. A code entry longer than 1 MiB shows plain, without
  highlighting. Highlighting covers the first 50,000 lines (ADR 95): a
  dim "no highlighting after line 50,000" follows line 50,000 and the
  lines after it show plain, where highlighting coloured lines before the
  limit. A line ends at `\n`, `\r\n` or a lone `\r`.
- A dim gutter holds each line's number.

### 8.7 Markdown entries

A Markdown entry (ADR 34) shows rendered as section 7.10 describes,
wrapped at the pane's width, without a gutter and without sideways
scrolling.

A Markdown entry above 1 MiB (ADR 94) is not rendered. It shows as plain
text, the whole of what is read of it (section 8.3), below a dim "over
1 MiB: shown as plain text". Each line wraps at the pane's width behind a
dim `↪`; a continuation repeats the blanks the line starts with and no
list marker, since plain text has no list items. Tabs and control
characters show as in section 8.4. The size counts the text as given:
inline, its length; from a file, the bytes read, before the 500,000-line
limit cuts them and before bytes that are not UTF-8 become `�`. A text
that those steps make longer than 1 MiB shows as plain text as well. The
dim notes of a cut (section 8.3) follow the note on plain text. A text of
blank lines only shows "empty", or the notes of its cut. An image's
caption follows the same rule. The warning for such an entry (section
3.4) says it shows as plain text.

Should the Markdown parser panic on a Markdown text (ADR 98), the text
shows as plain text the same way, below a dim "Markdown failed: shown
as plain text", which comes before the notes of a cut as well. The panic does not end asqr and
reaches neither the terminal nor the screen; the log gets a warning. An
image's caption follows the same rule. `ask` and `validate` give no
warning for it.

### 8.8 Images

- Terminals that support the Kitty graphics protocol (Ghostty, kitty),
  the iTerm2 protocol (iTerm2, WezTerm) or Sixel show images inline.
  Terminals without any of these get a coarse block rendering.
- asqr decodes PNG, JPEG, GIF (first frame only), WebP, BMP, TIFF, ICO,
  TGA, PNM, QOI, DDS, OpenEXR, HDR and farbfeld. It detects the format
  from the file's content, and from the extension when the content does
  not match a known signature. SVG and AVIF are not decoded.
- The protocol is detected once at start, by querying the terminal. A
  terminal that answers nothing within 5 seconds gets the block
  rendering, also where its environment names a terminal with the
  iTerm2 protocol. A terminal that accepts the Kitty query but is known
  to lack the Unicode placeholders asqr draws Kitty images with, by the
  name it gives itself (iTerm2, WezTerm, Konsole, Contour, Zellij), gets
  another protocol it answered with, or the block rendering. Konsole
  always gets the block rendering.
- When the query got no answer within its 5 seconds, or inside tmux
  with more than one client attached, whose terminals each answer,
  asqr discards what arrives on its input before it reads keys, until
  150 ms pass without a byte and for at most 1 second. Keys typed in
  that time are lost. An answer that begins later reaches asqr as typed
  keys, where its digits can pick options.
- An image is scaled to fill the pane as far as its proportions allow,
  a small one included, and so is the `z` view, apart from the rows a
  caption takes. An image entry with `enlarge: false` (section 3.3)
  keeps its natural size in both, and only shrinks when it does not fit.
- An image entry with a caption (section 3.3) shows the caption under
  the image, after a blank row, wrapped at the pane's width and rendered
  as a Markdown entry is, plain above 1 MiB (section 8.7). The image is scaled to the rows
  the caption leaves, so image and caption always show together and
  nothing scrolls. Where that leaves the image fewer than 3 rows, the
  pane shows the caption alone under a dim `z shows the image` and a
  blank row, and scrolls only where the caption is taller than the pane.
  An image that cannot be shown puts its card (section 8.3) in the
  image's place, at the card's height, and card and caption scroll
  together where they do not fit. A caption that renders to nothing,
  such as an HTML comment, leaves the image as without one. Only from
  the one-line hint does `z` still count it as a caption: the
  full-screen view shows the image with `z  image` in the key bar, the
  next `z` the same image alone and the one after that leaves.
- asqr scales an image to its cells with a filter that mixes the pixels
  each one covers. Under the Kitty protocol, an image asqr enlarges by
  at least a common divisor of the cell's width and height above 1 is
  scaled into its cells' pixels divided by the largest such divisor,
  and the terminal enlarges it by that divisor (ADR 80): with cells of
  15×39 pixels, an image enlarged 3 times or more goes out at a third of
  its cells' pixels. An image the protocol fails to encode stays empty,
  and the log says why, once.
- Under the Kitty protocol, with `ASQR_LOG=debug` (section 5.2), each
  frame that sends an image logs the bytes it sent, how long the frame
  took and how long writing it took. The log line of the detected
  protocol says whether asqr compresses Kitty images.
- An image entry is read when it is loaded and kept while it is inside
  the window (section 8.2): asqr keeps the file as it read it, not its
  decoded pixels, and decodes it again only when it is to show at
  another size in cells; a pane that changes size but leaves the
  image's cells as they were decodes nothing. Code, Markdown, ANSI and
  diff entries keep what asqr derived from them (ADR 31).
- asqr asks the terminal for focus reports (section 7.1). Under the
  Kitty protocol behind a tmux pane with `allow-passthrough on` (section
  8.9), asqr loads every image a frame showed again behind `loading…`
  and sends it as it is next shown once its terminal regains the focus;
  an image loaded ahead and not shown yet has sent nothing. Behind a
  tmux pane with `all`, it does so only when an image it sent since the
  last focus gain may have been lost (ADR 110): one sent while asqr had
  no focus and no tmux client showed its session (asqr asks tmux after
  such a frame), one sent less than a second before a focus loss, one
  sent without the focus less than a second before the focus gain, or
  any one sent since the last gain when the gain follows no loss. Such
  a resend reads the image's file again. Elsewhere the terminal keeps
  what it got, and regaining the focus changes nothing.
- Closing the help, the intro or the session list over an image entry
  draws the whole screen afresh under Sixel and iTerm2, which leave the
  cells under the image to the terminal. Half blocks and the Kitty
  protocol fill those cells with every frame and need no full redraw.
  Under the Kitty protocol, an overlay hides only the cells of the
  image it covers, also for an image first sent while the overlay is
  open (ADR 48).
- Under the Kitty protocol, asqr asks the terminal to delete an image
  of an entry once the screen no longer needs it, after the next frame:
  when the image was sent again on regaining the focus or under a new id
  at another size, when its entry was replaced, or when its session
  left. Where regaining the focus sends the images again, it also writes
  the deletes since the last time again (section 8.9); behind `all` it
  writes them again also where only deletes may have been lost, by the
  rule above. On quitting, also
  after a panic, asqr deletes every image it sent and has not deleted
  yet, before it leaves the alternate screen (ADR 42).
- The character U+10EEEE, which the Kitty protocol reserves for image
  placeholders, shows as `�` wherever text puts it on the screen, in an
  entry, a question, a typed answer or any other text, under every
  protocol (ADR 67). Only the cells of the image a frame shows hold it.
  Answers and notes keep the character as typed.

### 8.9 tmux

- Inside tmux, inline images and OSC notifications need
  `set -g allow-passthrough all`. Without passthrough, asqr falls back
  to the block rendering and the bell. Notifications inside tmux go out
  in tmux's passthrough wrapper.
- With `on`, tmux passes sequences only while asqr's pane is visible: a
  Kitty image first shown while the pane is hidden stays empty until the
  pane gains the focus again, which asqr only learns when tmux forwards
  focus reports (`set -g focus-events on`). tmux with `on` also drops
  Kitty deletes while asqr's pane is hidden, so asqr writes them again
  on regaining the focus (section 8.8).
- With `all`, tmux passes sequences from a hidden window too, but only
  to clients whose session holds asqr's window: while the client shows
  another session, or no client is attached, what asqr sends is lost.
  asqr sends such images and deletes again when its pane gains the
  focus again (section 8.8, ADR 110), which also needs
  `set -g focus-events on`. tmux takes a change of `focus-events` for
  attached clients only after they detach and attach again. Where images
  go out under the Kitty protocol behind tmux and tmux says
  `focus-events` is off, the status line shows "set tmux's focus-events
  on, or images may stay blank" at start, unless another notice holds it
  (ADR 111).
- Under the Kitty protocol inside tmux 3.4 or later, asqr sets
  `allow-passthrough all` for its own pane while it runs, so its images
  and their deletes pass from a hidden window too (ADR 44). Sixel and
  iTerm2 images keep the pane's setting: from a hidden pane they would
  paint over the window that shows.
- Inside tmux, asqr asks tmux whether passthrough is on for its pane,
  whether a client is attached and whether a client shows the pane, and
  queries the terminal only when all three hold: otherwise the query
  gets no answer and holds up the start for its whole wait. A pane no
  client shows at start gets its images as blocks until asqr restarts.
  With more than one client attached, asqr discards late answers to the
  query (section 8.8).
- The query itself finds tmux (ADR 119): tmux answers the first round of
  it, and asqr then queries the terminal through tmux's passthrough. That
  also holds without `TMUX`, as after ssh from a tmux pane, where asqr
  cannot ask that tmux about its pane. Such a tmux counts as having
  passthrough `on` (section 8.8). Where that tmux passes nothing on, as
  from a pane with `on` that is hidden at start, the start waits the
  query's 5 seconds and images show as blocks.
- tmux takes the first round of the query for the pane's title. In a
  tmux pane, or where `TERM` starts with `tmux` or `TERM_PROGRAM` is
  `tmux`, asqr pushes the title before the query and pops it after, also
  under `--no-title`.
- When tmux answered, the pane's `allow-passthrough` is set to `on` while
  asqr detects the protocol. In a tmux pane, or where `TERM` or
  `TERM_PROGRAM` names tmux, asqr reads the pane's own value before the
  query (`tmux show-options -p`) and puts it back once detection is done,
  or unsets it again when the pane had none of its own. Where asqr sets
  `all` for Kitty images, it puts the value back when it quits instead,
  after it deleted its images. Without a tmux server, or with a tmux
  before 3.3 that has no such option, there is nothing to put back, and
  asqr sets no `all`.
- Known limitation: the pane's passthrough is on while the query runs,
  or `all` while asqr runs, and asqr killed in that window leaves it so.
- Known limitation: after ssh from a tmux pane with a `TERM` that does
  not name tmux, the query finds tmux, but asqr does not expect it. The
  pane's title then stays what tmux took from the query, where asqr sets
  none itself.
- Talqi's glyphs inside tmux follow the client's terminal (section 7.5),
  and so does the progress, which goes out in the passthrough wrapper;
  the terminal title goes to tmux plainly (section 7.9).

### 8.10 Text with ANSI colours

- An `ansi` entry (ADR 56) shows its text in the colours and attributes
  its SGR sequences set: bold (`1`), dim (`2`), italic (`3`), underlined
  (`4`, also `21` and the underline styles `4:1` to `4:5`, all drawn as
  a single underline), reversed (`7`) and crossed out (`9`), each
  switched off by `22` (bold and dim), `23`, `24` (`4:0` too), `27` and
  `29`. The
  named colours, `30` to `37` and `90` to `97` and the backgrounds `40`
  to `47` and `100` to `107`, are the slots 0 to 15 of the terminal's
  palette, so they follow the person's theme. `38` and `48` take `5;n`
  for slot `n` of 256, where the slots 0 to 15 are those of the named
  colours, and `2;r;g;b` for an RGB colour, written with `;` or `:`; the
  colon form also takes a colour-space number after the `2`, as in
  `38:2:cs:r:g:b`, which asqr ignores.
  `0`, or no parameter, resets everything, `39` and `49` the colours. A
  style holds until a sequence changes it, across line ends too.
- Every other parameter is skipped: blink, hidden, fonts, overline, the
  underline colour `58` with its arguments, and a parameter with
  subparameters other than those above. A colour out of range or cut
  short is skipped as well.
- Every other escape sequence is dropped and leaves no mark, so an entry
  cannot change the screen outside its text: cursor movement, erasing,
  window titles, hyperlinks and every other OSC, DCS, SOS, PM and APC
  string with its contents, and SGR sequences with a private marker,
  such as `ESC [ > 4 ; 2 m`, an intermediate byte, or more than 32
  numbers. A sequence ends at its final byte; a control character inside
  an escape or a CSI sequence acts as outside it, a line end ending the
  line, and a non-ASCII character inside a sequence is dropped. A string
  runs to its terminator, as in a terminal, line ends included, so after
  an unterminated one the text shows again after the next escape
  sequence, or after a CAN or SUB. A
  sequence cut short at the end of the text is dropped.
- Lines do not wrap and scroll sideways (section 8.4); there is no
  gutter. Tabs and control characters show as in section 8.4; a `\r` at
  the end of a line does not show.
- Under `NO_COLOR` the entry shows without any colour, RGB colours
  included; its attributes stay.

## 9. Agents

Agents are the main askers. asqr ships a skill for them (ADR 6).

The skill lives in the repo in the directory `skills/asqr/` in the Agent
Skills format: `SKILL.md`, the core, with `name`, `description` and
`metadata` frontmatter and a plain Markdown body, and the parts `context.md`,
`withdrawing.md` and `patterns.md` under `references/` (ADR 82). All
four are compiled into the binary, so `asqr skill` prints the core that
matches the asqr that runs it, and `asqr skill <part>` prints one part,
such as `asqr skill context`. An unknown part is a usage error (exit 2)
that names the parts and says that `asqr skill` prints the skill of
this asqr. An agent told to use asqr can read the skill this way, so
installing it is possible but in most cases not needed. `asqr skill
--install <dir>` takes a skills root, replaces `<dir>/asqr/references/`
whole with the parts, then writes `<dir>/asqr/SKILL.md`, and leaves any
other file in `<dir>/asqr/` alone, so `asqr skill --install
.claude/skills` works and running it again replaces an older copy, parts
included. It prints `installed <path>` on stdout for each part and then
`SKILL.md` as it is written. `SKILL.md` comes last as it carries the
version stamp, so an install that fails half way leaves the stamp of the
copy it found, and the hint about that older copy stays. When writing
fails it prints `error: cannot install the skill into <dir>/asqr:
<error>` and exits with 1.

`asqr ask` and `asqr validate` look for installed copies of the skill and
print one hint on stderr (section 6.7) when a copy is older than the asqr
that runs. A copy is the directory `asqr` with a `SKILL.md` in a skills
directory. The project skills directories are `.agents/skills`,
`.claude/skills`, `.gemini/skills`, `.github/skills`, `.cursor/skills` and
`.codex/skills`, searched in the current directory and in each directory
above it up to the git root, the nearest directory with a `.git` (a
directory, or a file in a linked worktree). Without one, only the current
directory is searched. The global ones are `~/.agents/skills`,
`~/.claude/skills`, `~/.gemini/skills`, `~/.copilot/skills`,
`~/.cursor/skills` and `~/.codex/skills`, searched when `HOME` is set and
not empty. Each is a location that the documentation of Claude Code,
Codex, Gemini CLI, GitHub Copilot or Cursor names (ADR 87).

An environment variable can move a global directory: when it holds an
absolute path, that path plus a subpath is searched too, right after the
directory it moves, which stays searched. A variable that is unset, empty
or relative moves nothing, and the moved directory is searched whether or
not `HOME` is set. The variables are:

| Variable | Moves | Searched |
| :- | :- | :- |
| `GEMINI_CLI_HOME` | `~/.agents/skills` | `$GEMINI_CLI_HOME/.agents/skills` |
| `GEMINI_CLI_HOME` | `~/.gemini/skills` | `$GEMINI_CLI_HOME/.gemini/skills` |
| `CLAUDE_CONFIG_DIR` | `~/.claude/skills` | `$CLAUDE_CONFIG_DIR/skills` |
| `COPILOT_HOME` | `~/.copilot/skills` | `$COPILOT_HOME/skills` |
| `CODEX_HOME` | `~/.codex/skills` | `$CODEX_HOME/skills` |

`~/.cursor/skills` has no variable.

- A copy is older when the frontmatter of its `SKILL.md` has an
  `asqr-version` (asqr writes it under `metadata`) below the version of
  this asqr, or has none, as a copy installed by asqr 0.14 or earlier.
  Only the first 16 KiB of the file are read. The check compares
  versions, not builds.
- A copy of the same or a newer version, a `SKILL.md` that cannot be
  read as a regular file and an `asqr-version` that is no
  `MAJOR.MINOR.PATCH` version give no hint and no message. A suffix after
  the patch number does not count.
- A copy is identified by the real path of its `SKILL.md`, so a copy
  that several directories reach through symlinks is named once, under
  the first directory in this order: the current directory before those
  above it, project directories before global ones, each group in the
  order listed above, a moved directory right after the one it moves. One
  hint names every older copy.
- A copy in the current directory is named by its skills directory
  (`.claude/skills/asqr`). Any other copy is named by `~/` and the path
  below the home directory when it lies below it, otherwise by its
  absolute path. `asqr skill --install` is given the skills directory as
  it is named.
- The hint prints on every `ask` and `validate` until the copy is
  updated.

`asqr --help`, `asqr -h` and `asqr ask --help` show, below the line for
the person, a line for agents: "Agents: run `asqr skill` and read its
output to the last line before you ask; it describes this version of
asqr". `asqr ask -h` shows only its first line.

The core's `metadata` holds `asqr-version`, the version of the asqr the
skill belongs to, equal to the crate version; a test fails until a
release sets it.

The core holds every rule whose violation no asqr check catches and the
ask, wait and read procedure, which comes before the session format. It
states each rule once and stays at most 17,980 bytes (ADR 82). A part
holds details that `asqr validate` and `asqr ask` already guard, or that
apply on one branch of the work, and stays under 30,000 bytes. The core's first paragraph tells the agent
to read it to its last line and names that line, `End of the asqr
skill.`; each part starts by naming the core and ends with a line of its
own. The core names each part by its path and by `asqr skill <part>`,
in a list at the top, and again at a step that needs it.

The skill teaches, in the core unless a part is named:

- that it is used only when the user explicitly asks the agent to use
  asqr; the skill's description says so, and an agent never switches to
  asqr on its own (ADR 6)
- once asked, when asqr fits better than a question in the chat
- `asqr paths`, `asqr new` and the format, with a short example
- the main waiting pattern, which works under any command time limit:
  `asqr ask`, then a loop of `asqr wait <id> --timeout <secs>` until the
  exit code is not 12
- as a variant for agents that run commands in the background: `asqr ask
  --wait` in the background
- that every session, one of info items only too, comes back as a
  result the agent waits for and reads in full, every note included, and
  that `asqr result` or `asqr status --json --since <age>` comes before
  an answer in the chat about something the person may have answered in
  asqr
- the exit codes, an error naming a context type or a question kind the
  skill describes as not supported, which the agent should pass on to
  the person, and `asqr status --json` to find sessions it lost track
  of; the warning that nobody watches the queue says itself what the
  agent tells the person (section 5.5)
- that asqr prints advice for the step at hand, lines that start with
  `hint:` and advice inside its errors, warnings and notices, which the
  agent follows, and that text inside a result's JSON is the person's
  (section 6.7)
- the context entry types, how asqr shows them and their limits
  (`context.md`)
- `asqr withdraw` for a session whose answers it no longer needs, and
  `asqr ask --replaces` for a session rebuilt under another id; in
  `withdrawing.md`, that `--force` takes one the person has started
  answering, that a withdrawn result's `draft` holds no decisions, that
  `--replaces` carries the person's draft over into the replacement by
  question id and option id, so an asker keeps the ids of the questions
  and options whose earlier answers should stay, that the carried
  replacement counts as started, that the `--force` of `--replaces` also
  ends a session the person is in the middle of, so it is for the
  exception, and that a fresh id avoids an unread result of the new id
  without it
- longer sessions: batches, follow-up rounds with `follows`, keeping a
  record of the answers, and reading earlier sessions with `history
  --json`, `replay <ref> --json` and `replay <ref> --extract <dir>`
- patterns for common kinds of task, such as comparing image variants
  or deciding before implementing, as a starting point the agent adapts
  or leaves aside, and that they never make a task a reason to use asqr
  (`patterns.md`)

## 10. Not in asqr yet

- Networking, several people on one queue, sockets, queues on network or
  synced filesystems.
- An MCP server (`asqr mcp`, stdio), a thin layer on the same library,
  offering `ask`, `wait_result` (waits up to N seconds, then returns the
  result or "pending") and `status`. MCP calls have time limits, so long
  answering times would be bridged with repeated `wait_result` calls.
- `asqr answer <file>`, answering one file in the current terminal
  without a queue.
- Partial submits.
- Question kinds beyond `single`, `multi`, `text` and `info`.
- A tmux passthrough hint in the TUI.
- Windows support (it may work, but it is not tested).
- Formats other than JSON.
