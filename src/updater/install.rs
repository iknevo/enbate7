//! Replacing Enbate7 on Windows and Linux, where `site/install.ps1` and
//! `site/install.sh` put it in one folder with its licence. An update is
//! unpacked beside that folder, and Restart to update, or the next launch
//! (`waiting.rs`), swaps the program in it, so shortcuts, menu entries, launch at
//! login and the uninstaller keep pointing at the same path. The old program
//! waits in the update's folder until the new one has run for a few seconds: one
//! that fails to start gives way to it. Any other copy of Enbate7 only links to
//! the site.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Stdio;

use color_eyre::eyre::{Result, WrapErr, bail, eyre};

use super::staging::{self, PREFIX};
use super::waiting::{self, Waiting};
use super::{Method, signature};
use crate::desktop::background_process;

#[cfg(windows)]
pub(super) const PROGRAM: &str = "Enbate7.exe";
#[cfg(not(windows))]
pub(super) const PROGRAM: &str = "enbate7";
/// The replaced program, in the update's folder.
pub(super) const PREVIOUS: &str = "previous";
/// What a release file unpacks to there: Linux's holds one folder, Windows's
/// only files.
pub(super) const UNPACKED: &str = if cfg!(windows) { "new" } else { "new/enbate7" };
const TEXTS: [&str; 2] = ["LICENSE", "THIRD_PARTY_NOTICES.md"];

/// The programs the installers make: today's, and the one from when Enbate7
/// was called Oolha, which goes on updating where it is.
fn standard_programs() -> Option<[PathBuf; 2]> {
    #[cfg(windows)]
    let (folder, former) = (dirs::data_local_dir()?.join("Programs"), "Oolha.exe");
    #[cfg(not(windows))]
    let (folder, former) = (dirs::home_dir()?.join(".local/opt"), "oolha");
    Some([PROGRAM, former].map(|program| {
        let name = program.trim_end_matches(".exe");
        folder.join(name).join(program)
    }))
}

/// This Enbate7's own program, when an installer put it where it runs.
fn installed_program() -> Option<PathBuf> {
    let running = std::env::current_exe().ok()?.canonicalize().ok()?;
    standard_programs()?.into_iter().find(|program| {
        program.canonicalize().is_ok_and(|path| path == running)
            && program.parent().is_some_and(replaceable)
    })
}

/// The installer's folder, when this Enbate7 runs from it.
fn installed_folder() -> Option<PathBuf> {
    Some(installed_program()?.parent()?.to_owned())
}

/// Whether this person, and nobody else, can replace what is in `folder`.
pub(super) fn replaceable(folder: &Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        // geteuid has no preconditions and does not mutate process state.
        let user = unsafe { libc::geteuid() };
        // A group may write it: Ubuntu gives everyone a group of their own,
        // and new folders are writable by it.
        user != 0
            && [Some(folder), folder.parent()]
                .into_iter()
                .flatten()
                .all(|path| {
                    fs::metadata(path)
                        .is_ok_and(|data| data.uid() == user && data.mode() & 0o002 == 0)
                })
    }
    // The person's own profile.
    #[cfg(not(unix))]
    folder.is_dir()
}

pub fn method() -> Method {
    match installed_folder() {
        Some(_) => Method::Direct {
            channel: "stable".into(),
        },
        None => Method::Unknown,
    }
}

/// Unpacks a release file whose signature was already checked, and returns
/// the update's folder, which the signature lets wait for the next launch.
pub fn stage(archive: &Path, version: &str, signature: &[u8]) -> Result<PathBuf> {
    let folder =
        installed_folder().ok_or_else(|| eyre!("Enbate7 is not running from its own folder"))?;
    let update = prepare(archive, version, &folder)?;
    remove_updates(&folder, Some(&update));
    if let Err(error) = waiting::keep(&update, archive, signature) {
        tracing::warn!(error = %format!("{error:#}"), "only Restart to Update can use this update");
    }
    Ok(update)
}

pub(super) fn prepare(archive: &Path, version: &str, folder: &Path) -> Result<PathBuf> {
    let update = folder.with_file_name(format!("{PREFIX}{version}"));
    if update.exists() {
        fs::remove_dir_all(&update).wrap_err("could not remove an earlier copy of the update")?;
    }
    fs::create_dir(&update)?;
    let program = update.join(UNPACKED).join(PROGRAM);
    let ready = unpack(archive, &update.join("new"))
        .and_then(|()| check_version(&program, version))
        .and_then(|()| Ok(crate::durable::sync_file(&program)?));
    if let Err(error) = ready {
        let _ = fs::remove_dir_all(&update);
        return Err(error);
    }
    Ok(update)
}

