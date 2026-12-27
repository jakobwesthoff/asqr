---
title: "Show images inside a Markdown entry in the context pane"
kind: feature
component: tui
status: needs-discussion
origin: request
tags: [ux]
---
# Show images inside a Markdown entry in the context pane

Requested by Jakob on 2026-12-27, while reviewing the user guide section by
section in asqr. A document with pictures cannot be read in asqr as it is
meant: a Markdown entry shows a picture only as text, not as an image.

## Problem

patine, which renders Markdown for asqr, draws an image as
`[image: alt text]` with the path dimmed (patine 2.3.0, `README.md`). A
question or option shows one context entry, so text and picture cannot
stand in the pane together either. In the guide review the text went into
the question's context and each picture into an option of its own, which
shows it only while the cursor is on that option. Jakob missed the
pictures at first. For later sessions he asked for a separate question
with the picture right after the text.

## Wanted

A `markdown` entry with `![alt](picture.png)` shows the picture in its
place in the text and scrolls with it.

## Open questions

- Which pictures count: local files only, or also URLs? asqr has no
  networking today.
- What a relative path is relative to: the Markdown file of the entry, or
  the session file when the text is in `content`.
- How large a picture shows between paragraphs, and what a picture that is
  partly scrolled out of the pane looks like.
- Whether the question's `text`, the intro and option descriptions show
  pictures too, or only context entries.
- Whether asqr keeps such pictures with a finished session, as it keeps
  the files of a context entry, so that a replay can show them.
- What terminals without graphics show: blocks, or the text of today.

## Relations

- Relates to: [Show several context items per question in the context pane](01M4XFJG5ZYVHJ12G5NJA5970W-show-several-context-items-per-question-in-the-context-pane.md)
- Relates to: [Draw an image partly scrolled off in a pane](01M621K2HGAK8EDMX4T1RVXPAY-draw-an-image-partly-scrolled-off-in-a-pane.md)
