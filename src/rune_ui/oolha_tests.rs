//! Oolha's own screens, pressed as a person would. Oolha's window tests run
//! only on Linux, against its pictures; these run on every system.

use super::*;
use rune::text::TextSystem;
use rune::{Env, Key, KeyEvent, Mods, Runtime};

const PANE_SIZE: (f32, f32) = (980.0, 760.0);

fn runtime(scene: &str) -> Runtime<Ui> {
    let mut state = Ui::with(AppSettings::default(), Service::Fixture(Vec::new()));
    let (_, apply) = SCENES
        .iter()
        .find(|(name, _)| *name == scene)
        .unwrap_or_else(|| panic!("no scene {scene}"));
    apply(&mut state);
    let env = Env {
        system_dark: true,
        scale: 2.0,
    };
    let text = TextSystem::new(rune_theme_opencode::FONTS, rune_theme_opencode::FAMILIES);
    let mut rt = crate::rune_ui::offscreen::runtime(state, view, PANE_SIZE, env, text);
    rt.poll = Some(poll);
    rt.on_key = Some(on_key);
    rt.settle_all();
    rt.frame(0.0);
    rt
}

fn settle(rt: &mut Runtime<Ui>) {
    for _ in 0..60 {
        rt.frame(1.0 / 60.0);
    }
}

fn tap(rt: &mut Runtime<Ui>, key: &str) {
    let (x, y) = rt.find(key).unwrap_or_else(|| panic!("no element {key}"));
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    settle(rt);
}

fn typed(rt: &mut Runtime<Ui>, words: &str) {
    rt.key(KeyEvent {
        key: Key::Text(words.into()),
        mods: Mods::default(),
    });
}

fn texts(rt: &Runtime<Ui>) -> Vec<String> {
    rt.elements().into_iter().filter_map(|e| e.text).collect()
}