fn unpack(archive: &Path, into: &Path) -> Result<()> {
    fs::create_dir(into)?;
    #[cfg(windows)]
    let mut command = {
        let mut command = background_process::command("powershell.exe");
        command
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-Command",
                "$ErrorActionPreference = 'Stop'; $ProgressPreference = 'SilentlyContinue'; \
                 Expand-Archive -LiteralPath $env:ENBATE7_ARCHIVE -DestinationPath $env:ENBATE7_INTO",
            ])
            // A PowerShell 7 parent's module path breaks Windows PowerShell's
            // own modules.
            .env_remove("PSModulePath")
            .env("ENBATE7_ARCHIVE", archive)
            .env("ENBATE7_INTO", into);
        command
    };
    #[cfg(not(windows))]
    let mut command = {
        let mut command = background_process::command("tar");
        command.arg("-xzf").arg(archive).arg("-C").arg(into);
        command
    };
    let output = command
        .stdin(Stdio::null())
        .output()
        .wrap_err("could not unpack the update")?;
    if !output.status.success() {
        bail!(
            "could not unpack the update ({}): {}",
            output.status,
            String::from_utf8_lossy(&output.stderr).trim()
        );
    }
    Ok(())
}

/// Runs the unpacked program once, so one this system can't start, such as
/// for a missing library, is never swapped in.
fn check_version(program: &Path, version: &str) -> Result<()> {
    if !fs::symlink_metadata(program).is_ok_and(|data| data.is_file()) {
        bail!("the update has no {PROGRAM}");
    }
    let output = background_process::command(program)
        .arg("--version")
        .stdin(Stdio::null())
        .output()
        .wrap_err("could not start the update")?;
    let said = String::from_utf8_lossy(&output.stdout);
    if !output.status.success() || said.split_whitespace().last() != Some(version) {
        bail!(
            "the update did not say it is version {version} ({}): {}",
            output.status,
            String::from_utf8_lossy(&output.stderr).trim()
        );
    }
    Ok(())
}

/// Puts the new program in `folder` and keeps the old one. Neither system lets
/// a running program be written over, but both let it be renamed.
fn swap(update: &Path, program: &Path) -> Result<()> {
    let previous = update.join(PREVIOUS);
    // A second name for the old program leaves no moment without one.
    #[cfg(unix)]
    let kept = fs::hard_link(program, &previous);
    #[cfg(not(unix))]
    let kept = crate::durable::rename_atomic(program, &previous);
    kept.wrap_err("could not set the current Enbate7 aside")?;
    if let Err(error) = crate::durable::rename_atomic(&update.join(UNPACKED).join(PROGRAM), program)
    {
        put_back(update, program);
        return Err(error).wrap_err("could not put the new Enbate7 in place");
    }
    if let Some(folder) = program.parent() {
        let _ = crate::durable::sync_directory(folder);
    }
    Ok(())
}

fn put_back(update: &Path, program: &Path) {
    if let Err(error) = crate::durable::rename_atomic(&update.join(PREVIOUS), program) {
        tracing::error!(%error, "could not put the previous Enbate7 back");
    }
}

/// Swaps in the update and opens it once this process has quit, which the
/// caller must now do.
pub fn restart_into(update: &Path) -> Result<()> {
    let program =
        installed_program().ok_or_else(|| eyre!("Enbate7 is not running from its own folder"))?;
    switch(update, &program, &["app"])?;
    // If it can't start, no launch tries it again.
    let noted = super::updates_dir().and_then(|updates| {
        let version = update.file_name().and_then(|name| name.to_str());
        match version.and_then(|name| name.strip_prefix(PREFIX)) {
            Some(version) => Ok(waiting::note_tried(&updates, version)?),
            None => Ok(()),
        }
    });
    if let Err(error) = noted {
        tracing::warn!(%error, "could not note the update's version");
    }
    Ok(())
}

