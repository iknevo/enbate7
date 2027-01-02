//! Ranked full-text search over plain text: stemmed, fuzzy BM25 with quoted
//! phrases, and the person's vocabulary standing in for its mis-transcriptions.

use std::collections::{HashMap, HashSet};

use color_eyre::eyre::{Result, eyre};
use unicode_normalization::char::{decompose_compatible, is_combining_mark};

use crate::dictation::vocabulary::VocabularyEntry;

const SNIPPET_TOKENS: usize = 36;
const BM25_K1: f32 = 1.2;
const BM25_B: f32 = 0.75;

/// One text, with its words stemmed and counted.
struct Passage {
    text: String,
    tokens: Vec<Token>,
    frequencies: HashMap<String, u32>,
}

impl Passage {
    fn new(text: String) -> Self {
        let tokens = tokenize(&text);
        let mut frequencies = HashMap::new();
        for token in &tokens {
            *frequencies.entry(token.stem.clone()).or_insert(0) += 1;
        }
        Self {
            text,
            tokens,
            frequencies,
        }
    }
}

struct Token {
    stem: String,
    start: usize,
    end: usize,
}

/// Lowercase without diacritics: `Café` -> `cafe`.
pub fn fold(text: &str) -> String {
    // ASCII has nothing to decompose; this is the common case for search.
    if text.is_ascii() {
        return text.to_ascii_lowercase();
    }
    let mut folded = String::with_capacity(text.len());
    for lower in text.chars().flat_map(char::to_lowercase) {
        // Combining marks are dropped, so their canonical order never matters.
        decompose_compatible(lower, |part| {
            if !is_combining_mark(part) {
                folded.push(part);
            }
        });
    }
    folded
}

fn tokenize(text: &str) -> Vec<Token> {
    let mut tokens = Vec::new();
    let mut start = None;
    let mut word = String::new();
    let mut finish = |start: &mut Option<usize>, word: &mut String, end: usize| {
        if let Some(begin) = start.take() {
            let folded = fold(word);
            if !folded.is_empty() {
                tokens.push(Token {
                    stem: stem(folded),
                    start: begin,
                    end,
                });
            }
            word.clear();
        }
    };
    let mut last_end = 0;
    for (index, character) in text.char_indices() {
        if character.is_alphanumeric() {
            start.get_or_insert(index);
            word.push(character);
            last_end = index + character.len_utf8();
        } else if matches!(character, '\'' | '’') && start.is_some() {
            // `don't` and `Dax's` stay one word.
        } else {
            finish(&mut start, &mut word, last_end);
        }
    }
    finish(&mut start, &mut word, last_end);
    tokens
}

/// A light English stemmer: `scheduled`, `schedules`, and `scheduling` all
/// become `schedul`; `recurring` and `recur` become `recur`.
/// An owned word is trimmed in place rather than copied.
fn stem(word: impl Into<String>) -> String {
    let mut stem = word.into();
    if stem.chars().count() <= 3 || stem.bytes().any(|byte| byte.is_ascii_digit()) {
        return stem;
    }
    for (suffix, minimum, replacement) in [
        ("ingly", 3, ""),
        ("edly", 3, ""),
        ("ings", 3, ""),
        ("ing", 3, ""),
        ("ied", 2, "y"),
        ("ies", 2, "y"),
        ("ed", 3, ""),
        ("es", 3, ""),
        ("ly", 3, ""),
        ("s", 3, ""),
    ] {
        if stem.ends_with(suffix)
            && stem.len() - suffix.len() >= minimum
            && !(suffix == "s" && (stem.ends_with("ss") || stem.ends_with("us")))
        {
            stem.truncate(stem.len() - suffix.len());
            stem.push_str(replacement);
            break;
        }
    }
    let bytes = stem.as_bytes();
    if bytes.len() >= 4 {
        let (last, previous) = (bytes[bytes.len() - 1], bytes[bytes.len() - 2]);
        if last == previous && last.is_ascii_lowercase() && !b"aeioulsz".contains(&last) {
            stem.pop();
        }
    }
    if stem.len() >= 4 && stem.ends_with('e') {
        stem.pop();
    }
    stem
}

