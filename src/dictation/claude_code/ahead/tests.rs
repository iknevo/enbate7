use super::super::tests::{PROMPT, fake};
use super::super::write;
use super::*;

/// The process that waits is one for the whole program, so these take turns.
fn alone() -> MutexGuard<'static, ()> {
    static TURN: Mutex<()> = Mutex::new(());
    TURN.lock().unwrap_or_else(PoisonError::into_inner)
}

fn with(model: &str) -> Wanted {
    Wanted {
        model: model.into(),
        instructions: super::super::split(PROMPT).0.into(),
    }
}

/// Puts a stand-in for Claude Code on hold for a recording.
fn ahead(executable: &Path, kept: Duration) -> (u32, Ahead, thread::JoinHandle<()>) {
    let process = start(executable, executable.parent().unwrap(), with("sonnet")).unwrap();
    let id = process.child.id();
    let (ahead, recording) = Ahead::for_test();
    let held = thread::spawn(move || hold(process, &recording, kept));
    until(|| waits() == Some(id));
    (id, ahead, held)
}

fn waits() -> Option<u32> {
    waiting().as_ref().map(|process| process.child.id())
}

fn until(done: impl Fn() -> bool) {
    let started = Instant::now();
    while !done() {
        assert!(started.elapsed() < Duration::from_secs(10));
        thread::sleep(POLL);
    }
}

fn lives(id: u32) -> bool {
    // SAFETY: signal 0 only asks whether the process is there.
    unsafe { libc::kill(id as i32, 0) == 0 }
}

fn ask(executable: &Path, model: &str, cancelled: bool) -> Result<String> {
    write(
        executable,
        executable.parent().unwrap(),
        PROMPT,
        model,
        Duration::from_secs(10),
        &AtomicBool::new(cancelled),
    )
}

/// Answers a message when it waited for one, and says so; `cold` otherwise.
const BOTH: &str = r#"case "$*" in *stream-json*) ;; *) cat >/dev/null; echo cold; exit;; esac
read -r line || exit
echo '{"type":"system","subtype":"init","result":null}'
echo 'not json'
echo '{"type":"result","is_error":false,"result":" waited "}'
cat >/dev/null"#;

