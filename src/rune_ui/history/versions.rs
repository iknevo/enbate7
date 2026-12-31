//! The earlier texts of a dictation, and the model that made each.

use rune::{El, Tx, col, row, text};

use super::restore;
use crate::desktop::i18n::{event_age, tr};
use crate::history::HistoryEntry;
use crate::rune_ui::Ui;
use crate::rune_ui::controls::{ButtonKind, DESCRIPTION, Paint, button};
use crate::rune_ui::lists::section_label;

/// The model that made a text, with the language chosen for its run.
pub(super) fn model_label(model: Option<&str>, language: Option<&str>) -> Option<String> {
    let model = model?;
    Some(match language {
        Some(language) => format!(
            "{model} · {}",
            crate::transcription::models::language_name(language)
        ),
        None => model.to_owned(),
    })
}

/// Labs › Keep recordings: the texts Replace kept, newest first, each with
/// its model and age, Copy, and Use this version.
pub(super) fn versions_section(ui: &Ui, p: Paint, entry: &HistoryEntry) -> El {
    let id = entry.id;
    let mut section =
        col()
            .key("versions")
            .gap(12.0)
            .child(section_label(p, "label", tr("Earlier versions")));
    for (index, version) in entry.versions.iter().enumerate() {
        let mut meta = model_label(version.model.as_deref(), version.language.as_deref())
            .unwrap_or_else(|| tr("Unknown model").to_owned());
        meta.push_str(" · ");
        meta.push_str(&event_age(version.timestamp_ms));
        let copied = ui.history.version_copied == Some((id, index));
        section = section.child(
            col()
                .key(format!("version{index}"))
                .gap(6.0)
                .child(text(meta).key("meta").font(DESCRIPTION).color(p.muted()))
                .child(
                    text(version.final_text.clone())
                        .key("text")
                        .font(p.k.ty.body)
                        .color(p.text())
                        .wrap(),
                )
                .child(
                    row()
                        .key("actions")
                        .gap(8.0)
                        .child(button(
                            p,
                            "copy",
                            if copied { tr("Copied") } else { tr("Copy") },
                            ButtonKind::Secondary,
                            move |ui: &mut Ui, tx: &mut Tx| {
                                if let Some(version) = ui
                                    .history
                                    .entry(id)
                                    .and_then(|entry| entry.versions.get(index))
                                {
                                    tx.copy(version.final_text.clone());
                                    ui.history.version_copied = Some((id, index));
                                }
                            },
                        ))
                        .child(button(
                            p,
                            "use",
                            tr("Use this version"),
                            ButtonKind::Secondary,
                            move |ui: &mut Ui, _| restore(ui, id, index),
                        )),
                ),
        );
    }
    section
}
