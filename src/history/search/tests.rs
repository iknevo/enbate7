use super::*;

#[test]
fn a_term_found_in_fewer_passages_still_reaches_its_neighbours() {
    // The fixture's `blob` story with only two exact passages.
    let texts = [
        "keep the images in blob storage",
        "the blob store sits behind a CDN",
        "I wrote a blog post",
        "the onboarding video is done",
    ];
    let documents = texts.map(|text| vec![text]);
    let matched = |documents: &[Vec<&str>]| {
        search_texts(documents, "blob", &[])
            .unwrap()
            .into_iter()
            .map(|hit| hit.index)
            .collect::<Vec<_>>()
    };
    assert_eq!(matched(&documents), [0, 1, 2]);
    let mut common = documents.to_vec();
    common.push(vec!["one more blob"]);
    assert_eq!(matched(&common), [4, 0, 1]);
}

#[test]
fn an_all_exact_passage_outranks_a_higher_scoring_partial_one() {
    // `storage` is rare and `blob` common, so a short passage repeating
    // `storage` alone outscores a long one that has both words.
    let mut texts = vec![
        "blob first, then a long tangent about the quarter, the hiring plan, the offsite, the \
         budget review, and the roadmap before we finally got back to storage",
        "storage storage storage storage",
    ];
    texts.extend(["the blob again"; 8]);
    let documents = texts.iter().map(|text| vec![*text]).collect::<Vec<_>>();
    let hits = search_texts(&documents, "blob storage", &[]).unwrap();
    assert_eq!(hits[0].index, 0);
    let partial = hits.iter().find(|hit| hit.index == 1).unwrap();
    assert!(partial.score > hits[0].score, "{hits:?}");
}

#[test]
fn spelling_fallbacks_need_rare_terms_and_uncommon_candidates() {
    let common = 5.0;
    assert!(admits(MatchKind::Edit(1), 2, 4, common));
    assert!(admits(MatchKind::Edit(2), 2, 4, common));
    // The term is spelled this way often enough; neighbours are other words.
    assert!(!admits(MatchKind::Edit(1), RARE_EXACT_PASSAGES, 1, common));
    assert!(!admits(MatchKind::Sound, RARE_EXACT_PASSAGES, 1, common));
    // `made` for `media`.
    assert!(!admits(MatchKind::Sound, 1, 9, common));
    assert!(!admits(MatchKind::Edit(1), 1, 9, common));
    // A plain typo of a common word still reaches it, but only by one edit.
    assert!(admits(MatchKind::Edit(1), 0, 9, common));
    assert!(!admits(MatchKind::Edit(2), 0, 9, common));
    assert!(!admits(MatchKind::Sound, 0, 9, common));
    assert!(admits(MatchKind::Prefix, 50, 50, common));
}

#[test]
fn stems_folds_and_expands_words() {
    for (word, expected) in [
        ("scheduled", "schedul"),
        ("schedule", "schedul"),
        ("scheduling", "schedul"),
        ("sessions", "session"),
        ("recurring", "recur"),
        ("recur", "recur"),
        ("automated", "automat"),
        ("dax", "dax"),
        ("class", "class"),
    ] {
        assert_eq!(stem(word), expected, "{word}");
    }
    let vocabulary = [
        "schedul", "settl", "steal", "still", "dack", "deck", "docker",
    ]
    .map(String::from);
    let matches = |term: &str| {
        expand(term, vocabulary.iter(), true)
            .into_iter()
            .map(|(stem, _)| stem)
            .collect::<Vec<_>>()
    };
    // Sound-alikes apply to short, name-like words only.
    assert_eq!(matches("schedul"), ["schedul"]);
    assert_eq!(matches("dax"), ["dack", "deck"]);
    assert_eq!(soundex("dax"), soundex("dack"));
    assert_ne!(soundex("dax"), soundex("max"));
    assert_eq!(fold("Café DAX"), "cafe dax");
    // Non-ASCII still lowercases, then drops accents and compatibility forms.
    assert_eq!(fold("ÉCOLE Ｋｅｙ ﬁle Ångström"), "ecole key file angstrom");
    assert_eq!(edit_distance("cron", "corn", 1), Some(1));
    assert_eq!(edit_distance("cron", "crane", 1), None);
}

