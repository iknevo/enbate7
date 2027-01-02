//! Labs › Annotate on GNOME. A Wayland compositor without layer-shell
//! (GNOME) gives Rune no surface for Annotate's capsule or ink, so a capture
//! records but shows neither. With this explicit opt-in they open on
//! XWayland as override-redirect windows that take the pointer and never
//! keyboard focus, and only while this user's XWayland already runs: Enbate7
//! never starts it. The capsule, ink, and the picker's overlay share one
//! decision.

/// Whether Annotate's overlays may float on XWayland, read as each shows.
pub(crate) fn on_xwayland() -> bool {
    on_xwayland_for(crate::labs::gnome_annotate())
}

/// Whether the capsule's layer surface takes the keyboard while its Send to
/// search types: Enbate7 has no key tap on Wayland to feed it (#4339). Decided
/// when the overlay is made, as its key policy is. X11, and Wayland without
/// layer-shell (where the capsule can only float on XWayland, and Rune never
/// shows an overlay that may take keys there), keep it keyless.
pub(crate) fn capsule_takes_search_keys() -> bool {
    crate::linux::session::LinuxSession::detect().is_wayland() && !without_layer_shell()
}

/// Whether the ink overlay can only ever show on XWayland here. Its input
/// and key policy are fixed when it is made, so on such a session it takes
/// the pointer in regions and no keys from the start: an XWayland window
/// made click-through can never take the pointer later, and Rune never shows
/// a `KeyPolicy::OnDemand` overlay on XWayland.
pub(crate) fn ink_uses_xwayland_pointer() -> bool {
    without_layer_shell()
}

/// Whether a Labs overlay this user opted into may float on XWayland: only on
/// a Wayland compositor without layer-shell (GNOME), and only while this
/// user's XWayland already runs. Each check runs only when the ones before
/// pass, so with the lab off Enbate7 never looks for layer-shell or XWayland.
fn on_xwayland_for(opted_in: bool) -> bool {
    floats_on_xwayland(
        opted_in,
        without_layer_shell,
        crate::linux::clipboard::xwayland_running,
    )
}

/// Whether this session is Wayland on a compositor without layer-shell
/// (GNOME), where an overlay that takes clicks can only show on XWayland.
fn without_layer_shell() -> bool {
    crate::linux::session::LinuxSession::detect().is_wayland()
        && !crate::linux::paste::wayland_offers(crate::linux::rune_hud::LAYER_SHELL)
}

fn floats_on_xwayland(
    opted_in: bool,
    without_layer_shell: impl FnOnce() -> bool,
    running: impl FnOnce() -> bool,
) -> bool {
    opted_in && without_layer_shell() && running()
}

#[cfg(test)]
mod tests {
    use super::floats_on_xwayland;

    #[test]
    fn floats_only_by_opt_in_without_layer_shell_while_xwayland_runs() {
        assert!(floats_on_xwayland(true, || true, || true));
        assert!(
            !floats_on_xwayland(false, || true, || true),
            "off by default"
        );
        assert!(
            !floats_on_xwayland(true, || false, || true),
            "layer-shell (or X11) keeps its own overlays"
        );
        assert!(
            !floats_on_xwayland(true, || true, || false),
            "never starts XWayland"
        );
    }

    #[test]
    fn looks_for_nothing_while_the_lab_is_off() {
        let looked = std::cell::Cell::new(false);
        let look = || {
            looked.set(true);
            true
        };
        assert!(!floats_on_xwayland(false, look, look));
        assert!(!looked.get());
    }
}
