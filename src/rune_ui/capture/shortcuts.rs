//! Annotate's shortcut rows.

use super::super::controls::{CardRow, Paint, icon_row, note};
use super::super::general::keys_button;
use super::super::icons::PEN;
use super::super::settings::command_row;
use super::super::{ShortcutTarget, Ui};
use crate::desktop::i18n::tr;

pub(super) fn push_annotate_rows(ui: &Ui, p: Paint, rows: &mut Vec<CardRow>, title: &str) {
    if ui.records_shortcuts() {
        rows.push(
            icon_row(
                p,
                "capture-shortcut",
                &PEN,
                title,
                Some(tr("Hold while recording to draw")),
                keys_button(ui, p, ShortcutTarget::Capture),
            )
            .into(),
        );
        return;
    }
    rows.push(
        note(
            "no-portal",
            tr("Your desktop has no shortcuts portal. Bind this command in its keyboard settings."),
            p.muted(),
        )
        .into(),
    );
    rows.push(
        command_row(
            p,
            "capture-command",
            tr("Annotate"),
            tr("Start and stop an annotation"),
            &["enbate7 annotate toggle"],
        )
        .into(),
    );
}
