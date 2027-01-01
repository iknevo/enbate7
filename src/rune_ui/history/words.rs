//! Enbate7's Words tab in History: every saved word with its note in the list,
//! and the chosen one's fields beside it, saved when typing pauses. The rows
//! are the Saved words sheet's own, so both show the same edits.

use rune::{El, TextEdit, Tx, col, edit_access, row, text};
use rune_kit::TextInput;

use crate::dictation::vocabulary::MAX_ENTRIES;
use crate::rune_ui::Ui;
use crate::rune_ui::controls::{ButtonKind, Paint, button_enabled};
use crate::rune_ui::list_detail::{self as ld, Item};
use crate::rune_ui::lists::{section_label, select_at_once};
use crate::rune_ui::vocabulary::{self, Field, SavedWord};

fn select(ui: &mut Ui, id: Option<u64>) {
    vocabulary::blur(ui);
    ui.history.word = id;
}

/// Leaving the tab saves what was typed and drops a word left blank.
pub(in crate::rune_ui) fn leave(ui: &mut Ui) {
    if ui.history.word.take().is_some() {
        vocabulary::settle(ui);
    }
    vocabulary::show_saved(ui);
}

/// History's Add word button, while the tab shows. A full list takes no other
/// word, so it says so instead of showing one that is never saved.
pub(super) fn add(ui: &Ui, p: Paint) -> El {
    let full = ui.vocabulary.full();
    let add = button_enabled(
        p,
        "history-add-word",
        "Add word",
        ButtonKind::Secondary,
        !full,
        |ui: &mut Ui, tx: &mut Tx| {
            // The search would hide a word that has no letters yet.
            ui.history.search = TextEdit::default();
            vocabulary::settle(ui);
            ui.history.word = Some(vocabulary::add_row(ui));
            tx.scroll_to_bottom("history-scroll");
        },
    );
    if !full {
        return add;
    }
    let why = format!("Up to {MAX_ENTRIES} words are saved. Remove one to add another.");
    row()
        .key("history-words-full")
        .gap(12.0)
        .center_y()
        .child(ld::meta_text(p, &why).shrink())
        .child(add)
}

fn meta(word: &SavedWord) -> String {
    let heard = (!word.heard.trim().is_empty()).then(|| format!("Heard as {}", word.heard));
    let note = (!word.note.trim().is_empty()).then(|| word.note.to_owned());
    match (note, heard) {
        (Some(note), Some(heard)) => format!("{note} · {heard}"),
        (Some(one), None) | (None, Some(one)) => one,
        (None, None) => "No note".to_owned(),
    }
}

/// The words the search leaves, in the order they were saved.
fn shown(ui: &Ui) -> Vec<SavedWord<'_>> {
    let query = ui.history.search.text.to_lowercase();
    ui.vocabulary
        .saved_words()
        .filter(|word| {
            let fields = format!("{} {} {}", word.term, word.heard, word.note).to_lowercase();
            query.split_whitespace().all(|part| fields.contains(part))
        })
        .collect()
}

/// The list and the chosen word's card.
pub(super) fn view(ui: &Ui, p: Paint) -> (El, El) {
    let words = shown(ui);
    let count = words.len();
    let mut list = col().key("history-list").label("Words");
    for (index, word) in words.iter().enumerate() {
        let id = word.id;
        let selected = ui.history.word == Some(id);
        let blank = word.term.trim().is_empty();
        list = list.child(
            ld::item_with_press(
                p,
                Item {
                    key: format!("history-word{id}"),
                    title: if blank { "New word" } else { word.term }.to_owned(),
                    meta: meta(word),
                    meta_ink: None,
                    time: String::new(),
                    hover: Vec::new(),
                    selected,
                },
                move |row| select_at_once(row, selected, move |ui: &mut Ui| select(ui, Some(id))),
            )
            .position_in_set(index + 1, count),
        );
    }
    // Found among all the words: what is typed in the card, or in the search,
    // may leave it out of the list while it is open.
    let chosen = ui
        .vocabulary
        .saved_words()
        .find(|word| ui.history.word == Some(word.id));
    let card = match chosen {
        Some(word) => detail(ui, p, word.id),
        None if count == 0 && !ui.history.search.text.trim().is_empty() => ld::empty_state(
            p,
            "history-empty",
            ld::SEARCH_ICON,
            "No matching words",
            Some("Try another search"),
        ),
        None if count == 0 => ld::empty_state(
            p,
            "history-empty",
            ld::EDIT_ICON,
            "No saved words yet",
            Some("Press a wrong word in a dictation to fix it and save it here."),
        ),
        None => ld::empty_state(
            p,
            "history-detail",
            ld::EDIT_ICON,
            "Select a word",
            Some("Change it, its note, or what it is heard as"),
        ),
    };
    (list, card)
}

fn detail(ui: &Ui, p: Paint, id: u64) -> El {
    let field = |key: &'static str, label: &'static str, hint: &'static str, field: Field| {
        let value = ui.vocabulary.value(id, field);
        col()
            .key(format!("{key}-field"))
            .gap(6.0)
            .child(section_label(p, "label", label))
            .children(value.map(|value| {
                TextInput::new(value)
                    .label(label)
                    .placeholder(hint)
                    .width(None)
                    .on_edit(edit_access(move |ui: &mut Ui| {
                        ui.vocabulary.edit(id, field)
                    }))
                    .build(p.k)
                    .key(key)
            }))
            .children(ui.vocabulary.past_limits(id, field).map(|limit| {
                text(limit)
                    .key("limit")
                    .font(p.description())
                    .color(p.danger())
                    .wrap()
            }))
    };
    let about = |key: &'static str, copy: &'static str| {
        text(copy)
            .key(key)
            .font(p.description())
            .color(p.muted())
            .wrap()
    };
    let body = col()
        .key("detail-body")
        .gap(20.0)
        .child(field("word-term", "Word", "The right word", Field::Term))
        .child(
            field("word-note", "Note", "What it is, like a person or an app", Field::Note).child(about(
                "about",
                "With a note, it changes only where the sentence fits the note. Without one, it always changes.",
            )),
        )
        .child(
            field("word-heard", "Heard as", "The wrong word", Field::Heard)
                .child(about("about", "Put a comma between them if there are several.")),
        );
    let remove = ld::ghost_icon(
        p,
        "history-remove-word",
        ld::TRASH_ICON,
        "Remove word",
        move |ui: &mut Ui, _| {
            ui.history.word = None;
            vocabulary::remove_row(ui, id);
        },
    );
    col()
        .key("history-detail")
        .grow(1.0)
        .shrink()
        .child(ld::card_header(
            ld::card_title(p, "Saved word"),
            Vec::new(),
            vec![remove],
        ))
        .child(ld::card_scroll(p, "detail-scroll", body))
}
