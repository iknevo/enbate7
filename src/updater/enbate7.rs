//! Enbate7's own releases: the latest one in the public `enbate7`
//! repository, as GitHub's API describes it. A check sends nothing but the
//! version asking. Only a higher version is an update, so a build newer than the last release is left alone.
//!
//! A Mac replaces itself, and so does a copy the Windows or Linux installer
//! made (`install.rs`), once Enbate7's own release key is found to have signed
//! the file. For any other copy the update is a link to the page with the
//! install command.
//!
//! The same answer says what the release changes, one line starting with `- `
//! for each change. Those lines are shown with Restart to update. A release
//! without them is still an update.

use std::path::Path;
use std::time::Duration;

use color_eyre::eyre::{Result, WrapErr, eyre};
use serde_json::Value;

use super::transport::Target;
use super::{Method, Phase, Shared, StagedUpdate, lock, notes, transport};
use crate::desktop::host::UpdateNotes;

/// The releases and the key that signs them, in a build for the update check in
/// CI (`.github/workflows/installers.yml`). Such a build also restarts into an
/// update by itself. Named when it is built, so no published Enbate7 can be
/// pointed elsewhere.
pub(super) const TEST: Option<(&str, &str)> = match (
    option_env!("ENBATE7_TEST_LATEST"),
    option_env!("ENBATE7_TEST_KEY"),
) {
    (Some(latest), Some(key)) => Some((latest, key)),
    _ => None,
};
const LATEST: &str = match TEST {
    Some((latest, _)) => latest,
    None => "https://api.github.com/repos/iknevo/enbate7/releases/latest",
};
/// Where every file of a release is downloaded from.
const FILES: &str = match option_env!("ENBATE7_TEST_FILES") {
    Some(files) if TEST.is_some() => files,
    _ => "https://github.com/iknevo/enbate7/releases/download/",
};
/// Where every release has its own page.
const PAGES: &str = "https://github.com/iknevo/enbate7/releases/tag/";
/// The site's install commands.
const SITE: &str = "https://iknevo.github.io/enbate7/#download";
pub(super) const CHECK_INTERVAL: Duration = Duration::from_secs(24 * 60 * 60);

#[cfg(target_os = "macos")]
pub(super) const FILE: &str = "Enbate7-macos-arm64.zip";
#[cfg(target_os = "windows")]
pub(super) const FILE: &str = "Enbate7-windows-x64.zip";
#[cfg(target_os = "linux")]
pub(super) const FILE: &str = "enbate7-linux-x64.tar.gz";

#[derive(Debug, Eq, PartialEq)]
struct Release {
    version: String,
    /// The file for this system; a release may leave one out.
    file: Option<Target>,
    /// Its signature by Enbate7's release key, which the Mac app doesn't need.
    signature: Option<Target>,
    /// What it changes, as plain text from the network. Often empty.
    changes: Vec<String>,
}

impl Release {
    fn notes(&self) -> Option<UpdateNotes> {
        let url = release_page(&self.version).filter(|_| !self.changes.is_empty())?;
        Some(UpdateNotes {
            items: self.changes.clone(),
            url,
        })
    }
}

/// The page of `version`'s release, made from the version alone. None for a
/// version that is not a plain `major.minor.patch`, which no release has.
pub fn release_page(version: &str) -> Option<String> {
    notes::is_stable_version(version).then(|| format!("{PAGES}v{version}"))
}

/// The lines of a release's description that start with `- `. Anything else in
/// it is left out, and a description that can't be read has none.
fn changes(body: &Value) -> Vec<String> {
    let lines = body.as_str().unwrap_or_default().lines();
    notes::plain_items(lines.filter_map(|line| line.trim().strip_prefix("- ")))
}

