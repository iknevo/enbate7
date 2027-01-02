//! The Arabic dialect TinyASR Arabic listens for (`arabic_dialect`): its pack
//! recognizes one at a time. The dictation language stays Arabic.

use std::sync::atomic::{AtomicU8, Ordering};

use serde::{Deserialize, Deserializer, Serialize, Serializer};

static ARABIC_DIALECT: AtomicU8 = AtomicU8::new(0);

/// One dialect, saved as the pack's own code for it.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum ArabicDialect {
    #[default]
    Egyptian,
    Standard,
    Levantine,
    Gulf,
    Iraqi,
    Moroccan,
    Algerian,
    Tunisian,
    Libyan,
    Sudanese,
    Yemeni,
    Mauritanian,
}

impl ArabicDialect {
    /// In the order the menu lists them.
    pub const ALL: [Self; 12] = [
        Self::Egyptian,
        Self::Standard,
        Self::Levantine,
        Self::Gulf,
        Self::Iraqi,
        Self::Moroccan,
        Self::Algerian,
        Self::Tunisian,
        Self::Libyan,
        Self::Sudanese,
        Self::Yemeni,
        Self::Mauritanian,
    ];

    /// The pack's code, which is also what the settings file holds.
    pub const fn code(self) -> &'static str {
        match self {
            Self::Egyptian => "ar-EG",
            Self::Standard => "ar",
            Self::Levantine => "ar-Levantine",
            Self::Gulf => "ar-Gulf",
            Self::Iraqi => "ar-IQ",
            Self::Moroccan => "ar-MA",
            Self::Algerian => "ar-DZ",
            Self::Tunisian => "ar-TN",
            Self::Libyan => "ar-LY",
            Self::Sudanese => "ar-SD",
            Self::Yemeni => "ar-YE",
            Self::Mauritanian => "ar-MR",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Egyptian => "Egyptian",
            Self::Standard => "Standard Arabic",
            Self::Levantine => "Levantine",
            Self::Gulf => "Gulf",
            Self::Iraqi => "Iraqi",
            Self::Moroccan => "Moroccan",
            Self::Algerian => "Algerian",
            Self::Tunisian => "Tunisian",
            Self::Libyan => "Libyan",
            Self::Sudanese => "Sudanese",
            Self::Yemeni => "Yemeni",
            Self::Mauritanian => "Mauritanian",
        }
    }

    pub fn from_index(index: usize) -> Self {
        Self::ALL.get(index).copied().unwrap_or_default()
    }
}

impl Serialize for ArabicDialect {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.code())
    }
}

/// Anything the pack doesn't name is Egyptian, so a settings file edited by
/// hand still loads.
impl<'de> Deserialize<'de> for ArabicDialect {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let saved = serde_json::Value::deserialize(deserializer)?;
        Ok(Self::ALL
            .into_iter()
            .find(|dialect| saved.as_str() == Some(dialect.code()))
            .unwrap_or_default())
    }
}

pub(crate) fn apply_arabic_dialect(dialect: ArabicDialect) {
    let index = ArabicDialect::ALL.iter().position(|each| *each == dialect);
    ARABIC_DIALECT.store(index.unwrap_or(0) as u8, Ordering::Release);
}

/// The dialect to listen for now.
pub fn arabic_dialect() -> ArabicDialect {
    ArabicDialect::from_index(ARABIC_DIALECT.load(Ordering::Acquire).into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app_settings::AppSettings;

    #[test]
    fn every_dialect_is_saved_as_its_code() {
        for dialect in ArabicDialect::ALL {
            let saved = serde_json::to_value(dialect).unwrap();
            assert_eq!(saved, dialect.code());
            assert_eq!(
                serde_json::from_value::<ArabicDialect>(saved).unwrap(),
                dialect
            );
            apply_arabic_dialect(dialect);
            assert_eq!(arabic_dialect(), dialect);
        }
    }

    #[test]
    fn settings_without_a_dialect_or_with_an_unknown_one_are_egyptian() {
        let load = |json: &str| serde_json::from_str::<AppSettings>(json).unwrap();
        assert_eq!(load("{}").arabic_dialect, ArabicDialect::Egyptian);
        for unknown in [r#""ar-XX""#, r#""""#, "7", "null", "{}"] {
            let settings = load(&format!(
                r#"{{"arabic_dialect": {unknown}, "sound_effects": false}}"#
            ));
            assert_eq!(settings.arabic_dialect, ArabicDialect::Egyptian);
            assert!(!settings.sound_effects, "the rest of the file still counts");
        }
        let gulf = load(r#"{"arabic_dialect": "ar-Gulf"}"#);
        assert_eq!(gulf.arabic_dialect, ArabicDialect::Gulf);
        assert_eq!(gulf.transcription, AppSettings::default().transcription);
    }
}