/// Fix a word: press it in the dictation, say what it should be and what it
/// is, and it is saved, put right here, and kept by the Saved words sheet.
#[test]
fn oolha_fixes_a_word_from_a_dictation() {
    let mut rt = runtime("history-words");
    assert!(rt.find("fix-hint").is_some());
    let written = |rt: &Runtime<Ui>| {
        let entries = &rt.state.history.entries;
        let entry = entries.iter().find(|entry| entry.id == 2).unwrap();
        entry.final_text.clone()
    };
    // Pressing the word is the one way in: no button beside it does the same.
    for key in ["history-fix", "row-fix"] {
        assert!(rt.find(key).is_none(), "{key}");
    }

    // Pressing Excel in the text opens it on that word, ready to type.
    let word = |rt: &Runtime<Ui>, key: &str| {
        let suffix = format!("/{key}");
        let word = rt
            .elements()
            .into_iter()
            .find(|e| e.path.ends_with(&suffix));
        let [x, y, w, h] = word.unwrap_or_else(|| panic!("no {key}")).rect;
        (x + w / 2.0, y + h / 2.0)
    };
    let press = |rt: &mut Runtime<Ui>, key: &str| {
        let (x, y) = word(rt, key);
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        settle(rt);
    };
    press(&mut rt, "final#link-4");
    assert!(rt.state.is_modal(Modal::FixWord), "a word opens the sheet");
    // The word beside it joins; one further away starts over.
    let help = |rt: &Runtime<Ui>, words: &str| {
        let shown = texts(rt);
        let wanted = format!("Fixing “{words}”");
        assert!(shown.iter().any(|t| t.starts_with(&wanted)), "{shown:?}");
    };
    help(&rt, "Excel");
    press(&mut rt, "fix-written/words#link-5");
    help(&rt, "Excel today");
    press(&mut rt, "fix-heard/words#link-2");
    help(&rt, "فيجما");
    press(&mut rt, "fix-written/words#link-4");
    help(&rt, "Excel");
    typed(&mut rt, "Figma");
    settle(&mut rt);
    tap(&mut rt, "fix-note");
    typed(&mut rt, "a design app");
    settle(&mut rt);
    tap(&mut rt, "fix-save");
    assert!(!rt.state.is_modal(Modal::FixWord));
    assert_eq!(
        written(&rt),
        "I want to try Figma today, then send the report to Karim."
    );
    let saved = rt.state.settings.vocabulary.last().unwrap().clone();
    assert_eq!(
        (
            saved.term.as_str(),
            saved.sounds_like.join(","),
            saved.note.as_str()
        ),
        ("Figma", "Excel".into(), "a design app")
    );
    // The other sheet's copy has it too, so its next save keeps it.
    assert_eq!(rt.state.vocabulary.project(), rt.state.settings.vocabulary);

    // The word again shows what was saved, to change.
    press(&mut rt, "final#link-4");
    let shown = texts(&rt);
    assert!(shown.iter().any(|text| text == "a design app"), "{shown:?}");
    tap(&mut rt, "fix-cancel");

    // The Words tab lists it with its note, and edits and removes it.
    tap(&mut rt, "history-tab-words");
    let shown = texts(&rt);
    assert!(
        shown.iter().any(|t| t == "a design app · Heard as Excel"),
        "{shown:?}"
    );
    assert!(
        rt.find("fix-hint").is_none(),
        "no dictation beside the words"
    );
    let id = rt.state.vocabulary.saved_words().last().unwrap().id;
    tap(&mut rt, &format!("history-word{id}"));
    tap(&mut rt, "word-note");
    typed(&mut rt, " for Mac");
    tap(&mut rt, "history-tab-dictations");
    let saved = rt.state.settings.vocabulary.last().unwrap();
    assert!(saved.note.contains("for Mac"), "{saved:?}");
    assert_eq!(saved.sounds_like, ["Excel"]);

    // A new word left blank goes away; a removed one is gone for good.
    tap(&mut rt, "history-tab-words");
    let count = rt.state.settings.vocabulary.len();
    tap(&mut rt, "history-add-word");
    assert_eq!(rt.state.vocabulary.saved_words().count(), count + 1);
    tap(&mut rt, "history-tab-all");
    assert_eq!(rt.state.vocabulary.saved_words().count(), count);
    tap(&mut rt, "history-tab-words");
    tap(&mut rt, "history-add-word");
    typed(&mut rt, "Oolha");
    tap(&mut rt, "history-tab-all");
    assert_eq!(rt.state.settings.vocabulary.last().unwrap().term, "Oolha");
    tap(&mut rt, "history-tab-words");
    tap(&mut rt, &format!("history-word{id}"));
    tap(&mut rt, "history-remove-word");
    let terms: Vec<_> = rt
        .state
        .settings
        .vocabulary
        .iter()
        .map(|w| w.term.as_str())
        .collect();
    assert_eq!(terms, ["OpenCode", "Karim", "Oolha"]);
}

