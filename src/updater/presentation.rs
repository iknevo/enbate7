//! Single presentation model for [`DesktopUpdateStatus`] across the sidebar,
//! the Linux and Windows tray menus, and the macOS menu bar.

use crate::desktop::host::{DesktopAction, DesktopUpdateStatus};
#[cfg(any(target_os = "macos", test))]
use crate::desktop::i18n::menu_label;
use crate::desktop::i18n::tr;

/// An actionable update offer derived once from [`DesktopUpdateStatus`].
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct UpdateOffer {
    /// Sentence-case translated CTA for sidebar buttons and non-macOS trays
    /// (e.g. `"Restart to update"`, `"Download update"`).
    pub(crate) label: String,
    /// macOS menu-bar title (English Title Case and trailing `…` where the
    /// item opens a download; translated otherwise).
    #[cfg(any(target_os = "macos", test))]
    pub(crate) menu_title: String,
    /// The desktop action carrying out this offer.
    pub(crate) action: DesktopAction,
}

/// The actionable update offer for `status`, if one is waiting for the user.
/// Exhaustive over [`DesktopUpdateStatus`] so new variants cannot silently
/// drift across surfaces.
pub(crate) fn offer(status: &DesktopUpdateStatus) -> Option<UpdateOffer> {
    match status {
        DesktopUpdateStatus::ReadyToRestart => Some(UpdateOffer {
            label: tr("Restart to update").to_owned(),
            #[cfg(any(target_os = "macos", test))]
            menu_title: menu_label("Restart to Update", tr("Restart to update")),
            action: DesktopAction::RestartIntoUpdate,
        }),
        DesktopUpdateStatus::Available => Some(UpdateOffer {
            label: tr("Download update").to_owned(),
            #[cfg(any(target_os = "macos", test))]
            menu_title: menu_label("Download Update…", tr("Download update")),
            action: DesktopAction::OpenUpdate,
        }),
        DesktopUpdateStatus::Unavailable
        | DesktopUpdateStatus::Managed
        | DesktopUpdateStatus::Checking
        | DesktopUpdateStatus::Current
        | DesktopUpdateStatus::Failed
        | DesktopUpdateStatus::Downloading
        | DesktopUpdateStatus::SourceBuild
        | DesktopUpdateStatus::PackageManager => None,
    }
}

/// How the last check went, as the line above the tray's "Check for updates",
/// and whether one is still running. None where Enbate7 never checks, or while
/// an offer stands in its place.
#[cfg_attr(target_os = "macos", allow(dead_code))]
pub(crate) fn check_line(status: &DesktopUpdateStatus) -> Option<(&'static str, bool)> {
    match status {
        DesktopUpdateStatus::Checking => Some((tr("Checking for updates…"), true)),
        DesktopUpdateStatus::Downloading => Some((tr("Downloading update"), true)),
        DesktopUpdateStatus::Current => Some((tr("Enbate7 is up to date"), false)),
        DesktopUpdateStatus::Failed => Some((tr("Couldn't check for updates"), false)),
        DesktopUpdateStatus::ReadyToRestart
        | DesktopUpdateStatus::Available
        | DesktopUpdateStatus::Unavailable
        | DesktopUpdateStatus::Managed
        | DesktopUpdateStatus::SourceBuild
        | DesktopUpdateStatus::PackageManager => None,
    }
}

/// The macOS menu-bar title for `status`: the active offer's menu title, or
/// `"Check for Updates…"` when no offer is waiting.
#[cfg(any(target_os = "macos", test))]
pub(crate) fn menu_title(status: &DesktopUpdateStatus) -> String {
    offer(status).map_or_else(
        || menu_label("Check for Updates…", tr("Check for updates")),
        |offer| offer.menu_title,
    )
}

/// The action of the single macOS menu-bar update item for `status`.
#[cfg(any(target_os = "macos", test))]
pub(crate) fn menu_action(status: &DesktopUpdateStatus) -> DesktopAction {
    offer(status).map_or(DesktopAction::CheckForUpdates, |offer| offer.action)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::desktop::i18n;

    #[test]
    fn offers_and_menu_actions_stay_consistent_across_every_status() {
        i18n::apply(Some("en"));
        let ready = offer(&DesktopUpdateStatus::ReadyToRestart).expect("ready offer");
        assert_eq!(ready.label, "Restart to update");
        assert_eq!(ready.menu_title, "Restart to Update");
        assert_eq!(ready.action, DesktopAction::RestartIntoUpdate);
        assert_eq!(
            menu_title(&DesktopUpdateStatus::ReadyToRestart),
            "Restart to Update"
        );
        assert_eq!(
            menu_action(&DesktopUpdateStatus::ReadyToRestart),
            DesktopAction::RestartIntoUpdate
        );

        let available = offer(&DesktopUpdateStatus::Available).expect("available offer");
        assert_eq!(available.label, "Download update");
        assert_eq!(available.menu_title, "Download Update…");
        assert_eq!(available.action, DesktopAction::OpenUpdate);
        assert_eq!(
            menu_title(&DesktopUpdateStatus::Available),
            "Download Update…"
        );
        assert_eq!(
            menu_action(&DesktopUpdateStatus::Available),
            DesktopAction::OpenUpdate
        );

        let non_offers = [
            DesktopUpdateStatus::Unavailable,
            DesktopUpdateStatus::Managed,
            DesktopUpdateStatus::Checking,
            DesktopUpdateStatus::Current,
            DesktopUpdateStatus::Failed,
            DesktopUpdateStatus::Downloading,
            DesktopUpdateStatus::SourceBuild,
            DesktopUpdateStatus::PackageManager,
        ];
        for status in &non_offers {
            assert_eq!(offer(status), None, "{status:?} should have no CTA offer");
            assert_eq!(menu_title(status), "Check for Updates…", "{status:?}");
            assert_eq!(
                menu_action(status),
                DesktopAction::CheckForUpdates,
                "{status:?}"
            );
        }
    }

    #[test]
    fn presentation_follows_the_active_translation() {
        i18n::apply(Some("zh"));
        let ready = offer(&DesktopUpdateStatus::ReadyToRestart).unwrap();
        assert_eq!(ready.label, "重启以更新");
        assert_eq!(ready.menu_title, "重启以更新");
        assert_eq!(menu_title(&DesktopUpdateStatus::Current), "检查更新…");
        assert_eq!(menu_title(&DesktopUpdateStatus::Available), "下载更新…");
        i18n::apply(Some("en"));
    }
}
