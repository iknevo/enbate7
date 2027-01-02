//! Linux installs: one `site/install.sh` made replaces itself (`install.rs`), and
//! Nix updates its own.

use std::path::PathBuf;

use color_eyre::eyre::Result;

use super::Method;

/// The folder `install.rs` unpacked the update into.
#[derive(Clone, Debug)]
pub struct Staged(pub(super) PathBuf);

#[cfg(test)]
impl Staged {
    pub fn dummy() -> Self {
        Self(PathBuf::new())
    }
}

pub fn method() -> Method {
    match std::env::current_exe().and_then(|path| path.canonicalize()) {
        Ok(executable) if executable.starts_with("/nix/store") => Method::Package,
        Ok(_) => super::install::method(),
        Err(_) => Method::Unknown,
    }
}

pub fn updates_disabled_by_policy() -> bool {
    false
}

pub fn restart_into(staged: &Staged) -> Result<()> {
    super::install::restart_into(&staged.0)
}
