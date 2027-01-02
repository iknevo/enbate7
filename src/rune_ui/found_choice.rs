//! Onboarding's speech model list, shown only when the hub-cache scan found
//! a compatible model (`found_models`): the first run's model step
//! (`onboarding_kit::live`) shows one card of selectable rows, Enbate7's
//! recommended model first and selected, then the models already on this
//! computer. Picking a row starts it at once: ours downloads (or, when its
//! exact file is already here, is used in place), and a found model is used
//! where it is. Continue starts the selected row when none was picked.
//! Without a found model the step is exactly as before.
//!
//! Enbate7's own first run always asks ([`beside`]): QwenCleo, selected, then
//! the small TinyASR Arabic, then whatever was found. Here a row is only
//! selected by a press, and Continue starts it, so nothing downloads before
//! that. The choice is kept until the run is finished, so a run quit during
//! the download goes on with it instead of asking again.

use super::Ui;
use crate::desktop::i18n::{tr, tr_fill};
use crate::desktop::onboarding::{Input, ItemStatus, SetupItem};
use crate::transcription::found_models::Found;
use crate::transcription::models::{
    self as transcription_models, TranscriptionModelId, TranscriptionSelection,
};

/// Whether onboarding shows the list: something compatible was found, or
/// Enbate7 has two models to offer, and the model isn't ready yet, or the
/// person picked from it (it stays, so a ready pick moves on from the list and
/// Back returns to it).
pub(super) fn offered(ui: &Ui, model: ItemStatus) -> bool {
    (!ui.found.models.is_empty() || beside(ui).is_some())
        && (model != ItemStatus::Ready || ui.found.picked.is_some())
}

/// The model Enbate7's first run offers straight after the recommended one.
/// Not once the saved model's file is here: there is nothing to choose then,
/// only its check to run.
pub(super) fn beside(ui: &Ui) -> Option<TranscriptionModelId> {
    if !ui.pared_down {
        return None;
    }
    let saved = ui
        .found
        .recommended
        .as_ref()
        .unwrap_or(&ui.settings.transcription);
    let beside = transcription_models::beside_recommended(&saved.language)?;
    let recommended = transcription_models::recommended_selection(&saved.language).model;
    let ours = [recommended, beside].contains(&saved.model);
    let here = ui.found.picked.is_none() && ui.picker.selected_installed(&ui.settings);
    (ours && !here && transcription_models::definition(beside).available()).then_some(beside)
}

/// Whether Enbate7's choice is still the person's to make, so no download may
/// start by itself.
pub(super) fn unanswered(ui: &Ui) -> bool {
    beside(ui).is_some() && ui.found.picked.is_none()
}

/// The model the person chose of Enbate7's two. It becomes the saved one only
/// once it has loaded, so until then the run follows this.
pub(super) fn chosen(ui: &Ui) -> Option<TranscriptionSelection> {
    let beside = beside(ui)?;
    let recommended = recommended(ui);
    match ui.found.picked? {
        0 => Some(recommended),
        1 => Some(TranscriptionSelection {
            model: beside,
            ..recommended
        }),
        _ => None,
    }
}

/// Takes up the choice of a run that was quit before its model was ready.
pub(super) fn resume(ui: &mut Ui, saved: Option<TranscriptionModelId>) {
    if !unanswered(ui) {
        return;
    }
    ui.found.picked = match saved {
        Some(model) if model == recommended(ui).model => Some(0),
        Some(model) if Some(model) == beside(ui) => Some(1),
        _ => None,
    };
}

/// Forgets what an earlier run chose, for the next one.
pub(super) fn forget(ui: &mut Ui) {
    ui.found.picked = None;
    ui.found.selected = None;
    ui.found.choice = None;
    ui.found.recommended = None;
}

/// Deletes what a finished run downloaded of the model it didn't choose: only
/// an unfinished file, which nothing else would show or remove.
pub(super) fn discard_other(ui: &Ui) {
    let saved = &ui.settings.transcription;
    let Some(beside) = transcription_models::beside_recommended(&saved.language) else {
        return;
    };
    let recommended = transcription_models::recommended_selection(&saved.language).model;
    for model in [recommended, beside] {
        if model != saved.model
            && let Err(error) =
                transcription_models::discard_partial(&transcription_models::definition(model))
        {
            tracing::warn!(%error, "could not delete an unfinished model download");
        }
    }
}