/// Switches to an update that waits beside this Enbate7, before anything else
/// starts. True when this process must now quit; otherwise it goes on as it is.
pub fn apply_at_launch(method: &Method) -> bool {
    let (Some(program), Ok(updates)) = (installed_program(), super::updates_dir()) else {
        return false;
    };
    let launch = waiting::Launch {
        method,
        arguments: waiting::arguments(std::env::args_os().skip(1)),
        running: crate::VERSION,
        key: signature::KEY,
        updates: &updates,
    };
    let applied = waiting::apply(&program, &launch, supervised, |update, arguments| {
        #[cfg(windows)]
        keep_own_number();
        switch(update, &program, arguments)
    });
    applied.unwrap_or_else(|error| {
        tracing::warn!(error = %format!("{error:#}"), "the update that waits was not used");
        false
    })
}

/// Whether systemd would end the watcher an update leaves behind.
fn supervised() -> bool {
    #[cfg(target_os = "linux")]
    {
        waiting::own_service(
            &fs::read_to_string("/proc/self/cgroup").unwrap_or_default(),
            std::env::var("SYSTEMD_EXEC_PID").ok().as_deref(),
            std::process::id(),
        ) || crate::linux::service::supervised()
    }
    #[cfg(not(target_os = "linux"))]
    false
}

/// Keeps this process's number from going to another program for as long as the
/// opener runs, which inherits this handle. At a launch this process is gone
/// before PowerShell has looked for it, and it would wait for the wrong one.
#[cfg(windows)]
fn keep_own_number() {
    use windows_sys::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};
    // SAFETY: an inheritable handle to this process, which closes as it exits.
    unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 1, std::process::id()) };
}

/// Swaps in the update and leaves the process behind that opens it with
/// `arguments` once this one has quit.
fn switch(update: &Path, program: &Path, arguments: &[&str]) -> Result<()> {
    if !update.join(UNPACKED).join(PROGRAM).is_file() {
        bail!("the prepared update is no longer there");
    }
    swap(update, program)?;
    if let Err(error) = open_after_quit(update, program, arguments) {
        // The new program goes with the update's folder.
        put_back(update, program);
        return Err(error);
    }
    for text in TEXTS {
        if let Err(error) = crate::durable::rename_atomic(
            &update.join(UNPACKED).join(text),
            &program.with_file_name(text),
        ) {
            tracing::warn!(%error, text, "could not update a licence file");
        }
    }
    Ok(())
}

fn open_after_quit(update: &Path, program: &Path, arguments: &[&str]) -> Result<()> {
    // Someone's own systemd unit starts Enbate7, and would end this opener with
    // the old process.
    #[cfg(target_os = "linux")]
    if crate::linux::service::supervised() {
        return crate::linux::service::schedule_restart();
    }
    let mut command = opener(
        std::process::id(),
        program,
        &update.join(PREVIOUS),
        arguments,
    );
    if let Some(home) = dirs::home_dir() {
        command.current_dir(home);
    }
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(unix)]
    let opened = {
        use std::os::unix::process::CommandExt;
        // Ctrl-C in the terminal Enbate7 was opened from is not for this.
        command.process_group(0).spawn()
    };
    #[cfg(windows)]
    let opened = {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
        const CREATE_BREAKAWAY_FROM_JOB: u32 = 0x0100_0000;
        let flags = CREATE_NO_WINDOW | CREATE_NEW_PROCESS_GROUP;
        // Out of any job that ends with Enbate7, when the job allows it.
        command
            .creation_flags(flags | CREATE_BREAKAWAY_FROM_JOB)
            .spawn()
            .or_else(|_| command.creation_flags(flags).spawn())
    };
    opened.wrap_err("could not schedule the updated Enbate7")?;
    Ok(())
}

/// Waits for process `old`, opens `program` with `arguments`, and if that fails
/// while `previous` is still there ([`finish`] removes it), puts it back and
/// opens it instead. A program that quits normally in that time is left alone.
#[cfg(unix)]
fn opener(old: u32, program: &Path, previous: &Path, arguments: &[&str]) -> std::process::Command {
    let mut command = background_process::command("/bin/sh");
    command
        .args([
            "-c",
            "while kill -0 \"$ENBATE7_OLD\" 2>/dev/null; do sleep 0.2; done; \
             \"$ENBATE7_PROGRAM\" \"$@\" && exit; \
             [ -f \"$ENBATE7_PREVIOUS\" ] || exit; \
             mv -f \"$ENBATE7_PREVIOUS\" \"$ENBATE7_PROGRAM\" && exec \"$ENBATE7_PROGRAM\" \"$@\"",
            "enbate7",
        ])
        .args(arguments)
        .env("ENBATE7_OLD", old.to_string())
        .env("ENBATE7_PROGRAM", program)
        .env("ENBATE7_PREVIOUS", previous);
    command
}

