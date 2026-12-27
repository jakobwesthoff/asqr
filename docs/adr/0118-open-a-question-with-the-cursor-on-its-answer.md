# 118. Open a question with the cursor on its answer

Date: 2026-12-27

## Status

Accepted

Amends [8. TUI interaction model](0008-tui-interaction-model.md): the row
a question opens on

## Context

- Every question opened with the cursor on its first row, whatever was
  selected.
- On a `single`, `enter` picks the option under the cursor. On a question
  with a default or an earlier pick on another option, `enter` right
  after coming to it replaced that answer with the first option.

## Decision

- A question opens with the cursor on its selected option. An untouched
  default counts as selected; what the person picked goes before the
  default, as it replaces it.
- A `multi` with several selected options opens on the first of them in
  option order.
- Where the own answer is the pick, the question opens on its row, and
  the field has the keys as whenever the cursor lands there (ADR 36).
  Own text left unpicked (ADR 71) does not count.
- With nothing selected, also after `backspace` cleared the pick, the
  question opens on its first row.
- The rule holds when a session opens, from its draft too, on every way
  to the question from another tab, and in a replay (ADR 101).
- A session file replaced while its question is on screen keeps the
  person's row. In a session not on screen yet, a cursor still on the row
  its question opened on goes to the row the question opens on in the new
  file.
- The review still opens on Submit.

## Consequences

- `enter` on every question in turn confirms the defaults of its `single`
  questions.
- On a question answered in its own words, `←` and `→` first move through
  the text before they change the question, as on a `text` question.