/// Reads GitHub's description of a release, taking `file` only from the
/// release's own address and with the SHA-256 GitHub computed.
fn parse(text: &str, file: &str) -> Result<Release> {
    let release: Value = serde_json::from_str(text).wrap_err("the release is not JSON")?;
    let tag = release["tag_name"]
        .as_str()
        .ok_or_else(|| eyre!("the release has no tag"))?;
    let version = tag.strip_prefix('v').unwrap_or(tag);
    if numbers(version).is_none() || !is_version_name(version) {
        return Err(eyre!("the release's version {version:?} is not usable"));
    }
    let find = |file: &str| {
        let asset = release["assets"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|asset| asset["name"] == file && asset["state"] == "uploaded");
        asset
            .map(|asset| {
                let sha256 = asset["digest"]
                    .as_str()
                    .and_then(|digest| digest.strip_prefix("sha256:"))
                    .filter(|sha| sha.len() == 64 && sha.bytes().all(|b| b.is_ascii_hexdigit()));
                let url = format!("{FILES}{tag}/{file}");
                match (asset["size"].as_u64(), sha256) {
                    (Some(size), Some(sha256)) if asset["browser_download_url"] == url => {
                        Ok(Target {
                            url,
                            size,
                            sha256: sha256.to_ascii_lowercase(),
                        })
                    }
                    _ => Err(eyre!("the release's {file} is not usable")),
                }
            })
            .transpose()
    };
    Ok(Release {
        version: version.to_owned(),
        file: find(file)?,
        signature: find(&format!("{file}.sig"))?,
        changes: changes(&release["body"]),
    })
}

/// A version also names the folder an update is unpacked into, so it must be a
/// safe file name: 1–128 ASCII letters, digits, `.`, `-`, `+`, or `_`, not
/// starting with a dot.
fn is_version_name(text: &str) -> bool {
    (1..=128).contains(&text.len())
        && !text.starts_with('.')
        && text
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-' | b'+' | b'_'))
}

/// A plain `major.minor.patch`.
pub(super) fn numbers(version: &str) -> Option<[u64; 3]> {
    let parts = version
        .split('.')
        .map(|part| part.parse().ok())
        .collect::<Option<Vec<u64>>>()?;
    parts.try_into().ok()
}

pub(super) fn newer(offered: &str, running: &str) -> bool {
    matches!((numbers(offered), numbers(running)), (Some(offered), Some(running)) if offered > running)
}

pub(super) fn check(
    shared: &Shared,
    method: &Method,
    cache: &mut transport::ManifestCache,
    updates: &Path,
    staged: Option<&StagedUpdate>,
    timeout: Duration,
) -> Result<Phase> {
    let user_agent = format!("enbate7/{}", crate::VERSION);
    lock(&shared.core).checked = true;
    let release = parse(&cache.fetch(LATEST, &user_agent, updates, timeout)?, FILE)?;
    let notes = release.notes();
    let offered = release.file.filter(|_| {
        let than = staged.map_or(crate::VERSION, |staged| &staged.version);
        newer(&release.version, than)
    });
    tracing::info!(latest = %release.version, ?method, ?offered, "checked for a new Enbate7");
    let Some(file) = offered else {
        if staged.is_some() {
            // An update that an earlier launch left waiting has no notes yet.
            lock(&shared.core).add_notes(&release.version, notes);
            return Ok(Phase::Staged);
        }
        transport::prune(updates, None);
        return Ok(Phase::Idle);
    };
    if *method == Method::Direct {
        lock(&shared.core).begin_download();
        transport::prune(updates, Some(&file.sha256));
        #[cfg(not(target_os = "macos"))]
        let signature = verify_signature(
            shared,
            &release.version,
            &file,
            release.signature,
            &user_agent,
            updates,
        )
        .wrap_err_with(|| format!("Enbate7 {} can't be trusted", release.version))?;
        let archive = transport::download(
            &file.url,
            &user_agent,
            &file,
            updates,
            Some(&shared.canceled),
        )?;
        #[cfg(target_os = "macos")]
        let unpacked = super::platform::stage(&archive, &release.version);
        #[cfg(not(target_os = "macos"))]
        let unpacked = super::install::stage(&archive, &release.version, &signature)
            .map(super::platform::Staged);
        let unpacked =
            unpacked.wrap_err_with(|| format!("could not stage Enbate7 {}", release.version))?;
        let next = super::adopt(shared, unpacked, &release.version, notes);
        if next.is_none() && restarts_by_itself() {
            lock(&shared.core).finish_check(Phase::Staged);
            lock(&shared.core).request_restart(None)?;
        }
        return Ok(next.unwrap_or(Phase::Staged));
    }
    Ok(Phase::Available { url: SITE.into() })
}