#[cfg(windows)]
fn opener(old: u32, program: &Path, previous: &Path, arguments: &[&str]) -> std::process::Command {
    let mut command = background_process::command("powershell.exe");
    command
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-WindowStyle",
            "Hidden",
            "-Command",
            // Asked through the handle: the exited process stays listed while
            // this holds one. Reading it early keeps the new one's exit code.
            // Putting the old program back is tried for 30 seconds: a virus
            // scan or a second copy can hold the file, and nothing tries later.
            "$old = Get-Process -Id $env:ENBATE7_OLD -ErrorAction SilentlyContinue; \
             if ($old -and -not $old.WaitForExit(300000)) { exit 1 }; \
             $new = Start-Process -FilePath $env:ENBATE7_PROGRAM -ArgumentList $env:ENBATE7_ARGUMENTS -PassThru; \
             if ($new) { \
               $null = $new.Handle; \
               if (-not $new.WaitForExit(60000) -or $new.ExitCode -eq 0) { exit } \
             }; \
             if (-not (Test-Path -LiteralPath $env:ENBATE7_PREVIOUS)) { exit }; \
             for ($tries = 1; $true; $tries++) { \
               try { \
                 Move-Item -LiteralPath $env:ENBATE7_PREVIOUS -Destination $env:ENBATE7_PROGRAM -Force -ErrorAction Stop; \
                 break \
               } catch { \
                 if ($tries -ge 60) { exit 1 }; \
                 Start-Sleep -Milliseconds 500 \
               } \
             }; \
             Start-Process -FilePath $env:ENBATE7_PROGRAM -ArgumentList $env:ENBATE7_ARGUMENTS",
        ])
        .env_remove("PSModulePath")
        .env("ENBATE7_ARGUMENTS", arguments.join(" "))
        .env("ENBATE7_OLD", old.to_string())
        .env("ENBATE7_PROGRAM", program)
        .env("ENBATE7_PREVIOUS", previous);
    command
}

/// This Enbate7 has run long enough to count as started: the one it replaced,
/// and any update that can't be used any more, can go. Returns the update that
/// still waits, so it is offered without being unpacked again.
pub fn finish() -> Option<Waiting> {
    finish_beside(&installed_folder()?, crate::VERSION, signature::KEY)
}

pub(super) fn finish_beside(folder: &Path, running: &str, key: &str) -> Option<Waiting> {
    let found = waiting::find(folder, running);
    remove_updates(folder, found.as_ref().map(|(update, _)| update.as_path()));
    let (update, version) = found?;
    match waiting::verify(&update, &version, running, key, None) {
        Ok(sha256) => Some(Waiting {
            folder: update,
            version,
            sha256,
        }),
        Err(error) => {
            tracing::warn!(error = %format!("{error:#}"), "the update that waited is not usable");
            remove_updates(folder, None);
            None
        }
    }
}

fn remove_updates(folder: &Path, keep: Option<&Path>) {
    for failure in staging::remove_beside(folder, keep) {
        tracing::warn!(
            error = %failure.error,
            path = %failure.path.display(),
            "could not remove an earlier Enbate7 update"
        );
    }
}

