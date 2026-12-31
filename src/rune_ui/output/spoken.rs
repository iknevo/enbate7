//! Output › Without processing: Enbate7's switch for a second shortcut that
//! pastes the words as spoken. Enbate7 shows only the shortcut's recorder, whose
//! "Off" reads as a switch that does nothing.

use rune::El;

use super::super::Ui;
use super::super::controls::{Paint, icon_toggle_row};
use super::super::general;
use super::super::icons::{KEYBOARD, MIC};
use super::super::settings as s;
use super::super::shortcut_rule::hotkey_key_named;
use super::{ShortcutTarget, section};
use crate::app_settings::{AppSettings, HotkeyBinding, HotkeyModifiers, ModifierSide};
use crate::desktop::i18n::tr;

const TARGET: ShortcutTarget = ShortcutTarget::RawDictation;

pub(super) fn spoken(ui: &Ui, p: Paint) -> El {
    let on = s::binding(&ui.settings, TARGET).is_some();
    let mut rows = vec![
        icon_toggle_row(
            p,
            "raw-dictation",
            &MIC,
            tr("Dictate without processing"),
            "A second shortcut that pastes your words as you said them, not in English",
            on,
            flip,
        )
        .into(),
    ];
    // The recorder also shows while it waits for keys with none saved yet.
    if on || listening(ui) {
        rows.extend(general::shortcut_rows(
            ui,
            p,
            "raw-dictation-shortcut",
            &KEYBOARD,
            "Shortcut",
            TARGET,
            Some("Use it like your dictation shortcut. Press the keys to change them"),
        ));
    }
    section(p, "without-processing", tr("Without processing"), rows)
}

fn listening(ui: &Ui) -> bool {
    matches!(ui.capture, s::Capture::Listening { target, .. } if target == TARGET)
}

/// Off keeps the keys for this window, so on brings the same ones back.
fn flip(ui: &mut Ui) {
    if let Some(keys) = s::binding(&ui.settings, TARGET).cloned() {
        ui.output.spoken_keys = Some(keys);
        s::cancel_capture(ui);
        ui.update(|settings| s::turn_off(settings, TARGET));
        return;
    }
    let keys = ui
        .output
        .spoken_keys
        .take()
        .filter(|keys| s::validate(&ui.settings, TARGET, keys).is_ok())
        .or_else(|| free_keys(&ui.settings));
    match keys {
        Some(keys) => {
            s::cancel_capture(ui);
            ui.update(|settings| s::set_binding(settings, TARGET, keys.clone()));
        }
        // Every suggestion is taken: ask for keys instead.
        None => s::begin_capture(ui, TARGET),
    }
}

/// The dictation shortcut with Shift, or else ⌥⇧D or ⌃⌥D: the first that no
/// other shortcut uses.
fn free_keys(settings: &AppSettings) -> Option<HotkeyBinding> {
    let either = Some(ModifierSide::Either);
    let dictation = &settings.dictation_hotkey;
    let with_shift = (dictation.key.is_some() && dictation.modifiers.shift.is_none()).then(|| {
        let mut keys = dictation.clone();
        keys.modifiers.shift = either;
        keys
    });
    let letter = |modifiers: HotkeyModifiers| {
        let key = hotkey_key_named("d").ok()?;
        Some(HotkeyBinding {
            modifiers,
            key: Some(key),
        })
    };
    let option_shift = HotkeyModifiers {
        option: either,
        shift: either,
        ..Default::default()
    };
    let control_option = HotkeyModifiers {
        control: either,
        option: either,
        ..Default::default()
    };
    [with_shift, letter(option_shift), letter(control_option)]
        .into_iter()
        .flatten()
        .find(|keys| s::validate(settings, TARGET, keys).is_ok())
}

/// The switch on, over a dictation shortcut that has a key.
pub(in crate::rune_ui) fn fixture(ui: &mut Ui) {
    ui.settings.dictation_hotkey = HotkeyBinding::paste_last_default();
    ui.settings.dictation_hotkey.modifiers.shift = None;
    ui.settings.raw_dictation_hotkey = free_keys(&ui.settings);
    ui.pared_down = true;
}
