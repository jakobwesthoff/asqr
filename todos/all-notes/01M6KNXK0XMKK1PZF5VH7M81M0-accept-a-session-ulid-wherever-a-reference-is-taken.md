---
title: "Accept a session ULID wherever a reference is taken"
kind: improvement
component: cli
origin: request
tags: [ux]
---
# Accept a session ULID wherever a reference is taken

`asqr ask` prints a session's ULID, and agents hand that ULID to the
person, but `asqr replay` and `asqr history delete` only take the short
reference that `asqr history` prints. Accept the full ULID there as an
extra form, with the reference working as before.

## Problem

Found on 2026-11-04 with asqr 0.17.2. An agent gave the person the
session's ULID to look the session up again:

```text
$ asqr replay 01M6KN9EE9TNBA3YM4XYS7Z2KB --json
error: "01M6KN9EE9TNBA3YM4XYS7Z2KB" is too long; a REF has at most 8 characters
```

The person then had to run `asqr history` to find the reference
(`6ERF18MP` for that session). `asqr history --json` lists both `id`
(the ULID) and `ref` per entry, so the mapping exists. Elsewhere the
ULID is the handle: `asqr ask` prints it, and `asqr wait`, `asqr
result` and `asqr withdraw` take it.

## Findings

Checked in the code at `8170d08` on 2026-12-27; nothing speaks against
it:

- A 26-character ULID cannot be mistaken for a reference, which has 6 to
  8 characters.
- Two commands take a reference: `asqr replay` and `asqr history delete`.
  Both resolve it through `find_entry` in `src/cli/replay.rs` and
  `resolve_reference` in `src/queue/history.rs`, so one change covers
  both.
- The reference is not the end of the session's ULID. It is the last 8
  characters of the archive ULID, another value in the archive file name.
  The lookup for a session ULID has to compare the session id
  (`EntryRef::id`), ignoring case as `same_session_id` does.
- One id can name several finished sessions, such as after `asqr ask
  --force`. The list that an ambiguous reference prints covers that case,
  and its lines carry the reference of each.

## Proposal

- `resolve_reference` takes a text of 26 characters that is a ULID as a
  session id and finds the finished sessions with that id.
- The error for a text that is too long says that a session's ULID works
  too. The messages for no match and for several matches say `ends in`
  and `ends`, which does not fit an id and needs a wording of its own.
- Update the help texts of both commands, spec section 6.5, the README
  and the skill.

## Decisions

- 2026-11-04, user: accept the ULID as an additional form if the check
  finds no problem; the reference stays as it is.
