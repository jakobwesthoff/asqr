---
title: "Publish the user guide as a website with a design of its own"
kind: feature
component: project
status: needs-discussion
origin: request
tags: [ux]
---
# Publish the user guide as a website with a design of its own

asqr's user guide is in the repository as the ntropy vault `docs/guide` and
reads on GitHub. It should also be a website, as ntropy's guide is. The
content is done: Jakob approved every page on 2026-12-27 and wants the
design as the next step, after the content.

## What exists

- `ntropy --vault docs/guide -n site -o dist --strict` exports the guide
  without a warning. `docs/guide/.ntropy/config.toml` sets the title, the
  language, the start page and the navigation. There is no theme, so the
  export has ntropy's built-in look.
- `docs/design-guide.md` holds asqr's colours for the website and the
  documentation.
- ntropy publishes its own site this way: the vault `docs/website` with a
  theme in `.ntropy/themes/site/`, exported in
  `.github/workflows/pages.yml`.

## What is missing

- A site theme: colours from the design guide, typefaces, header, a light
  and a dark look.
- A front page, instead of the plain start note: Talqi, a large picture of
  asqr, how to install it.
- A workflow that publishes the site, its address, and an imprint.

## Open questions

- How it should look. Jakob picks from drafts made with real pages of the
  guide.
- The address. ntropy's is `ntropy.westhoffswelt.de`.

## Decisions

- 2026-10-30, Jakob: **an ntropy vault,** so a website can be built from it
  as the ntropy project does. Rejected: `docs/guide.md`; a long README
  section; a project-page-starter site.
- 2026-10-30, Jakob: **the vault first, the website later,** as a step of
  its own once the content stands.
- 2026-10-30, Jakob: **English only,** like the README, the spec and the
  skill.
- 2026-12-27, Jakob: **pages follow the note "Writing documentation in
  Jakob's style: the reader's problem first"** in the primary ntropy vault.
  New or reworked pages go to Jakob section by section in asqr.

## Technical notes

- The guide's vault has no views: the sidebar follows the tags
  `guide/<section>` and the `site` order of each note, and
  `tests/guide_links.rs` checks that the README lists the pages in the same
  order.
- `just guide-pictures` draws the pictures again from the scenes in
  `tools/screens/scenes/` (ADR 89). They are in `docs/guide/pictures/`,
  outside `all-notes/_assets/`, so `ntropy reconcile` warns about each of
  them, and with `--strict` it fails. The export does not.
- Left out on purpose: a check that the committed pictures match what the
  code draws, and one that the guide's help-text keys match
  `src/tui/render/keys.rs`.

## Relations

- Relates to: [Add an animated demo GIF from tools/screens to the README](01M3HNJJXAVRC9TJWRTPPTFNC0-add-an-animated-demo-gif-from-tools-screens-to-the-readme.md)
