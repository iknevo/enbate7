//! Starting OpenCode for Oolha. Its models answer only while its background
//! service runs, which a restart of the computer ends, so Oolha says when it
//! is stopped and starts it: when the person asks, and when a dictation needs
//! the OpenCode model they chose. Nothing about a dictation is in the command.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use color_eyre::eyre::{Result, WrapErr, eyre};

use super::background_process;
use super::opencode_service::{self, Missing, Service};

const VERSION_DEADLINE: Duration = Duration::from_secs(5);
const START_DEADLINE: Duration = Duration::from_secs(20);
const POLL: Duration = Duration::from_millis(20);

/// Why the picker lists no OpenCode models, when there is something to do
/// about it. An OpenCode that isn't installed is no trouble.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum Trouble {
    Stopped,
    /// OpenCode 1, or an early 2, which Oolha can't talk to.
    Outdated,
    /// It runs, but lists no models.
    NoModels,
    /// It was asked to start and didn't.
    Failed(String),
}

pub(crate) fn trouble() -> Option<Trouble> {
    match opencode_service::find() {
        Ok(_) => Some(Trouble::NoModels),
        Err(Missing::Outdated) => Some(Trouble::Outdated),
        Err(Missing::NotRunning) => {
            let version = version(&executable()?);
            Some(if version.as_deref().is_some_and(outdated) {
                Trouble::Outdated
            } else {
                Trouble::Stopped
            })
        }
    }
}

/// Starts OpenCode's background service, as its own commands do.
pub(crate) fn start() -> Result<()> {
    let never = AtomicBool::new(false);
    start_within(START_DEADLINE, &never)?;
    match opencode_service::find() {
        Err(Missing::NotRunning) => {
            Err(eyre!("OpenCode says it started, but Oolha can't reach it"))
        }
        _ => Ok(()),
    }
}

/// The running service. Oolha starts a stopped one within the same deadline.
pub(crate) fn find_or_start(
    deadline: Duration,
    cancelled: &AtomicBool,
) -> Result<Service, Missing> {
    if crate::app_paths::is_oolha() {
        started(deadline, cancelled)
    } else {
        opencode_service::find_cancellable(deadline, cancelled)
    }
}

fn started(deadline: Duration, cancelled: &AtomicBool) -> Result<Service, Missing> {
    let started = Instant::now();
    let found = opencode_service::find_cancellable(deadline, cancelled);
    if !matches!(found, Err(Missing::NotRunning)) || cancelled.load(Ordering::Acquire) {
        return found;
    }
    let left = || deadline.saturating_sub(started.elapsed());
    if let Err(error) = start_within(left().min(START_DEADLINE), cancelled) {
        tracing::warn!(error = %format!("{error:#}"), "could not start OpenCode for a dictation");
        return found;
    }
    opencode_service::find_cancellable(left(), cancelled)
}

fn start_within(deadline: Duration, cancelled: &AtomicBool) -> Result<()> {
    let executable = executable().ok_or_else(|| eyre!("OpenCode isn't installed"))?;
    run_start(&executable, deadline, cancelled)
}

fn run_start(executable: &Path, deadline: Duration, cancelled: &AtomicBool) -> Result<()> {
    let started = Instant::now();
    // OpenCode 1 would take "service" for a folder to open.
    match version(executable) {
        Some(version) if !outdated(&version) => {}
        Some(version) => return Err(eyre!("OpenCode {version} is too old; update it")),
        None => return Err(eyre!("OpenCode didn't say its version")),
    }
    let mut child = command(executable)
        .args(["service", "start"])
        .stdout(Stdio::null())
        .spawn()
        .wrap_err("could not run OpenCode")?;
    loop {
        if let Some(status) = child.try_wait()? {
            return if status.success() {
                tracing::info!("started OpenCode's background service");
                Ok(())
            } else {
                Err(eyre!("OpenCode couldn't start its service ({status})"))
            };
        }
        if cancelled.load(Ordering::Acquire) || started.elapsed() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            return Err(eyre!("OpenCode took too long to start"));
        }
        thread::sleep(POLL);
    }
}

fn command(executable: &Path) -> Command {
    let mut command = background_process::command(executable);
    command.stdin(Stdio::null()).stderr(Stdio::null());
    if let Some(home) = crate::app_paths::home_dir() {
        command.current_dir(home);
    }
    if let Some(path) = crate::dictation::claude_code::search_path(executable) {
        command.env("PATH", path);
    }
    command
}

/// What `opencode --version` answers: "opencode v2.7.0", or "1.1.2" from
/// OpenCode 1.
fn version(executable: &Path) -> Option<String> {
    let started = Instant::now();
    let mut child = command(executable)
        .arg("--version")
        .stdout(Stdio::piped())
        .spawn()
        .ok()?;
    // One short line, so it never fills the pipe.
    while child.try_wait().ok()?.is_none() {
        if started.elapsed() >= VERSION_DEADLINE {
            let _ = child.kill();
            let _ = child.wait();
            return None;
        }
        thread::sleep(POLL);
    }
    let output = child.wait_with_output().ok()?;
    let text = String::from_utf8_lossy(&output.stdout);
    let version = text.split_whitespace().last()?.trim_start_matches('v');
    version
        .starts_with(|c: char| c.is_ascii_digit())
        .then(|| version.to_owned())
}

