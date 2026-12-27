---
title: "Write a user guide with screenshots, every key and the agent setup"
kind: docs
component: project
origin: request
tags: [ux]
---
# Write a user guide with screenshots, every key and the agent setup

Requested by the user on 2026-10-15. asqr's documentation is the README
(what asqr is, install, flags), the specification (`docs/spec.md`, which
describes behaviour precisely but reads as a spec, not a guide) and the
skill that `asqr skill` prints for agents. There is no guide on main that shows a
person how asqr looks and how to work with it, and no step-by-step
description of setting it up with an agent. The guide is written, but on
the branch `user-guide-prep` (abf50b2, 2026-11-01), which is not merged.

The branch has the guide as the ntropy vault `docs/guide`: 21 pages, 48
pictures that `just guide-pictures` draws from the scenes in
`tools/screens/scenes/`, the agent setup, the task patterns, Talqi on the
start page, real images in the context pane, and two checks,
`tests/guide_keys.rs` (the key table against spec 7.6, keys only) and
`tests/guide_links.rs` (table of contents, links, pictures). Read with git
on 2026-12-27, not built or tested then.

## What remains

- Merge main into the branch. On 2026-12-27 a trial merge with 0.21.0 had
  one conflict, a test in `tools/screens/src/scene.rs`; an edit of this
  todo on main since then conflicts with the branch's copy of it as well.
- Bring the pages up to 0.21.0. Known to be out of date, from a search and
  spot reading, so there may be more:
  - `asqr compact`, `asqr prune`, `asqr queues remove` and `--removed` are
    `asqr history compact`, `asqr history prune`, `asqr queues hide` and
    `--hidden`; `asqr history delete` and `asqr queues delete` are missing.
  - `backspace` in the queue switcher and the start picker deletes a
    queue that holds nothing and hides any other.
  - A pick past `max` is no longer refused (ADR 112).
  - A question opens with the cursor on its answer (ADR 118).
  - `asqr history --all` next to `--queue` or `--dir` lists that queue only.
  - Inside tmux, asqr sends images again after a session switch and warns
    when `focus-events` is off (ADR 110, ADR 111).
- Draw every picture again with `just guide-pictures`.
- The website, a step of its own: a Pages workflow that exports
  `docs/guide` with `ntropy --vault docs/guide -n site -o dist --strict`,
  and a site theme.

Left out on purpose: a check that the committed pictures match what the
code draws, and one that the guide's help-text keys match
`src/tui/render/keys.rs`.

## Decisions

- 2026-10-30, Jakob: **an ntropy vault,** so a website can be built from
  it later as the ntropy project does: ntropy keeps its site as the vault
  `docs/website` and exports it with
  `ntropy --vault docs/website -n site -o dist --strict` in its
  `.github/workflows/pages.yml`. Rejected: `docs/guide.md`; a long README
  section; a project-page-starter site.
- 2026-10-30, Jakob: **the vault now, the website later.** The notes read
  on GitHub meanwhile; a Pages workflow is its own step once the content
  stands.
- 2026-10-30, Jakob: **pictures drawn by asqr's own code, with a Rust
  tool in the repository** (done: `tools/screens`, ADR 89). Screens are
  data, one TOML file per picture. A release refreshes every picture with
  one command. Rejected: VHS tapes; screenshots by hand; keeping the
  prototype from the 2026-10-30 conductor run as it was (a Rust program
  that writes SGR text plus Python scripts that parse it again and render
  with macOS fonts); hanging the pictures off the insta snapshot tests, so
  that accepting a snapshot never changes a picture.
- 2026-10-30, Jakob: **his terminal look in every picture,** from his
  Ghostty config: Gruvbox Material Hard dark (sainnhe/gruvbox-material,
  MIT), background `#1d2021`, foreground `#d4be98`, palette 0 to 15
  `#1d2021 #ea6962 #a9b665 #d8a657 #7daea3 #d3869b #89b482 #d4be98
  #eddeb5 #ea6962 #a9b665 #d8a657 #7daea3 #d3869b #89b482 #d4be98`;
  Victor Mono, SemiBold for regular text, Bold, SemiBold Italic and Bold
  Italic (Ghostty uses the Nerd Fonts build "VictorMono Nerd Font Mono"
  at 14 pt). Done in `tools/screens`.
