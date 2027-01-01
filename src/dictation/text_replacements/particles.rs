//! Arabic writes its particles onto the word they belong to: "كريم" is also
//! "وكريم", "لكريم" and "الكريم". A saved Arabic spelling is found behind them,
//! and the particle is kept.
//!
//! The word itself may have its alefs written with another hamza, vowel marks,
//! or stretching (ـ). It may not swap ي and ى or ة and ه: that would make "على"
//! (on) the name "علي", and a wrong match changes what someone said.

use std::collections::HashMap;
use std::ops::Range;

/// Fewest letters in a spelling found any way but as it was saved.
const MIN_LETTERS: usize = 3;
/// The letters of the longest particles, such as "وبال".
const MAX_PARTICLE: usize = 4;
const STRETCH: char = 'ـ';

/// Spellings to look for, by their first word.
#[derive(Clone, Default)]
pub(crate) struct Particles {
    spellings: HashMap<String, Vec<Spelling>>,
}

#[derive(Clone)]
struct Spelling {
    rule: usize,
    saved: String,
    /// The words after the first, as [`plain`] writes them.
    rest: Vec<String>,
    letters: usize,
}

/// A spelling found in a text.
pub(super) struct Found {
    pub(super) start: usize,
    /// Where the particle ends, which is `start` without one.
    pub(super) word: usize,
    pub(super) end: usize,
    pub(super) rule: usize,
    /// How far this is from the spelling as it was saved.
    pub(super) distance: u8,
}

/// One way to read a word: a particle up to byte `at`, and the word after it.
struct Reading {
    at: usize,
    word: String,
    /// Fewest letters of a spelling this reading is trusted for.
    least: usize,
}

impl Particles {
    /// Looks for each of `spellings`, numbered by its rule. Only Arabic ones
    /// take particles.
    pub(crate) fn new<'a>(spellings: impl IntoIterator<Item = (usize, &'a str)>) -> Self {
        let mut found = Self::default();
        for (rule, saved) in spellings {
            if !saved.chars().all(|c| c == ' ' || is_arabic(c)) {
                continue;
            }
            let mut words = saved.split(' ').map(plain);
            let Some(first) = words.next() else { continue };
            let rest: Vec<_> = words.collect();
            let letters = first.chars().count() + rest.concat().chars().count();
            if letters < MIN_LETTERS || first.is_empty() {
                continue;
            }
            found.spellings.entry(first).or_default().push(Spelling {
                rule,
                saved: saved.to_owned(),
                rest,
                letters,
            });
        }
        found
    }

    /// Every spelling in `text` that isn't there just as it was saved.
    pub(super) fn find(&self, text: &str) -> Vec<Found> {
        let mut found = Vec::new();
        if self.spellings.is_empty() {
            return found;
        }
        let words = words(text);
        for (index, range) in words.iter().enumerate() {
            for reading in readings(&text[range.clone()]) {
                for spelling in self.spellings.get(&reading.word).into_iter().flatten() {
                    if spelling.letters < reading.least {
                        continue;
                    }
                    let Some(end) = phrase_end(text, &words[index..], &spelling.rest) else {
                        continue;
                    };
                    let word = range.start + reading.at;
                    let distance = match (reading.at > 0, text[word..end] == spelling.saved) {
                        (false, true) => continue,
                        (true, true) => 1,
                        (false, false) => 2,
                        (true, false) => 3,
                    };
                    found.push(Found {
                        start: range.start,
                        word,
                        end,
                        rule: spelling.rule,
                        distance,
                    });
                }
            }
        }
        found
    }

    /// `term` in place of `heard`, when all of `heard` is one of the spellings
    /// written another way.
    pub(crate) fn corrected(&self, heard: &str, term: &str) -> Option<String> {
        self.find(heard)
            .into_iter()
            .filter(|found| (found.start, found.end) == (0, heard.len()))
            .min_by_key(|found| found.distance)
            .map(|found| attach(&heard[..found.word], term))
    }
}