/// Whether this is the update check's build, which restarts into an update
/// without a click unless the check has it wait for the next launch.
fn restarts_by_itself() -> bool {
    TEST.is_some() && std::env::var_os("ENBATE7_TEST_WAIT").is_none()
}

/// Refuses `file` before it is even downloaded, unless Enbate7's release key
/// signed it as this version's. Returns the signature.
#[cfg(not(target_os = "macos"))]
fn verify_signature(
    shared: &Shared,
    version: &str,
    file: &Target,
    signature: Option<Target>,
    user_agent: &str,
    updates: &Path,
) -> Result<Vec<u8>> {
    let signature = signature
        .filter(|signature| signature.size == 64)
        .ok_or_else(|| eyre!("its {FILE} has no signature"))?;
    let path = transport::download(
        &signature.url,
        user_agent,
        &signature,
        updates,
        Some(&shared.canceled),
    )?;
    let signature = std::fs::read(path)?;
    super::signature::verify(version, FILE, &file.sha256, &signature)?;
    Ok(signature)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHA: &str = "ba0d1b48e78fe83164ad2b074a7ebbd99947a7f2a4ee01d9c9122b66818483d3";

    fn release(tag: &str, url: &str, digest: &str) -> String {
        serde_json::json!({
            "tag_name": tag,
            "assets": [
                { "name": "SHA256SUMS", "size": 265, "state": "uploaded" },
                {
                    "name": "Enbate7.zip",
                    "size": 51_807_231,
                    "state": "uploaded",
                    "digest": digest,
                    "browser_download_url": url,
                },
            ],
        })
        .to_string()
    }

    #[test]
    fn versions_are_safe_names() {
        for valid in [crate::VERSION, "2.4.0", "2.4.0-beta.1", "0.0.0-dev-40"] {
            assert!(is_version_name(valid), "{valid}");
        }
        for unsafe_name in ["", ".", "..", ".hidden", "a/b", "a b", "a\\b", "2.4.0\n"] {
            assert!(!is_version_name(unsafe_name), "{unsafe_name:?}");
        }
    }

    #[test]
    fn a_release_names_its_version_and_this_systems_file() {
        let url = format!("{FILES}v3.9.2/Enbate7.zip");
        let text = release("v3.9.2", &url, &format!("sha256:{SHA}"));
        let found = parse(&text, "Enbate7.zip").unwrap();
        assert_eq!(found.version, "3.9.2");
        let file = found.file.unwrap();
        assert_eq!((file.url, file.size), (url, 51_807_231));
        assert_eq!(file.sha256, SHA);
        assert_eq!(found.signature, None);
        // A release without this system's file offers it nothing.
        assert_eq!(parse(&text, "Other.zip").unwrap().file, None);
    }

    /// The release above with `body` as its description.
    fn described(body: Value) -> String {
        let url = format!("{FILES}v3.9.2/Enbate7.zip");
        let text = release("v3.9.2", &url, &format!("sha256:{SHA}"));
        let mut release: Value = serde_json::from_str(&text).unwrap();
        release["body"] = body;
        release.to_string()
    }

    #[test]
    fn a_releases_bullets_are_its_notes() {
        let long = "é".repeat(300);
        let body = format!(
            "- Press a word to fix it\r\n  - Quieter\u{7}start \r\n\r\n- Press a word to fix it\r\n\
             - \r\n- \u{1b}\r\n-No space\r\n* A star\r\n- <b>Plain</b> [text](https://example.com)\r\n\
             - {long}\r\n\r\nTo install, open the site - it has the command.\r\n"
        );
        let found = parse(&described(body.into()), "Enbate7.zip").unwrap();
        let notes = found.notes().unwrap();
        assert_eq!(
            notes.items,
            [
                "Press a word to fix it",
                "Quieterstart",
                "<b>Plain</b> [text](https://example.com)",
                &"é".repeat(200),
            ]
        );
        assert_eq!(
            notes.url,
            "https://github.com/iknevo/enbate7/releases/tag/v3.9.2"
        );

        let many: String = (0..60).map(|n| format!("- Change {n}\n")).collect();
        let found = parse(&described(many.into()), "Enbate7.zip").unwrap();
        assert_eq!(found.changes.len(), 40);
        assert_eq!(found.changes[39], "Change 39");
    }

    #[test]
    fn a_release_without_bullets_is_still_an_update() {
        let text = described(Value::Null);
        let mut missing: Value = serde_json::from_str(&text).unwrap();
        missing.as_object_mut().unwrap().remove("body");
        let bodies = [
            Value::Null,
            42.into(),
            serde_json::json!(["- One"]),
            "".into(),
            "To install, open the site.".into(),
        ];
        let texts = bodies.map(described).into_iter();
        for text in texts.chain([missing.to_string()]) {
            let found = parse(&text, "Enbate7.zip").unwrap();
            assert_eq!(found.version, "3.9.2", "{text}");
            assert!(found.file.is_some(), "{text}");
            assert_eq!(found.notes(), None, "{text}");
        }
    }

    #[test]
    fn only_a_plain_version_has_a_release_page() {
        assert_eq!(
            release_page("4.4.0").as_deref(),
            Some("https://github.com/iknevo/enbate7/releases/tag/v4.4.0")
        );
        for version in [
            "0.0.0-dev-local-abc1234",
            "4.4",
            "4.4.0-beta.1",
            "+4.4.0",
            "v4.4.0",
            "",
        ] {
            assert_eq!(release_page(version), None, "{version}");
        }
    }

    #[test]
    fn a_file_from_elsewhere_or_without_its_sha256_is_refused() {
        let good = format!("{FILES}v3.9.2/Enbate7.zip");
        let digest = format!("sha256:{SHA}");
        for (tag, url, digest) in [
            ("v3.9.2", "https://example.com/Enbate7.zip", digest.as_str()),
            ("v3.9.2", &good, ""),
            ("v3.9.2", &good, "sha256:123"),
            ("v3.9.3", &good, &digest),
            ("latest", &good, &digest),
            ("v../../x", &good, &digest),
        ] {
            let text = release(tag, url, digest);
            assert!(parse(&text, "Enbate7.zip").is_err(), "{tag} {url} {digest}");
            // Notes don't make up for it.
            let mut noted: Value = serde_json::from_str(&text).unwrap();
            noted["body"] = "- One".into();
            assert!(parse(&noted.to_string(), "Enbate7.zip").is_err());
        }
        assert!(parse("<html>", "Enbate7.zip").is_err());
        assert!(parse("{}", "Enbate7.zip").is_err());
    }

    #[test]
    fn only_a_higher_version_is_an_update() {
        assert!(newer("3.9.3", "3.9.2"));
        assert!(newer("3.10.0", "3.9.9"));
        assert!(newer("4.0.0", "3.10.1"));
        assert!(!newer("3.9.2", "3.9.2"));
        assert!(!newer("3.9.2", "3.10.0"));
        assert!(!newer("3.9.3", "0.0.0-dev-local"));
    }
}
