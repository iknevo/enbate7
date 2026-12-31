# Working on Oolha

Oolha is dictation for macOS, Windows and Linux: Egyptian Arabic mixed with
English in, clean English out. [README.md](README.md) says what it does and how
to build it; [docs/README.md](docs/README.md) lists the notes on the code.

## Rules

- Only macOS, Windows and Linux. There are no phone apps.
- `app_paths::is_oolha()` is true in every build and false in unit tests, many
  of which still describe the app this was forked from. Window code reads flags
  set from it (`ui.pared_down`, `ui.output.english`, `ui.history.words`), so a
  test can turn them on.
- The window shows General, Output, History and Annotate. Meetings and Labs are
  hidden: don't add to them or bring them back.
- Audio never leaves the computer. Dictated text goes only to the AI model the
  person chose, and never into logs, tests or commits.
- Annotations are only copied, never sent to a coding agent.
- Keep `LICENSE` and `THIRD_PARTY_NOTICES.md`: the MIT licence requires them.

## Checking a change

```sh
scripts/check                   # format, lint, code shape and every test
scripts/check rune_ui::output   # format, then only the matching tests
cargo run -- app -- --snap /tmp/output.png --scene output-english --theme dark
```

The last line draws a page without starting the app; scenes are in
`src/rune_ui/scenes.rs`. Windows and Linux are compiled by the **Build Oolha**
action, which is started by hand.

## Where things are

- `src/dictation`, `src/recognition`, `src/paste`: from the shortcut to the text.
  `src/dictation/claude_code.rs` writes the English with Claude Code.
- `src/transcription`: the speech models.
- `src/rune_ui`: the window. Its colours are in `theme.rs`, and
  [DESIGN.md](DESIGN.md) says how to use them. Oolha's own parts are
  `output/english.rs`, `output/spoken.rs` and `history/words.rs`, with tests in
  `oolha_tests.rs`.
- `src/capture_host`, `crates/{capture,capture-core,router}`: Annotate.
- `src/{macos_rune,windows,linux}`: each system.
- `app/oolha/draw.swift`: draws every icon and gradient.
- `site`: the web page.