fn entry(term: &str, sounds_like: &[&str]) -> VocabularyEntry {
    VocabularyEntry {
        term: term.into(),
        sounds_like: sounds_like.iter().map(|&text| text.into()).collect(),
        note: String::new(),
    }
}

fn matched(texts: &[&str], query: &str, vocabulary: &[VocabularyEntry]) -> Vec<usize> {
    let documents = texts.iter().map(|text| vec![*text]).collect::<Vec<_>>();
    search_texts(&documents, query, vocabulary)
        .unwrap()
        .into_iter()
        .map(|hit| hit.index)
        .collect()
}

#[test]
fn a_vocabulary_term_finds_its_mis_transcriptions_below_exact_hits() {
    let texts = [
        "the cappuccino guides cover release notes and a long list of other things",
        "capuchin capuchin capuchin",
        "lunch was great",
        "cappuccino has the skills",
    ];
    let vocabulary = [entry("cappuccino", &[])];
    // Without the vocabulary, `capuchin` is too far from `cappuccino` to match.
    assert_eq!(matched(&texts, "cappuccino", &[]), [3, 0]);
    // With it, `capuchin` sounds alike, yet ranks after every exact hit even
    // though its repeated word scores higher.
    assert_eq!(matched(&texts, "cappuccinos", &vocabulary), [3, 0, 1]);
    let documents = texts.map(|text| vec![text]);
    let hits = search_texts(&documents, "cappuccino", &vocabulary).unwrap();
    assert_eq!(hits[2].snippet, "**capuchin** **capuchin** **capuchin**");
}

#[test]
fn sounds_like_spellings_and_split_words_alias_a_term() {
    let texts = [
        "the open coat release went out",
        "opencode beta shipped",
        "we should open code review to everyone",
        "the coat is open",
    ];
    let vocabulary = [entry("OpenCode", &["open coat"])];
    assert_eq!(matched(&texts, "opencode", &[]), [1]);
    let hits = matched(&texts, "OpenCode", &vocabulary);
    assert_eq!(hits[0], 1);
    let mut aliased = hits[1..].to_vec();
    aliased.sort_unstable();
    assert_eq!(aliased, [0, 2], "only adjacent words alias the term");
    // Fuzzy off searches the words as written.
    let passages = texts.map(|text| Passage::new(text.into()));
    let refs = passages.iter().collect::<Vec<_>>();
    let exact = score(
        &refs,
        &[0, 1, 2, 3],
        &ParsedQuery::parse("opencode"),
        false,
        &vocabulary,
    );
    assert_eq!(exact.iter().map(|hit| hit.passage).collect::<Vec<_>>(), [1]);
}

#[test]
fn vocabulary_never_pulls_in_common_words() {
    // `Rune` has one consonant sound, so sound-alikes come only from its
    // "sounds like" spellings: the vocabulary changes nothing here.
    let chatter = [
        "rune ships the new layout",
        "I went for a run",
        "the rain stopped",
        "the room is booked",
        "ruin the surprise",
        "rain again tomorrow",
    ];
    assert_eq!(
        matched(&chatter, "rune", &[entry("Rune", &[])]),
        matched(&chatter, "rune", &[])
    );
    // `scroll` sounds like `Scrawl`; once it is a common word here, it is
    // never treated as a mis-transcription.
    let mut texts = vec!["scrawl captures the page", "I fixed the scroll bug"];
    let vocabulary = [entry("Scrawl", &[])];
    assert_eq!(matched(&texts, "scrawl", &vocabulary), [0, 1]);
    texts.extend(["scroll down"; 5]);
    texts.extend(["the standup ran long"; 20]);
    assert_eq!(matched(&texts, "scrawl", &vocabulary), [0]);
    // A spelling the person wrote is always used.
    let written = [entry("Scrawl", &["scroll"])];
    assert_eq!(matched(&texts, "scrawl", &written).len(), 7);
    assert_eq!(matched(&texts, "scrawl", &written)[0], 0);
}

