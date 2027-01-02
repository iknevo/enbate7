//! The Arabic dialect under General › Language, shown only while a TinyASR
//! model is the speech model: it recognizes one dialect at a time.

use rune::El;

use super::super::Ui;
use super::super::controls::{CardRow, Paint, nested, setting_row};
use super::pick_select;
use crate::app_settings::ArabicDialect;
use crate::desktop::i18n::tr;
use crate::transcription::models::{ModelRuntime, definition};

pub(in crate::rune_ui) fn shown(ui: &Ui) -> bool {
    matches!(
        definition(ui.settings.transcription.model).runtime,
        ModelRuntime::TinyAsr(_)
    )
}

pub(super) fn rows(ui: &Ui, p: Paint, layer: &mut Vec<El>) -> Vec<CardRow> {
    if !shown(ui) {
        return Vec::new();
    }
    let dialects = ArabicDialect::ALL;
    let selected = dialects
        .iter()
        .position(|&dialect| dialect == ui.settings.arabic_dialect)
        .unwrap_or(0);
    let control = pick_select(
        ui,
        p,
        "arabic-dialect",
        tr("Dialect"),
        dialects.iter().map(|dialect| tr(dialect.label())).collect(),
        selected,
        |ui, index| {
            let dialect = ArabicDialect::from_index(index);
            if ui.settings.arabic_dialect != dialect {
                ui.update(|settings| settings.arabic_dialect = dialect);
            }
        },
        layer,
    );
    vec![
        nested(setting_row(
            p,
            "arabic-dialect",
            tr("Dialect"),
            None,
            control,
        ))
        .into(),
    ]
}
