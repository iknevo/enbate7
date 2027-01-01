//! Launches beside an installed version 1.0.0, with shell scripts for Enbate7.

use super::*;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::sync::Barrier;
use std::sync::atomic::{AtomicUsize, Ordering};

use ed25519_dalek::{Signer, SigningKey};

use crate::updater::install::{self, tests as installs};

struct Computer {
    root: PathBuf,
    folder: PathBuf,
    updates: PathBuf,
    key: String,
}

impl Computer {
    fn new(name: &str) -> Self {
        let (root, folder) = installs::installed(&format!("waiting-{name}"));
        let updates = root.join("updates");
        fs::create_dir(&updates).unwrap();
        let key = signing_key().verifying_key().to_bytes();
        Self {
            root,
            folder,
            updates,
            key: key.iter().map(|byte| format!("{byte:02x}")).collect(),
        }
    }

    /// Leaves a signed `version` that ends with `status` ready, as a check does.
    fn stage(&self, version: &str, status: u8) -> PathBuf {
        let archive = installs::release(&self.root, version, status);
        let update = install::prepare(&archive, version, &self.folder).unwrap();
        let sha256 = contents::sha256(&archive, None).unwrap();
        keep(&update, &archive, &sign(version, &sha256)).unwrap();
        // The next release is another file, not a change of this one.
        fs::remove_file(archive).unwrap();
        update
    }

    fn program(&self) -> PathBuf {
        self.folder.join(PROGRAM)
    }

    fn version(&self) -> String {
        installs::version(&self.folder)
    }

    fn launch_with(
        &self,
        running: &str,
        switch: impl FnOnce(&Path, &[&str]) -> Result<()>,
    ) -> Result<bool> {
        let launch = Launch {
            method: &direct(),
            arguments: Some(&["app", "--hidden"]),
            running,
            key: &self.key,
            updates: &self.updates,
        };
        apply(&self.program(), &launch, || false, switch)
    }

    /// Starts the installed 1.0.0 and, if it switches, waits for what its watcher
    /// opens, which adds to [`Self::opened`].
    fn launch(&self) -> Result<bool> {
        self.launch_with("1.0.0", |update, arguments| {
            installs::switch_and_wait(update, &self.program(), arguments, &self.root.join("log"));
            Ok(())
        })
    }

    fn opened(&self) -> String {
        fs::read_to_string(self.root.join("log")).unwrap_or_default()
    }

    fn finish(&self, running: &str) -> Option<Waiting> {
        install::finish_beside(&self.folder, running, &self.key)
    }
}