/// Whether the list waits for its first pick, so Continue starts the
/// selected row.
pub(super) fn pending(ui: &Ui, model: ItemStatus) -> bool {
    offered(ui, model)
        && matches!(model, ItemStatus::Todo | ItemStatus::Failed)
        && ui.found.picked.is_none()
        && !ui.found.adopting()
}

/// Enbate7's recommended model as the list first showed it: picking a found
/// model changes the saved selection, and the rows stay as they were.
pub(super) fn recommended(ui: &Ui) -> TranscriptionSelection {
    let saved = ui
        .found
        .recommended
        .clone()
        .unwrap_or_else(|| ui.settings.transcription.clone());
    if beside(ui).is_some() {
        return transcription_models::recommended_selection(&saved.language);
    }
    saved
}

/// One row of the list: Enbate7's recommended model, the one it offers beside
/// it, or a found file.
enum Entry<'a> {
    Recommended { on_disk: bool },
    Beside(TranscriptionModelId),
    Found(&'a Found),
}

fn entries(ui: &Ui) -> Vec<Entry<'_>> {
    let recommended = recommended(ui).model;
    let on_disk = ui
        .found
        .models
        .iter()
        .any(|found| found.catalog == Some(recommended));
    std::iter::once(Entry::Recommended { on_disk })
        .chain(beside(ui).map(Entry::Beside))
        .chain(
            ui.found
                .models
                .iter()
                .filter(|found| found.catalog != Some(recommended))
                .map(Entry::Found),
        )
        .collect()
}

/// One row of the list as the first run shows it.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct ChoiceRow {
    pub(super) name: String,
    pub(super) line: String,
    /// What the model costs to get, on a line of its own under why to choose
    /// it: only for the two Enbate7 offers.
    pub(super) cost: Option<String>,
    pub(super) recommended: bool,
    pub(super) selected: bool,
}

/// The list, one radio row per model.
pub(super) fn rows(ui: &Ui, model: ItemStatus) -> Vec<ChoiceRow> {
    let selected = ui.found.selected.or(ui.found.picked).unwrap_or(0);
    entries(ui)
        .into_iter()
        .enumerate()
        .map(|(index, entry)| row(ui, &entry, index == selected, model))
        .collect()
}

fn row(ui: &Ui, entry: &Entry<'_>, selected: bool, model: ItemStatus) -> ChoiceRow {
    let name = match entry {
        Entry::Recommended { .. } => transcription_models::definition(recommended(ui).model)
            .name
            .to_string(),
        Entry::Beside(model) => transcription_models::definition(*model).name.to_string(),
        Entry::Found(found) => found.catalog.map_or_else(
            || found.name.clone(),
            |id| transcription_models::definition(id).name.to_string(),
        ),
    };
    let started = selected && is_picked(ui);
    let mut cost = None;
    let line = match (entry, started, model) {
        (_, true, ItemStatus::Failed) => tr("Couldn't prepare this model").to_owned(),
        (_, true, ItemStatus::Ready) if !ui.found.adopting() => tr("Ready").to_owned(),
        (
            Entry::Recommended { on_disk: false } | Entry::Beside(_),
            true,
            ItemStatus::Downloading(progress),
        ) => tr_fill(
            "Downloading… {}%",
            &((progress * 100.0).round() as u32).to_string(),
        ),
        (_, true, _) if ui.found.adopting() || model != ItemStatus::Ready => {
            tr("Checking…").to_owned()
        }
        (Entry::Recommended { on_disk: false }, ..) if beside(ui).is_some() => {
            cost = Some(cost_of(ui, recommended(ui).model));
            tr("Better at the English words you mix in").to_owned()
        }
        (Entry::Beside(model), ..) => {
            cost = Some(cost_of(ui, *model));
            tr("Quicker to download and to run, but weaker on English words").to_owned()
        }
        (Entry::Recommended { on_disk: false }, ..) => tr_fill(
            "{} download",
            &transcription_models::definition(recommended(ui).model).size_label(),
        ),
        (Entry::Recommended { on_disk: true }, ..) => tr("On this computer").to_owned(),
        (Entry::Found(found), ..) if found.catalog.is_some() => tr("On this computer").to_owned(),
        (Entry::Found(_), ..) => tr("On this computer · not tested by Enbate7").to_owned(),
    };
    ChoiceRow {
        name: name.to_owned(),
        line,
        cost,
        recommended: matches!(entry, Entry::Recommended { .. }),
        selected,
    }
}

