//! Enbate7's own releases: the latest one in the public `enbate7`
//! repository, as GitHub's API describes it. A check sends nothing but the
//! version asking. Unlike the release service, only a higher version is an
//! update, so a build newer than the last release is left alone.
//!
//! A Mac replaces itself, and so does a copy the Windows or Linux installer
//! made (`install.rs`), once Enbate7's own release key is found to have signed
//! the file. For any other copy the update is a link to the page with the
//! install command.

use std::path::Path;
use std::time::Duration;

use color_eyre::eyre::{Result, WrapErr, eyre};
use serde_json::Value;

use super::protocol::{Target, is_version_name};
use super::{Available, Method, Phase, Shared, StagedUpdate, lock, transport};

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
    })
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
    lock(&shared.core).last_check = Some(("stable".into(), std::time::Instant::now()));
    let release = parse(&cache.fetch(LATEST, &user_agent, updates, timeout)?, FILE)?;
    let offered = release.file.filter(|_| {
        let than = staged.map_or(crate::VERSION, |staged| &staged.version);
        newer(&release.version, than)
    });
    tracing::info!(latest = %release.version, ?method, ?offered, "checked for a new Enbate7");
    let Some(file) = offered else {
        if staged.is_some() {
            return Ok(Phase::Staged);
        }
        transport::prune(updates, None);
        return Ok(Phase::Idle);
    };
    if matches!(method, Method::Direct { .. }) {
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
        let next = super::adopt(shared, unpacked, file.sha256, &release.version);
        if next.is_none() && restarts_by_itself() {
            lock(&shared.core).finish_check(Phase::Staged);
            lock(&shared.core).request_restart(None)?;
        }
        return Ok(next.unwrap_or(Phase::Staged));
    }
    Ok(Phase::Available(Available::Download { url: SITE.into() }))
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
            assert!(
                parse(&release(tag, url, digest), "Enbate7.zip").is_err(),
                "{tag} {url} {digest}"
            );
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