/// Before OpenCode 2; its preview builds are numbered 0.0.0-<channel>.
fn outdated(version: &str) -> bool {
    version.starts_with("1.") || (version.starts_with("0.") && !version.starts_with("0.0.0-"))
}

/// OpenCode's executable. An app opened from the desktop has no shell PATH,
/// so the places its installers and the usual version managers use are
/// searched by name.
fn executable() -> Option<PathBuf> {
    let names: &[&str] = if cfg!(windows) {
        &["opencode.exe", "opencode.cmd"]
    } else {
        &["opencode"]
    };
    let home = crate::app_paths::home_dir()?;
    let nvm = std::fs::read_dir(home.join(".nvm/versions/node"))
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path().join("bin"));
    [
        ".opencode/bin",
        ".local/bin",
        ".bun/bin",
        ".npm-global/bin",
        ".local/share/pnpm",
        ".local/share/mise/shims",
        ".asdf/shims",
        ".volta/bin",
        ".nix-profile/bin",
    ]
    .iter()
    .map(|folder| home.join(folder))
    .chain(
        [
            "/opt/homebrew/bin",
            "/home/linuxbrew/.linuxbrew/bin",
            "/usr/local/bin",
            "/run/current-system/sw/bin",
        ]
        .map(PathBuf::from),
    )
    .chain(nvm)
    .chain(
        std::env::var_os("PATH")
            .iter()
            .flat_map(std::env::split_paths),
    )
    .flat_map(|folder| names.iter().map(move |name| folder.join(name)))
    .find(|path| path.is_file())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_opencode_2_and_its_previews_are_started() {
        for old in ["1.1.2", "1.18.0", "0.15.3"] {
            assert!(outdated(old), "{old}");
        }
        for new in ["2.0.0", "2.7.0", "10.0.0", "0.0.0-beta-17236"] {
            assert!(!outdated(new), "{new}");
        }
    }

    /// A stand-in for OpenCode, in its own folder.
    #[cfg(unix)]
    fn fake(name: &str, script: &str) -> PathBuf {
        use std::os::unix::fs::PermissionsExt;
        let folder =
            std::env::temp_dir().join(format!("oolha-opencode-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        let program = folder.join("opencode");
        std::fs::write(&program, format!("#!/bin/sh\n{script}\n")).unwrap();
        std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
        program
    }

    #[cfg(unix)]
    #[test]
    fn only_the_service_is_started_and_never_by_opencode_1() {
        let never = AtomicBool::new(false);
        let script = |version: &str, start: &str| {
            format!(
                "if [ \"$1\" = --version ]; then echo {version}; exit; fi\n\
                 echo \"$*\" >> \"$(dirname \"$0\")/ran\"\n{start}"
            )
        };
        let ran = |program: &Path| std::fs::read_to_string(program.with_file_name("ran")).ok();
        let second = Duration::from_secs(10);

        let new = fake("new", &script("v2.7.0", "exit 0"));
        run_start(&new, second, &never).unwrap();
        assert_eq!(ran(&new).as_deref(), Some("service start\n"));

        // OpenCode 1 would open a folder named "service".
        let old = fake("old", &script("1.1.2", "exit 0"));
        let error = run_start(&old, second, &never).unwrap_err().to_string();
        assert!(error.contains("too old"), "{error}");
        assert_eq!(ran(&old), None);

        let failing = fake("failing", &script("v2.7.0", "exit 3"));
        assert!(run_start(&failing, second, &never).is_err());

        let slow = fake("slow", &script("v2.7.0", "exec sleep 30"));
        let started = Instant::now();
        let error = run_start(&slow, Duration::from_secs(1), &never).unwrap_err();
        assert!(error.to_string().contains("too long"), "{error}");
        assert!(started.elapsed() < Duration::from_secs(10));
        for program in [new, old, failing, slow] {
            let _ = std::fs::remove_dir_all(program.parent().unwrap());
        }
    }

    /// `HOME=<a home with OpenCode 2> cargo test --bin hex -- --ignored live_opencode`.
    #[test]
    #[ignore = "starts the real OpenCode"]
    fn live_opencode_starts_when_a_dictation_needs_it() {
        let never = AtomicBool::new(false);
        assert_eq!(trouble(), Some(Trouble::Stopped));
        let began = Instant::now();
        started(Duration::from_secs(20), &never).unwrap();
        println!("started and answered after {:?}", began.elapsed());
        let began = Instant::now();
        started(Duration::from_secs(20), &never).unwrap();
        println!("already running: {:?}", began.elapsed());
    }

    #[cfg(unix)]
    #[test]
    fn the_version_is_the_last_word_either_opencode_prints() {
        for (printed, expected) in [
            ("opencode v2.7.0", Some("2.7.0")),
            ("1.1.2", Some("1.1.2")),
            ("Usage: opencode", None),
        ] {
            let program = fake("version", &format!("echo '{printed}'"));
            assert_eq!(version(&program).as_deref(), expected, "{printed}");
            let _ = std::fs::remove_dir_all(program.parent().unwrap());
        }
    }
}
