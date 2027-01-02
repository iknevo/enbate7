//! The first run's scenes: the tour state a scene starts from, then the
//! first run played to a page.

use super::super::{Ui, onboarding};
use super::live::Page;

/// The tour state a Linux first-run scene starts from.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::rune_ui) enum FirstRun {
    /// Nothing installed; the recommended model just started downloading.
    Fresh,
    /// The download is a third of the way.
    Downloading,
    /// The download stopped.
    Failed,
    /// The model is installed.
    Ready,
    /// The model is installed, and the desktop asks before Enbate7's first
    /// paste (GNOME and KDE on Wayland).
    PasteAccess,
}

pub(in crate::rune_ui) fn first_run(ui: &mut Ui, state: FirstRun, page: Page) {
    *ui = super::super::portal_fixture();
    onboarding::fixture(ui, crate::desktop::onboarding::Step::Setup, true);
    match state {
        FirstRun::Fresh => onboarding::set_downloaded(ui, 8),
        FirstRun::Downloading => onboarding::set_downloaded(ui, 31),
        FirstRun::Failed => {
            if let Some(view) = &mut ui.view {
                view.transcription.preparing = None;
                view.transcription.error = Some("The connection was reset.".into());
            }
        }
        FirstRun::Ready | FirstRun::PasteAccess => {
            ui.picker.installed = Some(vec![ui.settings.transcription.model]);
            if let Some(view) = &mut ui.view {
                view.transcription.preparing = None;
            }
        }
    }
    if state == FirstRun::PasteAccess {
        ui.platform.paste = Some(super::super::paste_access::PasteAccess::Ask);
    }
    onboarding::poll(ui);
    super::live::fixture(ui, page);
}

/// Enbate7's own first run asking which model to download, with row
/// `selected` chosen; `state` is where its download stands once it started.
pub(in crate::rune_ui) fn model_choice(ui: &mut Ui, selected: usize, state: Option<FirstRun>) {
    *ui = super::super::portal_fixture();
    ui.pared_down = true;
    ui.settings.transcription = crate::transcription::models::recommended_selection("ar");
    onboarding::fixture(ui, crate::desktop::onboarding::Step::Setup, false);
    super::live::fixture(ui, Page::Download);
    super::super::found_choice::press(ui, selected);
    if let Some(state) = state {
        super::live::continue_model(ui);
        match state {
            FirstRun::Failed => {
                if let Some(view) = &mut ui.view {
                    view.transcription.error = Some("The connection was reset.".into());
                }
            }
            _ => onboarding::set_downloaded(ui, 42),
        }
    }
    onboarding::poll(ui);
    super::live::fixture_resume(ui, Page::Download);
}

pub(in crate::rune_ui) fn mac_first_run(ui: &mut Ui, step: onboarding::MacStep, page: Page) {
    *ui = super::super::mac_fixture();
    onboarding::mac_fixture(ui, step);
    super::live::fixture(ui, page);
}
