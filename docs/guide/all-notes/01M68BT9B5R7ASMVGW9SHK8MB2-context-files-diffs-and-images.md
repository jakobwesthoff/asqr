---
title: "Context: files, diffs and images"
tags: [guide/answer]
site:
  order: 2
---
Some questions are hard to answer from their text alone. "Merge the
change?" needs the change. So your agent can attach what you need to
decide, called the context: a diff, a file, a log or an image. asqr shows
it in a pane next to the question, and you read it without leaving your
answer.

![A question with its options and a diff beside it](../pictures/session-with-context.png)

This page shows how to read, scroll and enlarge it.

## Compare the options

An option can have a context of its own, such as the diff that choosing it
would lead to. Move the cursor over the options with `↑`/`↓`, and the pane
shows the context of the option you are on. Moving the cursor picks
nothing, so you can look at all of them first.

An option without its own context shows the one of the question, if there
is one. When neither has any, the pane is empty for that row.

## Scroll while you answer

A long file does not fit into the pane. You can scroll it from the
question, even in the middle of typing an answer:

- `pgup`/`pgdn` scroll by a page.
- `ctrl-u`/`ctrl-d` scroll by half a page.

To read more closely, press `tab` to move into the pane. The arrow keys, or
`h`, `j`, `k` and `l`, then scroll it line by line and sideways. `tab`,
`esc` or `q` bring you back to where you were.

## Get a larger view

When the pane is too small for what it shows, you have two ways to see
more:

- `z` shows the context full screen. `z` or `esc` bring the question back.
- `o` opens it in the app your system uses for that type of file, for example
  your image viewer.

> [!TIP]
> In a text field, `z`, `o` and `s` type letters. Press `tab` first to move
> into the pane, where they work as keys.

## See a diff side by side

A diff opens in one column, with removed and added lines below each other.
Press `s` to put the old text on the left and the new text on the right,
and `s` again to go back. If you prefer side by side for every diff, change
`Diffs open as` in the [settings](01M68C1XVEMX1D38GK6GY0V1NZ-settings.md).

## More about the pane

[The context pane in
detail](01M68BT9BDTGM96WSRXRSYFZKY-the-context-pane-in-detail.md) shows how
each kind of context looks. It also helps when you want the pane in another
place, or when it shows a red card instead of a file.
