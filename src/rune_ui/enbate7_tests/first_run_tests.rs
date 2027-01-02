//! Enbate7's first run asks which speech model to download. No test here has a
//! model file or a connection: a fixture only notes what it was asked for.

use super::super::onboarding_kit::live;
use super::super::{found, found_choice, onboarding};
use super::*;
use crate::desktop::onboarding::{ItemStatus, Step};
use crate::transcription::models::{self, TranscriptionModelId};

const QWEN: TranscriptionModelId = TranscriptionModelId::QwenCleoAsr17B;
const TINY: TranscriptionModelId = TranscriptionModelId::TinyAsrArabic;

/// Enbate7's first run as a new install opens it, with nothing on disk.
fn first_run() -> Runtime<Ui> {
    runtime("onboarding-choice")
}

/// Every model the service was asked to download and use, in order.
fn asked_for(rt: &Runtime<Ui>) -> Vec<TranscriptionModelId> {
    let Service::Fixture(sent) = &rt.state.service else {
        panic!("a fixture never reaches a host");
    };
    sent.iter()
        .filter_map(|request| match request {
            Request::ChooseModel { model, language } => {
                assert_eq!(language, "ar");
                Some(*model)
            }
            _ => None,
        })
        .collect()
}

fn look(rt: &mut Runtime<Ui>) {
    onboarding::poll(&mut rt.state);
    live::poll(&mut rt.state, &mut rune::Tx::default());
    settle(rt);
}

/// What the service reports while it downloads `model`.
fn downloading(rt: &mut Runtime<Ui>, model: TranscriptionModelId, percent: u64) {
    let bytes = models::definition(model).download_bytes().unwrap();
    let transcription = &mut rt.state.view.as_mut().unwrap().transcription;
    transcription.preparing = Some(model);
    transcription.downloaded_bytes = bytes * percent / 100;
    look(rt);
}

/// The service loaded `model` and saved it.
fn in_use(rt: &mut Runtime<Ui>, model: TranscriptionModelId) {
    rt.state.view.as_mut().unwrap().transcription.preparing = None;
    rt.state.picker.installed = Some(vec![model]);
    rt.state.settings.transcription.model = model;
    look(rt);
}

fn status(rt: &Runtime<Ui>) -> ItemStatus {
    rt.state.tour.as_ref().unwrap().flow.view().model
}

fn downloaded(rt: &Runtime<Ui>) -> (u64, u64) {
    let download = rt.state.first_run.as_ref().unwrap().download.unwrap();
    (download.downloaded, download.total)
}

fn shows(rt: &Runtime<Ui>, text: &str) -> bool {
    texts(rt).iter().any(|shown| shown == text)
}

/// A press only selects; Continue downloads the selected model and no other.
#[test]
fn nothing_downloads_until_the_person_continues() {
    let mut rt = first_run();
    for text in [
        "Choose a speech model",
        "QwenCleo-ASR 1.7B",
        "TinyASR Arabic",
        "Better at the English words you mix in",
        "2.2 GB download",
        "Quicker to download and to run, but weaker on English words",
        "33 MB download",
    ] {
        assert!(shows(&rt, text), "{text}: {:?}", texts(&rt));
    }
    let rows = found_choice::rows(&rt.state, ItemStatus::Todo);
    let state: Vec<_> = rows.iter().map(|r| (r.recommended, r.selected)).collect();
    assert_eq!(state, [(true, true), (false, false)]);
    for row in ["model1", "model0", "model1", "model0"] {
        tap(&mut rt, row);
        look(&mut rt);
    }
    assert_eq!(asked_for(&rt), []);
    tap(&mut rt, "continue");
    assert_eq!(asked_for(&rt), [QWEN]);

    let mut rt = first_run();
    tap(&mut rt, "model1");
    tap(&mut rt, "continue");
    assert_eq!(asked_for(&rt), [TINY]);
    downloading(&mut rt, TINY, 50);
    assert!(rt.find("model-list").is_none(), "the story goes on");
    let total = models::definition(TINY).download_bytes().unwrap();
    assert_eq!(downloaded(&rt), (total / 2, total));
}

