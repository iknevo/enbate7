//! Egyptian number words as digits, before a small model reads them. Gemma
//! mistook a third of the made-up spoken numbers it was given in words
//! ("تمنتاشر", "ربعمية وعشرين") and none in digits.
//!
//! Only what can't be anything else is changed: 11 and up, and compounds. One
//! to ten stay words, and so do "مية" (also water), "ألف" (also "ألف شكر"),
//! "ميتين" (also dead) and anything with "ال", such as الاتنين (Monday).

/// `text` with its number words from 11 up written in digits.
pub(super) fn in_digits(text: &str) -> String {
    let words = words(text);
    let mut out = String::with_capacity(text.len());
    let mut copied = 0;
    let mut at = 0;
    while at < words.len() {
        let after_the_hour = at > 0 && words[at - 1].plain == "الساعه";
        match number(&words[at..]) {
            // "الساعة خمسة وعشرين" is twenty past five, not 25.
            Some(found) if after_the_hour && found.value < 100 && found.words > 1 => {
                at += found.words;
            }
            Some(found) => {
                let first = &words[at];
                let last = &words[at + found.words - 1];
                out.push_str(&text[copied..first.start]);
                out.push_str(found.prefix);
                // A digit doesn't join the letter before it.
                if found.prefix.ends_with(['ب', 'ل', 'ف']) {
                    out.push_str("ـ ");
                }
                out.push_str(&found.value.to_string());
                copied = last.end;
                at += found.words;
            }
            None => at += 1,
        }
    }
    out.push_str(&text[copied..]);
    out
}

struct Word<'a> {
    /// The word's bytes in the text, without the punctuation after it.
    start: usize,
    end: usize,
    text: &'a str,
    /// It as spelled for the tables: one form of each letter.
    plain: String,
    /// Punctuation follows, so the number ends here.
    ends: bool,
}

fn words(text: &str) -> Vec<Word<'_>> {
    let mut words = Vec::new();
    let mut rest = 0;
    for chunk in text.split_whitespace() {
        let start = rest + text[rest..].find(chunk).unwrap_or(0);
        rest = start + chunk.len();
        let said = chunk.trim_end_matches(|c: char| !c.is_alphanumeric());
        if said.is_empty() {
            // Punctuation of its own ends the number before it.
            if let Some(Word { ends, .. }) = words.last_mut() {
                *ends = true;
            }
            continue;
        }
        words.push(Word {
            start,
            end: start + said.len(),
            text: said,
            plain: plain(said),
            ends: said.len() < chunk.len(),
        });
    }
    words
}

/// People and speech models spell the same word with either hamza, ة or ه,
/// and with ط or ت in the teens.
fn plain(word: &str) -> String {
    word.chars()
        .filter(|c| !matches!(c, 'ـ' | '\u{64B}'..='\u{652}'))
        .map(|c| match c {
            'أ' | 'إ' | 'آ' => 'ا',
            'ة' => 'ه',
            'ى' | 'ئ' => 'ي',
            'ث' => 'ت',
            'ط' => 'ت',
            other => other,
        })
        .collect()
}

struct Found<'a> {
    value: u32,
    words: usize,
    /// What was written against the first word: "و", "ب", "وب".
    prefix: &'a str,
}

fn unit(word: &str) -> Option<u32> {
    Some(match word {
        "واحد" | "وحده" => 1,
        "اتنين" | "اتنان" | "اتنا" | "اتني" => 2,
        "تلاته" | "تلات" | "تلت" => 3,
        "اربعه" | "اربع" => 4,
        "خمسه" | "خمس" => 5,
        "سته" | "ست" => 6,
        "سبعه" | "سبع" => 7,
        "تمانيه" | "تمنيه" | "تماني" | "تمان" | "تمن" => 8,
        "تسعه" | "تسع" => 9,
        _ => return None,
    })
}

fn teen(word: &str) -> Option<u32> {
    Some(match word {
        "حداشر" | "احداشر" | "حداعشر" => 11,
        "اتناشر" | "اتنعشر" | "تناشر" => 12,
        "تلتاشر" | "تلاتاشر" | "تلتتاشر" | "تلاتتاشر" => 13,
        "اربعتاشر" | "ربعتاشر" => 14,
        "خمستاشر" | "خمساشر" => 15,
        "ستاشر" | "ستتاشر" => 16,
        "سبعتاشر" => 17,
        "تمنتاشر" | "تمانتاشر" | "تمناشر" => 18,
        "تسعتاشر" => 19,
        _ => return None,
    })
}

