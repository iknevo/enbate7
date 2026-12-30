//! Output › English: Oolha's switch between writing English and pasting the
//! words as spoken, and the AI model that writes it. Both edit Global, the
//! mode every dictation uses unless an app has its own.

use rune::El;

use super::super::Ui;
use super::super::controls::{ButtonKind, Paint, button, setting_row, toggle_row};
use super::super::models::{self, Target};
use super::super::modes::Selection;
use super::section;
use crate::desktop::opencode_cli::Trouble;

/// Whether the pane shows it, and so needs the model list.
pub(in crate::rune_ui) fn shown(ui: &Ui) -> bool {
    ui.output.english
}

/// Claude is its own provider's only backup, so it needs no switch.
pub(in crate::rune_ui) fn backup_shown(ui: &Ui) -> bool {
    let rewrite = &ui
        .settings
        .dictation_processing
        .default_mode
        .post_processing;
    let claude = rewrite.model.as_deref().is_some_and(|key| {
        key.split_once('/')
            .is_some_and(|(provider, _)| provider == crate::dictation::claude_code::PROVIDER)
    });
    rewrite.enabled && !claude
}

pub(super) fn english(ui: &Ui, p: Paint, layer: &mut Vec<El>) -> El {
    let rewrite = &ui
        .settings
        .dictation_processing
        .default_mode
        .post_processing;
    let on = rewrite.enabled;
    let mut rows = vec![toggle_row(
        p,
        "write-in-english",
        "Write in English",
        if on {
            "Turns what you say into English. Sends the text to the model below, never the audio"
        } else {
            "Off: pastes your words in the language you said them"
        },
        on,
        flip,
    )];
    if on {
        rows.extend(models::rows(ui, p, Target::Mode(Selection::Default), layer));
        if backup_shown(ui) {
            rows.push(toggle_row(
                p,
                "claude-backup",
                "Use Claude if it fails",
                "Claude Sonnet translates when this model is refused, stopped or too slow",
                rewrite.claude_backup,
                |ui: &mut Ui| {
                    ui.update(|settings| {
                        let rewrite =
                            &mut settings.dictation_processing.default_mode.post_processing;
                        rewrite.claude_backup = !rewrite.claude_backup;
                    });
                },
            ));
        }
        if let Some(trouble) = ui.models.trouble() {
            rows.push(opencode_trouble(ui, p, trouble));
        } else if ui.models.nothing_found() {
            rows.push(setting_row(
                p,
                "no-ai-found",
                "No AI found on this computer",
                Some("Install Claude Code and sign in, or start OpenCode, then check again"),
                button(
                    p,
                    "check-for-ai",
                    "Check again",
                    ButtonKind::Secondary,
                    |ui: &mut Ui, _| ui.models.reload(),
                ),
            ));
        }
    }
    section(p, "english", "English", rows)
}

/// Why OpenCode's models aren't in the list, and what to do about it.
fn opencode_trouble(ui: &Ui, p: Paint, trouble: &Trouble) -> El {
    let (title, why) = match trouble {
        Trouble::Stopped => (
            "OpenCode isn't running",
            "Its models are listed while it runs in the background",
        ),
        Trouble::Outdated => (
            "OpenCode needs an update",
            "Oolha works with OpenCode 2. Update OpenCode, then check again",
        ),
        Trouble::NoModels => (
            "OpenCode listed no models",
            "Sign in to a provider in OpenCode, then check again",
        ),
        Trouble::Failed(error) => ("OpenCode didn't start", error.as_str()),
    };
    let control = if ui.models.starting() {
        button(
            p,
            "start-opencode",
            "Starting…",
            ButtonKind::Secondary,
            |_: &mut Ui, _| {},
        )
        .disabled(true)
    } else if matches!(trouble, Trouble::Stopped | Trouble::Failed(_)) {
        button(
            p,
            "start-opencode",
            "Start OpenCode",
            ButtonKind::Secondary,
            |ui: &mut Ui, _| ui.models.start_opencode(),
        )
    } else {
        button(
            p,
            "check-for-ai",
            "Check again",
            ButtonKind::Secondary,
            |ui: &mut Ui, _| ui.models.reload(),
        )
    };
    setting_row(p, "opencode-trouble", title, Some(why), control)
}

fn flip(ui: &mut Ui) {
    ui.update(|settings| {
        let rewrite = &mut settings.dictation_processing.default_mode.post_processing;
        rewrite.enabled = !rewrite.enabled;
    });
}

/// The section as a new Oolha shows it: on, written by Claude Code.
pub(in crate::rune_ui) fn fixture(ui: &mut Ui) {
    ui.output.english = true;
    ui.models = models::Models::fixture_claude_code();
    let rewrite = &mut ui
        .settings
        .dictation_processing
        .default_mode
        .post_processing;
    rewrite.enabled = true;
    rewrite.model = Some(crate::dictation::claude_code::DEFAULT_KEY.into());
    ui.pane = super::super::Pane::Output;
}

/// Another provider's model, so the backup switch shows.
pub(in crate::rune_ui) fn backup_fixture(ui: &mut Ui) {
    fixture(ui);
    let rewrite = &mut ui
        .settings
        .dictation_processing
        .default_mode
        .post_processing;
    rewrite.model = Some("example/paid".into());
}

/// Claude Code beside an OpenCode that is installed but stopped.
pub(in crate::rune_ui) fn stopped_fixture(ui: &mut Ui) {
    fixture(ui);
    ui.models = models::Models::fixture_trouble(Trouble::Stopped);
}
