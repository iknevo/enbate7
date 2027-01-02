//! The models a mode can choose: Claude Code's, then the one that runs on this
//! computer.

#[derive(Clone, Debug)]
pub struct ModelChoice {
    pub key: String,
    pub name: String,
    pub provider: String,
}

#[derive(Clone, Debug)]
pub struct ModelCatalog {
    pub models: Vec<ModelChoice>,
}

/// The models a mode can choose, or `None` with none. Looks for Claude Code on
/// the disk, so call it off the UI thread.
pub fn load_model_catalog() -> Option<ModelCatalog> {
    enbate7_catalog(
        crate::dictation::claude_code::choices(),
        crate::dictation::local_model::choices(),
    )
}

pub(super) fn enbate7_catalog(
    claude: Vec<ModelChoice>,
    local: Vec<ModelChoice>,
) -> Option<ModelCatalog> {
    let models: Vec<_> = claude.into_iter().chain(local).collect();
    (!models.is_empty()).then_some(ModelCatalog { models })
}
