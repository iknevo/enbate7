# tinyasr

The library that runs the TinyASR Arabic speech model, copied from
https://github.com/dkaraush/tinyasr at commit
`82df8aaa266baacd80f54f80459028dd24e55b31`. It is Apache-2.0 (`LICENSE`).

- `src/` and `LICENSE` are upstream's files, unchanged.
- `Cargo.toml` is Enbate7's: upstream's without its release profile, packaging
  fields and static library, and with its lints off.
- `rustfmt.toml` keeps `cargo fmt --all` from rewriting `src/`.

It is copied here because the version on crates.io is older, with another API,
and a git dependency would clone about 1.4 GB of model files.

To move to another commit, replace `src/` and `LICENSE`, then change the commit
here and in `THIRD_PARTY_NOTICES.md`. Check that `tinyasr::version()` still
reads the model files pinned in `src/transcription/artifacts.rs`.
