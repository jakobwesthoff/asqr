---
title: "Files, variables and the log"
tags: [guide/reference]
site:
  order: 3
---
This page shows where asqr keeps your sessions, settings and log, and which
environment variables change what it does. You need it to back up or inspect
those files, to set up asqr from your shell, or to find out what asqr did.

## Where the files are

`asqr paths` prints where everything is on your machine. By default it is here:

| What | macOS | Linux |
|---|---|---|
| Queues | `~/Library/Application Support/asqr/queues/` | `~/.local/share/asqr/queues/` |
| Settings | `~/Library/Application Support/asqr/settings.toml` | `~/.config/asqr/settings.toml` |
| Log | `~/Library/Caches/asqr/asqr.log` | `~/.cache/asqr/asqr.log` |

On Linux, `XDG_DATA_HOME`, `XDG_CONFIG_HOME` and `XDG_CACHE_HOME` move them.

For a script, `asqr paths --json` prints the same as a JSON object with the keys
`root`, `queue`, `inbox`, `outbox`, `drafts`, `archive`, `lock`, `log` and
`settings`. `root` is the directory that holds `queues/`, and `null` with
`--dir`.

The [settings page](01M68C1XVEMX1D38GK6GY0V1NZ-settings.md) lists the keys of
the settings file.

## The queue

Each queue is a directory of its own, named after the queue. Outside tmux, the
one you use without naming any is `default`. The files in it follow a session on
its way: it waits in the inbox, your answers are saved as a draft, and when you
finish, the result goes to the outbox and the session into the archive.

```
<queue>/
  inbox/<id>.json                  sessions waiting for you
  drafts/<id>.json                 answers you have not sent yet
  outbox/<id>.json                 results for the asker
  archive/<id>.<ulid>.json         finished sessions
  archive/<id>.<ulid>.result.json  results `asqr ask --force` moved aside
  archive/invalid.<ulid>.json      session files whose name is no valid id
  archive/<YYYY-MM>.zip            older sessions and results, one zip a month
  archive/files/<sha256>.<ext>     copies of files a finished session showed
  lock                             held by the asqr that watches the queue
  drafts.lock                      held while asqr changes files in the queue
  active                           marks a named queue as in use
```

asqr packs what is older than 30 days into the monthly zips. It never deletes a
session or a result on its own. [Keeping files, compact and
prune](01M68KBBYC1XNESEFMG0QW8GW1-keeping-files-compact-and-prune.md) explains
the archive and how you make room in it.

## Environment variables

To give asqr a setting for every start, or for one project, set a variable in
your shell. A flag wins over its variable, and an empty variable counts as
unset.

| Variable | What it sets |
|---|---|
| `ASQR_QUEUE` | The queue by name, like `--queue`. |
| `ASQR_DIR` | The queue by directory, like `--dir`. It does not combine with `ASQR_QUEUE`. |
| `ASQR_LAYOUT` | Where context shows: `auto`, `beside` or `below`, like `--layout`. |
| `ASQR_KEEP_FILES` | Which copies asqr keeps of the files a session showed: `compact`, `exact` or `off`. |
| `ASQR_LOG` | How much goes into the log, see [below](#the-log). |
| `NO_COLOR` | Any value makes asqr draw without colours. |
| `VISUAL`, `EDITOR` | The editor `ctrl-g` opens. `VISUAL` comes first. |

`ASQR_LAYOUT` and `ASQR_KEEP_FILES` also win over the settings file, so the
settings pane cannot change what they set.

> [!NOTE]
> asqr also reads variables your system sets: `HOME`, `TMPDIR`, variables that
> name your terminal or tmux, such as `TERM_PROGRAM`, and those that move the
> skills directory of an agent, such as `CLAUDE_CONFIG_DIR`.

## The log

When you want to know what asqr did, for example with a session you miss, look
into `asqr.log`. asqr writes a line there when it drops, finishes, archives or
deletes a session. asqr writes no text you typed into it: a line names ids,
status and counts, but no answers or notes.

For more detail, set `ASQR_LOG` to a level such as `debug`. The default is
`info`.

```sh
ASQR_LOG=debug asqr
```

That includes messages from the libraries asqr uses. `ASQR_LOG=info,asqr=debug`
adds only the details of asqr itself.

When `asqr.log` reaches 1 MiB, the next asqr command that opens it moves it to
`asqr-<timestamp>.log` in the same directory and starts a new one. Moved logs
are compressed later and never deleted.

> [!NOTE]
> Logs from asqr 0.15.0 and earlier may hold some of your answers and notes.
> If you used such a version and don't want to keep them, quit asqr and delete
> `asqr.log` and the moved logs beside it.
