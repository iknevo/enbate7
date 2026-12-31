---
name: hex
description: Read Enbate7's local dictation history and meeting transcripts, or drive Enbate7 dictation, settings, vocabulary, and models from the command line. Use when asked what was said in a meeting, for a transcript or notes, to search past dictations, to teach Enbate7 a name it mishears, or to install, configure, and manage Enbate7. Everything is local; Enbate7 has no cloud API.
---

# Enbate7

Enbate7 is a local voice appliance for macOS, Windows, and Linux: dictation, no-bot
meeting transcription, screen capture, and a read-only MCP server. The `hex`
command reads files on this machine. It never sends audio or text anywhere.

Source: https://github.com/anomalyco/hex (MIT). Docs:
https://anoma.ly/hex/llms-full.txt.

## Check what is installed

```sh
hex --version
enbate7 status --json
```

`enbate7 status --json` names what Enbate7 is doing and the OS's capabilities. On a
Mac, Enbate7 links `hex` into `/opt/homebrew/bin`, `/usr/local/bin`, or
`~/.local/bin` the first time it launches, and General › Control with an agent
does it on request. If `hex` is still missing, the app may be installed
without the link:

```sh
ln -s /Applications/Enbate7.app/Contents/MacOS/hex ~/.local/bin/hex
```

Linux and Windows installs put it on the PATH. Do not install Enbate7 unless the
person asks; read-only commands need no running app.

## Read meetings

Meetings runs on macOS, Windows, and Linux, off until it is turned on in the
Meetings tab. The read commands work on all three and can read a mirrored
folder with `--meetings-dir <path>`.

```sh
enbate7 meetings list --since 7d --json          # ids, titles, times, durations
enbate7 meetings show latest --md                # the whole transcript as Markdown
enbate7 meetings show <id> --from 12:30 --to 18:00 --md
enbate7 meetings chapters latest --json          # topics with time spans
enbate7 meetings search 'release schedule'       # ranked passages across meetings
enbate7 meetings search --meeting latest 'plan'
enbate7 meetings show latest --srt > call.srt
```

- `latest` is the newest finished meeting. A meeting still recording reports
  only its transcript so far.
- Transcripts are speech recognition, so words can be misheard. Search is
  stemmed and fuzzy; quote a phrase to require it exactly.
- Speakers are `You` (the microphone) and `Them` (system audio). Remote
  speakers are not separated.
- Notes are a stored title and at most two sentences. Decisions and action items
  are in the transcript, not the notes.
- Every command takes `--json`, for a stable shape. Output is versioned.

## Read dictation history

```sh
enbate7 history --since 3d --json
enbate7 history --since 7d --search 'problems board' --json
enbate7 history --app 'OpenCode' --grep 'migration' --json
enbate7 history stats --since 7d --json
```

History keeps 7 days by default, up to 10,000 entries or 16 MiB. It stores text,
never audio, unless Keep recordings was turned on. Do not clear history without
an explicit request: `enbate7 history clear --yes` is permanent.

## Manage vocabulary

Vocabulary is the list of names and terms Enbate7 should spell right: people,
products, projects. A term can carry "sounds like" spellings, which are what a
transcript shows when Enbate7 mishears it. These commands go through the running
app, which saves the change as an edit in its window would.

```sh
enbate7 vocabulary list --json                   # every term with its spellings
enbate7 vocabulary add OpenCode                  # a term on its own
enbate7 vocabulary add OpenCode --sounds-like "open code,opencoat"
enbate7 vocabulary add "Ada Lovelace" --sounds-like "aid a lovelace"
enbate7 vocabulary add Synter --sounds-like "center,sinter"   # a name that sounds like a common word
enbate7 vocabulary remove OpenCode
```

- `--sounds-like` takes the misheard spellings, comma-separated. There is no
  other flag: the term is the one positional argument, so quote one with
  spaces.
- Adding a term that is already listed merges the new spellings into it, and
  answers `changed: false` when there are none. Terms match in any case.
