//! Retired key names and the capabilities each key needs.

/// Keys that were replaced, and what replaced them.
pub const RETIRED: &[(&str, &str)] = &[
    ("labs.yearly_stats", "labs.history_stats true"),
    ("labs.cleanup_tagger", "clean_up_what_i_say true"),
    ("labs.cleanup_tagger_v2", "clean_up_what_i_say true"),
    ("labs.screen_vocabulary", "screen_vocabulary true"),
    ("labs.learn_from_corrections", "learn_from_corrections true"),
    ("labs.sidebar_search", "labs.new_settings_window true"),
    ("labs.settings_rows", "labs.new_settings_window"),
    ("labs.settings_rows_icons", "labs.new_settings_window_icons"),
];

/// Settings that act only where Enbate7 has a capability (by its
/// `rune_ui::capabilities` name), the same one that shows their row in the
/// window. The first matching prefix decides.
pub const NEEDS: &[(&str, &str)] = &[
    ("experimental.hex_microphone", "fun"),
    ("typed_text_hotkey", "typed_text"),
    ("show_dock_icon", "dock_icon"),
    ("screen_vocabulary", "screen_vocabulary"),
    ("learn_from_corrections", "learn_from_corrections"),
    ("labs.hide_menu_bar_icon", "dock_icon"),
    ("labs.app_model_switching", "app_model_switching"),
    ("keyboard_model_switching.", "keyboard_model_switching"),
    ("enable_on_launch", "listener_control"),
    ("share_dictation_shortcut", "share_shortcut"),
    // Screen recording controls whose backend is ScreenCaptureKit or the
    // video editor on macOS; Windows and Linux record with fixed encoding
    // and audio sources and save directly to `screenshots.folder`.
    ("screenshots.scale_to_1x", "recording_options"),
    ("screenshots.max_resolution", "recording_options"),
    ("screenshots.frame_rate", "recording_options"),
    ("screenshots.quality", "recording_options"),
    ("screenshots.record_codec", "recording_options"),
    ("screenshots.export_size", "recording_options"),
    ("screenshots.export_folder", "recording_options"),
    ("screenshots.record_kind", "recording_options"),
    ("screenshots.record_system_audio", "recording_options"),
    ("screenshots.record_quick_access", "recording_options"),
    ("screenshots.record_open_editor", "recording_options"),
];

/// The capability `key` needs, if any.
pub fn needs(key: &str) -> Option<&'static str> {
    NEEDS
        .iter()
        .find(|(prefix, _)| key == *prefix || key.starts_with(prefix))
        .map(|(_, capability)| *capability)
}
