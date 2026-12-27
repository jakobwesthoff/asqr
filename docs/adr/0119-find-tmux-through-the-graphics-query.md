# 119. Find tmux through the graphics query

Date: 2026-12-27

## Status

Accepted

Amends [9. Crate choices](0009-crate-choices.md): the version of
`ratatui-image`

Amends [44. Pass Kitty images through tmux from a hidden pane](0044-pass-kitty-images-through-tmux-from-a-hidden-pane.md):
when the pane's passthrough is set for the query

## Context

- iTerm2 accepts the Kitty graphics query but knows no Unicode
  placeholders, which asqr draws Kitty images with. ratatui-image 12.0.0
  picks the Kitty protocol there.
- ratatui-image 13.0.0-rc.2 and later rule the Kitty protocol out by the
  name the terminal gives itself (XTVERSION), for iTerm2 and Zellij among
  others. No final 13.0.0 exists.
- Version 13 takes no protocol and no tmux from environment variables. It
  queries the terminal once without tmux's passthrough wrapper. When tmux
  answers that round, it runs `tmux set -p allow-passthrough on` and
  queries again inside the wrapper.
- tmux takes the Kitty query outside the wrapper, an APC sequence, for
  the pane's title. Seen with tmux 3.8.
- Version 13 asks for shared memory by default, which asqr does not use.

## Decision

- asqr pins `ratatui-image` to `=13.0.0-rc.4`, as Cargo selects a
  pre-release only when it is named exactly.
- Images are wrapped for tmux where tmux answered the query.
- Before the query, asqr notes the pane's `allow-passthrough` where the
  environment says tmux may answer: `TMUX` is set, `TERM` starts with
  `tmux` or `TERM_PROGRAM` is `tmux`. It puts the value back as before.
- In the same places it pushes the window title before the query and pops
  it after, also under `--no-title`.
- The query does not ask for shared memory.

## Consequences

- iTerm2 gets images in its own protocol, sized for the pixels of a
  Retina display.
- Images show inside tmux also where `TERM` does not name tmux.
- After ssh from a tmux pane with a `TERM` that does not name tmux, the
  query finds a tmux asqr does not expect, and the title tmux took from
  the query stays where asqr sets none itself.
- The move to the final 13.0.0 needs a check of what changed since
  rc.4.
