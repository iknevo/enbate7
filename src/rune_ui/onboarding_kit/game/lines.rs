//! The practice game's messages: themes of three from one corner of the
//! player's life, each going a little further than the one before, and all
//! clear enough to answer at a glance. A run plays the themes in a random order; the story plays
//! them as written, so its scripted answers land where they always do.

use super::super::cards::{AMR, App, Notice, ZIAD};
use super::super::fixture::Take;

/// One message, and the story's answer to it.
#[derive(Clone, Copy)]
pub(super) struct Line {
    pub(super) notice: Notice,
    pub(super) demo: &'static Take,
    /// How hard the answer's words fly (`Flight` intensity).
    pub(super) heat: f32,
}

/// Three messages, from everyday to a little silly.
pub(super) type Theme = [Line; 3];

const fn messages(key: &'static str, from: &'static str, body: &'static str) -> Notice {
    Notice {
        key,
        app: App::Messages,
        from,
        place: None,
        body,
        field: "iMessage",
    }
}

const fn slack(
    key: &'static str,
    from: &'static str,
    place: &'static str,
    body: &'static str,
) -> Notice {
    Notice {
        key,
        app: App::Slack,
        from,
        place: Some(place),
        body,
        field: "Reply in thread",
    }
}

const fn line(notice: Notice, demo: &'static Take, heat: f32) -> Line {
    Line { notice, demo, heat }
}

