//! Drags on the picker: what an area starts, and where.
use super::{Action, Mode, PickerState, tests::aim};
use crate::capture_host::{CaptureTarget, DisplaySpace};
use rune::{Phase, Tx};
use std::sync::{Arc, Mutex};

fn drag_area(
    state: &mut PickerState,
    from: [f32; 2],
    to: [f32; 2],
    cancelled: bool,
) -> Option<CaptureTarget> {
    let starts = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&starts);
    state.set_act(Arc::new(move |action| {
        if let Action::Start(target) = action {
            sink.lock().unwrap().push(target);
        }
    }));
    let mut tx = Tx::default();
    state.dragged(Phase::Down, from, false, &mut tx);
    state.dragged(Phase::Move, to, false, &mut tx);
    let shortcut = state.shared.lock().unwrap().shortcut;
    if let Some(CaptureTarget::Area { rect }) = shortcut {
        // These fixtures have a zero display origin and 1× scale.
        assert_eq!(state.scene.target.map(f64::from), rect);
        assert_eq!(
            state.badge.text,
            super::size_label(rect[2] as f32, rect[3] as f32)
        );
    } else {
        assert_eq!(shortcut, None);
        assert_eq!(state.scene.kind, super::Kind::None);
    }
    state.dragged(Phase::Up, to, cancelled, &mut tx);
    let started = starts.lock().unwrap().clone();
    assert!(started.len() <= 1);
    assert_eq!(
        started.first().copied(),
        if cancelled { None } else { shortcut }
    );
    started.first().copied()
}

#[test]
fn a_new_picker_snaps_reverse_drags() {
    let mut state = PickerState::new();
    let mut tx = Tx::default();
    state.want = Some(Mode::Area);
    assert!(state.place_on_display(
        None,
        &DisplaySpace::default(),
        Mode::Area,
        [0.0, 0.0, 960.0, 600.0],
        [100.0, 100.0],
        &mut tx,
    ));
    state.scene.on = true;
    state.lifecycle = super::Lifecycle::Open;
    assert_eq!(
        drag_area(&mut state, [100.0, 100.0], [99.0, 98.0], false),
        Some(CaptureTarget::Area {
            rect: [64.0, 64.0, 36.0, 36.0]
        })
    );
    assert!(state.lifecycle.is_picked());
}

fn area_picker() -> PickerState {
    PickerState::still(aim(Mode::Area, [100.0, 100.0]), true)
}

#[test]
fn an_area_keeps_36pt_a_side_and_an_empty_or_cancelled_drag_picks_nothing() {
    for (to, cancelled) in [
        ([100.0, 100.0], false),
        ([100.0, 150.0], false),
        ([150.0, 100.0], false),
        ([101.0, 100.5], true),
    ] {
        let mut state = area_picker();
        assert_eq!(drag_area(&mut state, [100.0, 100.0], to, cancelled), None);
        assert!(!state.lifecycle.is_picked());
        assert!(state.aim().unwrap().drag.is_none());
    }
    for (from, to, rect) in [
        ([100.0, 100.0], [135.0, 180.0], [100.0, 100.0, 36.0, 80.0]),
        ([958.0, 598.0], [959.0, 599.0], [924.0, 564.0, 36.0, 36.0]),
    ] {
        let mut state = area_picker();
        assert_eq!(
            drag_area(&mut state, from, to, false),
            Some(CaptureTarget::Area { rect })
        );
        assert!(state.lifecycle.is_picked());
    }
}

#[test]
fn a_target_is_in_the_engine_s_pixels_on_a_retina_display() {
    let mut s = area_picker();
    let mut tx = Tx::default();
    let space = DisplaySpace {
        scale: 2.0,
        ..Default::default()
    };
    assert!(s.place_on_display(
        Some(2),
        &space,
        Mode::Area,
        [-960.0, -100.0, 960.0, 600.0],
        [-840.0, -20.0],
        &mut tx,
    ));
    s.scene.on = true;
    s.lifecycle = super::Lifecycle::Open;
    assert_eq!(s.aim().unwrap().pointer, Some([120.0, 80.0]));
    assert_eq!(
        s.aim().unwrap().shortcut(),
        Some(CaptureTarget::Display {
            at: [-1680.0, -40.0]
        })
    );
    s.dragged(Phase::Down, [120.0, 80.0], false, &mut tx);
    s.dragged(Phase::Move, [320.0, 180.0], false, &mut tx);
    assert_eq!(s.badge.text, "200 × 100");
    assert_eq!(
        s.aim().unwrap().target(),
        Some(CaptureTarget::Area {
            rect: [-1680.0, -40.0, 400.0, 200.0]
        })
    );
    s.dragged(Phase::Up, [320.0, 180.0], false, &mut tx);
    assert!(s.lifecycle.is_picked());
}
