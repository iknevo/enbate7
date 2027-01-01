//! Fix a word and the Words tab, pressed as a person would.

use super::*;
use crate::dictation::vocabulary::{self as saved, VocabularyEntry};
use crate::rune_ui::vocabulary::Field;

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
