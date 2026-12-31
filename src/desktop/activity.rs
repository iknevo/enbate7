use crate::desktop::events::{
    DictationPhase, EventReader, TranscriptPhase, VoiceEvent, VoiceState,
};

#[derive(Clone, Debug, Default, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub(crate) struct DesktopActivity {
    pub(crate) session_started_at: Option<u64>,
    pub(crate) state: Option<VoiceState>,
    pub(crate) device: Option<String>,
    pub(crate) error: Option<String>,
    pub(crate) last_failure: Option<(u64, String)>,
}

impl DesktopActivity {
    pub(crate) fn refresh(&mut self, reader: &mut EventReader) {
        self.refresh_changed(reader);
    }

    pub(crate) fn refresh_changed(&mut self, reader: &mut EventReader) -> bool {
        match reader.refresh_changed() {
            Ok(false) if self.error.is_none() => false,
            Ok(_) => {
                *self = Self::from_events(reader.events().iter().rev());
                true
            }
            Err(error) => {
                tracing::warn!(%error, path = %reader.path().display(), "could not refresh desktop activity");
                let message = Some(error.to_string());
                let changed = self.error != message;
                self.error = message;
                changed
            }
        }
    }

    #[cfg(not(target_os = "macos"))]
    pub(crate) fn state_label(&self) -> Option<crate::desktop::host::ListenerStatus> {
        use crate::desktop::host::ListenerStatus;
        self.state.map(|state| match state {
            VoiceState::Listening => ListenerStatus::Enabled,
            VoiceState::Sleeping => ListenerStatus::Sleeping,
            VoiceState::Dictating => ListenerStatus::Recording,
            VoiceState::Transcribing => ListenerStatus::Transcribing,
            VoiceState::Stopping => ListenerStatus::Disabling,
        })
    }

    /// The newest failure at or after `started_at`, hidden once a later
    /// dictation completed. Startup reads an event log that may still end in
    /// the previous session, so its own start time filters that out.
    #[cfg_attr(not(any(target_os = "macos", target_os = "windows")), allow(dead_code))]
    pub(crate) fn visible_failure_since(
        &self,
        started_at: u64,
        last_completed_at: Option<u64>,
    ) -> Option<String> {
        self.last_failure
            .as_ref()
            .filter(|(failed_at, _)| {
                *failed_at >= started_at
                    && last_completed_at.is_none_or(|completed| completed < *failed_at)
            })
            .map(|(_, message)| message.clone())
    }

    fn from_events<'a>(events: impl Iterator<Item = &'a VoiceEvent>) -> Self {
        let mut activity = Self::default();
        for event in events {
            match event {
                VoiceEvent::SessionStarted { timestamp_ms } => {
                    activity.session_started_at = Some(*timestamp_ms);
                    break;
                }
                VoiceEvent::State { state, device, .. } if activity.state.is_none() => {
                    activity.state = Some(*state);
                    activity.device = Some(device.clone());
                }
                VoiceEvent::Dictation {
                    timestamp_ms,
                    phase: DictationPhase::Failed(message),
                    ..
                } if activity.last_failure.is_none() => {
                    activity.last_failure = Some((*timestamp_ms, message.clone()));
                }
                _ => {}
            }
        }
        activity
    }
}

/// When the current session's newest dictation completed. `events` is oldest
/// first, as `EventReader` keeps them.
#[cfg_attr(not(any(target_os = "macos", target_os = "windows")), allow(dead_code))]
pub(crate) fn last_completed_at<'a>(
    events: impl DoubleEndedIterator<Item = &'a VoiceEvent>,
) -> Option<u64> {
    for event in events.rev() {
        match event {
            VoiceEvent::SessionStarted { .. } => return None,
            VoiceEvent::Transcript {
                timestamp_ms,
                phase: TranscriptPhase::Completed,
                ..
            } => return Some(*timestamp_ms),
            _ => {}
        }
    }
    None
}