- To find what to add, read `enbate7 history --since 7d --json` and look in
  `final_text` for a name or word that comes out wrong the same way more than
  once. Add the right spelling as the term and the wrong ones as
  `--sounds-like`. One odd transcript is not a pattern.
- A name can sound exactly like an ordinary word ("Synter" heard as
  "center"). History then shows the word often, mostly in its real sense, so
  count only the uses where the person meant the name. Enbate7 replaces every
  listed spelling wherever it appears, so listing "center" also turns each real
  "center" into "Synter". List a common word only when the name comes up far
  more than the word, and ask the person first. A spelling the person almost
  never means ("sinter") costs little to list.
- Say what you added. Don't remove or respell a term the person didn't name.
- Enbate7 has to be running: without it these exit 3 with `not-running`. Start it
  with `enbate7 start` only if the person asks.

## MCP for apps without a shell

An agent with a shell should run `hex`: it does everything on this page. For a
client without one (Claude Desktop, Cursor), the MCP server reads meetings
through typed tools and never starts Enbate7.

OpenCode, `opencode.json`:

```json
{ "mcp": { "servers": { "hex": { "type": "local", "command": ["hex", "mcp"] } } } }
```

Claude Code:

```sh
claude mcp add hex -- enbate7 mcp
```

Claude Desktop and Cursor:

```json
{ "mcpServers": { "hex": { "command": "hex", "args": ["mcp"] } } }
```

Tools: `list_meetings`, `search_transcripts`, `get_transcript`,
`get_meeting_notes`, `get_chapters`. Resource:
`hex-meeting://<meeting_id>`. The server is read-only: it cannot record, edit,
delete, or generate anything. Setup for each client:
https://anoma.ly/hex/mcp.

## Read a screen capture

Enbate7 Annotate captures someone's screen while they talk, click, and draw red
marks, as a `.hexannotation` folder: read `summary.md` first, then
`contact-sheet.webp` and `frames/`; `annotation.json` holds every word, mark,
and click. Run `enbate7 annotate list` for the newest captures first. With Labs ›
Agent tools for captures on (`enbate7 labs on annotate-agent-tools`), look closer
from the command line:

```sh
enbate7 annotate inspect --marks                 # what was said, drawn, and clicked
enbate7 annotate zoom --mark 2                   # a closer look at one mark
enbate7 annotate frames --from 0:04 --to 0:06
enbate7 annotate skill                           # the full guide for agents
```

The capture is the bug report: read it before asking the person to explain.
More: https://anoma.ly/hex/annotate/.

## Drive the app

Only run these when asked; they change the person's machine.

```sh
enbate7 start
enbate7 dictation toggle
enbate7 dictation stop --print                    # answers with the transcript
enbate7 transcribe meeting.m4a                   # a file, no app needed
enbate7 settings list --json                     # every setting, its value and kind
enbate7 settings get dictation_hotkey
enbate7 settings set dictation_hotkey menu
enbate7 settings set meetings.enabled true
enbate7 labs list
```

Settings keys are dotted paths (`dictation_hotkey`, `history_retention`,
`meetings.retention`). Read before writing, and never change a setting the
person did not name. Managed Macs and Windows PCs may lock features; a locked
setting refuses the write.

## Transcribe a file

```sh
enbate7 transcribe meeting.m4a
enbate7 transcribe interview.wav > transcript.txt
```

It reads WAV, AIFF, CAF, FLAC, MP3, Ogg, WebM, and MP4/M4A/MOV, including a
video's soundtrack, and works whether or not the app is running. Exit 4 means
no speech was heard; nothing is printed.

## Rules

- Never upload or copy Enbate7 audio, transcripts, or history to another service
  unless the person asks for that exact transfer.
- Never delete meetings, clear history, or change retention on your own.
- Say when a transcript is machine recognition, and quote the meeting id and
  time range with any excerpt.
- A read command never launches Enbate7. Don't start it just to read.