//! Output › English: Oolha's switch between writing English and pasting the
//! words as spoken, and the AI model that writes it. Both edit Global, the
//! mode every dictation uses unless an app has its own.

use rune::El;

use super::super::Ui;
use super::super::controls::{ButtonKind, Paint, button, setting_row, toggle_row};
use super::super::models::{self, Target};
use super::super::modes::Selection;
use super::section;

/// Whether the pane shows it, and so needs the model list.
pub(in crate::rune_ui) fn shown(ui: &Ui) -> bool {
    ui.output.english
}

pub(super) fn english(ui: &Ui, p: Paint, layer: &mut Vec<El>) -> El {
    let on = ui
        .settings
        .dictation_processing
        .default_mode
        .post_processing
        .enabled;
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
        if ui.models.nothing_found() {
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
