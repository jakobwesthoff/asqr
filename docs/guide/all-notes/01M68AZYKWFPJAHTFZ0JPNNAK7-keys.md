---
title: "Keys"
tags: [guide/reference]
site:
  index: true
  label: Reference
  order: 5
---
Look up here what a key does. The keys are sorted by where you are in asqr: on
a question, in a text field, on the review tab, in the context pane or in one of
the lists. [Answering a session](01M6916HYT9Z4N422AX47A8JQH-answering-a-session.md)
introduces the few keys you need for most sessions.

> [!TIP]
> You don't need this page while asqr runs: `?` shows the keys that work where
> you are. In a text field, press `esc` first.

## Keys on a question

These keys work while the cursor is on a question or one of its options. When
the cursor is in a text field, every key that produces text types instead,
`space`, `,` and `?` included, and `esc` brings these keys back.

| Key | What it does |
|---|---|
| `↑`/`↓`, `k`/`j` | Move between the rows. Where a question or an option is taller than the screen, they scroll through it first. |
| `←`/`→`, `h`/`l` | Go to the previous and the next question. The review tab is the last one. |
| `enter` | In a single choice, picks the option and moves on. In a multiple choice and on an info item, moves on. After the last question comes the review tab. |
| `space` | In a multiple choice, toggles the option. |
| `1`-`9` | In a single choice, picks that option and moves on. In a multiple choice, toggles it. |
| `backspace` | In a single choice, clears the pick when the cursor is on the picked option. This works for a default too. |
| `n` | Opens the note on the question. |
| `L` | Opens the list of waiting sessions. |
| `w` | Opens the queue switcher. |
| `,` | Opens the settings pane. |
| `i` | Shows the whole intro of the session. |
| `o`, `z`, `s` | `o` opens the context in the app your system has for its file type. `z` shows it full screen. `s` switches a diff between side by side and one column. |
| `tab`, `shift-tab` | Move into the context pane, also while you type in a field. `tab`, `shift-tab`, `esc` or `q` move back out. |
| `pgup`/`pgdn` | Scroll the context pane by a page, also while you type in a field. |
| `ctrl-u`/`ctrl-d` | Scroll the context pane by half a page, also while you type in a field. |
| `q`, `ctrl-c` | Quit asqr and keep your answers as a draft. In the context pane `q` goes back instead. |
| `?` | Shows the help. |

[Questions and answers](01M68BT9AXJNJQR45K1FBR9VTG-questions-and-answers.md)
explains how each kind of question is answered. While no session waits, `w`,
`,`, `q` and `ctrl-c` work.

## In a field

Your own answer, a typed answer, a note, the note to the asker and the reason
for rejecting are text fields. All but the note on a question take your typing
as soon as the cursor lands on them. You open that note with `n`.

These keys leave the field or act on it as a whole:

| Key | What it does |
|---|---|
| `enter` | Picks your own answer and moves on, moves on from a typed answer, and closes the note on a question. On the review tab it [submits or rejects](#on-the-review-tab). |
| `esc` | Leaves the field without moving on. |
| `ctrl-j` | Adds a line. |
| `ctrl-g` | Opens the text in your editor. |
| `←` at the start, `→` at the end of the text | Go to the previous and the next question. |
| `↑` on the first row, `↓` on the last row | Leave the field for the row above or below. |

The arrow keys never leave the note on a question. `enter` and `esc` do.

These move the text cursor:

| Key | Where it goes |
|---|---|
| `←`/`→`, `ctrl-b`/`ctrl-f` | One character back or forward |
| `ctrl-←`/`ctrl-→`, `alt-b`/`alt-f` | One word back or forward |
| `home`/`end`, `ctrl-a`/`ctrl-e` | The start or the end of the line |
| `↑`/`↓`, `ctrl-p`/`ctrl-n` | One row up or down |
| `alt-[`/`alt-]`, `alt-p`/`alt-n` | The previous or the next paragraph |
| `alt-<`/`alt->`, `ctrl-alt-p`/`ctrl-alt-n` | The first or the last line |

These change the text:

| Key | What it does |
|---|---|
| `backspace`, `ctrl-h` | Delete the character before the cursor. |
| `delete`, `ctrl-d` | Delete the character under the cursor. |
| `ctrl-w`, `alt-h`, `alt-backspace` | Delete the word before the cursor. |
| `alt-d`, `alt-delete` | Delete the word after the cursor. |
| `ctrl-k` | Deletes the rest of the line. |
| `ctrl-y` | Puts back what the last word or line deletion took. |
| `ctrl-u` | Undoes an edit. |
| `ctrl-r` | Redoes it. |

> [!NOTE]
> While a context pane shows, `ctrl-u` and `ctrl-d` scroll the pane, so they
> neither undo nor delete.

## On the review tab

The review tab lists your answers and sends them. What `enter` does depends on
the row the cursor is on:

| Row | What `enter` does |
|---|---|
| `[ Submit ]` | Submits the session. |
| The note to the asker | Submits the session with that note. |
| The reason for rejecting | Rejects the session with that reason. |
| A question in the list | Goes to that question. |

[Review, submit and come back
later](01M68BT9BMFVCVEAACWR03B827-review-submit-and-come-back-later.md) explains
what happens to your answers then.

## In the context pane

To scroll a file or a diff line by line, move into the context pane with `tab`.
The pane then takes every key until you go back:

| Key | What it does |
|---|---|
| `↑`/`↓`, `k`/`j` | Scroll by a line. |
| `←`/`→`, `h`/`l` | Scroll sideways where lines are cut at the pane's edge. |
| `pgup`/`pgdn` | Scroll by a page. |
| `ctrl-u`/`ctrl-d` | Scroll by half a page. |
| `g`/`G`, `home`/`end` | Go to the top and to the bottom. |
| `z`, `o`, `s`, `?` | Do the same as on a question. |
| `tab`, `shift-tab`, `esc`, `q` | Go back to where you were. |
| `ctrl-c` | Quits asqr. |

The full-screen view, which `z` opens, has the same keys. There `z` goes back
too. [The context pane in
detail](01M68BT9BDTGM96WSRXRSYFZKY-the-context-pane-in-detail.md) shows both.

## In the session list

`L` lists the sessions waiting in your queue.

| Key | What it does |
|---|---|
| `↑`/`↓`, `k`/`j` | Move between the sessions. |
| `enter` | Opens the session under the cursor. |
| `esc`, `L` | Close the list. |
| `q`, `ctrl-c` | Quit asqr. |

## In the queue switcher and the start picker

`w` opens the queue switcher. The start picker is the same list, which asqr can
show before it starts. [Queues](01M68C1XV58STWHBH179QYXPZR-queues-keep-your-projects-apart.md)
explains both.

| Key | What it does |
|---|---|
| `↑`/`↓`, `k`/`j` | Move between the queues. |
| `enter` | Watches the queue under the cursor. |
| `backspace` | Deletes a queue that holds nothing or hides one with history, after a question. `enter` or `y` confirms, any other key keeps the queue. |
| `esc`, `q`, `w` | Close the switcher. In the start picker `q` quits asqr, and `esc` and `w` do nothing. |
| `ctrl-c` | Quits asqr. |

`backspace` leaves some queues alone: `default`, the one you watch, one given by
`--dir` and one in which sessions wait.

The last row makes a new queue, and there you type its name:

| Key | What it does |
|---|---|
| letters, digits, `-`, `_`, `.` | Go into the name. |
| `backspace` | Removes the last character. |
| `enter` | Watches the queue of that name. |
| `esc` | Stops typing, so the keys of the list work again. |
| `↑` | Goes back to the queues. |

## In the settings

`,` opens the [settings pane](01M68C1XVEMX1D38GK6GY0V1NZ-settings.md).

| Key | What it does |
|---|---|
| `↑`/`↓`, `k`/`j` | Move between the settings. |
| `←`/`→`, `h`/`l` | Change the value and save it at once. |
| `esc`, `q`, `,` | Close the pane. |
| `ctrl-c` | Quits asqr. |

The first time asqr starts, it asks for one setting on a screen of its own:

| Key | What it does |
|---|---|
| `↑`/`↓`, `k`/`j` | Move between the values and the button. |
| `enter`, `space` | On a value, pick it. `enter` then moves to the button. |
| `enter` on `[ Save and start ]` | Saves the setting and starts asqr. |
| `q`, `ctrl-c` | Quit without saving. The next start asks again. |

## In the intro and the help

`?` shows the help, and any key closes it. Any key also closes the dialog that
reports an invalid session. `i` shows the whole intro of a
session, which can be longer than its frame, so it has keys of its own:

| Key | What it does |
|---|---|
| `↑`/`↓`, `k`/`j` | Scroll by a line. |
| `pgup`/`pgdn` | Scroll by a page. |
| `ctrl-u`/`ctrl-d` | Scroll by half a page. |
| `g`/`G`, `home`/`end` | Go to the top and to the bottom. |
| `esc`, `q`, `i` | Close the intro. |
| `ctrl-c` | Quits asqr. |

## In a replay

[A replay](01M68KBBY1Y1YB4YFQ8WC37QP5-history-and-replay-look-at-what-you-answered.md)
shows a finished session again without changing it. You move through it with the
keys you know, and the keys that would change something do nothing.

| Key | What it does |
|---|---|
| `↑`/`↓`, `k`/`j`, `←`/`→`, `h`/`l` | Move between rows and questions. |
| `enter` | Goes to the next question, and from the last one to the `Result` tab. On a question listed there, goes to that question. |
| `d` | Shows details of the file on screen, such as its original path. Any key closes them. |
| `tab`, `pgup`/`pgdn`, `ctrl-u`/`ctrl-d`, `o`, `z`, `s`, `i`, `?`, `q`, `ctrl-c` | Do the same as on a question. |
| `space`, `1`-`9`, `n`, `backspace`, `L`, `w`, `,`, `ctrl-g` | Do nothing. |