impl Drop for Computer {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

fn signing_key() -> SigningKey {
    SigningKey::from_bytes(&[7; 32])
}

fn sign(version: &str, sha256: &str) -> [u8; 64] {
    let message = format!("io.github.iknevo.oolha.release.v1\n{version}\n{FILE}\n{sha256}\n");
    signing_key().sign(message.as_bytes()).to_bytes()
}

fn direct() -> Method {
    Method::Direct {
        channel: "stable".into(),
    }
}

#[test]
fn the_next_launch_switches_to_the_update_and_opens_it_the_same_way() {
    let computer = Computer::new("works");
    let update = computer.stage("2.0.0", 0);
    assert_eq!(computer.version(), "enbate7 1.0.0\n");
    assert!(computer.launch().unwrap());
    assert_eq!(computer.opened(), "2.0.0 --hidden\n");
    assert_eq!(computer.version(), "enbate7 2.0.0\n");
    // The new version has nothing to switch to, and clears up after a while.
    assert!(!computer.launch_with("2.0.0", |_, _| panic!()).unwrap());
    assert!(computer.finish("2.0.0").is_none());
    assert!(!update.exists());
}

#[test]
fn an_update_that_cannot_start_gives_way_and_is_never_tried_again() {
    let computer = Computer::new("fails");
    computer.stage("2.0.0", 3);
    assert!(computer.launch().unwrap());
    assert_eq!(computer.opened(), "2.0.0 --hidden\n1.0.0 --hidden\n");
    assert_eq!(computer.version(), "enbate7 1.0.0\n");
    assert!(!computer.launch().unwrap());
    // The check finds the same release again, which Restart to Update offers.
    assert!(computer.finish("1.0.0").is_none());
    computer.stage("2.0.0", 3);
    for _ in 0..3 {
        assert!(!computer.launch().unwrap());
        assert_eq!(computer.finish("1.0.0").unwrap().version, "2.0.0");
    }
    assert_eq!(computer.opened(), "2.0.0 --hidden\n1.0.0 --hidden\n");
    // A newer one gets its own try.
    fs::remove_dir_all(computer.folder.with_file_name(format!("{PREFIX}2.0.0"))).unwrap();
    computer.stage("2.0.1", 0);
    assert!(computer.launch().unwrap());
    assert_eq!(computer.version(), "enbate7 2.0.1\n");
}

#[test]
fn a_crash_at_any_point_of_the_switch_is_not_repeated() {
    let computer = Computer::new("crash");
    let program = computer.program();
    // Before the swap, in the middle of it, and after it.
    for (crash, runs) in [(0, "1.0.0"), (1, "1.0.0"), (2, "2.0.0")] {
        let update = computer.stage("2.0.0", 0);
        let switched = computer.launch_with("1.0.0", |update, _| {
            if crash > 0 {
                fs::hard_link(&program, update.join(PREVIOUS))?;
            }
            if crash > 1 {
                fs::rename(update.join(UNPACKED).join(PROGRAM), &program)?;
            }
            bail!("the power went out")
        });
        assert!(switched.is_err());
        assert_eq!(computer.version(), format!("enbate7 {runs}\n"));
        assert!(!computer.launch().unwrap(), "{crash}");
        // What is left is cleared up, and unpacked again for Restart to Update.
        assert!(computer.finish("1.0.0").is_none());
        assert!(!update.exists());
        computer.stage("2.0.0", 0);
        assert!(!computer.launch().unwrap(), "{crash}");
        assert_eq!(computer.opened(), "");
        // For the next one: as if it had never been tried.
        fs::remove_file(computer.updates.join(TRIED)).unwrap();
    }
}

#[test]
fn launches_at_the_same_moment_switch_once() {
    let computer = Computer::new("together");
    computer.stage("2.0.0", 0);
    let (start, switches) = (Barrier::new(8), AtomicUsize::new(0));
    let applied: usize = std::thread::scope(|scope| {
        let launches: Vec<_> = (0..8)
            .map(|_| {
                scope.spawn(|| {
                    start.wait();
                    let applied = computer.launch_with("1.0.0", |_, _| {
                        switches.fetch_add(1, Ordering::SeqCst);
                        // One that starts during the swap leaves it alone too.
                        assert!(!computer.launch().unwrap());
                        Ok(())
                    });
                    usize::from(applied.unwrap_or(false))
                })
            })
            .collect();
        launches
            .into_iter()
            .map(|launch| launch.join().unwrap())
            .sum()
    });
    assert_eq!((applied, switches.into_inner()), (1, 1));
    assert_eq!(computer.opened(), "");
}

/// Everything is checked from disk again, so nobody gets in between.
#[test]
fn an_update_that_was_changed_while_it_waited_is_not_used() {
    type Change = Box<dyn Fn(&Path)>;
    let program = |update: &Path| update.join(UNPACKED).join(PROGRAM);
    let aside = |path: &Path| {
        let other = path.with_file_name("elsewhere");
        fs::rename(path, &other).unwrap();
        symlink(other, path).unwrap();
    };
    let mode = |path: &Path, mode| {
        fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
    };
    let changes: [(&str, Change); 13] = [
        (
            "another program",
            Box::new(move |update| fs::write(program(update), "#!/bin/sh\n").unwrap()),
        ),
        (
            "another release file",
            Box::new(|update: &Path| fs::write(update.join(RELEASE), "other").unwrap()),
        ),
        (
            "no release file",
            Box::new(|update: &Path| fs::remove_file(update.join(RELEASE)).unwrap()),
        ),
        (
            "someone else's signature",
            Box::new(|update: &Path| fs::write(update.join(READY), [7; 64]).unwrap()),
        ),
        (
            "an empty signature",
            Box::new(|update: &Path| fs::write(update.join(READY), "").unwrap()),
        ),
        (
            "a signature for another version",
            Box::new(|update: &Path| {
                let sha256 = contents::sha256(&update.join(RELEASE), None).unwrap();
                fs::write(update.join(READY), sign("2.0.1", &sha256)).unwrap();
            }),
        ),
        (
            "a linked program",
            Box::new(move |update| aside(&program(update))),
        ),
        (
            "a linked release file",
            Box::new(move |update| aside(&update.join(RELEASE))),
        ),
        (
            "a linked folder in it",
            Box::new(move |update| aside(&update.join("new"))),
        ),
        ("a linked folder", Box::new(aside)),
        (
            "a folder anyone can write",
            Box::new(move |update| mode(update, 0o777)),
        ),
        (
            "a program anyone can write",
            Box::new(move |update| mode(&program(update), 0o777)),
        ),
        (
            "a program folder anyone can write",
            Box::new(move |update| mode(&update.join(UNPACKED), 0o777)),
        ),
    ];
    for (name, change) in changes {
        let computer = Computer::new("changed");
        let update = computer.stage("2.0.0", 0);
        change(&update);
        assert!(computer.launch().is_err(), "{name}");
        assert_eq!(computer.opened(), "", "{name}");
        assert_eq!(computer.version(), "enbate7 1.0.0\n", "{name}");
        assert!(computer.finish("1.0.0").is_none(), "{name}");
    }
}

#[test]
fn a_folder_named_after_another_version_is_not_used() {
    let computer = Computer::new("renamed");
    let update = computer.stage("2.0.0", 0);
    fs::rename(
        update,
        computer.folder.with_file_name(format!("{PREFIX}3.0.0")),
    )
    .unwrap();
    assert!(computer.launch().is_err());
    assert_eq!(computer.version(), "enbate7 1.0.0\n");
    assert!(computer.finish("1.0.0").is_none());
}

#[test]
fn only_a_newer_update_that_is_ready_is_found() {
    let computer = Computer::new("found");
    let beside = |version: &str| computer.folder.with_file_name(format!("{PREFIX}{version}"));
    assert!(find(&computer.folder, "1.0.0").is_none());
    computer.stage("2.0.0", 0);
    computer.stage("1.10.0", 0);
    computer.stage("1.9.0", 0);
    // One that was never finished, or that `install.ps1` is working in.
    fs::create_dir(beside("3.0.0")).unwrap();
    fs::create_dir(beside("0f8fad5bd9cb469fa165")).unwrap();
    let found = |running| find(&computer.folder, running).map(|(_, version)| version);
    assert_eq!(found("1.0.0").as_deref(), Some("2.0.0"));
    fs::remove_file(beside("2.0.0").join(READY)).unwrap();
    assert_eq!(found("1.0.0").as_deref(), Some("1.10.0"));
    assert_eq!(found("1.10.0"), None);
    assert_eq!(found("0.0.0-dev-local"), None);
    // It stays offered, and only it stays.
    assert_eq!(computer.finish("1.0.0").unwrap().version, "1.10.0");
    let left = fs::read_dir(computer.folder.parent().unwrap()).unwrap();
    assert_eq!(left.count(), 2);
}

#[test]
fn a_check_that_takes_too_long_starts_the_version_here() {
    let computer = Computer::new("slow");
    let update = computer.stage("2.0.0", 0);
    let check = |until| verify(&update, "2.0.0", "1.0.0", &computer.key, until);
    assert!(check(Some(Instant::now())).is_err());
    assert!(check(None).is_ok());
    assert!(verify(&update, "2.0.0", "2.0.0", &computer.key, None).is_err());
}

#[test]
fn a_version_that_cannot_be_noted_is_not_switched_to() {
    let computer = Computer::new("unnoted");
    computer.stage("2.0.0", 0);
    fs::set_permissions(&computer.updates, fs::Permissions::from_mode(0o500)).unwrap();
    assert!(computer.launch().is_err());
    assert_eq!(computer.opened(), "");
    fs::set_permissions(&computer.updates, fs::Permissions::from_mode(0o700)).unwrap();
    // A note that can't be read counts too.
    fs::create_dir(computer.updates.join(TRIED)).unwrap();
    assert_eq!(tried(&computer.updates).as_deref(), Some(""));
}

#[test]
fn a_launch_only_switches_when_everything_allows_it() {
    let direct = direct();
    let others = [
        Method::Package("nix"),
        Method::DownloadOnly,
        Method::Source,
        Method::Unknown,
    ];
    let launch = |method, arguments| Launch {
        method,
        arguments,
        running: "1.0.0",
        key: "",
        updates: Path::new(""),
    };
    let app: Option<&'static [&'static str]> = Some(&["app"]);
    let allowed = |launch: &Launch, version, tried, supervised| {
        refusal(launch, version, tried, || supervised).is_none()
    };
    let usual = launch(&direct, app);
    assert!(allowed(&usual, "2.0.0", None, false));
    assert!(allowed(&usual, "2.0.0", Some("1.9.9"), false));
    for (version, tried, supervised) in [
        ("1.0.0", None, false),
        ("0.9.0", None, false),
        ("2.0.0", Some("2.0.0"), false),
        ("2.0.0", Some("2.0.1"), false),
        ("2.0.0", Some(""), false),
        ("2.0.0", Some("not a version"), false),
        ("2.0.0", None, true),
    ] {
        assert!(
            !allowed(&usual, version, tried, supervised),
            "{version} {tried:?} {supervised}"
        );
    }
    assert!(!allowed(&launch(&direct, None), "2.0.0", None, false));
    for method in &others {
        assert!(!allowed(&launch(method, app), "2.0.0", None, false));
    }
}