#[test]
fn a_waiting_claude_code_is_told_the_words_only_when_they_are_ready() {
    let _alone = alone();
    let claude = fake(
        "told",
        r#"printf '%s|' "$@" > arguments
read -r line
printf '%s' "$line" > said
echo '{"type":"result","is_error":false,"result":"Secret."}'"#,
    );
    let folder = claude.parent().unwrap();
    let (_, ahead, held) = ahead(&claude, KEPT);
    until(|| std::fs::read_to_string(folder.join("arguments")).is_ok_and(|text| !text.is_empty()));
    assert!(!folder.join("said").exists());
    assert_eq!(ask(&claude, "sonnet", false).unwrap(), "Secret.");
    drop(ahead);
    held.join().unwrap();

    let arguments = std::fs::read_to_string(folder.join("arguments")).unwrap();
    assert!(!arguments.contains("سري"));
    assert!(arguments.contains("--tools||--strict-mcp-config|--setting-sources||"));
    assert!(arguments.contains("--no-session-persistence|"));
    assert!(arguments.contains("--input-format|stream-json|"));
    let said = std::fs::read_to_string(folder.join("said")).unwrap();
    let said: serde_json::Value = serde_json::from_str(&said).unwrap();
    assert_eq!(
        said["message"]["content"].as_str(),
        Some(super::super::split(PROMPT).1)
    );
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn a_recording_without_words_leaves_no_claude_code() {
    let _alone = alone();
    let claude = fake("unused", BOTH);
    let (cancelled, ahead_of_it, held) = ahead(&claude, KEPT);
    assert!(lives(cancelled));
    drop(ahead_of_it);
    held.join().unwrap();
    assert!(!lives(cancelled) && waits().is_none());

    let (empty, ahead_of_it, held) = ahead(&claude, Duration::from_millis(50));
    ahead_of_it.finished();
    held.join().unwrap();
    assert!(!lives(empty) && waits().is_none());

    // One that doesn't listen is killed.
    let deaf = fake("deaf", "exec sleep 30");
    let (deaf_id, ahead_of_it, held) = ahead(&deaf, KEPT);
    drop(ahead_of_it);
    held.join().unwrap();
    assert!(!lives(deaf_id));
    for claude in [claude, deaf] {
        std::fs::remove_dir_all(claude.parent().unwrap()).unwrap();
    }
}

#[test]
fn only_the_newest_recording_has_a_claude_code_waiting() {
    let _alone = alone();
    let claude = fake("newest", BOTH);
    let (first, ahead_of_first, first_held) = ahead(&claude, KEPT);
    let (second, ahead_of_second, second_held) = ahead(&claude, KEPT);
    until(|| !lives(first));
    drop(ahead_of_first);
    first_held.join().unwrap();
    assert_eq!(waits(), Some(second), "the first's end isn't the second's");
    drop(ahead_of_second);
    second_held.join().unwrap();
    assert!(!lives(second));
    std::fs::remove_dir_all(claude.parent().unwrap()).unwrap();
}

/// Whatever is wrong with the one that waited, the dictation is still written.
#[test]
fn a_dictation_is_written_without_the_one_that_waited() {
    let _alone = alone();
    let cold = r#"case "$*" in *stream-json*) ;; *) cat >/dev/null; echo cold; exit;; esac"#;
    for (name, waited) in [
        ("died", "exit 1"),
        ("hung-up", "read -r line; exit 1"),
        (
            "failed",
            r#"read -r line; echo '{"type":"result","is_error":true,"result":"Please run /login"}'"#,
        ),
        (
            "silent",
            r#"read -r line; echo '{"type":"result","is_error":false,"result":""}'"#,
        ),
    ] {
        let claude = fake(name, &format!("{cold}\n{waited}"));
        let (id, ahead, held) = ahead(&claude, KEPT);
        if name == "died" {
            until(|| {
                let mut process = waiting();
                let child = &mut process.as_mut().unwrap().child;
                child.try_wait().unwrap().is_some()
            });
        }
        assert_eq!(ask(&claude, "sonnet", false).unwrap(), "cold", "{name}");
        drop(ahead);
        held.join().unwrap();
        until(|| !lives(id));
        std::fs::remove_dir_all(claude.parent().unwrap()).unwrap();
    }

    // Another model was chosen while the person spoke.
    let claude = fake("changed", BOTH);
    let (_, ahead, held) = ahead(&claude, KEPT);
    assert_eq!(ask(&claude, "haiku", false).unwrap(), "cold");
    assert_eq!(ask(&claude, "sonnet", false).unwrap(), "waited");
    assert_eq!(
        ask(&claude, "sonnet", false).unwrap(),
        "cold",
        "it is used once"
    );
    drop(ahead);
    held.join().unwrap();
    std::fs::remove_dir_all(claude.parent().unwrap()).unwrap();
}

#[test]
fn a_cancelled_rewrite_asks_nobody_else() {
    let _alone = alone();
    let claude = fake("esc", "cat >/dev/null");
    let (id, ahead, held) = ahead(&claude, KEPT);
    assert!(ask(&claude, "sonnet", true).is_err());
    drop(ahead);
    held.join().unwrap();
    until(|| !lives(id));
    std::fs::remove_dir_all(claude.parent().unwrap()).unwrap();
}

#[test]
fn nothing_is_started_while_another_model_writes() {
    want(None);
    assert!(recording_started().is_none());
}

/// Uses the person's Claude subscription, like `live_claude_code_writes_english`.
#[test]
#[ignore = "calls the real Claude Code"]
fn live_waiting_claude_code_writes_english() {
    let instructions = format!(
        "Return only the text that should be pasted.\n\nProfile instructions:\n{}",
        super::super::ENGLISH_PROMPT
    );
    let prompt = format!(
        "{instructions}\n\nForeground application: Notes\nBrowser host: none\n\nRaw transcript:\n<transcript>\nاعمل file جديد اسمه notes\n</transcript>"
    );
    let folder = std::env::temp_dir();
    let executable = super::super::executable().unwrap();
    let wanted = Wanted {
        model: "sonnet".into(),
        instructions,
    };
    let process = start(&executable, &folder, wanted).unwrap();
    let id = process.child.id();
    let (ahead, recording) = Ahead::for_test();
    let held = thread::spawn(move || hold(process, &recording, KEPT));
    thread::sleep(Duration::from_secs(6));
    ahead.finished();
    let started = Instant::now();
    let never = AtomicBool::new(false);
    let process = take("sonnet", super::super::split(&prompt).0).expect("it waits");
    let dictation = super::super::split(&prompt).1;
    let text = process
        .ask(dictation, started, Duration::from_secs(20), &never)
        .unwrap();
    println!("{:.3}s {text}", started.elapsed().as_secs_f32());
    assert!(text.contains("notes"), "{text}");
    until(|| !lives(id));
    held.join().unwrap();
}
