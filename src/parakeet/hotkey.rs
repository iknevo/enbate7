//! Hotkey-capture local OCR pin, and the service's submit, for the dictation worker.

use crate::dictation::DictationClip;
use crate::dictation::context::ContextSnapshot;

use super::{DictationJobId, DictationWorker, TranscriptionTarget};

impl DictationWorker {
    /// Pins one hotkey capture's local OCR context.
    pub fn begin_hotkey(&self, ocr: crate::dictation::ocr_capture::OcrCapture) {
        let mut state = self.state.lock().unwrap_or_else(|error| error.into_inner());
        state.ocr = Some(ocr);
    }

    /// Drops the hotkey capture's pin when its recording is cancelled.
    pub fn cancel_hotkey(&self) {
        let mut state = self.state.lock().unwrap_or_else(|error| error.into_inner());
        state.ocr = None;
    }

    /// A programmatic capture's final clip.
    pub fn transcribe_service(&self, clip: DictationClip) -> Result<DictationJobId, &'static str> {
        self.submit(
            clip,
            TranscriptionTarget::Service,
            ContextSnapshot::default(),
            None,
            None,
            None,
        )
    }
}