/// The tests stand in for Enbate7 with shell scripts.
#[cfg(all(test, unix))]
pub(super) mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;
    use std::process::Command;

    /// A folder with version 1.0.0 installed in `opt/enbate7`.
    pub fn installed(name: &str) -> (PathBuf, PathBuf) {
        let root =
            std::env::temp_dir().join(format!("enbate7-install-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let folder = root.join("opt/enbate7");
        program(&folder, "1.0.0", 0);
        (root, folder)
    }

    /// A program that says it is `version`, and as `app` notes that it was
    /// opened, with what else it was given, and ends with `status`.
    fn program(folder: &Path, version: &str, status: u8) {
        fs::create_dir_all(folder).unwrap();
        let path = folder.join(PROGRAM);
        fs::write(
            &path,
            format!(
                "#!/bin/sh\n[ \"$1\" = app ] || {{ echo \"enbate7 {version}\"; exit; }}\n\
                 shift; echo {version} \"$@\" >> \"$ENBATE7_TEST_LOG\"\nexit {status}\n"
            ),
        )
        .unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
        fs::write(folder.join("LICENSE"), version).unwrap();
    }

    pub fn release(root: &Path, version: &str, status: u8) -> PathBuf {
        program(&root.join("release/enbate7"), version, status);
        let archive = root.join("enbate7.tar.gz");
        let made = Command::new("tar")
            .arg("-czf")
            .arg(&archive)
            .arg("-C")
            .arg(root.join("release"))
            .arg("enbate7")
            .status()
            .unwrap();
        assert!(made.success());
        archive
    }

    pub fn version(folder: &Path) -> String {
        let output = Command::new(folder.join(PROGRAM)).output().unwrap();
        String::from_utf8(output.stdout).unwrap()
    }

    /// Swaps `staged` in and has its watcher open it after a process that is gone,
    /// as at a launch.
    pub fn switch_and_wait(staged: &Path, program: &Path, arguments: &[&str], log: &Path) {
        swap(staged, program).unwrap();
        let mut old = Command::new("true").spawn().unwrap();
        old.wait().unwrap();
        opener(old.id(), program, &staged.join(PREVIOUS), arguments)
            .env("ENBATE7_TEST_LOG", log)
            .status()
            .unwrap();
    }

    /// Swaps in a release that ends with `status`, and returns the versions
    /// that were opened, in order.
    fn update(name: &str, status: u8) -> (PathBuf, PathBuf, String) {
        let (root, folder) = installed(name);
        let staged = prepare(&release(&root, "2.0.0", status), "2.0.0", &folder).unwrap();
        assert_eq!(version(&folder), "enbate7 1.0.0\n", "only a restart swaps");
        swap(&staged, &folder.join(PROGRAM)).unwrap();
        assert_eq!(version(&folder), "enbate7 2.0.0\n");
        let log = root.join("log");
        let mut old = Command::new("sleep").arg("0.3").spawn().unwrap();
        let mut opener = opener(
            old.id(),
            &folder.join(PROGRAM),
            &staged.join(PREVIOUS),
            &["app"],
        )
        .env("ENBATE7_TEST_LOG", &log)
        .spawn()
        .unwrap();
        std::thread::sleep(std::time::Duration::from_millis(100));
        assert!(!log.exists(), "it waits for the old Enbate7 to quit");
        old.wait().unwrap();
        opener.wait().unwrap();
        (root, folder, fs::read_to_string(log).unwrap())
    }

    #[test]
    fn a_new_version_takes_the_old_ones_place_and_opens() {
        let (root, folder, opened) = update("works", 0);
        assert_eq!(opened, "2.0.0\n");
        assert_eq!(version(&folder), "enbate7 2.0.0\n");
        remove_updates(&folder, None);
        let left: Vec<_> = fs::read_dir(root.join("opt")).unwrap().flatten().collect();
        assert_eq!(left.len(), 1, "{left:?}");
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn a_new_version_that_fails_to_start_gives_way_to_the_old_one() {
        let (root, folder, opened) = update("fails", 3);
        assert_eq!(opened, "2.0.0\n1.0.0\n");
        assert_eq!(version(&folder), "enbate7 1.0.0\n");
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn a_failed_swap_leaves_the_old_version_in_place() {
        let (root, folder) = installed("swap");
        let staged = prepare(&release(&root, "2.0.0", 0), "2.0.0", &folder).unwrap();
        fs::remove_file(staged.join(UNPACKED).join(PROGRAM)).unwrap();
        assert!(swap(&staged, &folder.join(PROGRAM)).is_err());
        assert_eq!(version(&folder), "enbate7 1.0.0\n");
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn a_file_that_is_not_the_release_leaves_nothing_behind() {
        let (root, folder) = installed("refused");
        let archive = release(&root, "2.0.0", 0);
        assert!(prepare(&archive, "2.0.1", &folder).is_err());
        fs::write(&archive, "not an archive").unwrap();
        assert!(prepare(&archive, "2.0.0", &folder).is_err());
        assert_eq!(fs::read_dir(root.join("opt")).unwrap().count(), 1);
        assert_eq!(version(&folder), "enbate7 1.0.0\n");
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn a_folder_anyone_can_write_is_not_replaced() {
        let (root, folder) = installed("shared");
        let mode = |mode| fs::set_permissions(&folder, fs::Permissions::from_mode(mode)).unwrap();
        mode(0o775);
        assert!(replaceable(&folder));
        mode(0o777);
        assert!(!replaceable(&folder));
        assert!(!replaceable(Path::new("/usr/bin")));
        let _ = fs::remove_dir_all(root);
    }
}
