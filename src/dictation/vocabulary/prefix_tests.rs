//! Saved Arabic words behind the particles Arabic writes onto them.

use super::*;

fn entry(term: &str, spelling: &str) -> VocabularyEntry {
    VocabularyEntry {
        term: term.into(),
        sounds_like: vec![spelling.into()],
        note: String::new(),
    }
}

fn corrected(entries: &[VocabularyEntry], text: &str) -> String {
    let corrections = corrections_for(entries).unwrap();
    corrections.phrases.replace(text)
}

fn check(entries: &[VocabularyEntry], cases: &[(&str, &str)]) {
    for (heard, written) in cases {
        assert_eq!(corrected(entries, heard), *written, "{heard}");
    }
}

fn stays(entries: &[VocabularyEntry], texts: &[&str]) {
    for text in texts {
        assert_eq!(corrected(entries, text), *text);
    }
}

#[test]
fn a_particle_stays_beside_a_word_written_in_latin_letters() {
    check(
        &[entry("Karim", "كريم")],
        &[
            ("كريم", "Karim"),
            ("وكريم", "و Karim"),
            ("فكريم", "فـ Karim"),
            ("بكريم", "بـ Karim"),
            ("لكريم", "لـ Karim"),
            ("ككريم", "كـ Karim"),
            ("الكريم", "الـ Karim"),
            ("والكريم", "والـ Karim"),
            ("فالكريم", "فالـ Karim"),
            ("بالكريم", "بالـ Karim"),
            ("كالكريم", "كالـ Karim"),
            ("وبكريم", "وبـ Karim"),
            ("ولكريم", "ولـ Karim"),
            ("وبالكريم", "وبالـ Karim"),
            ("للكريم", "للـ Karim"),
            ("وللكريم", "وللـ Karim"),
            ("ابعته لكريم، وكريم يرد.", "ابعته لـ Karim، و Karim يرد."),
        ],
    );
}

#[test]
fn a_particle_stays_on_a_word_written_in_arabic_letters() {
    check(
        &[entry("كارم", "كريم")],
        &[
            ("كريم", "كارم"),
            ("وكريم", "وكارم"),
            ("لكريم", "لكارم"),
            ("والكريم", "والكارم"),
            ("للكريم", "للكارم"),
        ],
    );
    // A word with its own article never gets a second one, and loses its alef
    // after ل, as Arabic writes it.
    check(
        &[entry("القاهرة", "قاهره")],
        &[
            ("القاهره", "القاهرة"),
            ("بالقاهره", "بالقاهرة"),
            ("وقاهره", "والقاهرة"),
            ("لقاهره", "للقاهرة"),
            ("للقاهره", "للقاهرة"),
        ],
    );
}

#[test]
fn a_word_saved_with_its_article_is_found_after_a_lam() {
    check(
        &[entry("Cairo", "القاهرة")],
        &[("للقاهرة", "لـ Cairo"), ("وللقاهرة", "ولـ Cairo")],
    );
    stays(&[entry("Cairo", "القاهرة")], &["قاهرة"]);
}

#[test]
fn alef_seats_vowel_marks_and_stretching_make_no_difference() {
    check(
        &[entry("Ahmed", "احمد")],
        &[
            ("أحمد", "Ahmed"),
            ("إحمد", "Ahmed"),
            ("آحمد", "Ahmed"),
            ("ٱحمد", "Ahmed"),
            ("أَحْمَد", "Ahmed"),
            ("أحـــمد", "Ahmed"),
            ("لأحمد", "لـ Ahmed"),
            ("لـأحمد", "لـ Ahmed"),
            ("وَأحمد", "وَ Ahmed"),
        ],
    );
    check(
        &[entry("Ahmed", "أَحمد")],
        &[("احمد", "Ahmed"), ("أحمد", "Ahmed")],
    );
    // على is "on", the commonest word there is; علي is a name.
    stays(&[entry("Ali", "علي")], &["على", "وعلى"]);
    stays(&[entry("Sara", "ساره")], &["سارة"]);
}

#[test]
fn a_short_word_is_found_only_as_it_was_saved() {
    check(&[entry("Mai", "مي")], &[("مي", "Mai")]);
    stays(&[entry("Mai", "مي")], &["لمي", "ومي", "المي", "مَي"]);
    stays(&[entry("AI", "اي")], &["أي", "وأي"]);
    // كريم is a name of its own, not ريم after a ك.
    check(
        &[entry("Reem", "ريم")],
        &[("لريم", "لـ Reem"), ("وريم", "و Reem")],
    );
    stays(&[entry("Reem", "ريم")], &["كريم", "وكريم"]);
}

#[test]
fn a_phrase_takes_a_particle_on_its_first_word_only() {
    let entries = [entry("call center", "كول سنتر")];
    check(
        &entries,
        &[
            ("كول سنتر", "call center"),
            ("كلم الكول سنتر بكره", "كلم الـ call center بكره"),
            ("للكول سنتر", "للـ call center"),
        ],
    );
    stays(&entries, &["الكول", "الكول السنتر", "الكول، سنتر", "سنتر"]);
    // The longer phrase wins over a word inside it.
    check(
        &[entry("Karim", "كريم"), entry("Karim Ali", "كريم علي")],
        &[("لكريم علي", "لـ Karim Ali"), ("لكريم على", "لـ Karim على")],
    );
}

#[test]
fn a_word_saved_as_it_was_heard_wins_over_a_particle() {
    let entries = [entry("Karim", "كريم"), entry("Wakarim", "وكريم")];
    check(&entries, &[("وكريم", "Wakarim"), ("لكريم", "لـ Karim")]);
    // A saved word is never rewritten as another one, particle or not.
    stays(
        &[entry("Karim", "كريم"), entry("وكريم", "واكريم")],
        &["وكريم"],
    );
    // A word saved to get its hamza right gets it after a particle too.
    let entries = [entry("أحمد", "احمد")];
    check(&entries, &[("احمد", "أحمد"), ("واحمد", "وأحمد")]);
    stays(&entries, &["أحمد", "وأحمد", "لأحمد"]);
}

#[test]
fn other_words_and_mixed_scripts_stay_as_they_were() {
    let entries = [entry("Karim", "كريم"), entry("OpenCode", "open code")];
    stays(
        &entries,
        &[
            "كريمة",
            "وكريمة",
            "مكريم",
            "سلكريم",
            "لكريمabc",
            "éلكريم",
            "ـ",
            "َُِ",
            "ل",
            "الopen code",
            "reopen code",
            "",
        ],
    );
    check(
        &entries,
        &[
            ("😀لكريم😀 open code", "😀لـ Karim😀 OpenCode"),
            ("الـ open code", "الـ OpenCode"),
            ("الـ كريم", "الـ Karim"),
            ("这لكريم", "这لـ Karim"),
        ],
    );
}

#[test]
fn a_timed_word_keeps_its_particle() {
    let corrections = corrections_for(&[entry("Karim", "كريم")]).unwrap();
    assert_eq!(corrections.words.replace("لكريم"), "لـ Karim");
}
