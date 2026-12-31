//! The second step for a dictation whose speaker corrected themselves out
//! loud. Gemma 4 got 56 of 66 made-up dictations right in one step, mostly
//! failing on what was taken back, and 65 with this one.

use serde_json::{Value, json};

const INSTRUCTIONS: &str = r#"The user gives one dictated text in which the speaker may have corrected themselves out loud ("X, no wait, Y" / "X, I mean Y" / "X, no no, Y"). Rewrite it as the speaker finally meant it: delete X and the correction words, put Y in X's place, and keep every other word. If nothing was corrected, for example "I don't want X, I want Y" or "No, I disagree", return the text unchanged. Return only the text."#;

const EXAMPLES: &[(&str, &str)] = &[
    ("We'll start at eight, no no, nine.", "We'll start at nine."),
    (
        "Call Mona, no wait, call Sami and tell him to bring the papers.",
        "Call Sami and tell him to bring the papers.",
    ),
    (
        "I want the background to be white, I mean black, and the text bigger.",
        "I want the background to be black, and the text bigger.",
    ),
    (
        "I don't want dark mode, I want light mode.",
        "I don't want dark mode, I want light mode.",
    ),
    (
        "No no, don't be late, I'll be there.",
        "No no, don't be late, I'll be there.",
    ),
    (
        "Put the file in the first folder, no, the fourth, next to the images.",
        "Put the file in the fourth folder, next to the images.",
    ),
    ("Not on Friday, on Saturday.", "Not on Friday, on Saturday."),
];

/// Whether `said` has any of the words people take something back with. The
/// numbered parts of an annotation are left alone: a second step would have
/// to keep them apart too.
pub(super) fn heard(said: &str) -> bool {
    if said.starts_with("[1]") {
        return false;
    }
    let said = said.to_lowercase().replace(['أ', 'إ'], "ا");
    [
        "لا لا",
        "لا،",
        "، لا",
        "استنى",
        "استني",
        "قصدي",
        "اقصد",
        "no wait",
        "no, wait",
        "no no",
        "no, no",
        "i mean",
    ]
    .iter()
    .any(|mark| said.contains(mark))
}

pub(super) fn messages(text: &str) -> Value {
    let mut messages = vec![json!({ "role": "system", "content": INSTRUCTIONS })];
    for (said, meant) in EXAMPLES {
        messages.push(json!({ "role": "user", "content": said }));
        messages.push(json!({ "role": "assistant", "content": meant }));
    }
    messages.push(json!({ "role": "user", "content": text }));
    messages.into()
}

#[cfg(test)]
mod tests {
    use super::heard;

    #[test]
    fn only_a_spoken_correction_asks_for_the_second_step() {
        for said in [
            "نتقابل الساعة خمسة، لا لا، ستة",
            "كلم منى، لأ استنى، كلم كريم",
            "عايزها بيضا قصدي سودا",
            "Meet at five, no wait, six",
        ] {
            assert!(heard(said), "{said}");
        }
        for said in [
            "مش عايز شاي عايز قهوة",
            "ولا حاجة",
            "[1] الأول لا لا التاني\n[2]\n",
            "",
        ] {
            assert!(!heard(said), "{said}");
        }
    }
}
