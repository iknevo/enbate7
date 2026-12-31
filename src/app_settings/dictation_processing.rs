//! What happens to a dictation's text before it pastes: Global's steps and
//! the modes chosen by application or website.

use serde::{Deserialize, Serialize};

use super::{KeyboardModelChoice, TextReplacement};
use crate::dictation::vocabulary::{VocabularyEntry, serialize_saved};

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct DictationProcessingSettings {
    pub default_mode: DictationMode,
    pub modes: Vec<DictationMode>,
}

impl Default for DictationProcessingSettings {
    fn default() -> Self {
        Self {
            default_mode: DictationMode {
                name: "Global".into(),
                ..Default::default()
            },
            modes: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct DictationMode {
    pub name: String,
    pub applications: Vec<String>,
    pub browser_hosts: Vec<String>,
    pub replacements: Vec<TextReplacement>,
    pub transformations: Vec<String>,
    pub post_processing: DictationPostProcessing,
    /// The speech model and language this mode selects while it matches the
    /// foreground app (Labs › Switch model with app). None means don't switch.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub speech: Option<KeyboardModelChoice>,
    /// Names heard and spelled here ahead of the shared vocabulary.
    #[serde(
        skip_serializing_if = "Vec::is_empty",
        serialize_with = "serialize_saved"
    )]
    pub vocabulary: Vec<VocabularyEntry>,
    /// Rewrite this mode's dictations into plain, neutral wording on this Mac
    /// (Labs › Neutral voice, macOS). Off for every existing mode.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub neutral_voice: bool,
    /// Restructure this mode's dictations into a short prompt for a coding
    /// agent on this Mac (Labs › Rewrite as a prompt, macOS). Off for every
    /// existing mode.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub prompt_rewrite: bool,
}

/// Persisted OpenCode rewrite settings for one mode.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(default)]
pub struct DictationPostProcessing {
    pub enabled: bool,
    pub prompt: String,
    /// Optional `provider/model` key: in Enbate7 one of Claude Code's or the
    /// model on this computer, else from the OpenCode catalog.
    pub model: Option<String>,
    pub variant: Option<String>,
    pub deadline_seconds: u64,
    /// Dictations under this many words paste without the rewrite (Labs ›
    /// Paste short dictations fast). 0, every existing mode's
    /// value, always rewrites.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub skip_under_words: u32,
    /// Enbate7: Claude Code rewrites when the chosen model fails, so a refused
    /// or stopped provider doesn't paste the words untranslated.
    #[serde(default = "yes", skip_serializing_if = "is_yes")]
    pub claude_backup: bool,
}

fn yes() -> bool {
    true
}

fn is_yes(value: &bool) -> bool {
    *value
}

fn is_zero(words: &u32) -> bool {
    *words == 0
}

impl Default for DictationPostProcessing {
    /// Enbate7 writes English with Claude Code unless told otherwise.
    fn default() -> Self {
        if crate::app_paths::is_enbate7() {
            Self::enbate7_english()
        } else {
            Self::hex_off()
        }
    }
}

impl DictationPostProcessing {
    fn enbate7_english() -> Self {
        Self {
            enabled: true,
            prompt: crate::dictation::claude_code::ENGLISH_PROMPT.into(),
            model: Some(crate::dictation::claude_code::DEFAULT_KEY.into()),
            deadline_seconds: 20,
            ..Self::hex_off()
        }
    }

    /// Settings saved before Enbate7 wrote English hold Enbate7's default, off.
    /// Untouched ones take Enbate7's; anything the person changed stays.
    pub(super) fn adopt_enbate7_english(&mut self) {
        if *self == Self::hex_off() {
            *self = Self::enbate7_english();
        }
    }

    /// Enbate7 offered OpenCode's models up to 3.10. What a mode chose there, or
    /// left to it, becomes Claude Sonnet, which wrote for it whenever it failed.
    pub(super) fn leave_opencode(&mut self) {
        use crate::dictation::{claude_code, local_model};
        let kept = self
            .model
            .as_deref()
            .and_then(|key| key.split_once('/'))
            .is_some_and(|(provider, _)| {
                [claude_code::PROVIDER, local_model::PROVIDER].contains(&provider)
            });
        if !kept {
            self.model = Some(claude_code::DEFAULT_KEY.into());
            self.variant = None;
        }
    }

