//! Takes a fixed word back out of the saved words: History's Undo beside a
//! word just fixed.

use super::{MAX_ENTRIES, VocabularyEntry, contains, same};

/// What [`super::fix`] did to the saved words: the whole list on either side
/// of it, since a fix can rename a word or take a spelling from another.
pub(crate) struct WordFix {
    before: Vec<VocabularyEntry>,
    after: Vec<VocabularyEntry>,
}

impl WordFix {
    /// `None` when the fix changed no saved word.
    pub(crate) fn new(before: Vec<VocabularyEntry>, after: Vec<VocabularyEntry>) -> Option<Self> {
        (before != after).then_some(Self { before, after })
    }

    /// Puts every word the fix touched back as it was: one it made goes, and
    /// one it changed loses what it gained. A word changed since by someone
    /// else keeps that change and loses only the spellings the fix gave it.
    pub(crate) fn take_back(&self, list: &mut Vec<VocabularyEntry>) {
        if *list == self.after {
            list.clone_from(&self.before);
            return;
        }
        for fixed in &self.after {
            let was = find(&self.before, &fixed.term);
            let Some(at) = list
                .iter()
                .position(|entry| same(&entry.term, &fixed.term))
                .filter(|_| was != Some(fixed))
            else {
                continue;
            };
            if list[at] != *fixed {
                let had = was.map_or(&[][..], |was| &was.sounds_like);
                list[at]
                    .sounds_like
                    .retain(|spelling| has(had, spelling) || !has(&fixed.sounds_like, spelling));
            } else if let Some(was) = was {
                list[at] = was.clone();
            } else {
                list.remove(at);
            }
        }
        // A word the fix renamed comes back under the name it had.
        for (at, was) in self.before.iter().enumerate() {
            if !contains(&self.after, &was.term)
                && !contains(list, &was.term)
                && list.len() < MAX_ENTRIES
            {
                list.insert(at.min(list.len()), was.clone());
            }
        }
    }
}

fn find<'a>(list: &'a [VocabularyEntry], term: &str) -> Option<&'a VocabularyEntry> {
    list.iter().find(|entry| same(&entry.term, term))
}

fn has(spellings: &[String], spelling: &str) -> bool {
    spellings.iter().any(|one| same(one, spelling))
}

#[cfg(test)]
mod tests {
    use super::super::fix;
    use super::*;

    fn entry(term: &str, sounds_like: &[&str], note: &str) -> VocabularyEntry {
        VocabularyEntry {
            term: term.into(),
            sounds_like: sounds_like.iter().map(|&one| one.into()).collect(),
            note: note.into(),
        }
    }

    fn saved() -> Vec<VocabularyEntry> {
        vec![
            entry("Hex", &["hacks", "excel"], ""),
            entry("Figma", &["fig ma"], "a design app"),
            entry("Rune", &[], ""),
        ]
    }

    /// Fixes `heard` as `term` in the saved words.
    fn fixed(heard: &str, term: &str) -> (WordFix, Vec<VocabularyEntry>) {
        let mut list = saved();
        fix(&mut list, heard, term, "").unwrap();
        (WordFix::new(saved(), list.clone()).unwrap(), list)
    }

    #[test]
    fn a_fix_taken_back_leaves_the_words_as_they_were() {
        // A new word, a spelling that moved and cleared a note, a word
        // renamed, and a word written another way.
        for (heard, term) in [
            ("tea", "Coffee"),
            ("excel", "Figma"),
            ("Figma", "Figjam"),
            ("rune", "RUNE"),
        ] {
            let (undo, mut list) = fixed(heard, term);
            undo.take_back(&mut list);
            assert_eq!(list, saved(), "{heard} as {term}");
        }
        assert!(WordFix::new(saved(), saved()).is_none());
    }

    #[test]
    fn a_word_changed_since_the_fix_keeps_the_change() {
        let (undo, mut list) = fixed("excel", "Figma");
        list[1].note = "the design app".into();
        list[1].sounds_like.push("figmar".into());
        list.push(entry("Zed", &[], ""));
        undo.take_back(&mut list);
        assert_eq!(
            list,
            [
                // Nobody changed this one, so its spelling is back.
                entry("Hex", &["hacks", "excel"], ""),
                entry("Figma", &["fig ma", "figmar"], "the design app"),
                entry("Rune", &[], ""),
                entry("Zed", &[], ""),
            ]
        );

        // A new word that was given a note since stays, without the spelling.
        let (undo, mut list) = fixed("tea", "Coffee");
        list[3].note = "a drink".into();
        undo.take_back(&mut list);
        assert_eq!(list[3], entry("Coffee", &[], "a drink"));

        // One removed since stays removed, and a renamed one has its name back.
        let (undo, mut list) = fixed("Figma", "Figjam");
        list.retain(|entry| entry.term == "Hex");
        undo.take_back(&mut list);
        assert_eq!(
            list,
            [
                entry("Hex", &["hacks", "excel"], ""),
                entry("Figma", &["fig ma"], "a design app"),
            ]
        );
    }
}
