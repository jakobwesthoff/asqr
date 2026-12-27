---
title: "The skill and other agents"
tags: [guide/agents]
site:
  order: 3
---
The skill is a text that teaches an agent how to ask you through asqr: how to
write the questions, how to wait for you, and what to do with your answers.
It is part of asqr, so for most agents you have nothing to install. This page
says what to do when an agent does not find the skill, and how to install it
as a file.

## Point your agent to the skill

Tell your agent to use asqr, and it can find the skill through `asqr --help`,
which tells agents to run `asqr skill`. This works with any agent that can
run shell commands and write files. If yours does not find its way, name the
command:

> Run `asqr skill`, read all of its output, and then ask me the open
> questions through asqr.

`asqr skill` always prints the skill that matches the asqr you run, so there
is nothing to update separately.

The skill also sets a limit: an agent uses asqr only when you ask for it.
[What your agent can ask
you](01M68C6WV57K25ZD05875QJY73-what-your-agent-can-ask-you.md) shows how to
ask.

## Install the skill as a file

Many agents load skills from a directory of their own. If you want the asqr
skill there with your other skills, let asqr write it. For Claude Code, run
this in your project:

```sh
asqr skill --install .claude/skills
```

This creates `.claude/skills/asqr`, for this project only. To have the skill
in all your projects, install it into your home directory:

```sh
asqr skill --install ~/.claude/skills
```

> [!IMPORTANT]
> An installed copy does not change when you update asqr. Run the same
> command again to replace it. If you forget, `asqr ask` tells your agent
> that the copy is older than asqr and that it should ask you whether to
> update it.

## Directories of other agents

For another agent, give `--install` the directory where that agent looks for
skills. These are some of them:

| Agent | In a project | For all projects |
|---|---|---|
| Claude Code | `.claude/skills` | `~/.claude/skills` |
| Codex | `.agents/skills` | `~/.agents/skills` |
| Cursor | `.cursor/skills` | `~/.cursor/skills` |
| Gemini CLI | `.gemini/skills` | `~/.gemini/skills` |
| GitHub Copilot | `.github/skills` | `~/.copilot/skills` |

Cursor, Gemini CLI and GitHub Copilot read `.agents/skills` and
`~/.agents/skills` as well. If you use several of these agents, one copy
there serves all of them except Claude Code.

If your agent is not in the table, look up its skills directory in its
documentation. If it has none, tell it to run `asqr skill`, as shown above.

> [!NOTE]
> If you moved your agent's directory with a variable such as
> `CLAUDE_CONFIG_DIR` or `COPILOT_HOME`, install into the `skills` directory
> below it, for example `"$CLAUDE_CONFIG_DIR/skills"`.

## Scripts

A script needs no skill. It writes a session file and runs the same commands
as an agent. [How an agent
asks](01M68C6WTNJGM2A5WY0C3EYKRT-how-an-agent-asks.md#asking-from-a-script)
has an example.
