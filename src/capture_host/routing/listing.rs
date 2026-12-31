//! The destinations an answer lists, and why each is there.

use scrawl_capture::routing::smart;

use super::{RouteAnswer, RouteDest};

pub(super) fn lead_why(to: &smart::Scored) -> String {
    to.lead()
        .or_else(|| to.reasons.first())
        .map(|reason| reason.why.clone())
        .unwrap_or_default()
}

pub(super) fn recent(
    candidates: &[smart::Candidate],
    shown: &[&str],
    now_ms: u64,
) -> Vec<RouteDest> {
    let mut recent: Vec<_> = candidates
        .iter()
        .filter(|candidate| !shown.contains(&candidate.id.as_str()))
        .collect();
    recent.sort_by_key(|candidate| std::cmp::Reverse(candidate.updated_ms));
    recent
        .into_iter()
        .map(|candidate| RouteDest {
            session: candidate.id.clone(),
            name: candidate.label().to_owned(),
            why: crate::desktop::i18n::event_age_at(candidate.updated_ms, now_ms),
            directory: candidate.directory.clone(),
        })
        .collect()
}

pub(super) fn why(via: &str) -> &str {
    match via {
        "rule" | "app-rule" | "terminal-rule" => "rule",
        "signed" => "page names it",
        "named" | "speech" => "mentioned",
        "sdk" | "page" => "same page",
        "viewed" => "you were just in it",
        "localhost" | "port" => "dev server",
        "recorded" | "chosen" => "sent before",
        "publisher" => "published it",
        "dev-build" => "dev build",
        "terminal-session" => "open in this terminal",
        "terminal" => "same terminal",
        "document" => "same file",
        "app" => "same app",
        "title" => "same window",
        "last-pick" => "last one went here",
        "weighed" => "recent",
        _ => "",
    }
}

pub(super) fn listed(answer: &RouteAnswer) -> Vec<&RouteDest> {
    match answer {
        RouteAnswer::Looking
        | RouteAnswer::ResolvingRule { .. }
        | RouteAnswer::Unreachable { .. } => Vec::new(),
        RouteAnswer::Rule {
            to,
            suggested,
            recent,
            ..
        } => std::iter::once(to).chain(suggested).chain(recent).collect(),
        RouteAnswer::Guess {
            suggested, recent, ..
        } => suggested.iter().chain(recent).collect(),
        RouteAnswer::Nothing { recent } | RouteAnswer::NoAnswer { recent } => {
            recent.iter().collect()
        }
    }
}
