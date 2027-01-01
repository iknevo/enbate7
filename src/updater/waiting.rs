//! An update that waits on disk, on Windows and Linux, for someone who never
//! chooses Restart to Update: the next launch switches to it before anything else
//! starts, with the same swap and the same watcher (`install.rs`).
//!
//! The update's folder then also holds the release file it came from and, written
//! last, the release key's signature. That only says the folder is worth a look:
//! a launch checks the signature, the version, the program and who owns it all
//! again. Whatever goes wrong before the swap, the version already here starts.
//!
//! A launch tries a version once. It makes a file in the update's folder that only
//! one process can make, and notes the version among the downloads before it
//! swaps anything, so a crash at any point leaves a version that is not tried
//! again; Restart to Update still offers it.

use std::ffi::OsString;
use std::fs::{self, OpenOptions};
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use color_eyre::eyre::{Result, WrapErr, bail, ensure};

use super::enbate7::{FILE, newer, numbers};
use super::install::{PREVIOUS, PROGRAM, UNPACKED, replaceable};
use super::staging::PREFIX;
use super::{Method, contents, signature};

/// The signature, which only a folder that passed every check at the time has.
const READY: &str = "ready";
/// The release file the folder was unpacked from.
const RELEASE: &str = "release";
/// Made by the one launch that switches to the update.
const CLAIMED: &str = "claimed";
/// The version last switched to, among the downloads (`updater::updates_dir`).
const TRIED: &str = "tried";
/// The longest a launch checks an update before the version here starts instead.
const PATIENCE: Duration = Duration::from_secs(2);

/// An update that passed every check.
pub struct Waiting {
    pub folder: PathBuf,
    pub version: String,
    /// The release file's.
    pub sha256: String,
}

/// What a launch goes by, apart from the update itself.
pub struct Launch<'a> {
    pub method: &'a Method,
    /// See [`arguments`].
    pub arguments: Option<&'static [&'static str]>,
    /// The version that is starting.
    pub running: &'a str,
    /// The release key's public half.
    pub key: &'a str,
    /// Where [`note_tried`] writes.
    pub updates: &'a Path,
}

/// Lets `update`, just unpacked from `archive` and tried, wait for a launch.
pub fn keep(update: &Path, archive: &Path, signature: &[u8]) -> Result<()> {
    let release = update.join(RELEASE);
    fs::hard_link(archive, &release).or_else(|_| fs::copy(archive, &release).map(drop))?;
    crate::durable::write(&update.join(READY), signature)?;
    Ok(())
}

/// The newest update beside `folder` that waits and is newer than `running`, and
/// its version. Only its name and what it seems to hold are looked at.
pub fn find(folder: &Path, running: &str) -> Option<(PathBuf, String)> {
    fs::read_dir(folder.parent()?)
        .ok()?
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name();
            let version = name.to_str()?.strip_prefix(PREFIX)?;
            let update = entry.path();
            // One that a launch or Restart to Update began to use is never used
            // again: what is missing from it is where the program went.
            let waits = newer(version, running)
                && update.join(READY).is_file()
                && update.join(UNPACKED).join(PROGRAM).is_file()
                && !update.join(CLAIMED).exists()
                && !update.join(PREVIOUS).exists();
            waits.then(|| (update, version.to_owned()))
        })
        .max_by_key(|(_, version)| numbers(version))
}

/// Checks `update` from what is on disk, and returns its release file's SHA-256.
pub fn verify(
    update: &Path,
    version: &str,
    running: &str,
    key: &str,
    until: Option<Instant>,
) -> Result<String> {
    ensure!(
        newer(version, running),
        "{version} is not newer than {running}"
    );
    let program = update.join(UNPACKED).join(PROGRAM);
    let (ready, release) = (update.join(READY), update.join(RELEASE));
    ensure!(
        replaceable(update) && program.parent().is_some_and(replaceable),
        "someone else can change the update"
    );
    // `new`, and on Linux the folder in it.
    let unpacked = Path::new(UNPACKED)
        .ancestors()
        .filter(|path| !path.as_os_str().is_empty())
        .map(|path| update.join(path));
    for folder in unpacked.chain([update.to_owned()]) {
        ensure!(
            own(&folder, fs::FileType::is_dir),
            "{} is not an ordinary folder",
            folder.display()
        );
    }
    for file in [&ready, &release, &program] {
        ensure!(
            own(file, fs::FileType::is_file),
            "{} is not an ordinary file",
            file.display()
        );
    }
    ensure!(
        fs::metadata(&ready)?.len() == 64,
        "its signature is malformed"
    );
    let signature = fs::read(&ready)?;
    let sha256 = contents::sha256(&release, until)?;
    signature::verify_with(key, version, FILE, &sha256, &signature)?;
    // Without `new/`, which is ours.
    let name = Path::new(UNPACKED)
        .components()
        .skip(1)
        .map(|part| format!("{}/", part.as_os_str().to_string_lossy()))
        .collect::<String>()
        + PROGRAM;
    contents::compare(&release, &name, &program, until)?;
    Ok(sha256)
}

