//! What a click on the capsule's controls does.
use super::*;

impl Flow {
    pub(super) fn paste_bundle(&self) -> Option<&std::path::PathBuf> {
        if self.uncopied {
            return None;
        }
        matches!(self.phase, Phase::Saved { .. })
            .then_some(self.written.as_ref())
            .flatten()
    }

    /// What a click on `id` does: the action for the host, after moving
    /// the capsule as the click shows.
    pub(crate) fn click(&mut self, id: super::super::surface::Id, now: f64) -> Vec<Action> {
        let before = self.phase.clone();
        let cued = self.cues.len();
        let actions = self.press(id, now);
        // A click that became an input cued already.
        if self.cues.len() == cued {
            self.cue(&before, &actions);
        }
        actions
    }

    pub(super) fn press(&mut self, id: super::super::surface::Id, now: f64) -> Vec<Action> {
        use super::super::surface::Id;
        match (&self.phase, id) {
            (Phase::Selecting(current), Id::Mode(mode)) => {
                if *current == mode && mode.shows_record() {
                    return vec![Action::Record(mode)];
                }
                self.phase = Phase::Selecting(mode);
                Vec::new()
            }
            (Phase::Selecting(mode), Id::Record) => vec![Action::Record(*mode)],
            // A chip restarts rather than retargets (Scrawl's
            // `switch_recording`): Screen is what's recording, so it only
            // folds the chips; iPhone starts the phone in its place; Window
            // and Area drop it and become the picker.
            (Phase::Recording { .. }, Id::Mode(mode)) => match mode {
                Mode::Screen => {
                    self.phase = Phase::Recording {
                        chips_until: None,
                        discard_until: None,
                    };
                    Vec::new()
                }
                Mode::Iphone => {
                    self.phase = Phase::Recording {
                        chips_until: None,
                        discard_until: None,
                    };
                    vec![Action::Switch(mode)]
                }
                Mode::Area | Mode::Window => {
                    self.phase = Phase::Selecting(mode);
                    vec![Action::Discard]
                }
            },
            (Phase::Recording { .. }, Id::Finish) => vec![Action::Finish],
            (Phase::Recording { .. }, Id::Pen) => vec![Action::Pen],
            // The source button opens the target chips on demand.
            (Phase::Recording { discard_until, .. }, Id::Source) => {
                self.phase = Phase::Recording {
                    chips_until: Some(now + tuning::get().chips_open_s),
                    discard_until: *discard_until,
                };
                Vec::new()
            }
            // Discarding a recording takes a second click: ✕ asks first.
            (Phase::Recording { .. }, Id::Cancel | Id::Close) => {
                self.phase = Phase::Recording {
                    chips_until: None,
                    discard_until: Some(now + DISCARD_ASK_S),
                };
                Vec::new()
            }
            (Phase::Recording { .. }, Id::Keep) => {
                self.phase = Phase::Recording {
                    chips_until: None,
                    discard_until: None,
                };
                Vec::new()
            }
            (
                Phase::Recording {
                    discard_until: Some(_),
                    ..
                },
                Id::Discard,
            )
            | (Phase::Selecting(_), Id::Cancel | Id::Close) => {
                self.phase = Phase::Hidden;
                vec![Action::Cancel]
            }
            (_, Id::Paste) => {
                let Some(bundle) = self.paste_bundle().cloned() else {
                    return Vec::new();
                };
                self.phase = Phase::Hidden;
                vec![Action::Paste(bundle)]
            }
            (_, Id::Inspect) => {
                self.phase = Phase::Hidden;
                vec![Action::Inspect]
            }
            (
                Phase::Permission {
                    need,
                    grant,
                    asked_by,
                    ..
                },
                Id::Ask,
            ) => {
                let need = *need;
                let asked_by = *asked_by;
                match *grant {
                    Grant::Off | Grant::Asked => {
                        self.phase = Phase::Permission {
                            need,
                            grant: Grant::Asked,
                            at: now,
                            asked_by,
                        };
                        vec![Action::Allow(need)]
                    }
                    Grant::Restart => vec![Action::Restart],
                    Grant::Ready => {
                        self.phase = Phase::Hidden;
                        match asked_by {
                            // Annotate's own helper records the screen, as
                            // it always has.
                            AskedBy::Capture => vec![Action::Record(Mode::Screen)],
                            #[cfg(target_os = "macos")]
                            AskedBy::ScreenshotText => vec![Action::OpenScreenshotText],
                            // The Screenshots picker was what the shortcut
                            // asked for: open it again, never Annotate's
                            // whole-screen recording.
                            AskedBy::Screenshots { record } => {
                                vec![Action::OpenScreenshots { record }]
                            }
                        }
                    }
                }
            }
            (Phase::Saved { .. }, Id::Ask) if self.uncopied => self
                .written
                .iter()
                .map(|bundle| Action::Copy(bundle.clone()))
                .collect(),
            (_, Id::Close) => self.input(Input::Dismiss, now),
            _ => Vec::new(),
        }
    }
}
