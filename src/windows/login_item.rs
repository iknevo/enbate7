use std::io::ErrorKind;

use color_eyre::eyre::{Result, WrapErr};
use winreg::RegKey;
use winreg::enums::{HKEY_CURRENT_USER, KEY_READ};

use crate::desktop::login_item::{LoginItemStatus, from_rune};

const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const VALUE_NAME: &str = "Enbate7";

/// The name of the `Run` value. A copy installed as `Oolha.exe`, Enbate7's first
/// name, keeps the value it already has, which its uninstaller removes.
fn value_name() -> &'static str {
    let former = std::env::current_exe().is_ok_and(|program| {
        program
            .file_name()
            .is_some_and(|name| name.eq_ignore_ascii_case("Oolha.exe"))
    });
    if former { "Oolha" } else { VALUE_NAME }
}

fn rune_options() -> rune::login_item::LoginItemOptions {
    rune::login_item::LoginItemOptions::new()
        .app_id(value_name())
        .args(["app", "--hidden"])
}

/// Return the Windows startup status, including `RequiresApproval` when the
/// user disabled Enbate7 in Task Manager or Windows Startup Apps.
pub fn status() -> LoginItemStatus {
    from_rune(rune::login_item::status_with(&rune_options()))
}

/// Register or unregister Enbate7 for Windows startup and return the resulting
/// status (including `RequiresApproval` when blocked in Startup Apps).
pub fn set_status(enabled: bool) -> Result<LoginItemStatus> {
    rune::login_item::set_enabled_with(enabled, &rune_options())
        .map(from_rune)
        .map_err(|error| color_eyre::eyre::eyre!("{error}"))
}

/// Whether the Windows `Run` value exists, regardless of whether Startup Apps
/// currently approves it.
fn is_registered() -> Result<bool> {
    let current_user = RegKey::predef(HKEY_CURRENT_USER);
    let key = match current_user.open_subkey_with_flags(RUN_KEY, KEY_READ) {
        Ok(key) => key,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(false),
        Err(error) => return Err(error).wrap_err("could not read Windows startup applications"),
    };
    match key.get_value::<String, _>(value_name()) {
        Ok(_) => Ok(true),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(false),
        Err(error) => Err(error).wrap_err("could not read the Enbate7 startup registration"),
    }
}

/// Return whether Enbate7 is registered and approved to launch at Windows login.
pub fn is_enabled() -> Result<bool> {
    Ok(is_registered()? && status() == LoginItemStatus::Enabled)
}
