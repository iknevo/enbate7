//! The models a mode can choose as the window shows them: looking for them off
//! the UI thread, and how a model key is named.

use std::sync::mpsc::{Receiver, sync_channel};
use std::thread;
use std::time::Duration;

use crate::dictation::processor::ModelCatalog;

/// How often models are looked for again while there are none and a pane that
/// needs them shows.
pub(crate) const RETRY_INTERVAL: Duration = Duration::from_secs(60);

pub(crate) enum ModelCatalogState {
    Loading,
    Loaded(ModelCatalog),
    /// No Claude Code, and no model that runs on this computer.
    Nothing,
}

pub(crate) fn start_model_catalog_load() -> Receiver<ModelCatalogState> {
    let (sender, receiver) = sync_channel(1);
    thread::spawn(move || {
        let state = crate::dictation::processor::load_model_catalog()
            .map_or(ModelCatalogState::Nothing, ModelCatalogState::Loaded);
        let _ = sender.send(state);
    });
    receiver
}

pub(crate) struct ModelPresentation {
    pub(crate) name: String,
    pub(crate) provider: String,
}

/// What the row shows for the model `key` names, listed or not.
pub(crate) fn model_presentation(catalog: &ModelCatalogState, key: &str) -> ModelPresentation {
    let (provider, id) = key.split_once('/').unwrap_or((key, key));
    let listed = match catalog {
        ModelCatalogState::Loaded(catalog) => {
            catalog.models.iter().find(|choice| choice.key == key)
        }
        _ => None,
    };
    ModelPresentation {
        name: listed.map_or_else(|| id.to_owned(), |choice| choice.name.clone()),
        provider: provider_label(provider),
    }
}

pub(crate) fn provider_label(provider: &str) -> String {
    if provider == crate::dictation::claude_code::PROVIDER {
        return "Claude Code".into();
    }
    if provider == crate::dictation::local_model::PROVIDER {
        return "On this computer".into();
    }
    provider
        .split(['-', '_'])
        .filter(|part| !part.is_empty())
        .map(|part| {
            let mut characters = part.chars();
            characters.next().map_or_else(String::new, |first| {
                first.to_uppercase().chain(characters).collect()
            })
        })
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dictation::processor::ModelChoice;

    #[test]
    fn a_chosen_model_shows_its_name_and_provider() {
        let catalog = ModelCatalogState::Loaded(ModelCatalog {
            models: vec![ModelChoice {
                key: "claude-code/sonnet".into(),
                name: "Claude Sonnet".into(),
                provider: "claude-code".into(),
            }],
        });
        let shown = |catalog: &ModelCatalogState, key: &str| {
            let shown = model_presentation(catalog, key);
            (shown.name, shown.provider)
        };
        let named = |name: &str, provider: &str| (name.to_owned(), provider.to_owned());
        assert_eq!(
            shown(&catalog, "claude-code/sonnet"),
            named("Claude Sonnet", "Claude Code")
        );
        // Not in the list, or no list yet: its own id stands in for a name.
        assert_eq!(
            shown(&catalog, "local/gemma-4-e4b"),
            named("gemma-4-e4b", "On this computer")
        );
        assert_eq!(
            shown(&ModelCatalogState::Loading, "claude-code/sonnet"),
            named("sonnet", "Claude Code")
        );
    }
}
