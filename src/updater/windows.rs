//! Windows installs: one `site/install.ps1` made replaces itself (`install.rs`).
//! Administrators turn updates off with the `DisableUpdates` policy value.

use std::path::PathBuf;

use color_eyre::eyre::Result;

pub use super::install::method;

/// `HKLM` (or `HKCU`) `\SOFTWARE\Policies\Enbate7`, value `DisableUpdates`.
const POLICY_KEY: &str = r"SOFTWARE\Policies\Enbate7";

/// The folder `install.rs` unpacked the update into.
#[derive(Clone, Debug)]
pub struct Staged(pub(super) PathBuf);

#[cfg(test)]
impl Staged {
    pub fn dummy() -> Self {
        Self(PathBuf::new())
    }
}

pub fn updates_disabled_by_policy() -> bool {
    use winreg::RegKey;
    use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
    [HKEY_LOCAL_MACHINE, HKEY_CURRENT_USER]
        .into_iter()
        .any(|hive| {
            RegKey::predef(hive)
                .open_subkey(POLICY_KEY)
                .and_then(|key| key.get_value::<u32, _>("DisableUpdates"))
                .is_ok_and(|value| value != 0)
        })
}

pub fn restart_into(staged: &Staged) -> Result<()> {
    super::install::restart_into(&staged.0)
}