#[test]
fn oolha_turns_english_off_and_changes_its_model_in_output() {
    let rewrite = |rt: &Runtime<Ui>| {
        let mode = &rt.state.settings.dictation_processing.default_mode;
        (
            mode.post_processing.enabled,
            mode.post_processing.model.clone().unwrap_or_default(),
        )
    };
    let mut rt = runtime("output-english");
    assert_eq!(rewrite(&rt), (true, "claude-code/sonnet".into()));
    tap(&mut rt, "model-value");
    assert!(rt.state.models.picker.is_open());
    tap(&mut rt, "model-picker-option-1");
    assert_eq!(rewrite(&rt), (true, "claude-code/haiku".into()));
    tap(&mut rt, "write-in-english");
    assert_eq!(rewrite(&rt), (false, "claude-code/haiku".into()));
    assert!(rt.find("model-value").is_none(), "no model while off");
    tap(&mut rt, "write-in-english");
    assert_eq!(rewrite(&rt), (true, "claude-code/haiku".into()));

    // Claude, then OpenCode's paid model, then its free one, which can't be
    // picked. The backup switch comes with any model but Claude's.
    assert!(rt.find("claude-backup").is_none());
    tap(&mut rt, "model-value");
    tap(&mut rt, "model-picker-option-4");
    assert_eq!(rewrite(&rt), (true, "claude-code/haiku".into()));
    tap(&mut rt, "model-picker-option-3");
    assert_eq!(rewrite(&rt), (true, "example/paid".into()));
    let backup = |rt: &Runtime<Ui>| {
        let mode = &rt.state.settings.dictation_processing.default_mode;
        mode.post_processing.claude_backup
    };
    assert!(backup(&rt));
    tap(&mut rt, "claude-backup");
    assert!(!backup(&rt));

    rt.state.models = models::Models::fixture_not_running();
    rt.invalidate();
    settle(&mut rt);
    assert!(rt.find("check-for-ai").is_some());

    let rt = runtime("output");
    assert!(
        rt.find("write-in-english").is_none(),
        "Oolha keeps its pane"
    );
}

/// An annotation's words are fixed the way a dictation's are.
#[cfg(hex_capture)]
#[test]
fn oolha_fixes_a_word_from_an_annotation() {
    let mut rt = runtime("history-annotation");
    let shown = texts(&rt);
    assert!(
        shown.iter().any(|t| t.contains("الزرار ده كبير")),
        "{shown:?}"
    );
    for key in ["copy-words", "copy-picture"] {
        assert!(rt.find(key).is_some(), "no {key}");
    }
    assert!(rt.find("history-fix").is_none());
    let excel = rt
        .elements()
        .into_iter()
        .find(|e| e.path.contains("final#link-9"))
        .expect("the word Excel");
    let [x, y, w, h] = excel.rect;
    let (x, y) = (x + w / 2.0, y + h / 2.0);
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    settle(&mut rt);
    assert!(rt.state.is_modal(Modal::FixWord));
    typed(&mut rt, "Figma");
    settle(&mut rt);
    tap(&mut rt, "fix-save");
    let words = &rt.state.captures.annotation(4).unwrap().words;
    assert_eq!(words, "This button is too big, make it smaller in Figma.");
    let saved = rt.state.settings.vocabulary.last().unwrap();
    assert_eq!(
        (saved.term.as_str(), saved.sounds_like.as_slice()),
        ("Figma", &["Excel".to_owned()][..])
    );
}

/// Annotations are only copied: nothing offers to send one to a coding agent.
#[cfg(all(hex_capture, target_os = "macos"))]
#[test]
fn oolha_never_offers_to_send_an_annotation() {
    let mut rt = runtime("mac-annotate");
    rt.state.capture_folds.how_it_works = true;
    for oolha in [false, true] {
        rt.state.history.words = oolha;
        rt.update(|_, _| {});
        settle(&mut rt);
        let shown = texts(&rt).join(" | ");
        assert!(shown.contains("ready to paste"), "{shown}");
        assert_eq!(shown.contains("Auto-send rules"), !oolha, "{shown}");
        assert_eq!(shown.contains("Send to…"), !oolha, "{shown}");
        let labs: Vec<_> = labs::search_entries(&rt.state)
            .map(|lab| lab.english)
            .collect();
        for lab in [
            "Agent tools for captures",
            "Install agent skill from Annotate",
            "Suggest the last session",
            "Repeat the last send",
        ] {
            assert_eq!(labs.contains(&lab), !oolha, "{lab}");
        }
    }
}

