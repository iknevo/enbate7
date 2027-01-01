//! Rewrites a dictation with Gemma 4 on this computer, so nothing leaves it
//! and no subscription is needed. The model is an optional download. llama.cpp
//! runs it as a separate process, because the speech models already link
//! another version of the same library.

mod corrections;
mod engine;
mod files;
mod numbers;

use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant};

use color_eyre::eyre::{Result, eyre};
use serde_json::json;

pub(crate) use self::engine::{recording_started, want};
pub(crate) use self::files::{MEMORY, Status, available, cancel, delete, download, size, status};
use super::processor::ModelChoice;

/// The provider half of a `provider/model` key.
pub(crate) const PROVIDER: &str = "local";
pub(crate) const KEY: &str = "local/gemma-4-e4b";
pub(crate) const NAME: &str = "Gemma 4";

/// What the picker lists, or nothing where the engine hasn't been tried yet.
pub(crate) fn choices() -> Vec<ModelChoice> {
    if !available() {
        return Vec::new();
    }
    vec![ModelChoice {
        key: KEY.into(),
        name: NAME.into(),
        provider: PROVIDER.into(),
        variants: Vec::new(),
    }]
}

/// Whether a saved `provider/model` key is this one's.
pub(crate) fn is(key: Option<&str>) -> bool {
    key.and_then(|key| key.split_once('/'))
        .is_some_and(|(provider, _)| provider == PROVIDER)
}

/// One rewrite of `prompt`, or why there is none.
pub(crate) fn generate(prompt: &str, deadline: Duration, cancelled: &AtomicBool) -> Result<String> {
    if status() != Status::Ready {
        return Err(eyre!("{NAME} isn't downloaded yet"));
    }
    // Loading has its own time: right after the computer starts it alone can
    // take longer than a dictation may.
    let server = engine::ready_to_write(engine::LOAD, cancelled)?;
    let started = Instant::now();
    let (instructions, dictation) = super::claude_code::split(prompt);
    // Two minutes of speech, 1,300 letters, took 16 seconds on an M2. A slow
    // answer here is still being written, never lost on the way.
    let deadline = deadline + Duration::from_millis(20 * dictation.chars().count() as u64);
    let left = || deadline.saturating_sub(started.elapsed());
    let first = server.ask(
        &json!([
            { "role": "system", "content": instructions },
            { "role": "user", "content": with_digits(dictation) },
        ]),
        room(dictation),
        left(),
        cancelled,
    )?;
    let said = transcript(dictation).map_or(dictation, |(_, said, _)| said);
    if !corrections::heard(said) {
        return Ok(first);
    }
    // One instruction too many for a small model: it translates well, but
    // keeps what the speaker took back unless asked for that alone.
    match server.ask(
        &corrections::messages(&first),
        room(&first),
        left(),
        cancelled,
    ) {
        Ok(settled) => Ok(settled),
        Err(error) if cancelled.load(std::sync::atomic::Ordering::Acquire) => Err(error),
        Err(error) => {
            tracing::warn!(%error, "kept the translation without its corrections step");
            Ok(first)
        }
    }
}

/// The most tokens an answer to `text` may take: a letter is at most about
/// one, and an answer that runs away stops there.
fn room(text: &str) -> usize {
    (text.chars().count() + 100).min(engine::CONTEXT / 2)
}

/// What comes before the spoken words in a prompt, the words, and the rest.
fn transcript(dictation: &str) -> Option<(&str, &str, &str)> {
    const OPEN: &str = "<transcript>\n";
    let start = dictation.find(OPEN)? + OPEN.len();
    let end = start + dictation[start..].rfind("</transcript>")?;
    Some((
        &dictation[..start],
        &dictation[start..end],
        &dictation[end..],
    ))
}

fn with_digits(dictation: &str) -> String {
    match transcript(dictation) {
        Some((before, said, after)) => format!("{before}{}{after}", numbers::in_digits(said)),
        None => dictation.to_owned(),
    }
}

#[cfg(test)]
mod tests;
