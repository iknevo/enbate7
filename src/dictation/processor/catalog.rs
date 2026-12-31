//! The models a mode can choose, how they rank, and reading OpenCode's list.

use std::collections::HashSet;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use color_eyre::eyre::{Result, WrapErr, eyre};
use serde::Deserialize;

use super::Model;
use crate::desktop::opencode_service::Service;

const CATALOG_DEADLINE: Duration = Duration::from_secs(10);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RecommendedModel {
    pub id: &'static str,
    pub preferred_variants: &'static [&'static str],
}

/// Ranked fast, 100%-protocol-compliant OpenCode models for dictation
/// rewriting, ordered by latency, cost, and strict paste-ready output
/// compliance.
pub const RECOMMENDED_OPENCODE_MODELS: &[RecommendedModel] = &[
    RecommendedModel {
        id: "gemini-3.1-flash-lite",
        preferred_variants: &["minimal", "none", "low"],
    },
    RecommendedModel {
        id: "claude-haiku-4-5",
        preferred_variants: &["none", "minimal", "low"],
    },
    RecommendedModel {
        id: "gpt-5.4-nano",
        preferred_variants: &["none", "minimal", "low"],
    },
    RecommendedModel {
        id: "gpt-4.1-mini",
        preferred_variants: &["none", "minimal", "low"],
    },
    RecommendedModel {
        id: "gpt-4.1-nano",
        preferred_variants: &["none", "minimal", "low"],
    },
    RecommendedModel {
        id: "gpt-5.4-mini",
        preferred_variants: &["none", "minimal", "low"],
    },
    RecommendedModel {
        id: "gemini-3-flash",
        preferred_variants: &["minimal", "none", "low"],
    },
    RecommendedModel {
        id: "gpt-4o-mini",
        preferred_variants: &["none", "minimal", "low"],
    },
    RecommendedModel {
        id: "gpt-4.1",
        preferred_variants: &["none", "minimal", "low"],
    },
    RecommendedModel {
        id: "gpt-5.4",
        preferred_variants: &["none", "minimal", "low"],
    },
    RecommendedModel {
        id: "claude-sonnet-4-6",
        preferred_variants: &["none", "minimal", "low"],
    },
    RecommendedModel {
        id: "claude-sonnet-4-5",
        preferred_variants: &["none", "minimal", "low"],
    },
    RecommendedModel {
        id: "gemini-2.5-flash-lite",
        preferred_variants: &["none", "minimal", "low"],
    },
    RecommendedModel {
        id: "gemini-2.5-flash",
        preferred_variants: &["none", "minimal", "low"],
    },
];

/// What a processing log line names when the request named no model and
/// Enbate7's automatic ranked choice had no model answer.
pub(super) const AUTOMATIC_MODEL: &str = "automatic";

/// What a processing log line names when the request asked for no model:
/// OpenCode picked its own default.
pub(super) const OPENCODE_DEFAULT_MODEL: &str = "opencode default";

#[derive(Clone, Debug)]
pub struct ModelChoice {
    pub key: String,
    pub name: String,
    pub provider: String,
    pub variants: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct ModelCatalog {
    pub models: Vec<ModelChoice>,
    pub default_key: Option<String>,
    pub default_name: Option<String>,
    pub default_variant: Option<String>,
}

impl ModelCatalog {
    /// Whether an unset model key gets Enbate7's own ranked pick instead of
    /// OpenCode's default model. [`build_model_catalog`] sets the default
    /// from the ranked list exactly when this is true.
    pub fn automatic_default(&self) -> bool {
        !self.ranked_candidates(None).is_empty()
    }

    pub fn recommended_variant_for(&self, key: &str) -> Option<&str> {
        let choice = self.models.iter().find(|choice| choice.key == key)?;
        recommended_variant_for_choice(choice)
    }