    fn hex_off() -> Self {
        Self {
            enabled: false,
            prompt: "Rewrite the transcript into clear, natural text while preserving the speaker's intended meaning.".into(),
            model: None,
            variant: None,
            deadline_seconds: 30,
            skip_under_words: 0,
            claude_backup: true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::DictationMode;

    #[test]
    fn only_an_untouched_rewrite_becomes_enbate7s_english() {
        use super::DictationPostProcessing;
        let mut untouched = DictationPostProcessing::hex_off();
        untouched.adopt_enbate7_english();
        assert!(untouched.enabled);
        assert_eq!(untouched.model.as_deref(), Some("claude-code/sonnet"));
        let edited = DictationPostProcessing {
            prompt: "Mine".into(),
            ..DictationPostProcessing::hex_off()
        };
        let mut kept = edited.clone();
        kept.adopt_enbate7_english();
        assert_eq!(kept, edited);
    }

    #[test]
    fn an_opencode_choice_becomes_claude_sonnet() {
        use super::DictationPostProcessing;
        let chosen = |model: Option<&str>| {
            let mut rewrite = DictationPostProcessing {
                model: model.map(str::to_owned),
                variant: Some("low".into()),
                ..DictationPostProcessing::hex_off()
            };
            rewrite.leave_opencode();
            (rewrite.model.unwrap(), rewrite.variant.is_some())
        };
        for gone in [None, Some("opencode/big-pickle"), Some("github-copilot/x")] {
            assert_eq!(chosen(gone), ("claude-code/sonnet".into(), false));
        }
        for kept in ["claude-code/haiku", "local/gemma-4-e4b"] {
            assert_eq!(chosen(Some(kept)), (kept.into(), true));
        }
    }

    /// A mode saved before Labs › Neutral voice has no field, and loads with
    /// the stage off.
    #[test]
    fn a_mode_without_neutral_voice_loads_it_off() {
        let mode: DictationMode = serde_json::from_str(
            r#"{"name":"Chat","applications":["Slack"],"replacements":[],"transformations":[]}"#,
        )
        .unwrap();
        assert!(!mode.neutral_voice);
        assert!(!mode.prompt_rewrite);
    }

    #[test]
    fn a_mode_keeps_its_short_dictation_cutoff() {
        let mode: DictationMode = serde_json::from_str(
            r#"{"name":"Terminal","post_processing":{"enabled":true,"skip_under_words":30}}"#,
        )
        .unwrap();
        assert_eq!(mode.post_processing.skip_under_words, 30);
        let saved = serde_json::to_value(&mode).unwrap();
        assert_eq!(saved["post_processing"]["skip_under_words"], 30);
        let off = serde_json::to_value(DictationMode::default()).unwrap();
        assert!(off["post_processing"].get("skip_under_words").is_none());
    }

    #[test]
    fn a_mode_keeps_its_prompt_rewrite_choice() {
        let mode: DictationMode =
            serde_json::from_str(r#"{"name":"Terminal","prompt_rewrite":true}"#).unwrap();
        assert!(mode.prompt_rewrite);
        let saved = serde_json::to_value(&mode).unwrap();
        assert_eq!(saved["prompt_rewrite"], true);
        let off = serde_json::to_value(DictationMode::default()).unwrap();
        assert!(off.get("prompt_rewrite").is_none());
    }

    #[test]
    fn a_mode_keeps_its_neutral_voice_choice() {
        let mode: DictationMode =
            serde_json::from_str(r#"{"name":"Chat","neutral_voice":true}"#).unwrap();
        assert!(mode.neutral_voice);
        let saved = serde_json::to_value(&mode).unwrap();
        assert_eq!(saved["neutral_voice"], true);
    }

    /// An off mode writes no key, so an existing settings file isn't
    /// rewritten with `"neutral_voice": false`.
    #[test]
    fn an_off_mode_serializes_without_neutral_voice() {
        let saved = serde_json::to_value(DictationMode::default()).unwrap();
        assert!(saved.get("neutral_voice").is_none());
    }
}