const STOPWORDS: &[&str] = &[
    "a", "about", "an", "and", "are", "as", "at", "be", "but", "by", "did", "do", "for", "from",
    "had", "has", "have", "he", "i", "in", "is", "it", "its", "of", "on", "or", "our", "she", "so",
    "that", "the", "their", "them", "there", "they", "this", "to", "was", "we", "were", "what",
    "when", "where", "which", "who", "with", "you",
];

fn soundex(word: &str) -> Option<String> {
    let mut key = sound_key(word)?;
    key.truncate(4);
    while key.len() < 4 {
        key.push('0');
    }
    Some(key)
}

/// Soundex without its four-character cap or padding: the first letter, then
/// every consonant sound (`cappuccino` and `capuchin` are both `c125`).
fn sound_key(word: &str) -> Option<String> {
    let mut characters = word.chars().filter(char::is_ascii_alphabetic);
    let first = characters.next()?;
    let code = |character: char| match character {
        'b' | 'f' | 'p' | 'v' => Some('1'),
        'c' | 'g' | 'j' | 'k' | 'q' | 's' | 'x' | 'z' => Some('2'),
        'd' | 't' => Some('3'),
        'l' => Some('4'),
        'm' | 'n' => Some('5'),
        'r' => Some('6'),
        _ => None,
    };
    let mut key = String::from(first);
    let mut previous = code(first);
    for character in characters {
        let current = code(character);
        if let Some(digit) = current
            && current != previous
        {
            key.push(digit);
        }
        if !matches!(character, 'h' | 'w') {
            previous = current;
        }
    }
    Some(key)
}

/// Optimal string alignment distance, or `None` when above `limit`.
fn edit_distance(left: &str, right: &str, limit: usize) -> Option<usize> {
    let left = left.chars().collect::<Vec<_>>();
    let right = right.chars().collect::<Vec<_>>();
    if left.len().abs_diff(right.len()) > limit {
        return None;
    }
    let width = right.len() + 1;
    let mut rows = vec![vec![0; width]; left.len() + 1];
    for (index, row) in rows.iter_mut().enumerate() {
        row[0] = index;
    }
    for (index, cell) in rows[0].iter_mut().enumerate() {
        *cell = index;
    }
    for i in 1..=left.len() {
        for j in 1..=right.len() {
            let cost = usize::from(left[i - 1] != right[j - 1]);
            let mut value = (rows[i - 1][j] + 1)
                .min(rows[i][j - 1] + 1)
                .min(rows[i - 1][j - 1] + cost);
            if i > 1 && j > 1 && left[i - 1] == right[j - 2] && left[i - 2] == right[j - 1] {
                value = value.min(rows[i - 2][j - 2] + 1);
            }
            rows[i][j] = value;
        }
    }
    let distance = rows[left.len()][right.len()];
    (distance <= limit).then_some(distance)
}

#[derive(Debug, Default)]
struct ParsedQuery {
    terms: Vec<String>,
    phrases: Vec<Vec<String>>,
}

impl ParsedQuery {
    /// Unquoted words are ranked terms; `"quoted words"` are required exact
    /// phrases (stem-insensitive, never fuzzy).
    fn parse(query: &str) -> Self {
        let mut parsed = Self::default();
        let mut words = Vec::new();
        for (index, part) in query.split('"').enumerate() {
            let stems = tokenize(part)
                .into_iter()
                .map(|token| token.stem)
                .collect::<Vec<_>>();
            if index % 2 == 1 {
                if !stems.is_empty() {
                    parsed.phrases.push(stems);
                }
            } else {
                words.extend(stems);
            }
        }
        let content = words
            .iter()
            .filter(|word| !STOPWORDS.contains(&word.as_str()))
            .cloned()
            .collect::<Vec<_>>();
        parsed.terms = if content.is_empty() && parsed.phrases.is_empty() {
            words
        } else {
            content
        };
        let mut seen = HashSet::new();
        parsed.terms.retain(|term| seen.insert(term.clone()));
        parsed
    }

