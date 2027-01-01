//! Fix a word and the Words tab, pressed as a person would.

use super::*;
use crate::dictation::vocabulary::{self as saved, VocabularyEntry};
use crate::rune_ui::vocabulary::Field;

fn word(term: &str, heard: &[&str], note: &str) -> VocabularyEntry {
    VocabularyEntry {
        term: term.into(),
        sounds_like: heard.iter().map(|&one| one.into()).collect(),
        note: note.into(),
    }
}

/// Saves `words` as the whole vocabulary, shown by every list of it.
fn with_words(rt: &mut Runtime<Ui>, words: Vec<VocabularyEntry>) {
    rt.update(|ui, _| {
        ui.vocabulary.reload(&words);
        ui.settings.vocabulary = words;
    });
    settle(rt);
}

/// Presses link `link` of the sheet's text on `side`.
fn press_word(rt: &mut Runtime<Ui>, side: &str, link: usize) {
    let suffix = format!("/{side}/words#link-{link}");
    let found = rt
        .elements()
        .into_iter()
        .find(|e| e.path.ends_with(&suffix));
    let [x, y, w, h] = found.unwrap_or_else(|| panic!("no {suffix}")).rect;
    rt.pointer_down(x + w / 2.0, y + h / 2.0);
    rt.pointer_up(x + w / 2.0, y + h / 2.0);
    settle(rt);
}

#[track_caller]
fn says(rt: &Runtime<Ui>, words: &str) {
    let shown = texts(rt);
    assert!(shown.iter().any(|t| t.contains(words)), "{shown:?}");
}

/// Two words around a mark standing alone are fixed as the one phrase they
/// were picked as, here and in the next dictation.
#[test]
fn enbate7_two_words_around_a_mark_are_fixed_together() {
    for (body, want) in [
        ("Open Star - Cell now", "Open Figma now"),
        ("افتح ستار ، سيل دلوقتي", "افتح Figma دلوقتي"),
        ("Open Star , Cell now", "Open Figma now"),
        ("Open Star, Cell now", "Open Figma now"),
    ] {
        let mut rt = runtime("history-words");
        with_words(&mut rt, Vec::new());
        rt.update(|ui, _| {
            let mut entries = ui.history.entries.iter_mut();
            let entry = entries.find(|entry| entry.id == 2).unwrap();
            entry.raw_text = body.into();
            entry.final_text = body.into();
            history::fix::open(ui, 2, history::fix::Side::Written, 1);
        });
        settle(&mut rt);
        press_word(&mut rt, "fix-written", 2);
        typed(&mut rt, "Figma");
        settle(&mut rt);
        tap(&mut rt, "fix-save");
        let mut entries = rt.state.history.entries.iter();
        let entry = entries.find(|entry| entry.id == 2).unwrap();
        assert_eq!(entry.final_text, want);
        assert_eq!(entry.raw_text, want);
        says(&rt, "Saved “Figma”.");
        // The Words tab parts spellings at commas, so none is saved with one.
        let words = &rt.state.settings.vocabulary;
        assert_eq!(&rt.state.vocabulary.project(), words);
        assert_eq!(words[0].sounds_like.len(), 1, "{words:?}");
        let again = if body.contains(',') {
            "Open Star Cell now"
        } else {
            body
        };
        assert_eq!(saved::correct_rewrite(again, words), want);
    }
}

/// The word being edited keeps its card when what is typed no longer matches
/// the search that found it.
#[test]
fn enbate7_a_word_stays_open_while_the_search_no_longer_finds_it() {
    let mut rt = runtime("history-saved-words");
    rt.update(|ui, _| ui.history.search = rune::TextEdit::new("opencode"));
    settle(&mut rt);
    let id = rt.state.history.word.unwrap();
    rt.update(|ui, _| {
        let term = ui.vocabulary.edit(id, Field::Term);
        *term = rune::TextEdit::new("Sig");
        term.focused = true;
    });
    settle(&mut rt);
    assert!(rt.find("word-term").is_some(), "{:?}", texts(&rt));
    typed(&mut rt, "ma");
    settle(&mut rt);
    tap(&mut rt, "history-tab-all");
    assert_eq!(rt.state.settings.vocabulary[0].term, "Sigma");
}

