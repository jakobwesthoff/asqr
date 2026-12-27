---
title: "Queues: keep your projects apart"
tags: [guide/queues]
site:
  index: true
  label: Queues and settings
  order: 4
---
When several agents work for you at once, their questions can end up in one
long line. Queues keep them apart, for example one queue for each project. A
queue holds the sessions that wait for you, and one asqr watches one queue. This
page shows how asqr and your agents find the same queue, and how you move
between queues.

## Inside tmux

Give each project a tmux session of its own, and start asqr and your agent in
it. There is nothing to set up: the queue has the name of the tmux session, and
everything in that session uses it. In a tmux session `myproject`, both use the
queue `myproject`.

To use another queue in a tmux session, start asqr with its name:

```sh
asqr --queue weekly
```

asqr remembers the choice in the tmux session, so the agents there follow it,
and so does the next `asqr` you start there.

## Outside tmux

Without tmux, asqr and all your agents use the queue `default`. That is enough
as long as you don't mind the questions of all projects in one place. To keep a
project apart, name a queue in both places:

1. Start asqr with the name of the queue:

   ```sh
   asqr --queue myproject
   ```

2. Tell your agent to use the same queue, for example "Ask me through asqr,
   with `--queue myproject`."

A name can have letters, digits, `-`, `_` and `.`, and does not start with a
`.`. The queue needs no other preparation, as asqr creates it on first use.

### The start picker

Once you have queues besides `default`, a plain `asqr` asks which one to watch.
Pick a queue with `↑`/`↓` and `enter`, or type a new name on the last row.

![The start picker, which asks which queue to watch before asqr starts](../pictures/start-picker.png)

asqr does not ask when you start it with `--queue`, or when another asqr already
watches each of your other queues. It then starts right away.

## When sessions wait in another queue

An agent may ask in a queue you are not looking at. When no asqr watches that
queue, the status line above the key bar tells you, such as `2 sessions wait in
asqr-todos`. It does so without a bell or a notification.

![The status line says two sessions wait in another queue](../pictures/status-elsewhere.png)

You don't have to quit asqr to answer them. Press `w` and switch to that queue.

## Moving to another queue

`w` opens the queue switcher, which lists your queues and how many sessions wait
in each. Move with `↑`/`↓` and press `enter` to switch. asqr saves the answers
you have given so far as drafts, so you can come back and go on.

![The queue switcher over a session, inside tmux](../pictures/queue-switcher.png)

The dim queues at the bottom belong to another asqr, so you cannot switch to
them. If that asqr runs in tmux, the row names its tmux session.

To start a new queue, move to `✎ New queue`, type a name and press `enter`.

![Typing the name of a new queue in the queue switcher](../pictures/switcher-new-queue.png)

From then on, your agents have to ask in the new queue too. The bottom edge of
the frame says whether you have to tell them:

- Inside tmux, `agents in tmux session <name> follow this asqr`: you have
  nothing to do.
- Outside tmux, `tell your agents: --queue <name>`: pass that on to your
  agent. For `default` there is no such line, as agents use it without a flag.

## The sessions waiting

Several sessions can wait in the same queue, and you can answer them in any
order. `L` lists them with how many questions of each are answered. `enter`
switches to the session under the cursor, and `esc` closes the list.

![The list of the sessions waiting in the queue](../pictures/session-list.png)

## Hiding and deleting a queue

When a project is finished, its queue still shows in the switcher. To take it
out, press `w`, move to the queue and press `backspace`. The status line asks
first, `enter` or `y` confirms, and any other key keeps the queue.

- A queue with finished sessions is hidden. Its history stays, so you can still
  look at your answers with [history and
  replay](01M68KBBY1Y1YB4YFQ8WC37QP5-history-and-replay-look-at-what-you-answered.md).
- A queue that holds nothing is deleted.

A hidden queue comes back by itself as soon as an agent asks in it or you start
asqr on it.

Some queues stay, such as `default`, the queue you are watching and a queue in
which sessions still wait. The status line then says why.

> [!NOTE]
> asqr cleans up empty queues by itself. When you quit and the queue you
> watched holds nothing, asqr deletes it, unless it is `default` or a directory
> you chose with `--dir`.

### From the command line

`asqr queues` lists your queues, and `asqr queues --hidden` the hidden ones:

```
QUEUE      WAITING  ANSWERED  WATCHED BY
default          0         0  nobody
myproject        0        12  nobody
```

`asqr queues hide <name>` hides a queue as `backspace` does. To delete a queue
with everything in it, your answers included, use `delete`:

```sh
asqr queues delete myproject
asqr queues delete myproject --yes
```

The first command shows what the queue holds and deletes nothing. The second
deletes it. `asqr queues delete --empty` does the same for every queue that holds
nothing and that no asqr watches, and it needs `--yes` too.

> [!IMPORTANT]
> `asqr queues hide` and `asqr queues delete <name>` refuse a queue an asqr is
> watching. Switch that asqr to another queue or quit it first. They also
> refuse a queue in which sessions wait. With `--force` asqr rejects those
> sessions first, and an agent that waits for one of them gets the rejection.

## Choosing the queue yourself

You can also set the queue for a script, or for everything you start in one
shell. Commands such as `asqr ask` and `asqr wait` take the same flags and
variables as asqr itself:

- `--queue <name>` or the variable `ASQR_QUEUE` names a queue.
- `--dir <path>` or the variable `ASQR_DIR` uses a directory of your own as the
  queue. Your agents need the same path, inside tmux too.

A flag wins over a variable, and a variable over the queue of the tmux session.
`asqr paths` prints the queue asqr would use and where it lies. [Files,
variables and the
log](01M68CASKVXFA54B7MJHTKFFGW-files-variables-and-the-log.md) describes what is
in it.
