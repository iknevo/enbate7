//! Replacing Enbate7 on Windows and Linux, where `site/install.ps1` and
//! `site/install.sh` put it in one folder with its licence. An update is
//! unpacked beside that folder, and Restart to update swaps the program in it,
//! so shortcuts, menu entries, launch at login and the uninstaller keep
//! pointing at the same path. The old program waits in the update's folder
//! until the new one has run for a few seconds: one that fails to start gives
//! way to it. Any other copy of Enbate7 only links to the site.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Stdio;

use color_eyre::eyre::{Result, WrapErr, bail, eyre};

use super::Method;
use super::staging::{self, PREFIX};
use crate::desktop::background_process;

#[cfg(windows)]
const PROGRAM: &str = "Enbate7.exe";
#[cfg(not(windows))]
const PROGRAM: &str = "enbate7";
/// The replaced program, in the update's folder.
const PREVIOUS: &str = "previous";
/// What a release file unpacks to there: Linux's holds one folder, Windows's
/// only files.
const UNPACKED: &str = if cfg!(windows) { "new" } else { "new/enbate7" };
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
fn replaceable(folder: &Path) -> bool {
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
/// the update's folder.
pub fn stage(archive: &Path, version: &str) -> Result<PathBuf> {
    let folder =
        installed_folder().ok_or_else(|| eyre!("Enbate7 is not running from its own folder"))?;
    let update = prepare(archive, version, &folder)?;
    remove_updates(&folder, Some(&update));
    Ok(update)
}

fn prepare(archive: &Path, version: &str, folder: &Path) -> Result<PathBuf> {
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
    if !update.join(UNPACKED).join(PROGRAM).is_file() {
        bail!("the prepared update is no longer there");
    }
    swap(update, &program)?;
    if let Err(error) = open_after_quit(update, &program) {
        // The new program goes with the update's folder.
        put_back(update, &program);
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

fn open_after_quit(update: &Path, program: &Path) -> Result<()> {
    // Someone's own systemd unit starts Enbate7, and would end this opener with
    // the old process.
    #[cfg(target_os = "linux")]
    if crate::linux::service::supervised() {
        return crate::linux::service::schedule_restart();
    }
    let mut command = opener(std::process::id(), program, &update.join(PREVIOUS));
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

/// Waits for process `old`, opens `program`, and if that fails while
/// `previous` is still there ([`finish`] removes it), puts it back and opens
/// it instead. A program that quits normally in that time is left alone.
#[cfg(unix)]
fn opener(old: u32, program: &Path, previous: &Path) -> std::process::Command {
    let mut command = background_process::command("/bin/sh");
    command
        .args([
            "-c",
            "while kill -0 \"$ENBATE7_OLD\" 2>/dev/null; do sleep 0.2; done; \
             \"$ENBATE7_PROGRAM\" app && exit; \
             [ -f \"$ENBATE7_PREVIOUS\" ] || exit; \
             mv -f \"$ENBATE7_PREVIOUS\" \"$ENBATE7_PROGRAM\" && exec \"$ENBATE7_PROGRAM\" app",
        ])
        .env("ENBATE7_OLD", old.to_string())
        .env("ENBATE7_PROGRAM", program)
        .env("ENBATE7_PREVIOUS", previous);
    command
}

#[cfg(windows)]
fn opener(old: u32, program: &Path, previous: &Path) -> std::process::Command {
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
            "$old = Get-Process -Id $env:ENBATE7_OLD -ErrorAction SilentlyContinue; \
             if ($old -and -not $old.WaitForExit(300000)) { exit 1 }; \
             $new = Start-Process -FilePath $env:ENBATE7_PROGRAM -ArgumentList 'app' -PassThru; \
             if ($new) { \
               $null = $new.Handle; \
               if (-not $new.WaitForExit(60000) -or $new.ExitCode -eq 0) { exit } \
             }; \
             if (-not (Test-Path -LiteralPath $env:ENBATE7_PREVIOUS)) { exit }; \
             Move-Item -LiteralPath $env:ENBATE7_PREVIOUS -Destination $env:ENBATE7_PROGRAM -Force -ErrorAction Stop; \
             Start-Process -FilePath $env:ENBATE7_PROGRAM -ArgumentList 'app'",
        ])
        .env_remove("PSModulePath")
        .env("ENBATE7_OLD", old.to_string())
        .env("ENBATE7_PROGRAM", program)
        .env("ENBATE7_PREVIOUS", previous);
    command
}

/// This Enbate7 has run long enough to count as started: the one it replaced,
/// and any update that was never used, can go.
pub fn finish() {
    if let Some(folder) = installed_folder() {
        remove_updates(&folder, None);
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
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;
    use std::process::Command;

    /// A folder with version 1.0.0 installed in `opt/enbate7`.
    fn installed(name: &str) -> (PathBuf, PathBuf) {
        let root =
            std::env::temp_dir().join(format!("enbate7-install-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let folder = root.join("opt/enbate7");
        program(&folder, "1.0.0", 0);
        (root, folder)
    }

    /// A program that says it is `version`, and as `app` notes that it was
    /// opened and ends with `status`.
    fn program(folder: &Path, version: &str, status: u8) {
        fs::create_dir_all(folder).unwrap();
        let path = folder.join(PROGRAM);
        fs::write(
            &path,
            format!(
                "#!/bin/sh\n[ \"$1\" = app ] || {{ echo \"enbate7 {version}\"; exit; }}\n\
                 echo {version} >> \"$ENBATE7_TEST_LOG\"\nexit {status}\n"
            ),
        )
        .unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
        fs::write(folder.join("LICENSE"), version).unwrap();
    }

    fn release(root: &Path, version: &str, status: u8) -> PathBuf {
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

    fn version(folder: &Path) -> String {
        let output = Command::new(folder.join(PROGRAM)).output().unwrap();
        String::from_utf8(output.stdout).unwrap()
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
        let mut opener = opener(old.id(), &folder.join(PROGRAM), &staged.join(PREVIOUS))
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
