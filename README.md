# Oolha · قولها

Speak Egyptian Arabic mixed with English, and Oolha types clean English where
your cursor is.

It turns your speech into text on your own computer, then an AI model you
already have rewrites that text in English. There is no subscription of its own.

<img src="docs/images/output.png" width="640" alt="Oolha's Output page: Write in English, the AI model, cleanup, and dictating without processing">

## How it works

1. Hold the dictation shortcut, speak, and let go. It starts as Option on a
   Mac, the left Alt on Windows, and Alt+Space on Linux (Ctrl+Alt+Space on GNOME
   and KDE). You can change it in General.
2. [QwenCleo-ASR](https://huggingface.co/reomar15/QwenCleo-ASR-transcribe-cpp-GGUF),
   a speech model made for Egyptian Arabic mixed with English, writes down what
   you said. This happens on your computer. The first run downloads the model
   (2.2 GB).
3. Claude Sonnet, through Claude Code, turns those words into English.
4. The English is pasted into the app you're in.

**What leaves your computer:** the text of what you said, sent to the AI model
you chose. The audio never does. With **Write in English** off, or with
**Dictate without processing**, the text isn't sent either.

## What it does

- **Write in English** (Output): on by default. Turn it off to paste your words
  in the language you said them.
- **AI model** (Output): Claude through Claude Code by default, or any model you
  have in OpenCode. If another model fails, Claude can take over.
- **Dictate without processing** (Output): a second shortcut that pastes your
  words exactly as you said them, whenever you want Arabic instead of English.
- **History**: your past dictations and annotations. Press a wrong word to
  correct it, and Oolha remembers it next time.
- **Words** (History): the words you've saved. A note tells Oolha when a word
  applies, so it changes only where the sentence fits.
- **Annotate**: record the screen while you talk and draw. The result is
  copied to the clipboard, in English, for you to paste where you want.

<img src="docs/images/history.png" width="640" alt="Oolha's History page: a saved word with its note and what it was heard as">

## Install

There are no public downloads yet. Get a build from this repository's
[**Build Oolha**](https://github.com/iknevo/oolha/actions/workflows/build.yml)
action: open the latest run and download the file for your system under
**Artifacts**. Files are kept for 3 days; to make new ones, press **Run
workflow**.

To translate, you also need [Claude Code](https://claude.com/claude-code)
installed and signed in, or [OpenCode](https://opencode.ai) with a model you can
use.

| System | Download | State |
| --- | --- | --- |
| macOS 15 or later, Apple silicon | `Oolha-macos-arm64` | In daily use |
| Windows, x64 | `Oolha-windows-x64` | Early: not yet tried with real speech |
| Linux, x64 | `Oolha-linux-x64` | Early: not yet tried with real speech |

The Windows and Linux builds need a processor with AVX2 (2013 or newer).

### macOS

1. Unzip the download until you have **Oolha**, and move it to Applications.
2. The build isn't signed by a known developer, so macOS blocks it. Allow it
   once:

   ```sh
   xattr -dr com.apple.quarantine /Applications/Oolha.app
   ```

3. Open Oolha and allow the microphone and Accessibility when it asks.

macOS may ask for those permissions again after you install a newer download. A
build made on your own Mac keeps them (see below).

### Windows

Unzip the download, keep `Oolha.exe` in a folder of its own, and open it. If
Windows says it protected your PC, press **More info**, then **Run anyway**.

### Linux

Unzip the download, then:

```sh
tar -xzf oolha-linux-x64.tar.gz
./oolha/oolha
```

It needs glibc 2.36 or newer: Debian 12, Ubuntu 23.04, Fedora 37, or later.

## Build it yourself on a Mac

You need [Rust](https://rustup.rs), CMake, and Apple's Command Line Tools
(`xcode-select --install`). Xcode isn't needed.

```sh
HEX_TEST_BUILD=1 HEX_NO_APPLE_INTELLIGENCE=1 OOLHA_LOCAL_SIGNING=1 \
  scripts/build-app.sh
```

The app is then at `target/app/Oolha.app`. `HEX_TEST_BUILD=1` is what makes the
build Oolha. `OOLHA_LOCAL_SIGNING=1` signs it with a certificate made for your
Mac, so your permissions survive the next build.

## Licence

MIT; see [LICENSE](LICENSE) and
[THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md), which also cover the work
Oolha is built on.