/// Oolha's window has no Meetings, Labs, What's new, or agent cards, and no
/// search result or link still leads to them.
#[test]
fn oolha_leaves_out_meetings_labs_whats_new_and_agent_cards() {
    for oolha in [false, true] {
        let mut rt = runtime("mac-settings");
        rt.state.pared_down = oolha;
        rt.update(|_, _| {});
        settle(&mut rt);
        let general = texts(&rt);
        let has = |shown: &[String], text: &str| shown.iter().any(|t| t == text);
        for gone in [
            "Meetings",
            "Labs",
            "What's new",
            "Voice Filter",
            "Keep recordings",
            "Control with an agent",
            "Summarize my last meeting",
        ] {
            assert_eq!(has(&general, gone), !oolha, "{gone}: {general:?}");
        }
        let credit = general.iter().any(|t| t.starts_with("Built with"));
        assert_eq!(credit, !oolha, "{general:?}");
        for kept in [
            "General",
            "Output",
            "History",
            "Dictation shortcut",
            "Retention",
        ] {
            assert!(has(&general, kept), "{kept}: {general:?}");
        }
        let found: Vec<_> = find_popover::entry_titles(&rt.state);
        for gone in [
            "What's new",
            "Meetings",
            "Control with an agent",
            "Keep recordings",
        ] {
            assert_eq!(found.contains(&gone), !oolha, "{gone}: {found:?}");
        }
        rt.update(|ui, tx| ui.select_pane(Pane::Output, tx));
        settle(&mut rt);
        let output = texts(&rt).join(" | ");
        assert_eq!(output.contains("Tell your agent"), !oolha, "{output}");
        assert_eq!(output.contains("Every dictation"), !oolha, "{output}");
        assert!(output.contains("Clean up what I say"), "{output}");
        assert!(output.contains("Dictate without processing"), "{output}");
        rt.update(labs::open);
        settle(&mut rt);
        assert_eq!(rt.state.labs_open, !oolha);
    }
}

/// No page Oolha keeps still shows a Labs option or speaks of meetings.
#[cfg(all(hex_capture, target_os = "macos"))]
#[test]
fn oolhas_pages_show_nothing_from_labs_or_meetings() {
    let mut rt = runtime("mac-annotate");
    rt.state.pared_down = true;
    rt.state.history.words = true;
    assert_eq!(
        labs::main_panes(&rt.state),
        [Pane::General, Pane::Output, Pane::History, Pane::Annotate]
    );
    for pane in labs::main_panes(&rt.state) {
        rt.update(|ui, tx| ui.select_pane(pane, tx));
        settle(&mut rt);
        let shown = texts(&rt);
        assert!(shown.len() > 8, "{pane:?}: {shown:?}");
        for text in &shown {
            let labs = text.split(|c: char| !c.is_alphabetic()).any(|word| {
                let word = word.to_lowercase();
                ["lab", "labs", "meeting", "meetings"].contains(&word.as_str())
            });
            assert!(!labs, "{pane:?} still shows {text:?}");
        }
    }
}

