# Enbate7

Speak Egyptian Arabic mixed with English, and clean English is typed where your
cursor is. This repository holds the finished apps and
[the site](https://iknevo.github.io/enbate7/).

Your voice never leaves your computer. To write in English you need one of these
two:

- **Claude**, on Mac, Windows or Linux: [Claude Code](https://claude.com/claude-code),
  installed and signed in. It gets the text of what you said, never the audio.
- **Gemma 4**, on Mac or Linux for now: a 4.2 GB download in Enbate7, on the Output
  page. With "Use Claude if it fails" turned off, nothing you say is sent
  anywhere.

**macOS** 15 or later on Apple silicon, and **Linux** on 64-bit Intel or AMD:

```sh
curl -fsSL https://iknevo.github.io/enbate7/install.sh | sh
```

**Windows** on 64-bit Intel or AMD, in PowerShell:

```powershell
irm https://iknevo.github.io/enbate7/install.ps1 | iex
```

Enbate7 updates itself: choose **Restart to Update** in its menu. From version 3.9.2
or older on a Mac, or 3.9.4 or older on Windows and Linux, run the same command
again.
Windows and Linux are early: neither has been tried with real speech yet.

The Mac app is also under
[Releases](https://github.com/iknevo/enbate7/releases/latest). macOS
blocks it the first time: open System Settings, Privacy & Security, and press
**Open Anyway**.

MIT licensed; see [LICENSE](LICENSE) and
[THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md). Enbate7 isn't made or endorsed by
Anthropic or Google.
