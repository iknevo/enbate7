//! Starts Claude Code while the person is still speaking, and hands it the
//! words when they are ready, so its start isn't part of the wait. On an M2 a
//! short dictation took 2.1 seconds without this and 1.0 with it.
//!
//! `claude -p` gives up on a silent input after 3 seconds, except with
//! `--input-format stream-json`, which waits for its first message however
//! long it takes. Nothing is asked of Claude, or spent, until then. Closing its
//! input ends it, so it never outlives Enbate7.

use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, ChildStdout, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use color_eyre::eyre::{Result, WrapErr, eyre};
use serde::Deserialize;
use serde_json::json;

use super::{POLL, check, command};

/// How long it waits for the words of a recording that ended. Words that take
/// longer, or never come, find none waiting.
const KEPT: Duration = Duration::from_secs(10);
/// How long it may take to end by itself: it took up to 2 seconds. Killed, it
/// leaves files of its session behind.
const ENDING: Duration = Duration::from_secs(5);

/// The model and the instructions a process is started with.
#[derive(Clone, PartialEq)]
pub(crate) struct Wanted {
    pub(crate) model: String,
    pub(crate) instructions: String,
}

/// What the next dictation is written with; `None` while another model, or
/// none, writes the English.
fn wanted() -> MutexGuard<'static, Option<Wanted>> {
    static WANTED: Mutex<Option<Wanted>> = Mutex::new(None);
    WANTED.lock().unwrap_or_else(PoisonError::into_inner)
}
/// `wanted` without its lock, for the capture path.
static IS_WANTED: AtomicBool = AtomicBool::new(false);

/// Notes what dictations are written with, if Claude Code writes them.
pub(crate) fn want(with: Option<Wanted>) {
    IS_WANTED.store(with.is_some(), Ordering::Release);
    *wanted() = with;
}

/// A Claude Code that was started and told nothing yet.
pub(super) struct Waiting {
    child: Child,
    with: Wanted,
}

/// The one that waits: there is never a second.
fn waiting() -> MutexGuard<'static, Option<Waiting>> {
    static WAITING: Mutex<Option<Waiting>> = Mutex::new(None);
    WAITING.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A recording's hold on the Claude Code that waits for its words. Dropping it
/// ends the process, as a cancelled recording does.
#[must_use]
pub(crate) struct Ahead {
    finished: Sender<()>,
}

impl Ahead {
    /// The recording ended and its words are being written down.
    pub(crate) fn finished(self) {
        let _ = self.finished.send(());
    }

    #[cfg(test)]
    pub(crate) fn for_test() -> (Self, Receiver<()>) {
        let (finished, recording) = channel();
        (Self { finished }, recording)
    }
}

/// Starts Claude Code for a recording that just began. Costs the capture path
/// a thread, and nothing while another model is chosen.
#[cfg_attr(windows, allow(dead_code))]
pub(crate) fn recording_started() -> Option<Ahead> {
    if !IS_WANTED.load(Ordering::Acquire) {
        return None;
    }
    let (finished, recording) = channel();
    thread::Builder::new()
        .name("enbate7-claude".into())
        .spawn(move || {
            let Some(with) = wanted().clone() else {
                return;
            };
            let started =
                super::place().and_then(|(executable, folder)| start(&executable, &folder, with));
            match started {
                Ok(process) => hold(process, &recording, KEPT),
                Err(error) => {
                    tracing::warn!(%error, "could not start Claude Code ahead of the words");
                }
            }
        })
        .ok()?;
    Some(Ahead { finished })
}

pub(super) fn start(executable: &Path, folder: &Path, with: Wanted) -> Result<Waiting> {
    let child = command(executable, folder, &with.instructions, &with.model)
        .args(["--input-format", "stream-json"])
        .args(["--output-format", "stream-json", "--verbose"])
        .stderr(Stdio::null())
        .spawn()
        .wrap_err("could not start Claude Code")?;
    Ok(Waiting { child, with })
}

/// Keeps `process` waiting while its recording lasts and until its words had
/// time to come, then ends it if nothing used it.
pub(super) fn hold(process: Waiting, recording: &Receiver<()>, kept: Duration) {
    let id = process.child.id();
    let before = waiting().replace(process);
    if let Some(before) = before {
        end(before.child);
    }
    if recording.recv().is_ok() {
        thread::sleep(kept);
    }
    let unused = waiting().take_if(|process| process.child.id() == id);
    if let Some(unused) = unused {
        end(unused.child);
    }
}

/// The process that waits, if it was started with this model and these
/// instructions and still runs.
pub(super) fn take(model: &str, instructions: &str) -> Option<Waiting> {
    let mut process = waiting().take_if(|process| {
        process.with.model == model && process.with.instructions == instructions
    })?;
    matches!(process.child.try_wait(), Ok(None)).then_some(process)
}

/// Closes its input, which ends it, and kills it if that doesn't.
fn end(mut child: Child) {
    drop(child.stdin.take());
    let asked = Instant::now();
    while matches!(child.try_wait(), Ok(None)) {
        if asked.elapsed() >= ENDING {
            super::stop(&mut child);
            return;
        }
        thread::sleep(POLL);
    }
}

impl Waiting {
    /// What Claude Code makes of `dictation`. An error never repeats what it
    /// said, which may hold the dictation.
    pub(super) fn ask(
        mut self,
        dictation: &str,
        started: Instant,
        deadline: Duration,
        cancelled: &AtomicBool,
    ) -> Result<String> {
        let message = json!({
            "type": "user",
            "message": { "role": "user", "content": dictation },
        });
        let mut stdin = self.child.stdin.take();
        thread::spawn(move || {
            if let Some(stdin) = &mut stdin {
                let _ = writeln!(stdin, "{message}");
            }
        });
        let answer = answer(self.child.stdout.take());
        let text = loop {
            match answer.recv_timeout(POLL) {
                Ok(text) => break Ok(text),
                Err(RecvTimeoutError::Timeout) => {
                    if let Err(error) = check(started, deadline, cancelled) {
                        break Err(error);
                    }
                }
                Err(RecvTimeoutError::Disconnected) => {
                    break Err(eyre!("the waiting Claude Code gave no answer"));
                }
            }
        };
        // Its answer comes up to a second before its end.
        thread::spawn(move || end(self.child));
        text
    }
}

/// One line of what Claude Code prints. Only the last, a `result`, counts.
#[derive(Deserialize)]
struct Event {
    #[serde(rename = "type")]
    kind: String,
    #[serde(default)]
    is_error: bool,
    result: Option<String>,
}

/// Sends the answer once it is there, or hangs up without one. Reads on to
/// the end, so Claude Code is never stopped by a closed output.
fn answer(stdout: Option<ChildStdout>) -> Receiver<String> {
    let (sender, receiver) = channel();
    thread::spawn(move || {
        let mut sender = Some(sender);
        for line in stdout
            .into_iter()
            .flat_map(|out| BufReader::new(out).lines())
        {
            let Ok(line) = line else {
                return;
            };
            let Ok(event) = serde_json::from_str::<Event>(&line) else {
                continue;
            };
            if event.kind != "result" {
                continue;
            }
            let text = event.result.unwrap_or_default().trim().to_owned();
            if let Some(sender) = sender.take()
                && !event.is_error
                && !text.is_empty()
            {
                let _ = sender.send(text);
            }
        }
    });
    receiver
}

#[cfg(all(test, unix))]
mod tests;