/// A known reason a dictation failed, in words a person can act on. Unknown
/// failures stay as they were logged.
pub(crate) fn failure_explanation(message: &str) -> String {
    if message.contains(crate::audio::LID_CLOSED_ERROR) {
        crate::desktop::i18n::tr(
            "Built-in mic is off with the lid closed. Open the lid or connect a mic.",
        )
        .to_owned()
    } else if message.contains(crate::audio::NO_MICROPHONE_ERROR) {
        crate::desktop::i18n::tr("No microphone is available. Connect a microphone.").to_owned()
    } else if crate::paste::refused_by_macos(message) {
        crate::desktop::i18n::tr(crate::paste::POST_EVENT_REFUSED).to_owned()
    } else if crate::paste::blocked_by_windows(message) {
        crate::desktop::i18n::tr(crate::paste::WINDOWS_PASTE_BLOCKED).to_owned()
    } else {
        message.to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn projects_latest_state_and_device() {
        let events = [
            VoiceEvent::SessionStarted { timestamp_ms: 1 },
            VoiceEvent::State {
                timestamp_ms: 2,
                state: VoiceState::Listening,
                device: "Old microphone".into(),
            },
            VoiceEvent::State {
                timestamp_ms: 3,
                state: VoiceState::Dictating,
                device: "Current microphone".into(),
            },
        ];

        let activity = DesktopActivity::from_events(events.iter().rev());

        assert_eq!(activity.session_started_at, Some(1));
        assert_eq!(activity.state, Some(VoiceState::Dictating));
        assert_eq!(activity.device.as_deref(), Some("Current microphone"));
    }

    #[test]
    fn session_boundary_excludes_older_state_and_device() {
        let mut events = vec![
            VoiceEvent::State {
                timestamp_ms: 1,
                state: VoiceState::Dictating,
                device: "Old microphone".into(),
            },
            VoiceEvent::SessionStarted { timestamp_ms: 2 },
        ];
        let activity = DesktopActivity::from_events(events.iter().rev());
        assert_eq!(activity.session_started_at, Some(2));
        assert_eq!(activity.state, None);
        assert_eq!(activity.device, None);

        events.push(VoiceEvent::State {
            timestamp_ms: 3,
            state: VoiceState::Listening,
            device: "Current microphone".into(),
        });
        let activity = DesktopActivity::from_events(events.iter().rev());
        assert_eq!(activity.state, Some(VoiceState::Listening));
        assert_eq!(activity.device.as_deref(), Some("Current microphone"));
    }

    #[test]
    fn projects_the_latest_failure_only_from_the_current_session() {
        let mut events = vec![
            VoiceEvent::SessionStarted { timestamp_ms: 1 },
            VoiceEvent::Dictation {
                timestamp_ms: 2,
                phase: DictationPhase::Failed("first".into()),
                text: String::new(),
                processing: None,
                reason: None,
            },
            VoiceEvent::Dictation {
                timestamp_ms: 3,
                phase: DictationPhase::Failed("second".into()),
                text: String::new(),
                processing: None,
                reason: None,
            },
        ];
        assert_eq!(
            DesktopActivity::from_events(events.iter().rev()).last_failure,
            Some((3, "second".into()))
        );
        events.push(VoiceEvent::SessionStarted { timestamp_ms: 4 });
        assert!(
            DesktopActivity::from_events(events.iter().rev())
                .last_failure
                .is_none()
        );
    }

    #[test]
    fn newest_failure_shows_until_a_later_transcript_completes() {
        let activity = DesktopActivity {
            last_failure: Some((5, "OpenCode generation failed".into())),
            ..DesktopActivity::default()
        };
        assert_eq!(
            activity.visible_failure_since(0, Some(4)).as_deref(),
            Some("OpenCode generation failed")
        );
        assert_eq!(activity.visible_failure_since(0, Some(6)), None);
        assert_eq!(
            activity.visible_failure_since(0, None).as_deref(),
            Some("OpenCode generation failed")
        );
    }

    #[test]
    fn the_newest_completion_is_scoped_to_the_current_session() {
        let transcript = |timestamp_ms, text| VoiceEvent::Transcript {
            timestamp_ms,
            phase: TranscriptPhase::Completed,
            latency_ms: 10,
            text,
        };
        let events = [
            transcript(1, "Old session".into()),
            VoiceEvent::SessionStarted { timestamp_ms: 2 },
        ];
        assert_eq!(last_completed_at(events.iter()), None);
        let events = [
            VoiceEvent::SessionStarted { timestamp_ms: 2 },
            transcript(3, "First".into()),
            transcript(4, "Second".into()),
        ];
        assert_eq!(last_completed_at(events.iter()), Some(4));
    }

    #[test]
    fn a_startup_reader_ignores_the_previous_sessions_failure() {
        let activity = DesktopActivity {
            last_failure: Some((5, "Could not open microphone".into())),
            ..DesktopActivity::default()
        };
        assert_eq!(
            activity.visible_failure_since(6, None),
            None,
            "a failure before this runtime started is the previous session's"
        );
        assert_eq!(
            activity.visible_failure_since(5, None).as_deref(),
            Some("Could not open microphone")
        );
        assert_eq!(
            activity.visible_failure_since(5, Some(7)),
            None,
            "a later completed dictation still clears it"
        );
    }

    #[test]
    fn known_microphone_failures_get_an_actionable_explanation() {
        assert_eq!(
            failure_explanation(
                "Could not open microphone: the built-in microphone is off while the lid is closed"
            ),
            "Built-in mic is off with the lid closed. Open the lid or connect a mic."
        );
        assert_eq!(
            failure_explanation("Could not open microphone: no microphone is available"),
            "No microphone is available. Connect a microphone."
        );
        assert_eq!(
            failure_explanation("OpenCode generation failed"),
            "OpenCode generation failed"
        );
        assert_eq!(
            failure_explanation(crate::paste::POST_EVENT_REFUSED),
            crate::desktop::i18n::tr(crate::paste::POST_EVENT_REFUSED),
            "a refused paste names the pane to add Enbate7 to"
        );
        assert_eq!(
            failure_explanation(crate::paste::WINDOWS_PASTE_BLOCKED),
            crate::desktop::i18n::tr(crate::paste::WINDOWS_PASTE_BLOCKED),
            "a blocked Windows paste says the words are on the clipboard"
        );
    }
}
