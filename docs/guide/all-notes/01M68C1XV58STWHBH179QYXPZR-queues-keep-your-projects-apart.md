---
title: "Queues: keep your projects apart"
tags: [guide/queues]
site:
  index: true
  label: Queues and settings
  order: 4
---
Sessions wait in a queue, and one asqr watches one queue. Queues keep the
questions of your projects apart, and most of the time they need no setup.

## Most of the time

- Inside tmux, each tmux session has a queue of its own, which asqr and
  the agents of that tmux session use without any setup.
- Outside tmux, asqr and your agents use the default queue.
- To keep the questions of a project apart outside tmux, start `asqr
  --queue <name>` and tell your agent to use `--queue <name>` too.
- Once there is a queue besides `default` that no other asqr watches, a
  plain `asqr` outside tmux asks which queue to watch before it starts.
  `↑`/`↓` and `enter` pick one; [the start picker](#the-start-picker)
  below shows it.
- A project is finished and its queue clutters the switcher: press `w`, move to
  the queue and press `backspace`. The status line asks first, and `enter` or
  `y` confirms. A queue that holds nothing is deleted, any other is hidden and
  keeps its history. [Hiding and deleting a queue](#hiding-and-deleting-a-queue)
  has the rest.

> [!TIP]
> You do not need to quit asqr to watch another queue: `w` opens the
> queue switcher, and asqr saves the drafts of the old queue before it
> switches.

## Details

This part covers choosing the queue in detail, moving between queues
and the lists asqr shows about them.

### Which queue

A queue is a directory with an inbox for the sessions, an outbox for the
results, a place for drafts and an archive.

The default queue lives in the platform's data directory, in
`~/Library/Application Support/asqr/` on macOS and
`$XDG_DATA_HOME/asqr/` on Linux, usually `~/.local/share/asqr/`.
`asqr paths` prints where the queue and its files are.

- `--queue <name>` or `ASQR_QUEUE` picks a named queue under that
  directory, which keeps the questions of projects apart.
- `--dir <path>` or `ASQR_DIR` names the queue directory itself, the one
  with `inbox/` inside.
- A flag wins over a variable, and a variable wins over the tmux session
  and the default.
- An empty variable counts as unset, and so does one whose value is not
  UTF-8.

A queue given by `--dir` or `ASQR_DIR` is named by its absolute path, with
`~` for your home folder: on the waiting screen, in the title bar, in the
terminal title, in the queue switcher and in the status line after a
switch. The switcher's footer tells your agents that path written for a
shell.

`asqr ask`, `asqr wait` and the other commands take the same flags and
variables.

### Inside tmux

Inside tmux, asqr and the agents of the same tmux session use one queue
without any setup. It is the queue asqr pinned in that session, and at
first the queue named after the session, so several tmux sessions keep
their questions apart. `asqr --queue <name>` pins another queue in the
session. `asqr queues` lists the queues in use with their waiting and
answered sessions and the asqr that watches each, with that asqr's tmux
session.

### The sessions waiting

`L` opens the list of the sessions waiting in the queue, in queue order,
each with how many of its questions are answered. `↑`/`↓` or `k`/`j`
move, `enter` switches to the session, and `esc` or `L` close the list.

![The list of the sessions waiting in the queue](../pictures/session-list.png)

### Moving to another queue

`w` opens the queue switcher, so you can change the queue without a restart. It
lists the queues in use, sorted by name, with `default` among them. A queue with
waiting sessions shows `N waiting`, and the queue this asqr watches ends in
`◀ this asqr`. A queue given by `--dir` stands first. Queues that another asqr
watches follow below a blank row, dim, with `watched in tmux <session>`, and the
cursor never reaches them.

`↑`/`↓` or `k`/`j` move, `enter` switches to the queue under the cursor,
`backspace` deletes or hides it, and `esc`, `q` or `w` close the switcher. The
key bar names `backspace` on every queue row, as `delete` or `hide`, dim where
the switcher refuses the row. The footer on the frame's bottom edge says what a
switch means for the agents. Inside tmux it reads `agents in tmux session <name>
follow this asqr`. Outside tmux it reads `tell your agents: --queue <name>`.

![The queue switcher over a session, inside tmux](../pictures/queue-switcher.png)

The last row the cursor reaches is `✎ New queue`. It is a field as soon as
the cursor stands on it: letters, digits, `-`, `_` and `.` type there,
and `enter` with a name switches to a new queue of that name. A name does
not start with a `.`.

![Typing the name of a new queue in the queue switcher](../pictures/switcher-new-queue.png)

When you switch, asqr saves the draft of every session of the old queue that
holds an answer, and only then lets go of the old queue. The status line says
what came of it, such as `watching default · 2 sessions wait in asqr-todos`. In
a field `w` types, and the focused pane takes it. While `asqr history compact`,
`asqr queues hide` or `asqr queues delete` holds the queue for a moment, the
switch fails with `cannot switch to queue <name>: it is busy; try again in a
moment`, and so does a pick in the start picker.

### Hiding and deleting a queue

A queue stays in the lists after you finished with its project. `backspace` on
its row in the queue switcher (`w`) or in the start picker takes it out, after a
question in the status line:

- A queue that holds nothing, with no session, result, draft or archive entry,
  is deleted. The question reads `delete queue <name>? It holds nothing.`
- Any other queue is hidden, and the question reads `hide queue <name>? Its
  history stays.` Its finished sessions stay, so `asqr history --all` and `asqr
  replay` still find them.

`enter` or `y` confirms, and any other key keeps the queue.

At the command line:

- `asqr queues hide <name>` hides a queue, and `asqr queues --hidden` lists the
  hidden ones.
- `asqr queues delete <name>` deletes a queue with all its history: sessions,
  results, drafts, month bundles and kept files. Without `--yes` it lists what
  the queue holds, the results in the outbox apart, and deletes nothing.
- `asqr queues delete --empty` deletes every named queue that no asqr watches
  and that holds nothing. It too only lists them without `--yes`.

asqr also deletes the named queue it watches when it quits and the queue holds
nothing, such as one made by starting asqr in a tmux session and never used. The
default queue, a queue given by `--dir` and a queue directory that is a symbolic
link stay, and so does a queue the switcher leaves.

- An agent that asks into a hidden queue, or an asqr started on it, brings it
  back. A tmux session keeps its pin of a hidden or deleted queue, so the next
  question of an agent in that session brings a hidden queue back and makes a
  deleted one again, empty.
- `backspace` leaves the default queue, the queue this asqr watches and a queue
  given by `--dir` alone, and the status line says why. At the command line,
  `asqr queues hide` refuses the default queue, and both `hide` and `delete`
  refuse a queue an asqr watches.
- A queue with waiting sessions is refused in the switcher and the picker, and
  the status line names `asqr queues hide --force <name>`. `--force` rejects the
  waiting sessions first, with a reason that names the queue, so the `asqr wait`
  of each waiting agent ends with exit code 10.
- `asqr queues delete` needs `--force` for a queue with waiting sessions too,
  and rejects them the same way. A `wait` running at that moment ends with 10,
  one started after the deletion with 13.

### Which queues the lists show

`asqr queues`, the switcher and the start picker list the queues in use. A
named queue is in use once something is asked into it or an asqr is
started on it, and while a session waits in it or an asqr watches it. The
default queue is always in use. `asqr queues --hidden` lists the others.
A queue from before asqr 0.17.0 is out of the lists until the next ask into
it or the next start on it, unless a session waits in it or an asqr
watches it.

### Other queues with waiting sessions

While asqr has nothing to say, the status line counts the sessions
waiting in named queues that no asqr watches, such as
`2 sessions wait in asqr-todos   w  queues`. It never rings or notifies,
as several queues can be fine. asqr looks at the other queues when it
starts, when the switcher closes and every 5 seconds.

![The status line says two sessions wait in another queue](../pictures/status-elsewhere.png)

### The start picker

Outside tmux, when no flag or variable chose a queue, and when there is a queue
besides `default` that no other asqr watches, asqr asks which queue to watch
before it starts. The picker is the switcher's list under a title line that
reads `asqr`. `↑`/`↓` move, `enter` watches the queue under the cursor,
`backspace` deletes or hides it as in the switcher and `q` quits. While the
new-queue row has the keys, the key bar reads `enter create esc stop typing`. A
queue that another asqr took in the meantime, or one asqr cannot watch or read,
leaves the picker open with the notice of a failed switch in its status line.
The first-start screen, where it shows, comes before the picker.

On a terminal smaller than 60 columns by 15 rows the picker shows the
message that asqr needs at least that size, as the session screen does.
Under `NO_COLOR` it draws without colours and keeps bold and dim.

![The start picker, which asks which queue to watch before asqr starts](../pictures/start-picker.png)
