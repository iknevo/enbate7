//! Inline selects shared by General and the other settings panes.

use rune::El;
use rune_kit::{Placement, Select, SelectAppearance};

use super::super::controls::{Paint, revealing_press};
use super::super::settings as s;
use super::{Menu, Ui};

/// [`pick_select`] for rows made at run time, opened as `menu`. Labels are
/// owned so a card can build them from its own choices.
#[allow(clippy::too_many_arguments)]
pub(in crate::rune_ui) fn quiet_select(
    ui: &Ui,
    p: Paint,
    menu: Menu,
    key: String,
    name: &str,
    labels: Vec<String>,
    selected: usize,
    pick: impl Fn(&mut Ui, usize) + 'static,
    layer: &mut Vec<El>,
) -> El {
    let choices = labels.clone();
    let pick = std::rc::Rc::new(pick);
    let current = labels.get(selected).cloned().unwrap_or_default();
    let open = ui.open == Some(menu);
    Select::new(key.clone(), &labels)
        .appearance(SelectAppearance::Inline)
        .current(labels.get(selected).map(String::as_str))
        .open(open)
        .placement(Placement::BottomEnd)
        .on_close(|ui: &mut Ui| ui.open = None)
        .on_choose(move |ui: &mut Ui, value: &str, _: &mut rune::Tx| {
            ui.open = None;
            if let Some(index) = choices.iter().position(|label| label == value) {
                pick(ui, index);
            }
        })
        .build(p.k, layer)
        .on_press(revealing_press(
            open,
            format!("{key}-content"),
            Some(format!("option{selected}")),
            move |ui: &mut Ui| s::toggle_menu(ui, menu),
        ))
        .label(name)
        .a11y_value(current)
        .mr(-8.0)
}