#[test]
fn sound_alikes_need_two_consonant_sounds_and_few_changes() {
    assert_eq!(sound_key("cappuccino"), sound_key("capuchin"));
    assert!(sounds_alike("cappuccino", "capuchin"));
    assert!(sounds_alike("claud", "cloud"));
    assert!(sounds_alike("scrawl", "scroll"));
    // One consonant sound matches too many words.
    assert!(!sounds_alike("rune", "rain"));
    assert!(!sounds_alike("dax", "docks"));
    // The first letter and most letters must agree.
    assert!(!sounds_alike("effect", "affect"));
    assert!(!sounds_alike("parakeet", "pirate"));
    assert!(!sounds_alike("capuchin", "capuchin"));
    // Soundex itself is unchanged by the uncapped key.
    assert_eq!(soundex("cappuccino").as_deref(), Some("c125"));
    assert_eq!(soundex("dax").as_deref(), Some("d200"));
    assert_eq!(soundex("moonshine").as_deref(), Some("m525"));
}

/// The transcript lines these tests rank: a storage discussion (12 to 16) amid
/// chatter full of `made`, `blog`, `Bob`, and `believe`, which are one edit or a
/// Soundex code away from `media` and `blob`. `blob` is said in three lines (the
/// third is the last), so it is no longer rare.
const CHATTER: [&str; 22] = [
    "Morning. I made a short agenda for today.",
    "Great. Bob made the slides for the review, I believe.",
    "I made a blog post about the launch last night.",
    "Nice, I believe the blog post is already getting traffic.",
    "Bob said he made the onboarding video too.",
    "We made good progress on the editor this week.",
    "Bob is out on Friday, so plan around that.",
    "Who made the decision about the pricing page?",
    "I believe it was the two of us, honestly.",
    "Fine. The search box still feels slow on large projects.",
    "Let's profile it after lunch.",
    "Okay, next topic is where uploads should live.",
    "We should keep the images out of the database and put them in blob storage instead.",
    "Right, the media files are huge, so blob storage with a CDN in front makes sense.",
    "Then the database only keeps a key for each image plus its media type.",
    "Thumbnails for the images can sit in the same bucket, generated on upload.",
    "And the storage costs stay predictable because old renders expire.",
    "Good. Back to the blog: who reviews the next post?",
    "Bob made a list of reviewers, I believe he shared it.",
    "Also someone made a mess of the staging deploy yesterday.",
    "That was me, I made a typo in the config.",
    "No worries. Separately, someone asked whether the old blob left over from the prototype can be deleted, and I said yes once the migration finishes next week. Let's wrap up and write the notes.",
];

#[test]
fn exact_stems_outrank_loose_matches_to_common_words() {
    let hits = matched(&CHATTER, "images database blob storage media", &[]);
    let mut top = hits[..5].to_vec();
    top.sort_unstable();
    assert_eq!(top, [12, 13, 14, 15, 16], "{hits:?}");
    // `made` is said throughout, so it never stands in for `media`, and `blob`
    // is spelled that way in three lines, so it no longer reaches `blog`,
    // `Bob`, or `believe`.
    assert!(!hits.contains(&1) && !hits.contains(&2), "{hits:?}");
    let mut blobs = matched(&CHATTER, "blob", &[]);
    blobs.sort_unstable();
    assert_eq!(blobs, [12, 13, 21]);
}

#[test]
fn texts_matching_every_term_exactly_rank_first() {
    let hits = matched(&CHATTER, "blob storage", &[]);
    assert!(hits.len() > 3, "{hits:?}");
    let mut exact = hits[..2].to_vec();
    exact.sort_unstable();
    assert_eq!(exact, [12, 13], "{hits:?}");
}

#[test]
fn a_misspelled_rare_word_still_finds_its_text() {
    assert_eq!(matched(&CHATTER, "thumbnial", &[]), [15]);
}

#[test]
fn quoted_phrases_are_required_in_order_and_accents_fold() {
    let texts = [
        "the scheduled sessions idea",
        "sessions, then a schedule",
        "the Café dashboard",
    ];
    assert_eq!(matched(&texts, "\"scheduled sessions\"", &[]), [0]);
    assert!(matched(&texts, "\"dashboard sessions\"", &[]).is_empty());
    let documents = texts.map(|text| vec![text]);
    let hits = search_texts(&documents, "cafe", &[]).unwrap();
    assert_eq!(hits[0].snippet, "the **Café** dashboard");
}
