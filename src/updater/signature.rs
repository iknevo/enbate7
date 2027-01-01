//! Whether Enbate7's own release key signed a Windows or Linux file.
//! `scripts/release-key.sh` signs the version, the file's name and its
//! SHA-256 together when a release is made, so neither GitHub nor anyone who
//! gets into the account can offer another file, or an old one as new.

use color_eyre::eyre::{Result, WrapErr, eyre};

/// The public half of the key, unless this is a build for the update check in
/// CI, which trusts the throwaway key its own releases are signed with.
pub(super) const KEY: &str = match super::enbate7::TEST {
    Some((_, key)) => key,
    None => include_str!("../../app/enbate7-release-key.txt"),
};

pub fn verify(version: &str, file: &str, sha256: &str, signature: &[u8]) -> Result<()> {
    verify_with(KEY, version, file, sha256, signature)
}

/// [`verify`] with `key` as the public half, which the tests replace.
pub(super) fn verify_with(
    key: &str,
    version: &str,
    file: &str,
    sha256: &str,
    signature: &[u8],
) -> Result<()> {
    use ed25519_dalek::{Signature, VerifyingKey};
    let key = bytes(key.trim()).ok_or_else(|| eyre!("the release key is malformed"))?;
    let signature = Signature::from_slice(signature).wrap_err("the signature is malformed")?;
    let message = format!("io.github.iknevo.oolha.release.v1\n{version}\n{file}\n{sha256}\n");
    VerifyingKey::from_bytes(&key)
        .wrap_err("the release key is malformed")?
        .verify_strict(message.as_bytes(), &signature)
        .wrap_err("Enbate7's release key did not sign it")
}

fn bytes(hex: &str) -> Option<[u8; 32]> {
    let mut bytes = [0; 32];
    if hex.len() != 64 || !hex.is_ascii() {
        return None;
    }
    for (index, byte) in bytes.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&hex[index * 2..index * 2 + 2], 16).ok()?;
    }
    Some(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    const FILE: &str = "oolha-linux-x64.tar.gz";
    const SHA: &str = "5891b5b522d5df086d0ff0b110fbd9d21bb4fc7163af34d08286a2e846f6be03";

    /// Made by `scripts/release-key.sh` with a key that was then thrown away.
    #[test]
    fn only_the_signed_version_file_and_bytes_pass() {
        let key = "9bccf8c2a52098a61ff1806cd3f369a0f1091e31766e269a09c7b705ac074b58\n";
        let signature = [
            bytes("a8414bbcf34ebad0805bde4e0eaa65144034240b9ce23c4ac5c902599daf7608").unwrap(),
            bytes("152341ffc636893f9d570d881eb238ad713114c27cb6d818a6593c1e5604050b").unwrap(),
        ]
        .concat();
        let check = |version, file, sha: &str| verify_with(key, version, file, sha, &signature);
        assert!(check("9.9.9", FILE, SHA).is_ok());
        assert!(check("9.9.10", FILE, SHA).is_err());
        assert!(check("9.9.9", "Oolha-windows-x64.zip", SHA).is_err());
        assert!(check("9.9.9", FILE, &"0".repeat(64)).is_err());
        assert!(verify_with(key, "9.9.9", FILE, SHA, &signature[1..]).is_err());
        assert!(verify("9.9.9", FILE, SHA, &signature).is_err());
    }

    #[test]
    fn the_release_key_is_a_key() {
        let key = bytes(KEY.trim()).unwrap();
        assert!(ed25519_dalek::VerifyingKey::from_bytes(&key).is_ok());
    }
}