/// Whether what is at `path` itself, never what a link there leads to, is of
/// `kind` and this person's alone to change.
fn own(path: &Path, kind: impl Fn(&fs::FileType) -> bool) -> bool {
    fs::symlink_metadata(path).is_ok_and(|data| {
        #[cfg(unix)]
        let ours = {
            use std::os::unix::fs::MetadataExt;
            // geteuid has no preconditions and does not mutate process state.
            data.uid() == unsafe { libc::geteuid() } && data.mode() & 0o002 == 0
        };
        // The person's own profile.
        #[cfg(not(unix))]
        let ours = true;
        ours && kind(&data.file_type())
    })
}

/// How to open the update the way this launch was started, from what was asked
/// of it. `None` for anything but opening the app, such as systemd's `service`,
/// which another process could not take over.
pub fn arguments(given: impl IntoIterator<Item = OsString>) -> Option<&'static [&'static str]> {
    let given: Vec<OsString> = given.into_iter().collect();
    let given: Vec<&str> = given
        .iter()
        .map(|one| one.to_str())
        .collect::<Option<_>>()?;
    match given[..] {
        [] | ["app"] => Some(&["app"]),
        ["app", "--hidden"] => Some(&["app", "--hidden"]),
        _ => None,
    }
}

/// Whether systemd started process `pid` itself as someone's own service, which
/// ends everything the process leaves behind, the watcher too. `exec_pid` is
/// what systemd calls the process it started (`SYSTEMD_EXEC_PID`), and `cgroup`
/// is `/proc/self/cgroup`. Desktops start apps as services named `app-…`, which
/// last as long as anything in them.
#[cfg(any(target_os = "linux", all(test, unix)))]
pub fn own_service(cgroup: &str, exec_pid: Option<&str>, pid: u32) -> bool {
    exec_pid.and_then(|exec_pid| exec_pid.parse().ok()) == Some(pid)
        && cgroup
            .lines()
            .filter_map(|line| line.rsplit('/').next())
            .any(|unit| unit.ends_with(".service") && !unit.starts_with("app-"))
}

/// Why this launch leaves `version` waiting, if it does. `tried` is the note of
/// [`note_tried`]: one that can't be read counts as this version's.
fn refusal(
    launch: &Launch,
    version: &str,
    tried: Option<&str>,
    supervised: impl FnOnce() -> bool,
) -> Option<&'static str> {
    if !matches!(launch.method, Method::Direct { .. }) {
        return Some("this copy does not update itself");
    }
    if launch.arguments.is_none() {
        return Some("this launch is not for the app");
    }
    if !newer(version, launch.running) {
        return Some("it is not newer");
    }
    if tried.is_some_and(|tried| !newer(version, tried)) {
        return Some("it was tried before");
    }
    // Asked last: it runs a program.
    supervised().then_some("systemd runs this copy")
}

/// Notes that `version` is being switched to. Once it runs, the note says
/// nothing new; if it never does, no launch tries it again.
pub fn note_tried(updates: &Path, version: &str) -> io::Result<()> {
    crate::durable::write(&updates.join(TRIED), version.as_bytes())
}

fn tried(updates: &Path) -> Option<String> {
    match fs::read_to_string(updates.join(TRIED)) {
        Ok(version) => Some(version.trim().to_owned()),
        Err(error) if error.kind() == ErrorKind::NotFound => None,
        Err(_) => Some(String::new()),
    }
}

/// Switches to the update waiting beside `program`'s folder, if this launch may:
/// `switch` then swaps it in and leaves the watcher behind. True when this process
/// must now quit. An error, like false, means that nothing changed.
pub fn apply(
    program: &Path,
    launch: &Launch,
    supervised: impl FnOnce() -> bool,
    switch: impl FnOnce(&Path, &[&str]) -> Result<()>,
) -> Result<bool> {
    let waiting = program
        .parent()
        .and_then(|folder| find(folder, launch.running));
    let Some((update, version)) = waiting else {
        return Ok(false);
    };
    let tried = tried(launch.updates);
    if let Some(why) = refusal(launch, &version, tried.as_deref(), supervised) {
        tracing::info!(%version, why, "the update goes on waiting");
        return Ok(false);
    }
    let Some(arguments) = launch.arguments else {
        bail!("this launch is not for the app");
    };
    let until = Instant::now() + PATIENCE;
    verify(&update, &version, launch.running, launch.key, Some(until))
        .wrap_err_with(|| format!("could not check Enbate7 {version}"))?;
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(update.join(CLAIMED))
        .wrap_err("another launch has this update")?;
    note_tried(launch.updates, &version).wrap_err("could not note the update's version")?;
    switch(&update, arguments)?;
    tracing::info!(%version, "switched to the update that was waiting");
    Ok(true)
}

#[cfg(all(test, unix))]
mod tests;
