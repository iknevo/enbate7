//! The `capture-finish` thread: writes stopped captures and settles them.

use std::sync::mpsc::Receiver;

use super::outcomes::{CaptureEnd, SharedOutcomes, lock};
#[cfg(target_os = "macos")]
use super::paste_source;
use super::{FinishJob, copy_to_clipboard, restrict_bundle};

/// The `capture-finish` thread: writes stopped captures in order, one at a
/// time, copies each to the clipboard, and settles each outcome.
pub(super) fn finish_captures(jobs: Receiver<FinishJob>, outcomes: SharedOutcomes) {
    for FinishJob {
        bundle,
        capture,
        audio,
    } in jobs
    {
        let finished = capture.finish(audio);
        restrict_bundle(&bundle);
        match finished {
            Ok(written) => {
                tracing::info!(
                    bundle = %bundle.display(),
                    words = written.words,
                    gaps = written.gaps,
                    missing_transcript = written.missing_transcript.as_deref(),
                    "capture finished"
                );
                super::english::write(&bundle);
                let copy_error = copy_to_clipboard(&bundle)
                    .err()
                    .map(|error| format!("{error:#}"));
                #[cfg(target_os = "macos")]
                if crate::app_settings::capture_on()
                    && let Err(error) = paste_source::mark_ready(&bundle, crate::history::now_ms())
                {
                    tracing::warn!(%error, "capture written without Paste Last provenance");
                }
                lock(&outcomes).settle(
                    bundle.clone(),
                    CaptureEnd::Written {
                        audio: written,
                        copy_error,
                    },
                );
            }
            Err(error) => {
                let error = format!("{error:#}");
                tracing::error!(error, "capture failed");
                lock(&outcomes).settle(bundle, CaptureEnd::Failed(error));
            }
        }
    }
}