/// With every word there is room for, Add word can't be pressed and says why,
/// so no row shows a word that isn't saved.
#[test]
fn enbate7_a_full_list_of_words_takes_no_more() {
    // Five hundred rows are slow to draw, so a few long frames pass.
    fn wait(rt: &mut Runtime<Ui>) {
        for _ in 0..5 {
            rt.frame(0.2);
        }
    }
    fn press(rt: &mut Runtime<Ui>, key: &str) {
        let (x, y) = rt.find(key).unwrap_or_else(|| panic!("no element {key}"));
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        wait(rt);
    }
    let mut rt = runtime("history-saved-words");
    let words = (0..saved::MAX_ENTRIES).map(|n| word(&format!("Word {n}"), &[], ""));
    let words: Vec<_> = words.collect();
    rt.update(|ui, _| {
        ui.vocabulary.reload(&words);
        ui.settings.vocabulary = words;
    });
    wait(&mut rt);
    says(&rt, "Up to 500 words are saved");
    press(&mut rt, "history-add-word");
    typed(&mut rt, "One too many");
    wait(&mut rt);
    let listed = |rt: &Runtime<Ui>| -> Vec<String> {
        let words = rt.state.vocabulary.saved_words();
        words.map(|word| word.term.to_owned()).collect()
    };
    assert_eq!(listed(&rt).len(), saved::MAX_ENTRIES);
    assert!(listed(&rt).iter().all(|term| term != "One too many"));

    // With one gone there is room again.
    rt.update(|ui, _| {
        let last = ui.vocabulary.saved_words().last().unwrap().id;
        crate::rune_ui::vocabulary::remove_row(ui, last);
    });
    wait(&mut rt);
    assert!(!texts(&rt).iter().any(|t| t.contains("Up to 500")));
    press(&mut rt, "history-add-word");
    typed(&mut rt, "Just enough");
    wait(&mut rt);
    press(&mut rt, "history-tab-all");
    let kept: Vec<_> = rt.state.settings.vocabulary.iter().collect();
    assert_eq!(kept.len(), saved::MAX_ENTRIES);
    assert_eq!(kept.last().unwrap().term, "Just enough");
}

/// What a word has no room for is said beside it, and the tab shows only what
/// was saved once it is left.
#[test]
fn enbate7_a_word_past_its_limits_says_so() {
    let limits = "Up to 16 spellings per term are saved";
    let note_limit = "Up to 200 characters of a note are saved";
    let mut rt = runtime("history-saved-words");
    let id = rt.state.history.word.unwrap();
    let set = |rt: &mut Runtime<Ui>, field: Field, value: String| {
        rt.update(|ui, _| *ui.vocabulary.edit(id, field) = rune::TextEdit::new(value));
        settle(rt);
    };
    let has = |rt: &Runtime<Ui>, copy: &str| texts(rt).iter().any(|t| t.starts_with(copy));
    assert!(!has(&rt, limits) && !has(&rt, note_limit));
    set(&mut rt, Field::Term, "x".repeat(65));
    assert!(has(&rt, limits));
    set(&mut rt, Field::Term, "OpenCode".into());
    assert!(!has(&rt, limits));
    set(&mut rt, Field::Note, "n".repeat(201));
    assert!(has(&rt, note_limit) && !has(&rt, limits));
    let spellings: Vec<_> = (0..17).map(|n| format!("open {n}")).collect();
    set(&mut rt, Field::Heard, spellings.join(", "));
    assert!(has(&rt, limits));

    tap(&mut rt, "history-tab-all");
    tap(&mut rt, "history-tab-words");
    let first = rt.state.vocabulary.saved_words().next().unwrap();
    assert_eq!(first.heard, spellings[..16].join(", "));
    assert_eq!(first.note.len(), 200);
}
