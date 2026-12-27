---
title: "The context pane in detail"
tags: [guide/answer]
site:
  order: 6
---
The context pane shows the diff, file, log or image that comes with a
question. [Context: files, diffs and
images](01M68BT9B5R7ASMVGW9SHK8MB2-context-files-diffs-and-images.md) has the
few keys you need to read it. This page goes further: how to choose where the
pane stands, how to move around in it, what each kind of context looks like,
and what to do when asqr cannot show a file. What the pane shows is called an
entry here, as in the help of asqr.

## Beside or below

asqr places the pane by the shape of your terminal. On a wide terminal,
such as 120 columns by 40 rows, it stands beside the question. On a tall
one, such as 90 by 50, it stands below.

![The context pane below the question](../pictures/context-below.png)

If you always want it in the same place, press `,` and set `Context` to
`always beside` or `always below`. To choose for a single run, start asqr
with `--layout beside` or `--layout below`.
[Settings](01M68C1XVEMX1D38GK6GY0V1NZ-settings.md) describes the setting
and the variable that does the same.

The pane needs some room: beside the question it takes a terminal of at
least 103 columns. When your chosen place does not fit, asqr uses the other
one. When neither fits, one line at the bottom names the entry, and `z`
shows it full screen.

## Scrolling from the question

You can scroll the pane without leaving the question or the field you are
typing in. `pgup`/`pgdn` move by a page and `ctrl-u`/`ctrl-d` by half a
page.

![ctrl-d pages the context pane while the text field has the keys](../pictures/scroll-while-typing.png)

The bottom edge of the pane tells you where you are. `10–28 of 60` means
that you see lines 10 to 28 of 60. The word `tab` beside it means that the
entry is longer or wider than the pane, and that `tab` takes you in.

After `pgdn`, the last two lines you saw stand at the top, so you do not
lose your place. asqr also remembers how far you scrolled each entry, so
you can look at another option and come back.

> [!NOTE]
> On a question without a pane, `ctrl-u` and `ctrl-d` edit the field you
> type in: `ctrl-u` undoes your last edit and `ctrl-d` deletes the
> character under the cursor.

## Moving into the pane

To scroll by single lines, sideways, or straight to the end, press `tab`.
The pane then has the focus, which means that it takes every key. You see
it by its yellow edge and its highlighted name.

![The context pane with the focus after tab: its rules and name turn yellow](../pictures/pane-focused.png)

These keys now move the pane:

- `↑`/`↓` or `k`/`j` scroll by a line.
- `←`/`→` or `h`/`l` scroll sideways when lines are wider than the pane.
- `g`/`G` or `home`/`end` go to the top and to the bottom.

`tab`, `esc` or `q` go back to where you were, also into a field. `q` does
not quit asqr here. `?` lists all keys of the pane.

![The help of the focused context pane](../pictures/pane-help.png)

## Full screen

`z` gives the entry the whole area of the question, which helps with wide
code or a detailed image.

![The context shown full screen after z](../pictures/full-screen.png)

You scroll with the same keys as in the pane. The question behind it gets
no keys, so you cannot answer it by accident. `z`, `esc`, `tab` or `q`
bring it back, and `?` lists the keys.

![The help of the full-screen view](../pictures/full-screen-help.png)

## Diffs

A diff shows what a change removes and adds. Removed lines have a red
background and a `-`, added lines a green one and a `+`. The numbers in
front are the line numbers in the old and in the new text.

You see only the changed places, each with three unchanged lines around it,
and not the whole file. To compare old and new line by line, press `s`.

![A diff shown side by side after s](../pictures/diff-side-by-side.png)

The switch holds as long as you look at this diff. When you come back to it
later, it opens as the setting `Diffs open as` says. Side by side needs
room for two columns. If the pane is too narrow, the diff stays in one
column and the status line suggests `z`, the full-screen view.

## Code

Code shows exactly as it is written, with line numbers and coloured by its
language. When asqr does not know the language, the text has no colours.

![A code entry in the context pane](../pictures/context-code.png)

Long lines do not wrap in code, diffs and coloured text. A `›` at the end
of a line means that it goes on. Press `tab` and scroll with `→` to read
the rest.

## Markdown

A Markdown document shows formatted, with its headings, lists and tables.
Its lines wrap at the width of the pane.

![A Markdown entry in the context pane](../pictures/context-markdown.png)

## Text with colours

The output of a command often carries its meaning in colours, such as a test
run with green and red lines. Your agent can attach such output with its
colours, and asqr shows them.

![An ansi entry, text in the colours of its escape sequences](../pictures/context-ansi.png)

## Images

asqr shows an image right in the terminal, as large as the pane allows. A
caption stands under it. When you want to see the image without the
caption, press `z`.

![An image entry with its caption beside the question, as a terminal with graphics shows it](../pictures/context-image.png)

How sharp the image is depends on your terminal. Ghostty, kitty, iTerm2 and
WezTerm, for example, can show real images. A terminal without support for
images gets a coarse picture made of coloured blocks. `o` then shows you
the original in your image viewer.

> [!TIP]
> If you see blocks inside tmux although your terminal can show images,
> tmux holds them back. [Notifications, the terminal and
> tmux](01M68C1XVP8WV9Z6NWRJ1BEWT8-notifications-the-terminal-and-tmux.md#inside-tmux)
> has the lines for your tmux configuration.

## Open in another app

Sometimes you want to search a file, or zoom into an image. `o` opens the
entry in the app your system uses for that type of file, and asqr stays
open beside it.

If your agent attached a file, the app gets that file itself. A diff, or
text your agent wrote straight into the session, has no file of its own, so
asqr writes it to a temporary file and opens that. Text with colours is the
exception: `o` does not open it.

## An entry asqr cannot show

A red card in place of the content means that asqr cannot show the file.
The card names the reason and the file. These are the common reasons:

- The file is missing, or you have no permission to read it.
- The path leads to something else than a file, such as a folder (`not a
  regular file`).
- A file that should hold text is binary (`binary file`).
- An image is damaged, has a format asqr does not know, or is larger than
  64 MiB.

You can still answer the question. If you need the file to decide, skip the
question and say so in its note with `n`. Your agent gets the note with
your answers.

> [!NOTE]
> `asqr ask` warns your agent about such files. You see the card when it
> asked anyway, or when the file changed or went away afterwards.

## Large and slow entries

A dim `loading…` means that asqr is still reading the entry. You can go on
answering meanwhile.

asqr cuts very large files, and shows some large texts without colours or
formatting. A dim line in the pane tells you where it cut.
[Limits](01M68CASM4YTGM03NS3CKQS28G-limits.md) lists the sizes.
