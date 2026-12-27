---
title: "Lift the unicode-width 0.2.2 pin once ratatui counts halfwidth sound marks once"
kind: chore
component: project
status: blocked
origin: upstream
tags: [ux]
---
# Lift the unicode-width 0.2.2 pin once ratatui counts halfwidth sound marks once

asqr pins `unicode-width = "=0.2.2"` in `Cargo.toml` since 4550bf7
(2026-11-01). It does not use the crate itself; the pin holds the version
in the lockfile, as ratatui draws the halfwidth katakana sound marks U+FF9E
(`ﾞ`) and U+FF9F (`ﾟ`) in two cells each with unicode-width 0.2.3. Once
ratatui counts them once, the pin and its comment go, and `cargo update`
takes unicode-width 0.2.3 or newer.

## What was found (2026-11-01)

- Terminals draw each of the two marks in a cell of its own. unicode-width
  0.2.2 gives them no width, as they extend the grapheme before them;
  unicode-width 0.2.3 gives each of them width 1 (its crate docs: U+FF9E
  and U+FF9F "have width 1").
- ratatui-core's `impl CellWidth for str` (`src/buffer/cell_width.rs`,
  lines 42-43 in ratatui-core 0.1.2, the newest release) returns
  `self.width() + count_halfwidth_sound_marks(self)`,
  one extra cell per mark on top of unicode-width. That came in with
  ratatui PR #2499 (merged 2026-04-26), written for unicode-width's zero
  width. ratatui-core accepts `unicode-width >= 0.2.0` since PR #2482, so a
  plain `cargo update` pulls 0.2.3 in.
- Measured with ratatui 0.30.2, ratatui-core 0.1.2 and unicode-width 0.2.3
  (end column of `Buffer::set_stringn` from column 0): `ｶﾞ` 3, `ﾞ` 2,
  `aﾞ` 3, `ﾞﾞ` 4, `👍ﾞ🏻` 6. Terminals draw `ｶﾞ` in 2 and a lone mark in 1.
  With unicode-width 0.2.2, ratatui gives 2, 1, 2 and 2 for the first four.
- asqr's own width code (`columns` in `src/tui/render/source_line.rs`) goes
  through `CellWidth`, so it agrees with what ratatui draws. With 0.2.3 in
  the lockfile four library tests fail (again with 0.21.0 on 2026-12-27):
  `tui::render::source_line::tests::the_width_is_the_columns_on_screen`
  (left 3, right 2),
  `tui::render::source_line::tests::columns_count_what_each_grapheme_takes_on_screen`,
  `tui::render::text::tests::a_halfwidth_sound_mark_in_running_text_wraps_between_words`
  and
  `tui::render::patine_adapter::tests::widths_agree_with_patine_for_a_halfwidth_sound_mark`.
- patine 2.2.1 counts each mark as one column under unicode-width 0.2.2 and
  0.2.3 alike (patine commit ff89e2a, patine ADR 0019: per mark it adds only
  the column unicode-width leaves out). patine therefore agrees with
  terminals under either version, and with ratatui only under 0.2.2.
  Requiring unicode-width 0.2.3 in patine was considered and dropped on
  2026-11-01, as it would force every program on patine and ratatui into
  ratatui's double count.
- ratatui PR #2790 (open), "fix(core): make Span::width count the cells
  that get rendered", makes `Span::width` count through `CellWidth`. It
  does not change `CellWidth`, so it does not matter for the pin.
- Reported upstream on 2026-11-01:
  https://github.com/ratatui/ratatui/issues/2886. Closed on 2026-11-02:
  ratatui PR #2892 fixes it on `main` by requiring unicode-width 0.2.3,
  and a maintainer names ratatui-core 0.1.3 as the release that ships it.
  On 2026-12-27 the newest release was still 0.1.2.

## What lifting the pin takes

A ratatui-core release whose `CellWidth` gives each mark one cell under
unicode-width 0.2.3. `cargo update` does not take it while the pin
stands, as ratatui `main` requires unicode-width 0.2.3 or newer, so look
for it on crates.io. Then: remove the pin and its comment from
`Cargo.toml`, `cargo update`, and run `just check` with unicode-width 0.2.3
in the lockfile; the four tests above must pass unchanged, as their
expectations are what terminals draw. The CHANGELOG lines of 0.17.0 and
0.21.0 explain the pin; the release that lifts it says so.

## Relations

- Blocked by: the release of ratatui-core 0.1.3