/// What `model` costs to get.
fn cost_of(ui: &Ui, model: TranscriptionModelId) -> String {
    let definition = transcription_models::definition(model);
    if ui.picker.installed(&definition, &recommended(ui).language) {
        tr("On this computer").to_owned()
    } else {
        tr_fill("{} download", &definition.size_label())
    }
}

/// Whether the pick is under way or ready, so the first run can move on:
/// ours downloading, or a model on this computer checked and in use.
pub(super) fn started(ui: &Ui, model: ItemStatus) -> bool {
    ui.found.picked.is_some()
        && !ui.found.adopting()
        && matches!(model, ItemStatus::Ready | ItemStatus::Downloading(_))
}

/// Whether Continue would try the pick that failed again.
pub(super) fn retries(ui: &Ui, model: ItemStatus) -> bool {
    model == ItemStatus::Failed && is_picked(ui)
}

/// Whether the selected row is the one already picked.
fn is_picked(ui: &Ui) -> bool {
    ui.found.picked.is_some()
        && ui
            .found
            .selected
            .is_none_or(|row| ui.found.picked == Some(row))
}

/// Starts the selected row when the person continues without picking one.
pub(super) fn start_selected(ui: &mut Ui) {
    let selected = ui.found.selected.take().or(ui.found.picked).unwrap_or(0);
    pick(ui, selected);
}

/// A press on row `index`: selects it where Enbate7 asks, which Continue then
/// starts, and otherwise starts it.
pub(super) fn press(ui: &mut Ui, index: usize) {
    if beside(ui).is_none() {
        pick(ui, index);
    } else if !ui.found.adopting() {
        ui.found.selected = Some(index);
    }
}

/// Whether Continue has a row to start: none was picked, another is selected,
/// or the pick failed.
pub(super) fn starts(ui: &Ui, model: ItemStatus) -> bool {
    pending(ui, model)
        || beside(ui).is_some()
            && !ui.found.adopting()
            && (model == ItemStatus::Failed
                || ui
                    .found
                    .selected
                    .is_some_and(|row| ui.found.picked != Some(row)))
}

/// Picks row `index` and starts it. A newer pick supersedes one still
/// preparing, as the picker's does.
pub(super) fn pick(ui: &mut Ui, index: usize) {
    let failed = ui
        .tour
        .as_ref()
        .is_some_and(|tour| tour.flow.view().model == ItemStatus::Failed);
    if (ui.found.picked == Some(index) && !failed) || ui.found.adopting() {
        return;
    }
    let found = match entries(ui).get(index) {
        None => return,
        Some(Entry::Recommended { .. } | Entry::Beside(_)) => None,
        Some(Entry::Found(found)) => Some((*found).clone()),
    };
    ui.found.picked = Some(index);
    ui.found.error = None;
    let ours = chosen(ui);
    if ui.live() && beside(ui).is_some() {
        crate::desktop::onboarding::record_model(ours.as_ref().map(|choice| choice.model));
    }
    match found {
        None => prepare(ui, ours.unwrap_or_else(|| recommended(ui))),
        Some(found) => match found.catalog {
            Some(model) => {
                let language = transcription_models::definition(model)
                    .language_for(&recommended(ui).language)
                    .to_owned();
                prepare(ui, TranscriptionSelection { model, language });
            }
            // Hashed once and registered in place first, then prepared.
            None => super::found::adopt(ui, found, true),
        },
    }
}

/// Prepares `selection` for onboarding: through the tour the first time,
/// so its progress shows, and as a newer choice afterwards.
pub(super) fn prepare(ui: &mut Ui, selection: TranscriptionSelection) {
    let requested = ui.tour.as_ref().is_some_and(|tour| {
        !matches!(
            tour.flow.view().model,
            ItemStatus::Todo | ItemStatus::Failed
        )
    });
    if requested {
        ui.send(super::Request::ChooseModel {
            model: selection.model,
            language: selection.language,
        });
    } else {
        ui.found.choice = Some(selection);
        super::onboarding::input(ui, Input::Grant(SetupItem::Model));
    }
}