pub(super) const THEMES: [Theme; 9] = [
    // The neighbor.
    [
        line(
            messages(
                "milk",
                "Hany · Neighbor",
                "Are you near the store? Can you get me milk?",
            ),
            &Take {
                updates: &[
                    (0.25, "Sure,"),
                    (0.45, "Sure, oat"),
                    (0.62, "Sure, oat or"),
                    (0.85, "Sure, oat or normal?"),
                    (1.05, "Sure, oat or normal? Back"),
                    (1.2, "Sure, oat or normal? Back in"),
                    (1.42, "Sure, oat or normal? Back in ten."),
                ],
                release: 1.6,
            },
            0.5,
        ),
        line(
            messages(
                "eggs",
                "Hany · Neighbor",
                "And some eggs and bread too, please.",
            ),
            &Take {
                updates: &[(0.3, "Anything"), (0.55, "Anything else?")],
                release: 0.8,
            },
            0.65,
        ),
        line(
            messages(
                "cat",
                "Hany · Neighbor",
                "One more thing: your cat is in my kitchen.",
            ),
            &Take {
                updates: &[
                    (0.3, "Sorry,"),
                    (0.5, "Sorry, coming"),
                    (0.8, "Sorry, coming to get her."),
                ],
                release: 1.05,
            },
            0.92,
        ),
    ],
    // The meeting that grows.
    [
        line(
            slack(
                "meeting",
                "Yasmin",
                "#general",
                "Can we talk for 5 minutes before the meeting?",
            ),
            &Take {
                updates: &[(0.3, "Sure,"), (0.65, "Sure, five minutes.")],
                release: 0.9,
            },
            0.5,
        ),
        line(
            slack(
                "hour",
                "Yasmin",
                "#general",
                "Actually, I need an hour. Is that okay?",
            ),
            &Take {
                updates: &[(0.3, "I'll bring"), (0.6, "I'll bring the coffee.")],
                release: 0.85,
            },
            0.65,
        ),
        line(
            slack(
                "friday",
                "Yasmin",
                "#general",
                "Everyone is busy, so it's on Friday. Our day off.",
            ),
            &Take {
                updates: &[
                    (0.3, "Can we"),
                    (0.55, "Can we do"),
                    (0.8, "Can we do Sunday instead?"),
                ],
                release: 1.0,
            },
            0.9,
        ),
    ],
    // The family group chat.
    [
        line(
            Notice {
                place: Some("Family chat"),
                ..messages("box", "Mama", "Who took my box with the blue lid?")
            },
            &Take {
                updates: &[(0.3, "Not me.")],
                release: 0.6,
            },
            0.6,
        ),
        line(
            Notice {
                place: Some("Family chat"),
                ..messages("search", "Mama", "I looked everywhere. Who has it?")
            },
            &Take {
                updates: &[(0.3, "Ask"), (0.5, "Ask Baba.")],
                release: 0.75,
            },
            0.7,
        ),
        line(
            Notice {
                place: Some("Family chat"),
                ..messages("dinner", "Mama", "No dinner until my box comes home.")
            },
            &Take {
                updates: &[
                    (0.3, "The box"),
                    (0.55, "The box is coming"),
                    (0.8, "The box is coming home."),
                ],
                release: 1.0,
            },
            0.92,
        ),
    ],
    // The landlord.
    [
        line(
            messages(
                "tap",
                "Hassan · Landlord",
                "I'm coming on Tuesday to fix the kitchen tap.",
            ),
            &Take {
                updates: &[(0.3, "Tuesday"), (0.55, "Tuesday works.")],
                release: 0.8,
            },
            0.5,
        ),
        line(
            messages(
                "cousin",
                "Hassan · Landlord",
                "My cousin will fix it. He watched a video.",
            ),
            &Take {
                updates: &[(0.3, "A video?")],
                release: 0.6,
            },
            0.8,
        ),
        line(
            messages(
                "bucket",
                "Hassan · Landlord",
                "Small problem. Do you have a bucket?",
            ),
            &Take {
                updates: &[(0.3, "I have"), (0.55, "I have two buckets.")],
                release: 0.85,
            },
            0.9,
        ),
    ],
    // The coffee that becomes a party.
    [
        line(
            messages(
                "coffee",
                "Laila",
                "Hey! Are we still on for coffee on Saturday?",
            ),
            &Take {
                updates: &[(0.3, "Can't"), (0.5, "Can't wait.")],
                release: 0.75,
            },
            0.5,
        ),
        line(
            messages("friends", "Laila", "I invited two friends. Is that okay?"),
            &Take {
                updates: &[(0.3, "Of course,"), (0.6, "Of course, bring them.")],
                release: 0.85,
            },
            0.65,
        ),
        line(
            messages(
                "twenty",
                "Laila",
                "They told everyone. There are twenty of us now.",
            ),
            &Take {
                updates: &[
                    (0.3, "We need"),
                    (0.55, "We need a"),
                    (0.8, "We need a bigger table."),
                ],
                release: 1.0,
            },
            0.92,
        ),
    ],
    // The group project.
    [
        line(
            slack(
                "slides",
                "Mahmoud",
                "#group-4",
                "Did anyone start the slides?",
            ),
            &Take {
                updates: &[(0.3, "Not yet.")],
                release: 0.6,
            },
            0.55,
        ),
        line(
            slack(
                "one-slide",
                "Mahmoud",
                "#group-4",
                "I started. I made one slide. It says hello.",
            ),
            &Take {
                updates: &[(0.3, "Good"), (0.5, "Good start.")],
                release: 0.75,
            },
            0.7,
        ),
        line(
            slack(
                "traffic",
                "Mahmoud",
                "#group-4",
                "We present in 10 and I'm stuck in traffic.",
            ),
            &Take {
                updates: &[
                    (0.3, "I'll"),
                    (0.5, "I'll start,"),
                    (0.75, "I'll start, drive safely."),
                ],
                release: 0.95,
            },
            0.92,
        ),
    ],
    // The cat sitter.
    [
        line(
            messages(
                "fed",
                "Farida · Cat sitter",
                "I fed the cat. She keeps staring at me.",
            ),
            &Take {
                updates: &[(0.3, "She likes you.")],
                release: 0.6,
            },
            0.6,
        ),
        line(
            messages(
                "sofa",
                "Farida · Cat sitter",
                "She took the sofa. I'm sitting on the floor.",
            ),
            &Take {
                updates: &[(0.3, "It's her"), (0.5, "It's her sofa.")],
                release: 0.75,
            },
            0.7,
        ),
        line(
            messages(
                "key",
                "Farida · Cat sitter",
                "She locked me out. Where is the spare key?",
            ),
            &Take {
                updates: &[(0.3, "Under"), (0.5, "Under the plant.")],
                release: 0.7,
            },
            0.95,
        ),
    ],
    // Baba's tech support.
    [
        line(
            messages("bigger", "Baba", "How do I make the text bigger?"),
            &Take {
                updates: &[(0.3, "Command"), (0.5, "Command plus.")],
                release: 0.75,
            },
            0.5,
        ),
        line(
            messages(
                "huge",
                "Baba",
                "Now it's too big. I see one word at a time.",
            ),
            &Take {
                updates: &[(0.3, "Command"), (0.5, "Command minus.")],
                release: 0.75,
            },
            0.65,
        ),
        line(
            messages(
                "aunt",
                "Baba",
                "I pressed something. Now I'm calling your aunt.",
            ),
            &Take {
                updates: &[
                    (0.3, "Say"),
                    (0.5, "Say hello"),
                    (0.75, "Say hello from me."),
                ],
                release: 0.95,
            },
            0.92,
        ),
    ],
    // The team.
    [
        line(
            ZIAD,
            &Take {
                updates: &[
                    (0.3, "On"),
                    (0.45, "On it,"),
                    (0.75, "On it, five minutes."),
                ],
                release: 1.0,
            },
            0.6,
        ),
        line(
            AMR,
            &Take {
                updates: &[
                    (0.3, "Send me"),
                    (0.55, "Send me the"),
                    (0.85, "Send me the right one."),
                ],
                release: 1.05,
            },
            0.75,
        ),
        line(
            slack(
                "lunch",
                "Mostafa",
                "#general",
                "Fixed! The client is happy. Lunch is on me.",
            ),
            &Take {
                updates: &[(0.3, "Koshary,"), (0.5, "Koshary, please.")],
                release: 0.75,
            },
            0.92,
        ),
    ],
];

