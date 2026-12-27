---
title: "Commands"
tags: [guide/reference]
site:
  order: 2
---
Look up here what each asqr command does, which flags it takes and what its exit
code means. To answer questions you need only the first one, `asqr`. The others
let you look back at finished sessions and tidy up, and your agent asks with
them.

`asqr --help` lists the commands too, `asqr <command> --help` describes the
flags of one, and `asqr --version` prints the version.

## Commands

### Answer sessions

| Command | What it does |
|---|---|
| `asqr`, `asqr watch` | Starts asqr in your terminal, where you answer sessions. |

| Flag | What it does |
|---|---|
| `--no-notify` | Sends no desktop notification when a session arrives. |
| `--no-bell` | Does not ring the terminal bell when a session arrives. |
| `--no-title` | Leaves the terminal title alone. |
| `--layout auto\|beside\|below` | Shows context beside or below the question, whatever the `Context` setting says. `auto` picks by the shape of your terminal. |

### Look at finished sessions

A finished session stays available after you sent it. `asqr history` lists the
finished sessions, each with a short reference, the `REF`. `asqr replay` takes
that reference and shows the session again. [History and
replay](01M68KBBY1Y1YB4YFQ8WC37QP5-history-and-replay-look-at-what-you-answered.md)
explains both.

| Command | What it does |
|---|---|
| `asqr history` | Lists the finished sessions of the queue, the newest first. |
| `asqr replay <ref>` | Opens a finished session read-only, with your answers filled in. |

| Flag | Command | What it does |
|---|---|---|
| `--limit <count>` | `history` | Lists at most this many sessions of each queue. The default is 10. |
| `--since <age>` | `history` | Lists only sessions finished within this age, such as `2d`. |
| `--all` | `history` | Lists the sessions of every queue. Together with `--queue` or `--dir` it lists every session of that queue. |
| `--json` | `history`, `replay` | Prints the list or the session as JSON. |
| `--extract <dir>` | `replay` | Writes the session, its result and the kept files into a new or empty directory. |

### Make room

These commands work on finished sessions. [Keeping files, compact and
prune](01M68KBBYC1XNESEFMG0QW8GW1-keeping-files-compact-and-prune.md) explains
what each of them removes.

| Command | What it does |
|---|---|
| `asqr history compact` | Packs sessions and results older than 30 days into one zip for each month. Copies of files that no session shows any more are removed. |
| `asqr history prune --older-than <age>` | Deletes the archived sessions and results of months older than this age, with the files kept for them. |
| `asqr history delete <ref>` | Deletes one finished session, with the files kept for it alone. Its result stays. |

| Flag | Command | What it does |
|---|---|---|
| `--all` | `compact` | Packs every named queue. |
| `--older-than <age>` | `prune` | The age, at least 30 days, such as `90d`, `5w`, `6mo` or `1y`. A month counts as 30 days and a year as 365. |
| `--yes` | `prune`, `delete` | Deletes. Without it, the command only lists what it would delete. |

### Manage queues

[Queues](01M68C1XV58STWHBH179QYXPZR-queues-keep-your-projects-apart.md) explains
what a queue is and when to hide or delete one.

| Command | What it does |
|---|---|
| `asqr status` | Lists the waiting and the answered sessions of the queue, and the asqr that watches it. |
| `asqr queues` | Lists the queues in use, how many sessions wait in each and which asqr watches it. |
| `asqr queues hide <name>` | Takes a queue out of the lists and keeps its history. |
| `asqr queues delete <name>` | Deletes a queue with all its history. |
| `asqr queues delete --empty` | Deletes every named queue that holds nothing and that no asqr watches. |
| `asqr paths` | Prints where the queue, the log and the settings file are. |

| Flag | Command | What it does |
|---|---|---|
| `--json` | `status`, `queues`, `paths` | Prints the output as JSON. |
| `--limit <count>` | `status` | Lists at most this many answered sessions. The default is 10. |
| `--all` | `status` | Lists every answered session. It does not combine with `--limit`. |
| `--since <age>` | `status` | Lists only sessions answered within this age, such as `2h`. |
| `--hidden` | `queues` | Lists the hidden queues instead. |
| `--force` | `queues hide`, `queues delete` | Goes on although sessions wait in the queue, and rejects them first. |
| `--yes` | `queues delete` | Deletes. Without it, the command only lists what it would delete. |

### Ask questions

Your agent or a script asks with these commands. [How an agent
asks](01M68C6WTNJGM2A5WY0C3EYKRT-how-an-agent-asks.md) shows them at work.

| Command | What it does |
|---|---|
| `asqr new` | Prints an example session to start a session file from. |
| `asqr validate <file>` | Checks a session file and reports errors and warnings. |
| `asqr ask <file>` | Checks a session file, puts it into the queue and prints its id. A session without an id gets one, and the paths of its files become absolute. |
| `asqr wait <id>` | Waits until the session has a result and prints it. |
| `asqr result <id>` | Prints the result if it is there, without waiting. |
| `asqr withdraw <id>` | Takes a waiting session back and prints its result, with the status `withdrawn`. |
| `asqr schema` | Prints the JSON Schema of session files. |
| `asqr skill` | Prints the skill, the instructions for agents that come with asqr. |
| `asqr skill <part>` | Prints one part of them, such as `context`. |

| Flag | Command | What it does |
|---|---|---|
| `--wait` | `ask` | Waits for the result and prints it instead of the id. |
| `--timeout <secs>` | `wait`, `ask --wait` | Stops waiting after this many seconds. Without it, the command waits until there is a result. |
| `--replaces <id>` | `ask` | Withdraws this waiting session and puts the new one in its place. What you had entered is carried over where it fits. |
| `--force` | `ask` | Moves an unread result of the same id into the archive first. With `--replaces`, it replaces a session even if you have started answering it. |
| `--force` | `withdraw` | Withdraws a session even if you have started answering it. |
| `--result` | `schema` | Prints the JSON Schema of result files. |
| `--install <dir>` | `skill` | Writes the instructions as a skill to `<dir>/asqr/`. |

## Flags every command takes

A command works on one queue, and usually asqr finds the right one itself. To
name another, add one of these flags. They do not combine.

| Flag | What it does |
|---|---|
| `--queue <name>` | Works on the queue of this name. |
| `--dir <path>` | Works on the queue in this directory. |

[Queues](01M68C1XV58STWHBH179QYXPZR-queues-keep-your-projects-apart.md) says how
asqr chooses the queue without them. `asqr queues hide` and `asqr queues delete`
take the queue's name as an argument, so these flags choose nothing there.

## Exit codes

A script can tell from the exit code how a command ended. The codes from 10 to
14 say what became of a session. `asqr history` and `asqr replay` never end with
them, as they show how a session ended in their output.

| Code | Meaning |
|---|---|
| 0 | Success. For `wait` and `result`: you submitted the session. |
| 1 | asqr failed or refused, for example because the queue is watched by another asqr or there is no terminal. |
| 2 | A wrong argument, or a variable with a wrong value. |
| 10 | You rejected the session. |
| 11 | The session file is invalid. |
| 12 | There is no result yet. |
| 13 | No result will come: the queue does not know the id, or the session left without a result. |
| 14 | The asker took the session back. |

The reason for a failure stands on stderr. An error starts with `error: `, a
warning with `warning: ` and advice for the next step with `hint: `. [Common
questions](01M690YKZXCMGCA31H3HTHFYJE-common-questions.md) explains the errors
you are most likely to meet.
