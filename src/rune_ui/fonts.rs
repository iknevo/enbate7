//! The fonts Enbate7 draws its window with.
//!
//! Inter and IBM Plex Mono have no Arabic letters. macOS and Windows always
//! have a font that does, but a Linux computer may not, and every letter is
//! then an empty box, so Enbate7 brings its own there.

#[cfg(not(target_os = "linux"))]
pub(super) use rune_theme_opencode::{FAMILIES, FONTS};
#[cfg(target_os = "linux")]
pub(super) use with_arabic::{FAMILIES, FONTS};

#[cfg(any(target_os = "linux", test))]
mod with_arabic {
    use rune_theme_opencode::FONTS as LATIN;

    pub(in crate::rune_ui) const FONTS: &[&[u8]] = &[
        LATIN[0],
        LATIN[1],
        LATIN[2],
        include_bytes!("../../assets/fonts/IBMPlexSansArabic-Regular.ttf"),
        include_bytes!("../../assets/fonts/IBMPlexSansArabic-Medium.ttf"),
    ];

    /// The theme's families, each with the Arabic one after it.
    pub(in crate::rune_ui) const FAMILIES: (&str, &str) = (
        "Inter, IBM Plex Sans Arabic",
        "IBM Plex Mono, IBM Plex Sans Arabic",
    );
}

#[cfg(test)]
mod tests {
    use super::with_arabic::{FAMILIES, FONTS};
    use rune::text::{FontConfig, TextLayout, TextSystem, resolved_family_of};
    use rune::{Family, TextStyle};

    #[test]
    fn arabic_is_drawn_without_any_installed_font() {
        assert_eq!(
            FONTS.len(),
            rune_theme_opencode::FONTS.len() + 2,
            "the theme has a font that fonts.rs leaves out"
        );
        let mut text = TextSystem::with_config(
            FontConfig::new()
                .fonts(FONTS)
                .families(FAMILIES.0, FAMILIES.1)
                .system_fonts(false),
        );
        for (family, latin) in [(Family::Sans, "Inter"), (Family::Mono, "IBM Plex Mono")] {
            for weight in [440.0, 500.0, 580.0] {
                let style = TextStyle::new(14.0, weight).family(family);
                let mut drawn_with = |words: &str| {
                    let layout = text.layout_rich(words, &[], style, 1.0, None);
                    resolved_family_of(&TextLayout::Single(layout))
                };
                assert_eq!(drawn_with("Hello").as_deref(), Some(latin));
                assert_eq!(
                    drawn_with("عايز").as_deref(),
                    Some("IBM Plex Sans Arabic"),
                    "{family:?} at {weight}"
                );
            }
        }
    }
}