/// Dictate without processing is a switch: on gives it keys no other
/// shortcut uses, shows them, and off and on again keeps the person's own.
#[cfg(target_os = "macos")]
#[test]
fn dictate_without_processing_turns_on_with_keys_and_off_again() {
    use crate::app_settings::{HotkeyBinding, HotkeyKey, HotkeyModifiers, ModifierSide};
    let either = Some(ModifierSide::Either);
    let mut rt = runtime("output-english");
    rt.state.pared_down = true;
    rt.state.settings.dictation_hotkey = HotkeyBinding {
        modifiers: HotkeyModifiers {
            option: either,
            ..Default::default()
        },
        key: Some(HotkeyKey {
            code: 10,
            label: "§".into(),
        }),
    };
    rt.update(|_, _| {});
    settle(&mut rt);
    let caps = |rt: &Runtime<Ui>| {
        let keys = rt.state.settings.raw_dictation_hotkey.as_ref();
        keys.map(HotkeyBinding::keycaps)
    };
    assert_eq!(caps(&rt), None);
    assert!(!texts(&rt).iter().any(|t| t == "Shortcut"));

    tap(&mut rt, "raw-dictation");
    settle(&mut rt);
    assert_eq!(caps(&rt).unwrap(), ["⌥", "⇧", "§"]);
    assert!(texts(&rt).iter().any(|t| t == "Shortcut"));
    let dictation = rt.state.settings.dictation_hotkey.clone();
    let raw = rt.state.settings.raw_dictation_hotkey.clone().unwrap();
    assert!(!raw.overlaps(&dictation), "each starts its own dictation");

    // Its own keys survive a trip through off.
    let mut own = raw.clone();
    own.key = Some(HotkeyKey {
        code: 11,
        label: "B".into(),
    });
    rt.state.settings.raw_dictation_hotkey = Some(own.clone());
    tap(&mut rt, "raw-dictation");
    settle(&mut rt);
    assert_eq!(caps(&rt), None);
    tap(&mut rt, "raw-dictation");
    settle(&mut rt);
    assert_eq!(rt.state.settings.raw_dictation_hotkey, Some(own));

    // A dictation shortcut without a key still gets a full one here.
    rt.state.settings.raw_dictation_hotkey = None;
    rt.state.output = Default::default();
    rt.state.settings.dictation_hotkey.key = None;
    tap(&mut rt, "raw-dictation");
    settle(&mut rt);
    assert_eq!(caps(&rt).unwrap(), ["⌥", "⇧", "D"]);
}

/// The sidebar's foot: Oolha's version with a check beside it, how a check
/// that was asked for went, and the update once there is one. It never offers
/// another channel.
#[test]
fn oolha_checks_for_updates_from_the_sidebar() {
    let mut rt = runtime("mac-settings");
    rt.state.pared_down = true;
    let status = |rt: &mut Runtime<Ui>, status: DesktopUpdateStatus| {
        rt.state.view.as_mut().unwrap().update_status = status;
        rt.invalidate();
        settle(rt);
        texts(rt)
    };
    let shown = status(&mut rt, DesktopUpdateStatus::Current);
    assert!(shown.iter().any(|t| t == "Oolha 0.0.0"), "{shown:?}");
    assert!(!shown.iter().any(|t| t == "Oolha is up to date"));
    assert!(rt.find("update-channel").is_none());

    tap(&mut rt, "update-check");
    let Service::Fixture(sent) = &rt.state.service else {
        panic!("a fixture");
    };
    assert!(
        sent.iter()
            .any(|request| matches!(request, Request::Desktop(DesktopAction::CheckForUpdates)))
    );
    let shown = status(&mut rt, DesktopUpdateStatus::Current);
    assert!(shown.iter().any(|t| t == "Oolha is up to date"));

    let shown = status(&mut rt, DesktopUpdateStatus::ReadyToRestart);
    assert!(shown.iter().any(|t| t == "Restart to update"), "{shown:?}");
    assert!(rt.find("update-check").is_none());
}

/// OpenCode that is installed but stopped is said, with a button to start it,
/// instead of its models just missing from the list.
#[test]
fn a_stopped_opencode_is_said_beside_claude_codes_models() {
    use crate::desktop::opencode_cli::Trouble;
    let mut rt = runtime("output-english-stopped");
    let has = |rt: &Runtime<Ui>, words: &str| texts(rt).iter().any(|t| t == words);
    assert!(has(&rt, "OpenCode isn't running"), "{:?}", texts(&rt));
    assert!(rt.find("start-opencode").is_some());

    rt.state.models = models::Models::fixture_trouble(Trouble::Outdated);
    rt.invalidate();
    settle(&mut rt);
    assert!(has(&rt, "OpenCode needs an update"));
    assert!(rt.find("start-opencode").is_none());

    rt.state.models = models::Models::fixture_claude_code();
    rt.invalidate();
    settle(&mut rt);
    assert!(rt.find("opencode-trouble").is_none());
}