    fn is_empty(&self) -> bool {
        self.terms.is_empty() && self.phrases.is_empty()
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum MatchKind {
    Exact,
    Prefix,
    /// A spelling variant this many edits away.
    Edit(usize),
    Sound,
    /// A vocabulary term's "sounds like" spelling, or the term as two words.
    Alias,
    /// A word that sounds like a vocabulary term ([`sounds_alike`]).
    Phonetic,
}

impl MatchKind {
    fn weight(self) -> f32 {
        match self {
            Self::Exact => 1.0,
            Self::Prefix | Self::Alias => 0.5,
            Self::Edit(_) => 0.35,
            Self::Phonetic => 0.3,
            Self::Sound => 0.2,
        }
    }
}

/// Spelling fallbacks (edit distance and Soundex) apply only to a term found
/// exactly in fewer passages than this: with more, the transcripts already
/// spell the word that way and its near neighbours are other words.
const RARE_EXACT_PASSAGES: u32 = 3;
/// A spelling fallback is skipped when it is a common word: in more than this
/// share of the passages searched, and at least `COMMON_MIN_PASSAGES`.
const COMMON_SHARE: f32 = 0.005;
const COMMON_MIN_PASSAGES: f32 = 5.0;

/// Whether an expansion found by [`expand`] is used. Prefixes are kept like
/// stems. Spelling fallbacks need a term whose exact hits are rare and a
/// candidate that is not a common word, except that a term with no exact hit
/// at all still reaches a common word one edit away (a plain typo). A
/// vocabulary alias the person wrote is always used; a phonetic one only when
/// it is not a common word, however often the term itself appears.
fn admits(kind: MatchKind, exact_passages: u32, passages: u32, common: f32) -> bool {
    match kind {
        MatchKind::Exact | MatchKind::Prefix | MatchKind::Alias => true,
        MatchKind::Phonetic => passages as f32 <= common,
        MatchKind::Edit(_) | MatchKind::Sound => {
            exact_passages < RARE_EXACT_PASSAGES
                && (passages as f32 <= common
                    || (kind == MatchKind::Edit(1) && exact_passages == 0))
        }
    }
}

fn expand<'a>(
    term: &str,
    vocabulary: impl Iterator<Item = &'a String>,
    fuzzy: bool,
) -> Vec<(String, MatchKind)> {
    let term_sound = soundex(term);
    let length = term.chars().count();
    let mut expansions = Vec::new();
    for candidate in vocabulary {
        let kind = if candidate == term {
            Some(MatchKind::Exact)
        } else if !fuzzy {
            None
        } else {
            let candidate_length = candidate.chars().count();
            if (length >= 4 && candidate.starts_with(term) && candidate_length <= length + 5)
                || (candidate_length >= 5
                    && term.starts_with(candidate.as_str())
                    && length - candidate_length <= 3)
            {
                Some(MatchKind::Prefix)
            } else if let Some(distance) = (length >= 4)
                .then(|| edit_distance(term, candidate, if length >= 8 { 2 } else { 1 }))
                .flatten()
            {
                Some(MatchKind::Edit(distance))
            } else if (3..=5).contains(&length)
                && (3..=6).contains(&candidate_length)
                && length.abs_diff(candidate_length) <= 2
                && term_sound.is_some()
                && soundex(candidate) == term_sound
            {
                Some(MatchKind::Sound)
            } else {
                None
            }
        };
        if let Some(kind) = kind {
            expansions.push((candidate.clone(), kind));
        }
    }
    expansions.sort_unstable_by(|left, right| left.0.cmp(&right.0));
    expansions
}

/// Transcript stems, one word or an adjacent phrase, that stand for a
/// vocabulary term.
struct Alias {
    stems: Vec<String>,
    kind: MatchKind,
}

/// The aliases a query `term` gets when it names a one-word vocabulary term:
/// the term's "sounds like" spellings, the term split into two adjacent words
/// found in `corpus` (`open code` for OpenCode), and words in `corpus` that
/// sound like it ([`sounds_alike`]) and pass [`admits`]. Multi-word terms get
/// none; their words are searched like any other.
fn vocabulary_aliases(
    term: &str,
    vocabulary: &[VocabularyEntry],
    corpus: &HashMap<&String, u32>,
    common: f32,
) -> Vec<Alias> {
    let mut aliases: Vec<Alias> = Vec::new();
    let mut add = |stems: Vec<String>, kind: MatchKind| {
        if stems.is_empty() || stems == [term] {
            return;
        }
        match aliases.iter_mut().find(|alias| alias.stems == stems) {
            Some(alias) if alias.kind.weight() < kind.weight() => alias.kind = kind,
            Some(_) => {}
            None => aliases.push(Alias { stems, kind }),
        }
    };
    for entry in vocabulary {
        let tokens = tokenize(&entry.term);
        let [token] = tokens.as_slice() else {
            continue;
        };
        if token.stem != term {
            continue;
        }
        for spelling in &entry.sounds_like {
            add(
                tokenize(spelling)
                    .into_iter()
                    .map(|token| token.stem)
                    .collect(),
                MatchKind::Alias,
            );
        }
        let word = fold(&entry.term[token.start..token.end])
            .chars()
            .filter(|character| character.is_alphanumeric())
            .collect::<String>();
        let boundaries = word
            .char_indices()
            .map(|(index, _)| index)
            .collect::<Vec<_>>();
        for &split in boundaries.iter().skip(3) {
            if word[split..].chars().count() < 3 {
                break;
            }
            let (left, right) = (stem(&word[..split]), stem(&word[split..]));
            if corpus.contains_key(&left) && corpus.contains_key(&right) {
                add(vec![left, right], MatchKind::Alias);
            }
        }
        for (candidate, passages) in corpus {
            if sounds_alike(term, candidate) && admits(MatchKind::Phonetic, 0, *passages, common) {
                add(vec![(*candidate).clone()], MatchKind::Phonetic);
            }
        }
    }
    aliases.sort_unstable_by(|left, right| left.stems.cmp(&right.stems));
    aliases
}

/// Consonant sounds a vocabulary term needs before words that merely sound
/// like it count as hits. Names with fewer (Rune, Dax) match too many words
/// this way and rely on "sounds like" spellings.
const SOUND_ALIKE_MIN_CONSONANTS: usize = 2;

/// Whether the corpus stem `candidate` is a likely mis-transcription of the
/// vocabulary stem `term` (`capuchin` for `cappuccino`): the same uncapped
/// Soundex key with at least [`SOUND_ALIKE_MIN_CONSONANTS`] consonant sounds,
/// at most half the letters changed, and not a stopword.
fn sounds_alike(term: &str, candidate: &str) -> bool {
    let length = term.chars().count().max(candidate.chars().count());
    candidate != term
        && candidate.chars().count() >= 4
        && !STOPWORDS.contains(&candidate)
        // The key is the first letter, then one digit per consonant sound.
        && sound_key(term).is_some_and(|key| {
            key.len() > SOUND_ALIKE_MIN_CONSONANTS && sound_key(candidate) == Some(key)
        })
        && edit_distance(term, candidate, length / 2).is_some()
}

struct Scored {
    passage: usize,
    score: f32,
    /// Every query term matched an exact stem.
    exact: bool,
    matched: Vec<usize>,
}

/// Best first: a passage matching every term exactly outranks one that needs
/// a fuzzy match, whatever their scores; then by score.
fn relevance(left: &Scored, right: &Scored) -> std::cmp::Ordering {
    right
        .exact
        .cmp(&left.exact)
        .then_with(|| right.score.total_cmp(&left.score))
}

/// Which of two matches in a passage stands for a query term: the exact stem
/// whenever present, then the higher score, the more trusted kind, and the
/// alphabetically first stem, so equal matches resolve the same way every run.
fn stands_for_term(
    (score, stem, kind): (f32, &str, MatchKind),
    (other_score, other_stem, other_kind): (f32, &str, MatchKind),
) -> std::cmp::Ordering {
    (kind == MatchKind::Exact)
        .cmp(&(other_kind == MatchKind::Exact))
        .then(score.total_cmp(&other_score))
        .then(kind.weight().total_cmp(&other_kind.weight()))
        .then(other_stem.cmp(stem))
}

/// BM25 over `passages` as one corpus, with stemmed, optionally fuzzy terms.
/// `owners[i]` is passage `i`'s document: alternative texts of one document
/// (contiguous, such as a raw and a corrected transcript) count once in
/// document frequencies. Fuzzy search adds `vocabulary` aliases, which never
/// count as exact. Unsorted; passages that match nothing are omitted.
fn score(
    passages: &[&Passage],
    owners: &[usize],
    query: &ParsedQuery,
    fuzzy: bool,
    vocabulary: &[VocabularyEntry],
) -> Vec<Scored> {
    debug_assert_eq!(passages.len(), owners.len());
    // Per stem: documents containing it, and the last document counted.
    let mut counted: HashMap<&String, (u32, usize)> = HashMap::new();
    let mut total_length = 0_usize;
    let mut documents = 0_u32;
    for (index, (passage, owner)) in passages.iter().zip(owners).enumerate() {
        total_length += passage.tokens.len();
        if index == 0 || owners[index - 1] != *owner {
            documents += 1;
        }
        for stem in passage.frequencies.keys() {
            let (count, last) = counted.entry(stem).or_insert((0, usize::MAX));
            if *last != *owner {
                *count += 1;
                *last = *owner;
            }
        }
    }
    if passages.is_empty() {
        return Vec::new();
    }
    let document_frequency = counted
        .into_iter()
        .map(|(stem, (count, _))| (stem, count))
        .collect::<HashMap<_, _>>();
    let average_length = total_length as f32 / passages.len() as f32;
    let idf = |stem: &str| {
        let frequency = document_frequency
            .get(&stem.to_string())
            .copied()
            .unwrap_or(0) as f32;
        (1.0 + (documents as f32 - frequency + 0.5) / (frequency + 0.5)).ln()
    };
    let passages_with = |stem: &String| document_frequency.get(stem).copied().unwrap_or(0);
    let common = (documents as f32 * COMMON_SHARE).max(COMMON_MIN_PASSAGES);
    let expansions = query
        .terms
        .iter()
        .map(|term| {
            let exact_passages = passages_with(term);
            let mut stems = expand(term, document_frequency.keys().copied(), fuzzy)
                .into_iter()
                .filter(|(stem, kind)| admits(*kind, exact_passages, passages_with(stem), common))
                .collect::<Vec<_>>();
            let mut phrases = Vec::new();
            if fuzzy {
                for alias in vocabulary_aliases(term, vocabulary, &document_frequency, common) {
                    let [stem] = alias.stems.as_slice() else {
                        phrases.push(alias);
                        continue;
                    };
                    stems.retain(|(other, kind)| {
                        other != stem || kind.weight() >= alias.kind.weight()
                    });
                    if !stems.iter().any(|(other, _)| other == stem) {
                        stems.push((stem.clone(), alias.kind));
                    }
                }
            }
            let stems = stems
                .into_iter()
                .map(|(stem, kind)| {
                    let weight = kind.weight() * idf(&stem);
                    (stem, kind, weight)
                })
                .collect::<Vec<_>>();
            let phrases = phrases
                .into_iter()
                .map(|alias| {
                    let weight =
                        alias.kind.weight() * alias.stems.iter().map(|stem| idf(stem)).sum::<f32>();
                    let label = alias.stems.join(" ");
                    (alias, label, weight)
                })
                .collect::<Vec<_>>();
            (stems, phrases)
        })
        .collect::<Vec<_>>();
    let mut hits = Vec::new();
    for (index, passage) in passages.iter().enumerate() {
        let length_norm =
            1.0 - BM25_B + BM25_B * passage.tokens.len() as f32 / average_length.max(1.0);
        let saturate = |frequency: u32| {
            let frequency = frequency as f32;
            frequency * (BM25_K1 + 1.0) / (frequency + BM25_K1 * length_norm)
        };
        let mut matched_stems: HashSet<&str> = HashSet::new();
        let mut matched_positions = Vec::new();
        let mut phrase_score = 0.0;
        let mut missing_phrase = false;
        for phrase in &query.phrases {
            let starts = phrase_starts(passage, phrase);
            if starts.is_empty() {
                missing_phrase = true;
                break;
            }
            let phrase_idf = phrase.iter().map(|stem| idf(stem)).sum::<f32>();
            phrase_score += 1.5 * phrase_idf * saturate(starts.len() as u32);
            for start in starts {
                matched_positions.extend(start..start + phrase.len());
            }
        }
        if missing_phrase {
            continue;
        }
        let mut term_score = 0.0;
        let mut matched_weight = 0.0;
        let mut exact_terms = Vec::with_capacity(query.terms.len());
        for (candidates, phrases) in &expansions {
            let mut best: Option<(f32, &str, MatchKind)> = None;
            for (stem, kind, weight) in candidates {
                if let Some(frequency) = passage.frequencies.get(stem) {
                    matched_stems.insert(stem);
                    let candidate = (weight * saturate(*frequency), stem.as_str(), *kind);
                    if best.is_none_or(|best| stands_for_term(candidate, best).is_gt()) {
                        best = Some(candidate);
                    }
                }
            }
            for (alias, label, weight) in phrases {
                let starts = phrase_starts(passage, &alias.stems);
                if starts.is_empty() {
                    continue;
                }
                for start in &starts {
                    matched_positions.extend(*start..*start + alias.stems.len());
                }
                let candidate = (
                    weight * saturate(starts.len() as u32),
                    label.as_str(),
                    alias.kind,
                );
                if best.is_none_or(|best| stands_for_term(candidate, best).is_gt()) {
                    best = Some(candidate);
                }
            }
            exact_terms.push(matches!(best, Some((_, _, MatchKind::Exact))));
            if let Some((score, _, kind)) = best {
                term_score += score;
                matched_weight += kind.weight();
            }
        }
        if term_score == 0.0 && phrase_score == 0.0 {
            continue;
        }
        // Fuzzy matches cover a term only as far as they are trusted.
        let coverage = if query.terms.is_empty() {
            1.0
        } else {
            0.5 + 0.5 * matched_weight / query.terms.len() as f32
        };
        let mut adjacency = 0.0;
        for pair in 0..query.terms.len().saturating_sub(1) {
            if !(exact_terms[pair] && exact_terms[pair + 1]) {
                continue;
            }
            let (first, second) = (&query.terms[pair], &query.terms[pair + 1]);
            if passage
                .tokens
                .windows(2)
                .any(|window| window[0].stem == *first && window[1].stem == *second)
            {
                adjacency += 0.5 * (idf(first) + idf(second));
            }
        }
        for (position, token) in passage.tokens.iter().enumerate() {
            if matched_stems.contains(token.stem.as_str()) {
                matched_positions.push(position);
            }
        }
        matched_positions.sort_unstable();
        matched_positions.dedup();
        hits.push(Scored {
            passage: index,
            score: term_score * coverage + phrase_score + adjacency,
            exact: exact_terms.iter().all(|exact| *exact),
            matched: matched_positions,
        });
    }
    hits
}

/// One ranked document from [`search_texts`], through its best text.
#[derive(Debug)]
pub struct TextHit {
    /// The document's index.
    pub index: usize,
    pub score: f32,
    /// A window of the best text around the matches, which are wrapped in `**`.
    pub snippet: String,
}

/// Rank documents of plain text with stemmed, fuzzy BM25
/// and quoted-phrase rules. A document's texts are alternatives, such as a raw
/// and a corrected transcript: they count as one document for term statistics,
/// and the best of them is its hit. Best first; ties keep input order.
pub fn search_texts(
    documents: &[Vec<&str>],
    query: &str,
    vocabulary: &[VocabularyEntry],
) -> Result<Vec<TextHit>> {
    let parsed = ParsedQuery::parse(query);
    if parsed.is_empty() {
        return Err(eyre!("The search query has no words."));
    }
    let mut owners = Vec::new();
    let mut passages = Vec::new();
    for (document, texts) in documents.iter().enumerate() {
        for text in texts {
            owners.push(document);
            passages.push(Passage::new((*text).to_owned()));
        }
    }
    let texts = passages.iter().collect::<Vec<_>>();
    let mut scored = score(&texts, &owners, &parsed, true, vocabulary);
    scored.sort_by(|left, right| relevance(left, right).then(left.passage.cmp(&right.passage)));
    let mut seen = HashSet::new();
    Ok(scored
        .into_iter()
        .filter(|scored| seen.insert(owners[scored.passage]))
        .map(|scored| TextHit {
            index: owners[scored.passage],
            score: scored.score,
            snippet: snippet(&passages[scored.passage], &scored.matched),
        })
        .collect())
}

fn phrase_starts(passage: &Passage, phrase: &[String]) -> Vec<usize> {
    if phrase.is_empty() || passage.tokens.len() < phrase.len() {
        return Vec::new();
    }
    (0..=passage.tokens.len() - phrase.len())
        .filter(|start| {
            phrase
                .iter()
                .enumerate()
                .all(|(offset, stem)| passage.tokens[start + offset].stem == *stem)
        })
        .collect()
}

fn snippet(passage: &Passage, matched: &[usize]) -> String {
    let tokens = &passage.tokens;
    if tokens.is_empty() {
        return passage.text.clone();
    }
    let window = SNIPPET_TOKENS.min(tokens.len());
    let best_start = (0..=tokens.len() - window)
        .max_by_key(|start| {
            let count = matched
                .iter()
                .filter(|&&position| (*start..*start + window).contains(&position))
                .count();
            // Prefer windows that lead into the first match a little.
            (
                count,
                std::cmp::Reverse(
                    matched
                        .first()
                        .map_or(0, |first| first.saturating_sub(4).abs_diff(*start)),
                ),
            )
        })
        .unwrap_or(0);
    let end = best_start + window;
    let text_start = if best_start == 0 {
        0
    } else {
        tokens[best_start].start
    };
    let text_end = if end == tokens.len() {
        passage.text.len()
    } else {
        tokens[end - 1].end
    };
    let mut output = String::new();
    if best_start > 0 {
        output.push('…');
    }
    let mut cursor = text_start;
    for (position, token) in tokens.iter().enumerate().take(end).skip(best_start) {
        if !matched.contains(&position) {
            continue;
        }
        output.push_str(&passage.text[cursor..token.start]);
        output.push_str("**");
        output.push_str(&passage.text[token.start..token.end]);
        output.push_str("**");
        cursor = token.end;
    }
    output.push_str(&passage.text[cursor..text_end]);
    if end < tokens.len() {
        output.push('…');
    }
    output.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests;