fn tens(word: &str) -> Option<u32> {
    Some(match word {
        "عشرين" | "عشرون" => 20,
        "تلاتين" | "تلاتون" => 30,
        "اربعين" | "اربعون" => 40,
        "خمسين" | "خمسون" => 50,
        "ستين" | "ستون" => 60,
        "سبعين" | "سبعون" => 70,
        "تمانين" | "تمانون" => 80,
        "تسعين" | "تسعون" => 90,
        _ => return None,
    })
}

fn hundreds(word: &str) -> Option<u32> {
    let stem = ["ميه", "مايه", "ماءه", "مييه"]
        .iter()
        .find_map(|end| word.strip_suffix(end));
    if let Some(stem) = stem {
        return match stem {
            "" => Some(100),
            "ربع" => Some(400),
            stem => unit(stem).filter(|n| *n > 2).map(|n| n * 100),
        };
    }
    matches!(word, "ميتين" | "ميتان" | "مايتين").then_some(200)
}

/// "تلاتلاف", said and often written as one word.
fn joined_thousands(word: &str) -> Option<u32> {
    ["تالاف", "تلاف", "لاف"]
        .iter()
        .find_map(|end| match word.strip_suffix(end)? {
            "عشر" => Some(10_000),
            stem => unit(stem).filter(|n| *n > 2).map(|n| n * 1_000),
        })
}

/// What part of a number a run of words was.
#[derive(Clone, Copy, PartialEq)]
enum Kind {
    /// One to ten.
    Small,
    /// A word that can mean something else on its own.
    Doubtful,
    Sure,
}

struct Run {
    value: u32,
    words: usize,
    kind: Kind,
}

/// The word at `at` when it can follow what came before: "و" is written
/// against it, or alone before it, unless `bare` lets it come without one,
/// as in the year "ألفين ستة وعشرين".
fn joined(words: &[Word<'_>], at: usize, bare: bool) -> Option<(String, usize)> {
    if at == 0 || words.get(at - 1)?.ends {
        return None;
    }
    let word = words.get(at)?;
    if word.plain == "و" && !word.ends {
        return Some((words.get(at + 1)?.plain.clone(), 2));
    }
    if let Some(rest) = word.plain.strip_prefix('و')
        && !rest.is_empty()
        && word.plain != "واحد"
    {
        return Some((rest.to_owned(), 1));
    }
    bare.then(|| (word.plain.clone(), 1))
}

/// 1 to 99, starting with `first`, which is `words[at]` without its prefix.
fn below_hundred(words: &[Word<'_>], at: usize, first: &str) -> Option<Run> {
    let one = |value, kind| Run {
        value,
        words: 1,
        kind,
    };
    if let Some(value) = teen(first).or_else(|| tens(first)) {
        return Some(one(value, Kind::Sure));
    }
    if matches!(first, "عشره" | "عشر") {
        return Some(one(10, Kind::Small));
    }
    let value = unit(first)?;
    if !words[at].ends
        && words
            .get(at + 1)
            .is_some_and(|w| matches!(w.plain.as_str(), "عشر" | "عشره"))
    {
        return Some(Run {
            value: value + 10,
            words: 2,
            kind: Kind::Sure,
        });
    }
    if let Some((next, used)) = joined(words, at + 1, false)
        && let Some(tens) = tens(&next)
    {
        return Some(Run {
            value: value + tens,
            words: 1 + used,
            kind: Kind::Sure,
        });
    }
    Some(one(value, Kind::Small))
}

fn below_thousand(words: &[Word<'_>], at: usize, first: &str) -> Option<Run> {
    let Some(value) = hundreds(first) else {
        return below_hundred(words, at, first);
    };
    for bare in [false, true] {
        if let Some((next, used)) = joined(words, at + 1, bare)
            && let Some(rest) = below_hundred(words, at + used, &next)
            // "إزازة مية خمستاشر جنيه": the water costs 15, not 115.
            && (!bare || (value > 100 && rest.kind == Kind::Sure))
        {
            return Some(Run {
                value: value + rest.value,
                words: used + rest.words,
                kind: Kind::Sure,
            });
        }
    }
    Some(Run {
        value,
        words: 1,
        kind: if value <= 200 {
            Kind::Doubtful
        } else {
            Kind::Sure
        },
    })
}

/// The number the words start with, when it is one this changes.
fn number<'a>(words: &[Word<'a>]) -> Option<Found<'a>> {
    let word = words.first()?;
    // The word as it is first: "واحد" and "ربعمية" start with letters that
    // are also prefixes.
    for prefix in ["", "و", "ب", "ل", "ف", "وب", "ول", "وف"] {
        let Some(first) = word.plain.strip_prefix(prefix) else {
            continue;
        };
        if let Some(run) = whole(words, first) {
            return (run.kind == Kind::Sure).then(|| Found {
                value: run.value,
                words: run.words,
                // These letters are never respelled, so the bytes are theirs.
                prefix: word.text.get(..prefix.len()).unwrap_or(prefix),
            });
        }
    }
    None
}

