---
title: "Common questions"
tags: [guide/start]
site:
  order: 3
---
This page answers what comes up around your first sessions: what asqr needs
from your agent, and what happens to your answers. If something is not
working right now, go to [When something does not
work](#when-something-does-not-work), which starts from what you see on
your screen.

## Before your first session

### Which agents work with asqr?

Every agent that can run shell commands and write files. Claude Code, which
this guide uses as its example, is one of them. A script can ask in the
same way, with the same commands. [How an agent
asks](01M68C6WTNJGM2A5WY0C3EYKRT-how-an-agent-asks.md) shows them.

### Do I need an MCP server?

No, asqr has none and your agent needs none. The agent writes its questions
into a file, hands it over with `asqr ask` and gets your answers from `asqr
wait`. These are ordinary shell commands, so there is nothing to
configure.

> [!NOTE]
> You can take longer to answer than your agent lets a command run. `asqr
> wait --timeout` ends before that limit, and the agent starts it again
> until your answers are there.

### Do I have to install anything into my agent?

No. When you tell your agent to use asqr, it can read the instructions from
asqr itself, with `asqr skill`. If you prefer a copy among your agent's
skills, [The skill and other
agents](01M68C6WTY7EK8Q9RB1MCWSFM3-the-skill-and-other-agents.md) shows how
to install one.

### Will my agent start using asqr on its own?

The instructions in asqr tell your agent to use it only when you ask for
it, for example with "ask me through asqr". Without that, your agent is to
ask you the way it normally does.

### Do I need tmux?

No. asqr and your agent find each other in two plain terminals. If you work
in tmux, each tmux session keeps its own questions, which is handy with
several projects.
[Queues](01M68C1XV58STWHBH179QYXPZR-queues-keep-your-projects-apart.md)
shows how to keep projects apart with and without tmux.

### Does asqr send anything over the network?

No. asqr and your agent exchange files on your machine, and asqr has no
networking.

## While you work with it

### What if asqr is not running when my agent asks?

Nothing is lost. The session waits, and asqr shows it when you start it.
Your agent gets a warning that no asqr is watching, with the advice to ask
you to start it.

### Can several agents ask at once?

Yes. Their sessions wait in the order they arrive, and you answer them one
after another. Press `L` to see which ones are waiting.

### Can I stop in the middle?

Yes. Press `q` to quit, and asqr keeps your answers as a draft. While you
type in a field, press `esc` first. The next time you open the session,
your answers are back. [Review, submit and come back
later](01M68BT9BMFVCVEAACWR03B827-review-submit-and-come-back-later.md)
has more on this.

### What if I do not want to answer a session?

You can reject it. On the review tab, go to the `Reject` field, type a
reason if you like and press `enter`. Your agent learns that you rejected
the session, and why.

If you have answered in the chat already, tell your agent to take the
session back instead.

### What does my agent get back?

Your answers and all your notes. It also learns which questions you skipped
and where you left a default as it was. [How an agent
asks](01M68C6WTNJGM2A5WY0C3EYKRT-how-an-agent-asks.md) shows a complete
result.

### Can I see later what I answered?

Yes. `asqr history` lists the finished sessions of your queue, and with
`--all` those of every queue. `asqr replay <REF>` opens one again with your
answers, using the reference from that list. [History and
replay](01M68KBBY1Y1YB4YFQ8WC37QP5-history-and-replay-look-at-what-you-answered.md)
explains both.

### Does asqr delete my sessions?

Not on its own. Finished sessions and your answers stay until you delete
them, and every command that deletes them needs `--yes`. [Keeping files,
compact and
prune](01M68KBBYC1XNESEFMG0QW8GW1-keeping-files-compact-and-prune.md) shows
how to clean up.

### How do I update asqr?

With Homebrew, run `brew upgrade asqr`. If you built it with `cargo`, run
`cargo install asqr` again. If you downloaded a binary, replace it with the
one from the [latest
release](https://github.com/jakobwesthoff/asqr/releases/latest).

Then quit asqr and start it again, so that the new version runs. If you
installed the skill as a file, [install it
again](01M68C6WTY7EK8Q9RB1MCWSFM3-the-skill-and-other-agents.md#install-the-skill-as-a-file)
too.

## When something does not work

Find the heading that matches what you see. Each section says what is
behind it and what to do.

### Nothing shows up when my agent asks

Your agent has asked, but asqr still says "Nothing to answer". Most likely
the two use different queues. A queue is the place where sessions wait, and
asqr watches one at a time. Each tmux session has its own queue, so this
happens when only one of the two runs in tmux, or when they run in
different tmux sessions.

Look at the line above the keys at the bottom. If it says something like `1
session waits in default`, press `w`, move to that queue and press `enter`.
asqr then shows the session.

If there is no such line, run `asqr queues` in another terminal. It lists your
queues, how many sessions wait in each and which asqr watches it. When another
asqr watches the queue with your session, answer it there.

To avoid this the next time, start asqr and your agent the same way: both
in plain terminals, or both in one tmux session.
[Queues](01M68C1XV58STWHBH179QYXPZR-queues-keep-your-projects-apart.md)
explains which queue each of them uses.

### No desktop notification arrives

asqr asks your terminal to show the notification, and not every terminal
can. Ghostty, iTerm2 and kitty, for example, do. In other terminals, listen
for the bell, which asqr rings when a session arrives.

If you use tmux, it also has to let the notification through. [Inside
tmux](01M68C1XVP8WV9Z6NWRJ1BEWT8-notifications-the-terminal-and-tmux.md#inside-tmux)
gives the lines for your tmux configuration.

> [!NOTE]
> Sessions that were already waiting when you started asqr do not trigger a
> notification.

### Images show as coarse blocks

Your terminal cannot show images, or tmux does not let them through. asqr
then draws the image with blocks instead. To see the real image:

- Use a terminal that shows images, such as Ghostty, kitty, iTerm2 or WezTerm.
- In tmux, add the lines from [Inside
  tmux](01M68C1XVP8WV9Z6NWRJ1BEWT8-notifications-the-terminal-and-tmux.md#inside-tmux)
  to your configuration.

Then start asqr again, as it checks only at the start what your terminal
can show.

### An image stays blank in tmux

Most likely the image arrived while your terminal showed something else in
tmux, and it got lost. In Ghostty and kitty, for example, asqr sends it again
when you come back, but only if tmux reports that you did. [Inside
tmux](01M68C1XVP8WV9Z6NWRJ1BEWT8-notifications-the-terminal-and-tmux.md#inside-tmux)
has the setting for that, `focus-events`, and the steps to make it take
effect.

### asqr says another asqr is watching this queue

```
error: another asqr is watching this queue (pid <pid> on <host>)
```

You have an asqr open already, in another terminal. Only one can watch a
queue at a time. Answer in the one that is open, or quit it and start asqr
here again. If you cannot find it, `asqr queues` shows for each queue which
asqr watches it, and in which tmux session that asqr runs.

### asqr says it needs a terminal

```
error: asqr needs a terminal; run it in a terminal of its own
```

Something started asqr where it has no screen and no keyboard. That can be
a script, or your agent. Open a terminal and start `asqr` there yourself.

### asqr says the terminal is too small

asqr needs at least 60 columns by 15 rows. Make the window or the tmux pane
larger, and the session shows again.

### asqr shows a red card instead of a file

asqr could not show a file that belongs to the question. The card names the
file and the reason, for example that the file does not exist. If you
need it to decide, skip the question and write in a note (`n`) what was
missing, so that your agent can ask again. [An entry asqr cannot
show](01M68BT9BDTGM96WSRXRSYFZKY-the-context-pane-in-detail.md#an-entry-asqr-cannot-show)
lists the reasons.

### A dialog says a session is invalid

Your agent wrote a session file with mistakes in it, so asqr cannot show the
questions. You do not have to repair anything: your agent gets the same list
of problems and can ask again. Press any key to close the dialog. [When a
session is
invalid](01M68BT9BMFVCVEAACWR03B827-review-submit-and-come-back-later.md#when-a-session-is-invalid)
shows an example.

### My agent says asqr does not know a kind or type

The asqr on your screen is older than the one your agent uses. This happens
when you update asqr while it is running. Quit asqr, start it again and
tell your agent to ask once more.

### A setting does not change

In the settings pane, `←`/`→` do nothing on a row that says `set by`, such as
`set by ASQR_LAYOUT`. The setting then comes from the flag or variable named
there. Start asqr without it, and you can change the setting in the pane.
[Settings](01M68C1XVEMX1D38GK6GY0V1NZ-settings.md#when-a-setting-does-not-change)
has the details.

### asqr takes too much disk space

Finished sessions stay on your disk, together with the copies asqr kept of
the files they showed. To see what you could delete, list the old ones, for
example those from more than 90 days ago:

```sh
asqr history prune --older-than 90d
```

This deletes nothing yet. Run it again with `--yes` to delete what it
listed. [Making
room](01M68KBBYC1XNESEFMG0QW8GW1-keeping-files-compact-and-prune.md#making-room)
has more ways.