/// Either model takes the run to the end, and only once Enbate7 uses it: the
/// file being here is not enough.
#[test]
fn the_run_goes_on_with_either_model() {
    for (row, model) in [("model0", QWEN), ("model1", TINY)] {
        let mut rt = first_run();
        tap(&mut rt, row);
        tap(&mut rt, "continue");
        downloading(&mut rt, model, 100);
        rt.state.picker.installed = Some(vec![model]);
        if model != rt.state.settings.transcription.model {
            look(&mut rt);
            assert_ne!(
                status(&rt),
                ItemStatus::Ready,
                "{model:?} is not in use yet"
            );
        }
        in_use(&mut rt, model);
        assert_eq!(status(&rt), ItemStatus::Ready);
        let (bytes, total) = downloaded(&rt);
        assert_eq!(bytes, total);
        let step = rt.state.tour.as_ref().unwrap().flow.step();
        assert_eq!(step, Step::TryIt, "the practice is next");
        // The practice itself, with nothing streamed while it listens.
        rt.state.first_run.as_mut().unwrap().jump_to_try();
        look(&mut rt);
        assert!(rt.find("model-list").is_none());
        assert_eq!(asked_for(&rt), [model]);
    }
}

/// Back returns to the list, and the other model replaces the first, counted
/// from nothing, also after the first was ready.
#[test]
fn the_choice_can_change_after_a_download_started() {
    let mut rt = first_run();
    tap(&mut rt, "continue");
    downloading(&mut rt, QWEN, 30);
    live::back_to_models(&mut rt.state);
    look(&mut rt);
    assert!(shows(&rt, "Downloading… 30%"), "{:?}", texts(&rt));
    tap(&mut rt, "continue");
    look(&mut rt);
    assert_eq!(asked_for(&rt), [QWEN], "only looking changes nothing");

    live::back_to_models(&mut rt.state);
    look(&mut rt);
    tap(&mut rt, "model1");
    assert_eq!(asked_for(&rt), [QWEN], "a press only selects");
    tap(&mut rt, "continue");
    assert_eq!(asked_for(&rt), [QWEN, TINY]);
    downloading(&mut rt, TINY, 0);
    let total = models::definition(TINY).download_bytes().unwrap();
    assert_eq!(downloaded(&rt), (0, total));
    in_use(&mut rt, TINY);
    assert_eq!(status(&rt), ItemStatus::Ready);

    live::back_to_models(&mut rt.state);
    look(&mut rt);
    assert!(shows(&rt, "Ready"), "{:?}", texts(&rt));
    tap(&mut rt, "model0");
    tap(&mut rt, "continue");
    downloading(&mut rt, QWEN, 10);
    assert_eq!(asked_for(&rt), [QWEN, TINY, QWEN]);
    assert_eq!(status(&rt), ItemStatus::Downloading(0.1));
}

/// A download that stopped says why, and can be tried again or changed.
#[test]
fn a_failed_download_is_tried_again_or_changed() {
    for (row, model, button) in [("model1", TINY, "Try again"), ("model0", QWEN, "Continue")] {
        let mut rt = runtime("onboarding-choice-failed");
        assert!(shows(&rt, "The connection was reset."), "{:?}", texts(&rt));
        assert!(shows(&rt, "Try again"), "{:?}", texts(&rt));
        takes_after_the_failure(&mut rt, row, model, button);
    }
}

/// The same when it was the recommended model that failed.
#[test]
fn a_failed_recommended_download_is_tried_again_or_changed() {
    for (row, model, button) in [("model0", QWEN, "Try again"), ("model1", TINY, "Continue")] {
        let mut rt = first_run();
        tap(&mut rt, "continue");
        downloading(&mut rt, QWEN, 10);
        live::back_to_models(&mut rt.state);
        let transcription = &mut rt.state.view.as_mut().unwrap().transcription;
        transcription.preparing = None;
        transcription.error = Some("The connection was reset.".into());
        look(&mut rt);
        assert!(shows(&rt, "The connection was reset."), "{:?}", texts(&rt));
        takes_after_the_failure(&mut rt, row, model, button);
    }
}

/// Selects `row` after a failure, and the button under the list, which says
/// `button`, downloads `model`.
fn takes_after_the_failure(
    rt: &mut Runtime<Ui>,
    row: &str,
    model: TranscriptionModelId,
    button: &str,
) {
    let before = asked_for(rt).len();
    tap(rt, row);
    look(rt);
    assert!(shows(rt, button), "{button}: {:?}", texts(rt));
    tap(rt, "continue");
    assert_eq!(asked_for(rt)[before..], [model]);
    downloading(rt, model, 20);
    assert!(!shows(rt, "The connection was reset."));
    assert!(rt.find("model-list").is_none(), "{model:?} is under way");
}