    pub fn ranked_candidates(&self, variant_override: Option<&str>) -> Vec<Model> {
        ranked_choice_indices(&self.models)
            .into_iter()
            .filter_map(|index| {
                let choice = &self.models[index];
                let (provider, id) = choice.key.split_once('/')?;
                let variant = variant_override
                    .filter(|v| choice.variants.iter().any(|candidate| candidate == *v))
                    .or_else(|| recommended_variant_for_choice(choice))
                    .map(str::to_owned);
                Some(Model {
                    provider: provider.into(),
                    id: id.into(),
                    variant,
                })
            })
            .collect()
    }
}

fn leaf_model_id(key: &str) -> &str {
    key.rsplit_once('/').map_or(key, |(_, id)| id)
}

fn matches_recommended_model_id(leaf: &str, recommended_id: &str) -> bool {
    if leaf == recommended_id {
        return true;
    }
    let Some(suffix) = leaf.strip_prefix(recommended_id) else {
        return false;
    };
    suffix == "-preview"
        || suffix == "-latest"
        || (suffix.starts_with("-20") && suffix[1..].bytes().all(|byte| byte.is_ascii_digit()))
}

fn recommendation_entry_for_key(key: &str) -> Option<(usize, &'static RecommendedModel)> {
    let leaf = leaf_model_id(key);
    RECOMMENDED_OPENCODE_MODELS
        .iter()
        .enumerate()
        .find(|(_, rec)| matches_recommended_model_id(leaf, rec.id))
}

fn recommended_variant_for_choice(choice: &ModelChoice) -> Option<&str> {
    let (_, rec) = recommendation_entry_for_key(&choice.key)?;
    rec.preferred_variants
        .iter()
        .copied()
        .find(|preferred| choice.variants.iter().any(|v| v == *preferred))
}

/// Providers that wrap a model in a local agent harness instead of calling
/// its API directly. Each request pays that harness's startup, so they stay
/// selectable but are never picked automatically (#1954).
const AGENT_HARNESS_PROVIDERS: &[&str] = &["claude-agent", crate::dictation::claude_code::PROVIDER];

fn is_agent_harness_provider(provider: &str) -> bool {
    AGENT_HARNESS_PROVIDERS.contains(&provider)
}

fn provider_priority(provider: &str) -> usize {
    match provider {
        "google" | "anthropic" | "openai" => 0,
        "opencode" => 1,
        "github-copilot" => 2,
        p if p.starts_with("console-") => 3,
        _ => 4,
    }
}

fn ranked_choice_indices(choices: &[ModelChoice]) -> Vec<usize> {
    let mut ranked = Vec::new();
    for rec in RECOMMENDED_OPENCODE_MODELS {
        if let Some((best_idx, _)) = choices
            .iter()
            .enumerate()
            .filter(|(_, choice)| !is_agent_harness_provider(&choice.provider))
            .filter(|(_, choice)| matches_recommended_model_id(leaf_model_id(&choice.key), rec.id))
            .min_by_key(|(idx, choice)| (provider_priority(&choice.provider), *idx))
            && !ranked.contains(&best_idx)
        {
            ranked.push(best_idx);
        }
    }
    ranked
}

#[derive(Deserialize)]
pub(super) struct ModelsResponse {
    pub(super) data: Vec<ModelInfo>,
}

#[derive(Deserialize)]
pub(super) struct DefaultModelResponse {
    pub(super) data: Option<ModelInfo>,
}

#[derive(Clone, Deserialize)]
pub(super) struct ModelInfo {
    pub(super) id: String,
    #[serde(rename = "providerID")]
    pub(super) provider_id: String,
    pub(super) name: String,
    pub(super) enabled: bool,
    pub(super) capabilities: ModelCapabilities,
    pub(super) variants: Vec<ModelVariant>,
}

#[derive(Clone, Deserialize)]
pub(super) struct ModelCapabilities {
    pub(super) output: Vec<String>,
}

#[derive(Clone, Deserialize)]
pub(super) struct ModelVariant {
    pub(super) id: String,
}

fn model_is_available(model: &ModelInfo) -> bool {
    model.enabled
        && model
            .capabilities
            .output
            .iter()
            .any(|output| output == "text")
}

/// The ranked default candidates for the service at `address`, cached with
/// the last catalog so a rewrite doesn't fetch it every time.
pub(super) static CACHED_RANKED_CANDIDATES: std::sync::Mutex<Option<(Service, Vec<Model>)>> =
    std::sync::Mutex::new(None);

/// An empty list is never cached: a catalog read while OpenCode was still
/// loading its providers lists no ranked model yet, and no candidate would
/// ever fail to drop it (#3050). The next generation reads the catalog again.
fn cache_ranked_candidates(service: &Service, catalog: &ModelCatalog) {
    let candidates = catalog.ranked_candidates(None);
    if let Ok(mut guard) = CACHED_RANKED_CANDIDATES.lock() {
        *guard = (!candidates.is_empty()).then(|| (service.clone(), candidates));
    }
}

/// Drops the cached ranked candidates once one of them failed: the catalog
/// may have been read while OpenCode was still loading, listing models that
/// left it since (#1123). The next generation reads the catalog again.
pub(super) fn forget_ranked_candidates() {
    if let Ok(mut guard) = CACHED_RANKED_CANDIDATES.lock() {
        *guard = None;
    }
}

pub(super) fn ranked_candidates_for(
    service: &Service,
    deadline: Duration,
    cancelled: &AtomicBool,
) -> Vec<Model> {
    if let Ok(guard) = CACHED_RANKED_CANDIDATES.lock()
        && let Some((cached, candidates)) = guard.as_ref()
        && cached == service
    {
        return candidates.clone();
    }
    let Ok(models) = opencode_api_within::<ModelsResponse>(
        service,
        "/api/model",
        deadline.min(CATALOG_DEADLINE),
        cancelled,
    ) else {
        // A cancelled or timed-out lookup caches nothing, like any other
        // catalog failure: the next generation reads it again.
        return Vec::new();
    };
    let catalog = build_model_catalog(models.data, None);
    cache_ranked_candidates(service, &catalog);
    catalog.ranked_candidates(None)
}

/// The models a mode can choose. In Enbate7 that is [`enbate7_catalog`]; else
/// the running OpenCode service's. Reads OpenCode's registration and
/// talks loopback HTTP; never starts anything. Call off the UI thread.
/// `None` when OpenCode isn't running; an obsolete OpenCode is an error that
/// says to update it.
pub fn load_model_catalog() -> Result<Option<ModelCatalog>> {
    if crate::app_paths::is_enbate7() {
        Ok(enbate7_catalog(
            crate::dictation::claude_code::choices(),
            crate::dictation::local_model::choices(),
        ))
    } else {
        load_opencode_catalog()
    }
}

/// Enbate7's own list: Claude Code's models, then the one that runs on this
/// computer. `None` with neither.
pub(super) fn enbate7_catalog(
    claude: Vec<ModelChoice>,
    local: Vec<ModelChoice>,
) -> Option<ModelCatalog> {
    let models: Vec<_> = claude.into_iter().chain(local).collect();
    (!models.is_empty()).then_some(ModelCatalog {
        models,
        default_key: None,
        default_name: None,
        default_variant: None,
    })
}

fn load_opencode_catalog() -> Result<Option<ModelCatalog>> {
    use crate::desktop::opencode_service::Missing;
    let service = match crate::desktop::opencode_service::find() {
        Ok(service) => service,
        Err(Missing::NotRunning) => return Ok(None),
        Err(missing) => return Err(eyre!(missing.message())),
    };
    let models: ModelsResponse = opencode_api(&service, "/api/model")?;
    let default: DefaultModelResponse = opencode_api(&service, "/api/model/default")?;
    let catalog = build_model_catalog(models.data, default.data);
    cache_ranked_candidates(&service, &catalog);
    Ok(Some(catalog))
}

pub(super) fn build_model_catalog(
    models: Vec<ModelInfo>,
    default: Option<ModelInfo>,
) -> ModelCatalog {
    let fallback_default_key = default
        .as_ref()
        .map(|model| format!("{}/{}", model.provider_id, model.id));
    let fallback_default_name = default.as_ref().map(|model| model.name.clone());
    let mut seen = HashSet::new();
    let raw_choices: Vec<ModelChoice> = models
        .into_iter()
        .chain(default)
        .filter(model_is_available)
        .filter_map(|model| {
            let key = format!("{}/{}", model.provider_id, model.id);
            seen.insert(key.clone()).then_some(ModelChoice {
                key,
                name: model.name,
                provider: model.provider_id,
                variants: model
                    .variants
                    .into_iter()
                    .map(|variant| variant.id)
                    .collect(),
            })
        })
        .collect();
    let ranked_indices = ranked_choice_indices(&raw_choices);
    let mut choices = Vec::with_capacity(raw_choices.len());
    for &idx in &ranked_indices {
        choices.push(raw_choices[idx].clone());
    }
    for (idx, choice) in raw_choices.into_iter().enumerate() {
        if !ranked_indices.contains(&idx) {
            choices.push(choice);
        }
    }
    let (default_key, default_name, default_variant) = if !ranked_indices.is_empty()
        && let Some(top) = choices.first()
    {
        (
            Some(top.key.clone()),
            Some(top.name.clone()),
            recommended_variant_for_choice(top).map(str::to_owned),
        )
    } else {
        (fallback_default_key, fallback_default_name, None)
    };
    ModelCatalog {
        default_key,
        default_name,
        default_variant,
        models: choices,
    }
}

fn decode_api_response<T: for<'de> Deserialize<'de>>(path: &str, body: &[u8]) -> Result<T> {
    let value: serde_json::Value = serde_json::from_slice(body)
        .wrap_err_with(|| format!("OpenCode {path} returned invalid JSON"))?;
    if let Some(message) = value.get("message").and_then(|message| message.as_str())
        && value.get("_tag").is_some()
    {
        return Err(eyre!("OpenCode {path} failed: {message}"));
    }
    serde_json::from_value(value)
        .wrap_err_with(|| format!("OpenCode {path} returned an invalid response"))
}

fn opencode_api<T: for<'de> Deserialize<'de>>(service: &Service, path: &str) -> Result<T> {
    opencode_api_within(service, path, CATALOG_DEADLINE, &AtomicBool::new(false))
}

fn opencode_api_within<T: for<'de> Deserialize<'de>>(
    service: &Service,
    path: &str,
    deadline: Duration,
    cancelled: &AtomicBool,
) -> Result<T> {
    let workspace = crate::app_paths::opencode_workspace()?;
    let response = service.request("GET", path, None, Some(&workspace), deadline, cancelled)?;
    if !(200..300).contains(&response.status) {
        return Err(eyre!("OpenCode {path} answered HTTP {}", response.status));
    }
    decode_api_response(path, &response.body)
}