fn whole(words: &[Word<'_>], first: &str) -> Option<Run> {
    let thousands = if let Some(value) = joined_thousands(first) {
        Run {
            value,
            words: 1,
            kind: Kind::Sure,
        }
    } else if first == "الف" {
        Run {
            value: 1_000,
            words: 1,
            kind: Kind::Doubtful,
        }
    } else if first == "الفين" {
        Run {
            value: 2_000,
            words: 1,
            kind: Kind::Sure,
        }
    } else {
        let run = below_thousand(words, 0, first)?;
        let many = !words[run.words - 1].ends
            && words
                .get(run.words)
                .is_some_and(|w| matches!(w.plain.as_str(), "الف" | "الاف" | "تلاف"));
        if !many {
            return Some(run);
        }
        Run {
            value: run.value * 1_000,
            words: run.words + 1,
            kind: Kind::Sure,
        }
    };
    let at = thousands.words;
    for bare in [false, true] {
        if let Some((next, used)) = joined(words, at, bare)
            && let Some(rest) = below_thousand(words, at + used - 1, &next)
            && (!bare || rest.kind == Kind::Sure)
        {
            return Some(Run {
                value: thousands.value + rest.value,
                words: at + used - 1 + rest.words,
                kind: Kind::Sure,
            });
        }
    }
    Some(thousands)
}

#[cfg(test)]
mod tests {
    use super::in_digits;

    #[test]
    fn number_words_from_eleven_up_become_digits() {
        for (said, written) in [
            (
                "خلي الـ padding أربعتاشر في الـ view",
                "خلي الـ padding 14 في الـ view",
            ),
            (
                "حداشر اتناشر تلاتاشر خمسطاشر سطاشر تمنتاشر",
                "11 12 13 15 16 18",
            ),
            ("السعر خمسة وعشرين جنيه", "السعر 25 جنيه"),
            ("السعر خمسة و عشرين جنيه", "السعر 25 جنيه"),
            ("واحد وتلاتين يوم", "31 يوم"),
            ("ميتين وخمسين", "250"),
            ("تلتمية", "300"),
            ("ربعمية وعشرين", "420"),
            ("مية وخمسة", "105"),
            ("تسعمية تسعة وتسعين", "999"),
            ("ألف ومية", "1100"),
            ("ألف وتسعمية خمسة وتسعين", "1995"),
            ("ألف وتسعمية وخمسة وتسعين", "1995"),
            ("سنة ألفين ستة وعشرين", "سنة 2026"),
            ("سنة ألفين وستة وعشرين", "سنة 2026"),
            ("خمسين ألف جنيه", "50000 جنيه"),
            ("مية ألف", "100000"),
            ("تلات آلاف وخمسمية", "3500"),
            ("تلاتلاف", "3000"),
            ("خمستلاف", "5000"),
            ("عشرتلاف", "10000"),
            ("خمسة عشر طالبا", "15 طالبا"),
            ("ثلاثمائة وأربعون", "340"),
            ("بخمستاشر جنيه", "بـ 15 جنيه"),
            ("وبخمسة وعشرين", "وبـ 25"),
            ("قلم وخمستاشر كتاب", "قلم و15 كتاب"),
            ("الساعة حداشر", "الساعة 11"),
            ("خمستاشر، لا لا، ستاشر.", "15، لا لا، 16."),
            ("خمسة وعشرين، وتلاتين", "25، و30"),
        ] {
            assert_eq!(in_digits(said), written);
        }
    }

    /// Words that are also something else, and everything that isn't a number.
    #[test]
    fn words_that_mean_something_else_stay() {
        for said in [
            "نتقابل الساعة خمسة، لا لا، ستة",
            "عايز مية ساقعة",
            "الخلاف بين الاتنين",
            "ألف شكر يا كريم",
            "احنا ميتين من الضحك",
            "يوم الاتنين والخميس",
            "الساعة خمسة وعشرين",
            "الساعة خمسة وعشرة",
            "تلاتة وأربعة وخمسة",
            "عشر دقايق",
            "واحد صاحبي",
            "ست البيت",
            "سبع سنين",
            "ابعت الـ report النهارده 25%",
            "Set the padding to 14.",
            "  \n",
            "",
        ] {
            assert_eq!(in_digits(said), said);
        }
    }

    #[test]
    fn spaces_lines_and_marks_around_a_number_stay() {
        assert_eq!(
            in_digits("[1] خمستاشر\n[2]  ستاشر !\n"),
            "[1] 15\n[2]  16 !\n"
        );
    }
}