/// The order a run plays the themes in, its `cycle`th time through them:
/// seed 0 plays them as written, any other seed shuffles each cycle.
pub(super) fn order(seed: u64, cycle: usize) -> [usize; THEMES.len()] {
    let mut order: [usize; THEMES.len()] = std::array::from_fn(|i| i);
    if seed == 0 {
        return order;
    }
    let mut state = seed ^ (cycle as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    for i in (1..order.len()).rev() {
        // splitmix64
        state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^= z >> 31;
        order.swap(i, (z % (i as u64 + 1)) as usize);
    }
    order
}

/// The `n`th message a run with `seed` shows, counting messages only.
pub(super) fn nth(seed: u64, n: usize) -> Line {
    let per_cycle = THEMES.len() * 3;
    let order = order(seed, n / per_cycle);
    let within = n % per_cycle;
    THEMES[order[within / 3]][within % 3]
}

/// A seed for a real run: different every time, never the story's 0.
pub(super) fn fresh_seed() -> u64 {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(1, |d| d.as_nanos() as u64);
    nanos | 1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_message_fits_one_line_of_the_card() {
        let k = crate::rune_ui::theme::kit(true);
        let width = super::super::super::cards::CARD_W - 2.0 * 14.0 - 32.0 - 10.0;
        let (_, one) = rune::text::measure("M", &[], k.ty.ui, Some(width));
        let mut keys = std::collections::HashSet::new();
        for line in THEMES.iter().flatten() {
            let n = line.notice;
            let (_, h) = rune::text::measure(n.body, &[], k.ty.ui, Some(width));
            assert_eq!(h, one, "{:?} wraps", n.body);
            assert!(keys.insert(n.key), "{} twice", n.key);
            assert!(!line.demo.text().is_empty());
        }
    }

    #[test]
    fn a_run_plays_every_theme_in_threes_before_any_again() {
        for seed in [0, 1, 7, 12345] {
            let first: Vec<&str> = (0..THEMES.len() * 3)
                .map(|n| nth(seed, n).notice.key)
                .collect();
            let unique: std::collections::HashSet<_> = first.iter().collect();
            assert_eq!(unique.len(), first.len());
            for (theme, three) in first.chunks(3).enumerate() {
                let written = THEMES.iter().find(|t| t[0].notice.key == three[0]);
                let written = written.unwrap_or_else(|| panic!("theme {theme} starts mid-way"));
                let keys: Vec<&str> = written.iter().map(|l| l.notice.key).collect();
                assert_eq!(keys, three);
            }
        }
        assert_eq!(nth(0, 0).notice.key, "milk");
        assert_ne!(order(3, 0), order(3, 1), "each cycle shuffles again");
    }
}
