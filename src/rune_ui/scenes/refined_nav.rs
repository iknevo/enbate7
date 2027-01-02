//! Fixture scenes with the `RefinedNavigation` dev lab enabled.

use super::{Ui, labs_with_some_on};

pub(super) fn labs(ui: &mut Ui) {
    labs_with_some_on(ui);
    ui.settings.labs.refined_navigation = true;
}

pub(super) fn labs_enabled(ui: &mut Ui) {
    labs(ui);
    ui.lab_store.enabled_only = true;
}