#[test]
fn only_opening_the_app_is_passed_on() {
    let given = |given: &[&str]| arguments(given.iter().map(OsString::from));
    assert_eq!(given(&[]), Some(&["app"][..]));
    assert_eq!(given(&["app"]), Some(&["app"][..]));
    assert_eq!(given(&["app", "--hidden"]), Some(&["app", "--hidden"][..]));
    for other in [
        &["service"][..],
        &["app", "--hidden", "--other"],
        &["app", "--", "--snap"],
        &["dictate"],
    ] {
        assert_eq!(given(other), None, "{other:?}");
    }
}

#[test]
fn only_someones_own_service_is_left_to_systemd() {
    let service = "0::/user.slice/user-1000.slice/user@1000.service/app.slice/dictation.service\n";
    assert!(own_service(service, Some("42"), 42));
    // Started by something in a service, such as a compositor.
    assert!(!own_service(service, Some("41"), 42));
    assert!(!own_service(service, None, 42));
    for app in [
        "0::/user.slice/user-1000.slice/user@1000.service/app.slice/app-enbate7@autostart.service\n",
        "0::/user.slice/user-1000.slice/user@1000.service/app.slice/app-gnome-enbate7-42.scope\n",
        "0::/user.slice/user-1000.slice/session-2.scope\n",
        "",
    ] {
        assert!(!own_service(app, Some("42"), 42), "{app}");
    }
}
