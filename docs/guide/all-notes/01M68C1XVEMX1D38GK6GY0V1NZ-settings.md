---
title: "Settings"
tags: [guide/queues]
site:
  order: 2
---
Four settings change how asqr shows a session and what it keeps of it: how diffs
open, how wide a question gets, where the context stands and whether asqr keeps
copies of the files you saw. You change them inside asqr, while a session is
open or while you wait for one.

## The settings pane

Press `,` to open the settings. In a text field `,` types a comma, so press
`esc` first.

![The settings pane over a session](../pictures/settings.png)

`↑`/`↓` move between the settings, and `←`/`→` change the one under the
cursor. The text below the dotted line explains the value you see. asqr saves
each change at once, and `esc` closes the pane.

| Setting | What it decides | Values |
|---|---|---|
| `Diffs open as` | Whether a diff shows removed and added lines below each other or the old and the new version next to each other. | `one column` (default), `side by side` |
| `Max question width` | How wide the text of a question gets at most. | `80 columns`, `100 columns` (default), `120 columns`, `full width` |
| `Context` | Where the files, images and diffs of a question show. `beside or below` picks by the shape of your terminal. | `beside or below` (default), `always beside`, `always below` |
| `Keep files` | Whether asqr keeps a copy of the files a session showed, so that you can look at them again later. | `compact copies` (default), `exact copies`, `no copies` |

You see the effect of the first three right away. To see a single diff the other
way, you don't need the setting: `s` switches the diff you look at.

`Keep files` applies from the next session you finish. [Keeping
files](01M68KBBYC1XNESEFMG0QW8GW1-keeping-files-compact-and-prune.md) explains
what each of its values keeps.

> [!NOTE]
> When asqr cannot save a change, the status line says `cannot save the
> setting` with the reason. Your choice then holds until you quit asqr.

## The first start

The files a session shows are often temporary, and asqr can show them again
later only if it kept a copy. So it asks you about `Keep files` once, before
your first session.

![The first-start screen, which asks whether asqr keeps the files a session showed](../pictures/first-start.png)

Press `enter` twice to keep the default, `compact copies`. For another value,
move to it with `↑`/`↓`, press `enter` to pick it and `enter` again on `[ Save
and start ]`.

`q` quits without saving, and the next start asks again. Whatever you choose,
you can change it later in the settings pane.

## A setting a flag or a variable holds

If `←`/`→` do nothing on a row, look at the text beside its value, such as `set
by --layout`. You started asqr with a flag, or your shell sets a variable, and
that wins over the setting.

![The settings pane with the Context row held by --layout](../pictures/settings-locked.png)

Two settings can be held this way:

- `Context`, by the flag `--layout` or the variable `ASQR_LAYOUT`.
- `Keep files`, by the variable `ASQR_KEEP_FILES`.

To choose in the pane again, start asqr without the flag, or remove the variable
from your shell setup and start asqr again.

## The settings file

You can also edit the settings by hand. They are in `settings.toml`, and the
bottom edge of the settings pane shows its path:

- macOS: `~/Library/Application Support/asqr/settings.toml`
- Linux: `~/.config/asqr/settings.toml`, or `asqr/settings.toml` in
  `$XDG_CONFIG_HOME` where you set it

A file with every default looks like this:

```toml
diff_layout = "unified"
max_question_width = 100
context = "auto"
keep_files = "compact"
```

You can leave out any key, and its default applies.

| Key | In the pane | Values |
|---|---|---|
| `diff_layout` | `Diffs open as` | `"unified"`, `"side-by-side"` |
| `max_question_width` | `Max question width` | `80`, `100`, `120`, `"full"` |
| `context` | `Context` | `"auto"`, `"beside"`, `"below"` |
| `keep_files` | `Keep files` | `"compact"`, `"exact"`, `"off"` |

asqr reads the file when it starts, so start it again after an edit. A change in
the pane replaces only the value of that setting. Your comments and other
changes stay.

If the file has a mistake, asqr still starts and the status line tells you. A
wrong value costs only that setting, which takes its default. When asqr cannot
read the file as TOML at all, every setting takes its default, and asqr leaves
the file as it is until you repair it.
