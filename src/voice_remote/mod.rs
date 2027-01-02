//! Labs › Voice remote (labs.voice_remote, Audience::Dev, macOS, off by default):
//! Tier 0 < 1 ms deterministic spoken command FSM for silent cursor-free
//! scrolling, OpenCode (Rune) session switching, MRU "go back", and compact
//! silent HUD echo confirmation.
//!
//! While the lab is off, zero threads run, zero OpenCode requests fire, and
//! normal dictation behaves identically.

pub(crate) mod grammar;
pub(crate) mod hud;
pub(crate) mod macos_bridge;
pub(crate) mod sessions;
pub(crate) mod state;
#[cfg(test)]
mod tests;

use std::sync::Mutex;

use self::grammar::ScrollDirection;
use self::hud::EchoKind;
use self::sessions::SessionCatalog;
use self::state::{Coordinator, DispatchOutcome, RemoteAction};

/// Execution port so tests verify side effects without touching live windows,
/// posting real CGEvents, or opening deep links.
pub(crate) trait RemoteExecutor {
    fn scroll(&mut self, direction: ScrollDirection) -> bool;
    fn open_rune_session(&mut self, session_id: &str) -> bool;
    fn show_echo(&mut self, echo: &EchoKind);
}

struct SystemExecutor;

impl RemoteExecutor for SystemExecutor {
    fn scroll(&mut self, direction: ScrollDirection) -> bool {
        macos_bridge::scroll(direction)
    }

    fn open_rune_session(&mut self, session_id: &str) -> bool {
        macos_bridge::open_rune_session(session_id)
    }

    fn show_echo(&mut self, echo: &EchoKind) {
        hud::show_echo(echo);
    }
}

static COORDINATOR: Mutex<Coordinator> = Mutex::new(Coordinator::new());

/// Evaluates a finished shortcut dictation transcript when Labs › Voice remote
/// is enabled. Returns true when a Tier 0 command handled the utterance
/// silently (skipping paste, clipboard, and History), or false when the text
/// is ordinary dictation prose.
pub(crate) fn try_dispatch(transcript: &str) -> bool {
    if !crate::labs::voice_remote() {
        return false;
    }
    let catalog = SessionCatalog::default();
    let mut coordinator = COORDINATOR.lock().unwrap_or_else(|e| e.into_inner());
    dispatch_with(&mut coordinator, transcript, &catalog, &mut SystemExecutor)
}

pub(crate) fn dispatch_with(
    coordinator: &mut Coordinator,
    transcript: &str,
    catalog: &SessionCatalog,
    executor: &mut impl RemoteExecutor,
) -> bool {
    match coordinator.evaluate_utterance(transcript, catalog) {
        DispatchOutcome::PassThrough => false,
        DispatchOutcome::Handled { action, echo } => {
            match &action {
                RemoteAction::Scroll(direction) => {
                    let _ = executor.scroll(*direction);
                }
                RemoteAction::OpenSession(entry) => {
                    let _ = executor.open_rune_session(&entry.id);
                }
                RemoteAction::NoticeOnly => {}
            }
            executor.show_echo(&echo);
            tracing::info!(
                command = action.kind_name(),
                words = transcript.split_whitespace().count(),
                "voice remote command handled"
            );
            true
        }
    }
}