- 2026-10-30, Jakob: **upstream Victor Mono with Ghostty's cell
  proportions.** For every glyph asqr draws the Nerd Fonts build and the
  upstream font are the same (1241 of 1267 upstream glyphs identical in
  outline and advance; the rest are combining marks), but the Nerd build
  has taller line metrics (hhea ascent and descent 1200 and -350 against
  1100 and -250, at 1100 units per em), so Ghostty's cells are taller.
  The tool sets cell size and baseline as named constants from Ghostty's
  rules for the Nerd build at 14 pt: 15 by 39 pixels, baseline at row 30.
  Rejected: committing the Nerd build (10 MB for four styles plus the
  icon sets' licences); local font files that override the committed
  ones, which would make pictures depend on the machine. macOS's own
  fallback fonts (Apple Symbols, Menlo), which Ghostty uses for glyphs
  Victor Mono lacks, cannot be committed. Done.
- 2026-10-30, Jakob: **fonts committed with their licences.** The
  upstream Victor Mono (rubjo/victor-mono) is under the SIL Open Font
  License 1.1 with no reserved font name, so it may be redistributed. The
  Nerd Fonts build is not committed: it carries icon sets under licences
  of their own, and asqr draws no Nerd Font icon. A test checks that the
  fonts cover every glyph asqr draws. Done.
- 2026-10-30, lead: **the fallback fonts,** in this order after Victor
  Mono: DejaVu Sans Mono (box marks, checks, `❯`, `⏎`, `✎`), DejaVu Sans
  (`ℹ`), Noto Sans Symbols 2 (the Control Pictures), each with its
  licence; the Kitty image placeholder stays out of the coverage test, as
  it is never drawn from a font. Done.
- 2026-10-30, lead: captions are metadata in the tool's `index.md`, not
  drawn into the pictures; asqr's resolution of relative context paths
  is public (`asqr::format::make_context_paths_absolute`) and the tool
  uses it; Talqi in sextants by default; ADR 89; no ligatures in the
  first step; Ghostty's MIT notice next to the code that follows its
  geometry. Done.
- 2026-10-30, Jakob: **later, real images:** as the tool draws the PNG
  itself, it can paste the actual picture into the context pane where
  asqr places an image, instead of half blocks, once asqr's drawing
  reports where it placed one. Done on the branch (d941b37).
- 2026-10-30, Jakob: **the full tour:** every screen: the empty queue, a
  session with its tabs, options, own answers and notes, context beside
  and below, full screen, diffs unified and side by side, the review tab,
  the help, the session list, the queue switcher, the start picker, the
  invalid-session dialog, and the less obvious keys (the example above).
  Rejected: a quick start with 5 to 8 pictures first.
- 2026-10-30, Jakob: **agent setup as steps plus one worked example for
  Claude Code:** install the skill, start asqr in the agent's tmux
  session, ask the agent to put its questions through asqr, answer, see
  the result come back. The guide points to `asqr skill` for the format.
  Rejected: examples for several agents; copying the format into the
  guide.
- 2026-10-30, Jakob: **two or three task patterns with a picture each,**
  from `asqr skill patterns`, so the person sees what agents can ask
  (`examples/sessions/alt-rework-batch.json` and `mascot-poses.json` can
  feed them). Rejected: only pointing to the skill.
- 2026-10-30, Jakob: **Talqi at the top of the guide's start page**
  (`assets/talqi-512.webp`); the README logo stays. Rejected: also in the
  README.
- 2026-10-30, Jakob: **English only,** like the README, the spec and the
  skill.

## Technical notes (lead, 2026-10-30)

- New sessions written for the guide go to `examples/sessions/`, so the
  README examples and the pictures share sources.
- `Cargo.toml` excludes `docs/` and `assets/` from the crate, so links
  from the README into the guide are absolute GitHub URLs.
- The guide's vault has no views, as ntropy's own `docs/website` has
  none: the sidebar follows the tags `guide/<section>` and the `site`
  order of each note.

## Relations

- Relates to: [Add an animated demo GIF from tools/screens to the README](01M3HNJJXAVRC9TJWRTPPTFNC0-add-an-animated-demo-gif-from-tools-screens-to-the-readme.md)