/// Where there is no list, the download's own page says why it stopped, and
/// Try again asks for the same model.
#[test]
fn the_download_page_tries_again() {
    let mut rt = runtime("onboarding-download-failed");
    assert!(rt.find("model-list").is_none());
    assert!(shows(&rt, "The connection was reset."), "{:?}", texts(&rt));
    let Service::Fixture(sent) = &mut rt.state.service else {
        panic!("a fixture never reaches a host");
    };
    sent.clear();
    let saved = rt.state.settings.transcription.model;
    tap(&mut rt, "retry-download");
    let Service::Fixture(sent) = &rt.state.service else {
        panic!("a fixture never reaches a host");
    };
    assert!(
        matches!(sent.as_slice(), [Request::ChooseModel { model, .. }] if *model == saved),
        "{sent:?}"
    );
}

/// A run quit during the download goes on with its model; one quit before the
/// choice asks again, whatever step it had saved.
#[test]
fn a_run_that_was_quit_keeps_its_choice() {
    for step in [Step::Welcome, Step::Setup] {
        for saved in [Some(QWEN), Some(TINY), None] {
            let mut rt = first_run();
            rt.state.first_run = None;
            found_choice::forget(&mut rt.state);
            onboarding::fixture(&mut rt.state, step, false);
            found_choice::resume(&mut rt.state, saved);
            live::open(&mut rt.state);
            look(&mut rt);
            assert_eq!(found_choice::unanswered(&rt.state), saved.is_none());
            let expected: Vec<_> = saved.into_iter().collect();
            assert_eq!(asked_for(&rt), expected, "{step:?}");
            if saved.is_none() {
                live::fixture_resume(&mut rt.state, live::Page::Download);
                look(&mut rt);
                assert!(rt.find("model-list").is_some(), "{step:?}");
            }
        }
    }
}

/// Only Enbate7 asks, only where it has two models, and never whoever has one.
#[test]
fn the_run_asks_only_when_there_is_something_to_choose() {
    let mut ui = first_run().state;
    assert_eq!(found_choice::beside(&ui), Some(TINY));
    ui.picker.installed = Some(vec![QWEN]);
    assert_eq!(found_choice::beside(&ui), None, "its file is here");
    ui.picker.installed = Some(Vec::new());
    ui.pared_down = false;
    assert_eq!(found_choice::beside(&ui), None, "not Enbate7");
    ui.pared_down = true;
    found_choice::forget(&mut ui);
    ui.settings.transcription = models::recommended_selection("fr");
    assert_eq!(found_choice::beside(&ui), None, "one model for French");
}

/// Models already on this computer come after Enbate7's two.
#[test]
fn models_found_on_this_computer_follow_the_two() {
    let mut rt = first_run();
    rt.state.found.models = found::fixture();
    rt.state.picker.installed = Some(vec![TINY]);
    look(&mut rt);
    let rows = found_choice::rows(&rt.state, ItemStatus::Todo);
    assert_eq!(rows.len(), 2 + found::fixture().len());
    assert_eq!(rows[1].name, "TinyASR Arabic");
    assert_eq!(rows[1].cost.as_deref(), Some("On this computer"));
    assert_eq!(rows[2].line, "On this computer");
    assert_eq!(rows[2].cost, None);
    tap(&mut rt, "model1");
    assert_eq!(asked_for(&rt), []);
    tap(&mut rt, "continue");
    assert_eq!(asked_for(&rt), [TINY]);
}

/// On macOS the permissions come in between: allowing them all doesn't start a
/// download nobody chose, and a small model that is ready first waits for them.
#[test]
fn the_choice_and_the_permissions_wait_for_each_other_on_macos() {
    use onboarding::MacStep;
    for (granted, permissions) in [(false, MacStep::Setup), (true, MacStep::SetupWaiting)] {
        let mut rt = first_run();
        let mut ui = mac_fixture();
        ui.pared_down = true;
        ui.settings.transcription = models::recommended_selection("ar");
        rt.state = ui;
        onboarding::mac_fixture(&mut rt.state, permissions);
        let transcription = &mut rt.state.view.as_mut().unwrap().transcription;
        transcription.preparing = None;
        transcription.downloaded_bytes = 0;
        live::open(&mut rt.state);
        live::fixture_resume(&mut rt.state, live::Page::Download);
        look(&mut rt);
        assert!(rt.find("model-list").is_some(), "granted: {granted}");
        assert_eq!(asked_for(&rt), []);

        tap(&mut rt, "model1");
        tap(&mut rt, "continue");
        assert_eq!(asked_for(&rt), [TINY]);
        in_use(&mut rt, TINY);
        assert_eq!(status(&rt), ItemStatus::Ready);
        let step = rt.state.tour.as_ref().unwrap().flow.step();
        let expected = if granted { Step::TryIt } else { Step::Setup };
        assert_eq!(step, expected);
    }
}
