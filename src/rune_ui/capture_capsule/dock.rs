//! Annotate's capsule in the overlay dock (`desktop::overlay_dock`). It claims
//! the pill it draws under the menu bar, so the dictation HUD clears it.

use super::PANEL_MARGIN;
use super::surface::PANEL_W;
use crate::desktop::overlay_dock::{self, Claim, Display, Edge, Surface};

/// Where the capsule sits in the dock.
#[derive(Debug, Default)]
pub(super) struct Docked {
    /// The display it was last placed on, as read just before the placement.
    on: Option<Display>,
    /// How far below its natural place it was put under the menu bar.
    shift: f32,
}

impl Docked {
    /// Reads the display under the pointer, which the placement about to
    /// happen puts the panel on.
    pub(super) fn measure(&mut self) {
        self.on = Some(overlay_dock::pointer_display());
    }

    /// The panel's margin from the screen's top under the menu bar.
    pub(super) fn margin(&self) -> f32 {
        PANEL_MARGIN + self.shift
    }

    /// Claims the pill as it shows (`shell`, in panel points, plus any open
    /// list or popover extending to `bottom` in panel points) and works out
    /// its shift. True when the capsule under the menu bar must be placed
    /// again: something in its way moved, showed, or went.
    pub(super) fn sync(&mut self, shown: bool, shell: [f32; 4], bottom: Option<f32>) -> bool {
        let claim = match (shown, &self.on) {
            (true, Some(display)) => Some(natural(shell, display)),
            _ => None,
        };
        let Some(natural) = claim else {
            overlay_dock::claim(Surface::AnnotateCapsule, None);
            let moved = self.shift != 0.0 && shown;
            self.shift = 0.0;
            return moved;
        };
        let shift = overlay_dock::clearance(Surface::AnnotateCapsule, &natural);
        let claimed_h = bottom.map_or(natural.size.1, |b| (b - shell[1]).max(natural.size.1));
        overlay_dock::claim(
            Surface::AnnotateCapsule,
            Some(Claim {
                margin: natural.margin + shift,
                size: (natural.size.0, claimed_h),
                ..natural
            }),
        );
        // Half a point either way is the same place.
        let moved = (shift - self.shift).abs() >= 0.5;
        if moved {
            self.shift = shift;
        }
        moved
    }
}

/// The pill `shell` (panel points) under the menu bar, centred.
fn natural(shell: [f32; 4], display: &Display) -> Claim {
    let [x, y, width, height] = shell;
    Claim {
        display: display.clone(),
        edge: Edge::Top,
        inset: x + width / 2.0 - PANEL_W / 2.0,
        margin: PANEL_MARGIN + y,
        size: (width, height.max(0.0)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::desktop::overlay_dock::GAP;

    fn laptop() -> Display {
        Display::Id("1".into())
    }

    /// A pill 300 wide, 44 tall, 20 pt into a panel centred under the bar.
    const SHELL: [f32; 4] = [PANEL_W / 2.0 - 150.0, 20.0, 300.0, 44.0];

    #[test]
    fn under_the_menu_bar_the_pill_is_centred_past_the_panel_margin() {
        let claim = natural(SHELL, &laptop());
        assert_eq!(claim.inset, 0.0);
        assert_eq!(claim.margin, PANEL_MARGIN + 20.0);
        assert_eq!(claim.size, (300.0, 44.0));
    }

    #[test]
    fn an_open_list_moves_what_the_capsule_outranks() {
        let mut docked = Docked {
            on: Some(laptop()),
            shift: 0.0,
        };
        assert!(!docked.sync(true, SHELL, None));
        assert_eq!(docked.margin(), PANEL_MARGIN);
        // With an open list hanging down to y = 260, lower-ranked surfaces
        // (CaptureBar, Dictation HUD) step past the open list, while the
        // capsule itself stays anchored at the top.
        assert!(!docked.sync(true, SHELL, Some(260.0)));
        let below = Claim {
            display: laptop(),
            edge: Edge::Top,
            inset: 0.0,
            margin: PANEL_MARGIN + SHELL[1],
            size: (200.0, 40.0),
        };
        assert_eq!(
            overlay_dock::clearance(Surface::Dictation, &below),
            (260.0 - SHELL[1]) + GAP
        );
        // Hidden, it claims nothing.
        docked.sync(false, SHELL, None);
        overlay_dock::claim(Surface::AnnotateCapsule, None);
    }
}