/// `term` with `particle` in front: joined to an Arabic word, and written the
/// way people write one before an English word, as in "الـ meeting".
pub(super) fn attach(particle: &str, term: &str) -> String {
    let particle = particle.trim_end_matches(STRETCH);
    if particle.is_empty() {
        return term.to_owned();
    }
    if !term.starts_with(is_arabic) {
        // A و never joins the letter after it, so it has nothing to stretch.
        let stretch = if plain(particle).ends_with('و') {
            ""
        } else {
            "ـ"
        };
        return format!("{particle}{stretch} {term}");
    }
    // ل drops the alef of an article after it, and a word has only one article.
    let (before, article) = if let Some(before) = particle.strip_suffix("ال") {
        (before, true)
    } else if particle.ends_with("لل") {
        (&particle[..particle.len() - 'ل'.len_utf8()], true)
    } else {
        (particle, false)
    };
    let own = term.strip_prefix("ال");
    match own.or(article.then_some(term)) {
        Some(word) if before.ends_with('ل') => format!("{before}ل{word}"),
        Some(word) => format!("{before}ال{word}"),
        None => format!("{before}{term}"),
    }
}

fn is_arabic(character: char) -> bool {
    matches!(character, '\u{0620}'..='\u{065F}' | '\u{0670}'..='\u{06D3}')
}

/// The letters of `word` with where each starts: alefs without their hamza,
/// and no vowel marks or stretching.
fn letters(word: &str) -> impl Iterator<Item = (usize, char)> {
    word.char_indices()
        .filter(|(_, c)| !matches!(c, '\u{064B}'..='\u{0655}' | '\u{0670}' | &STRETCH))
        .map(|(at, c)| match c {
            'أ' | 'إ' | 'آ' | 'ٱ' => (at, 'ا'),
            _ => (at, c),
        })
}

fn plain(word: &str) -> String {
    letters(word).map(|(_, letter)| letter).collect()
}

/// `word` as it is, then with each particle it could start with taken off.
fn readings(word: &str) -> Vec<Reading> {
    if !word.contains(is_arabic) {
        return Vec::new();
    }
    let letters: Vec<_> = letters(word).collect();
    let text = |range: Range<usize>| letters[range].iter().map(|(_, c)| *c).collect::<String>();
    let mut readings = vec![Reading {
        at: 0,
        word: text(0..letters.len()),
        least: MIN_LETTERS,
    }];
    for count in 1..letters.len().min(MAX_PARTICLE + 1) {
        let particle = text(0..count);
        if !is_particle(&particle) {
            continue;
        }
        let word = text(count..letters.len());
        if particle.ends_with("لل") {
            // "للقاهرة" is also ل before a word saved with its article.
            readings.push(Reading {
                at: letters[count - 1].0,
                word: format!("ال{word}"),
                least: MIN_LETTERS + 2,
            });
        }
        readings.push(Reading {
            at: letters[count].0,
            word,
            // Few say ك alone, and it would make "كريم" out of "ريم".
            least: MIN_LETTERS + usize::from(particle.ends_with('ك')),
        });
    }
    readings
}

/// Whether `letters` are particles in an order Arabic attaches them in: "and"
/// or "so", then a preposition, then the article.
fn is_particle(letters: &str) -> bool {
    let after = letters.strip_prefix(['و', 'ف']).unwrap_or(letters);
    matches!(after, "" | "ب" | "ل" | "ك" | "ال" | "بال" | "كال" | "لل")
}

/// Where a phrase ends whose first word is the first of `words`, when `rest`
/// follows it.
fn phrase_end(text: &str, words: &[Range<usize>], rest: &[String]) -> Option<usize> {
    let mut end = words.first()?.end;
    for (word, wanted) in words[1..].iter().zip(rest) {
        if &text[end..word.start] != " " || plain(&text[word.clone()]) != *wanted {
            return None;
        }
        end = word.end;
    }
    (words.len() > rest.len()).then_some(end)
}

/// Where each word is, between the same boundaries a whole phrase matches at.
fn words(text: &str) -> Vec<Range<usize>> {
    let mut words = Vec::new();
    let mut start = None;
    for (at, character) in text.char_indices() {
        match (super::word_character(character), start) {
            (true, None) => start = Some(at),
            (false, Some(from)) => {
                words.push(from..at);
                start = None;
            }
            _ => {}
        }
    }
    words.extend(start.map(|from| from..text.len()));
    words
}
