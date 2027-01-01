//! llama.cpp's server as a child process: started when a recording starts,
//! stopped after a few idle minutes to give its memory back, and gone when
//! Enbate7 is. It listens only on this computer and wants a key made for each
//! start. What it prints is thrown away, so no dictated text reaches a log.

use std::net::{Ipv4Addr, TcpListener};
use std::path::Path;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use color_eyre::eyre::{Result, WrapErr, eyre};
use serde::Deserialize;
use serde_json::{Value, json};

use super::{NAME, files};

/// Tokens for one request, question and answer together.
pub(super) const CONTEXT: usize = 8192;
/// Translating and correcting each keep their instructions read.
const SLOTS: usize = 2;
/// How long it stays loaded after its last use.
const IDLE: Duration = Duration::from_secs(5 * 60);
/// And once another model is chosen.
const UNWANTED: Duration = Duration::from_secs(60);
/// It took 14 seconds the first time on an M2, and 2 after that.
pub(super) const LOAD: Duration = Duration::from_secs(40);
const POLL: Duration = Duration::from_millis(15);
/// How long it may take to end by itself before it is killed.
const ENDING: Duration = Duration::from_secs(3);

struct Running {
    child: Child,
    /// It may use the graphics card.
    gpu: bool,
    server: Server,
    used: Instant,
}

/// Where the running engine answers.
#[derive(Clone)]
pub(super) struct Server {
    address: String,
    key: String,
}

fn running() -> MutexGuard<'static, Option<Running>> {
    static RUNNING: Mutex<Option<Running>> = Mutex::new(None);
    RUNNING.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The instructions the chosen modes give it; `None` while another model
/// writes the English.
fn wanted() -> MutexGuard<'static, Option<String>> {
    static WANTED: Mutex<Option<String>> = Mutex::new(None);
    WANTED.lock().unwrap_or_else(PoisonError::into_inner)
}
/// `wanted` without its lock, for the capture path.
static IS_WANTED: AtomicBool = AtomicBool::new(false);

/// The engine failed by itself on the graphics card since Enbate7 started.
static GPU_FAILED: AtomicBool = AtomicBool::new(false);

/// Whether the next engine may use the graphics card. Without it, it is slower
/// and works. A Mac's always can.
#[cfg(target_os = "macos")]
fn on_gpu() -> bool {
    true
}
#[cfg(not(target_os = "macos"))]
fn on_gpu() -> bool {
    use crate::app_settings::TranscriptionDevice;
    crate::transcription::local_transcriber::device() != TranscriptionDevice::Cpu
        && !GPU_FAILED.load(Ordering::Acquire)
        && !files::gpu_failed()
}

/// Whether the engine ended by itself, as a broken graphics driver makes it.
/// Not when something killed it, such as Linux short of memory, or when the
/// shell couldn't start it at all.
fn gave_up(status: ExitStatus) -> bool {
    status
        .code()
        .is_some_and(|code| !matches!(code, 0 | 126 | 127 | 137 | 143))
}

/// Notes whether a mode uses this model, and with what instructions.
pub(crate) fn want(instructions: Option<String>) {
    IS_WANTED.store(instructions.is_some(), Ordering::Release);
    *wanted() = instructions;
}

/// The model is being loaded ahead of the words, instructions included.
static LOADING: AtomicBool = AtomicBool::new(false);

/// Loads the model while the person is still speaking. Costs the capture
/// path a thread, and nothing while another model is chosen.
#[cfg_attr(windows, allow(dead_code))]
pub(crate) fn recording_started() {
    if !IS_WANTED.load(Ordering::Acquire) || LOADING.swap(true, Ordering::AcqRel) {
        return;
    }
    let spawned = thread::Builder::new()
        .name("enbate7-gemma".into())
        .spawn(|| {
            if let Err(error) = load() {
                tracing::warn!(%error, "could not load the translation model ahead of the words");
            }
            LOADING.store(false, Ordering::Release);
        });
    if spawned.is_err() {
        LOADING.store(false, Ordering::Release);
    }
}

fn load() -> Result<()> {
    if files::installed().is_none() {
        return Ok(());
    }
    let never = AtomicBool::new(false);
    let before = running()
        .as_ref()
        .map(|running| running.server.address.clone());
    let server = ready(LOAD, &never)?;
    let fresh = before.as_ref() != Some(&server.address);
    let instructions = wanted().clone();
    if let Some(instructions) = instructions.filter(|_| fresh) {
        // Reading the instructions is most of a short dictation's wait.
        server.ask(
            &json!([
                { "role": "system", "content": instructions },
                { "role": "user", "content": "." },
            ]),
            1,
            LOAD,
            &never,
        )?;
    }
    Ok(())
}

/// `ready`, once it has read the instructions if it is about to. Asking
/// sooner makes it read them twice at once: 23 seconds on a slow processor.
pub(super) fn ready_to_write(deadline: Duration, cancelled: &AtomicBool) -> Result<Server> {
    let started = Instant::now();
    while LOADING.load(Ordering::Acquire) {
        check(started, deadline, cancelled)?;
        thread::sleep(POLL);
    }
    ready(deadline.saturating_sub(started.elapsed()), cancelled)
}

/// The engine with the model loaded, starting it if it isn't running.
pub(super) fn ready(deadline: Duration, cancelled: &AtomicBool) -> Result<Server> {
    let started = Instant::now();
    let mut tried = false;
    let agent = crate::net::loopback_agent(|config| {
        config
            .timeout_global(Some(Duration::from_secs(2)))
            .http_status_as_error(false)
    });
    loop {
        let (server, gpu) = keep_running(&mut tried)?;
        if agent
            .get(format!("http://{}/health", server.address))
            .call()
            .is_ok_and(|response| response.status() == 200)
        {
            // Only now is it known that the graphics card was the reason.
            if !gpu && GPU_FAILED.load(Ordering::Acquire) && !files::gpu_failed() {
                files::remember_gpu_failed();
            }
            return Ok(server);
        }
        check(started, deadline, cancelled)?;
        thread::sleep(POLL);
    }
}

/// The engine that runs, and whether it may use the graphics card. Starts one
/// if there is none: once for each wait (`tried`), and once more without the
/// graphics card when that is what failed.
fn keep_running(tried: &mut bool) -> Result<(Server, bool)> {
    let mut running = running();
    let ended = match running.as_mut() {
        None => Some(false),
        Some(running) => match running.child.try_wait() {
            Ok(None) => None,
            Ok(Some(status)) => Some(running.gpu && !cfg!(target_os = "macos") && gave_up(status)),
            Err(_) => Some(false),
        },
    };
    if let Some(gpu_failed) = ended {
        if gpu_failed {
            GPU_FAILED.store(true, Ordering::Release);
            tracing::warn!(
                "the translation model failed on the graphics card; using the processor"
            );
        } else if *tried {
            return Err(eyre!("{NAME} couldn't start"));
        }
        *tried = true;
        let (program, model) =
            files::installed().ok_or_else(|| eyre!("{NAME} isn't downloaded yet"))?;
        let watched = running.is_some();
        *running = Some(start(&program, &model, on_gpu())?);
        if !watched {
            thread::spawn(stop_when_idle);
        }
    }
    let running = running.as_mut().expect("just started");
    running.used = Instant::now();
    Ok((running.server.clone(), running.gpu))
}

fn check(started: Instant, deadline: Duration, cancelled: &AtomicBool) -> Result<()> {
    if cancelled.load(Ordering::Acquire) {
        return Err(eyre!("the rewrite was cancelled"));
    }
    if started.elapsed() >= deadline {
        return Err(eyre!("{NAME} took too long"));
    }
    Ok(())
}

fn start(program: &Path, model: &Path, gpu: bool) -> Result<Running> {
    // Free now, and nothing else asks for it in the moment between.
    let port = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?
        .local_addr()?
        .port();
    let mut random = [0_u8; 24];
    getrandom::fill(&mut random).map_err(|error| eyre!("no secure random source: {error}"))?;
    let key: String = random.iter().map(|byte| format!("{byte:02x}")).collect();
    let mut command = tied_to_us(program);
    command
        .arg("--model")
        .arg(model)
        .args(["--host", "127.0.0.1", "--port", &port.to_string()])
        .args(["--ctx-size", &(CONTEXT * SLOTS).to_string()])
        .args(["--parallel", &SLOTS.to_string()])
        .args(["--jinja", "--offline"])
        .args(["--no-ui", "--no-slots", "--log-disable"])
        // Not an argument: other programs can read those.
        .env("LLAMA_API_KEY", &key)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    if cfg!(target_os = "macos") {
        command.args(["--n-gpu-layers", "99"]);
    } else if !gpu {
        command
            .args(["--device", "none"])
            // It looks for graphics cards even so, and a broken driver can
            // crash it there: the second name is the one older systems read.
            .env("VK_DRIVER_FILES", "/dev/null")
            .env("VK_ICD_FILENAMES", "/dev/null");
    }
    // Otherwise it puts on the card what fits beside the speech model, and
    // the rest on the processor.
    let child = command
        .spawn()
        .wrap_err_with(|| format!("could not start {NAME}"))?;
    tracing::info!(gpu, "loading the translation model");
    Ok(Running {
        child,
        gpu,
        server: Server {
            address: format!("127.0.0.1:{port}"),
            key,
        },
        used: Instant::now(),
    })
}

/// A command for `program` that ends when Enbate7 does, however it does: a
/// shell waits on a pipe only Enbate7 holds, and kills the program when it
/// closes. It ends as the program did, for `gave_up`.
#[cfg(unix)]
fn tied_to_us(program: &Path) -> Command {
    const SCRIPT: &str = r#"exec 3<&0
"$0" "$@" </dev/null 3<&- &
engine=$!
(cat <&3 >/dev/null; kill -9 $engine 2>/dev/null) &
watcher=$!
exec 3<&-
wait $engine
ended=$?
kill $watcher 2>/dev/null
exit $ended"#;
    let mut command = crate::desktop::background_process::command("/bin/sh");
    command.args(["-c", SCRIPT]).arg(program);
    // For `kill`, which has to reach the program and not only the shell.
    std::os::unix::process::CommandExt::process_group(&mut command, 0);
    command
}

/// Windows isn't offered the model yet (`files::ENGINE`).
#[cfg(not(unix))]
fn tied_to_us(program: &Path) -> Command {
    crate::desktop::background_process::command(program)
}

/// Stops the engine and gives its memory back.
pub(super) fn stop() {
    let stopped = running().take();
    if let Some(stopped) = stopped {
        end(stopped.child);
    }
}

fn end(mut child: Child) {
    // Closing the pipe ends the engine, and then the shell around it.
    drop(child.stdin.take());
    #[cfg(not(unix))]
    kill(&mut child);
    let asked = Instant::now();
    while matches!(child.try_wait(), Ok(None)) {
        if asked.elapsed() >= ENDING {
            tracing::warn!("the translation model didn't end by itself; killing it");
            kill(&mut child);
            let _ = child.wait();
            return;
        }
        thread::sleep(POLL);
    }
}

/// Kills the shell and the engine in it: `tied_to_us` gave them a group.
#[cfg(unix)]
fn kill(child: &mut Child) {
    // SAFETY: only sends a signal, and `child` isn't waited for yet, so its
    // number is still its own.
    unsafe { libc::kill(-(child.id() as i32), libc::SIGKILL) };
}

#[cfg(not(unix))]
fn kill(child: &mut Child) {
    let _ = child.kill();
}

fn stop_when_idle() {
    loop {
        thread::sleep(Duration::from_secs(10));
        let limit = if IS_WANTED.load(Ordering::Acquire) {
            IDLE
        } else {
            UNWANTED
        };
        let mut running = running();
        match running.as_ref() {
            None => return,
            Some(engine) if engine.used.elapsed() < limit => {}
            Some(_) => {
                let idle = running.take();
                drop(running);
                if let Some(idle) = idle {
                    end(idle.child);
                    tracing::info!("unloaded the idle translation model");
                }
                return;
            }
        }
    }
}

#[derive(Deserialize)]
struct Answer {
    choices: Vec<Choice>,
}

#[derive(Deserialize)]
struct Choice {
    message: Message,
    finish_reason: Option<String>,
}

#[derive(Deserialize)]
struct Message {
    content: Option<String>,
}

impl Server {
    /// One answer to `messages`, of at most `room` tokens.
    pub(super) fn ask(
        &self,
        messages: &Value,
        room: usize,
        deadline: Duration,
        cancelled: &AtomicBool,
    ) -> Result<String> {
        let started = Instant::now();
        check(started, deadline, cancelled)?;
        let body = serde_json::to_vec(&json!({
            "messages": messages,
            "max_tokens": room,
            "temperature": 0,
            "chat_template_kwargs": { "enable_thinking": false },
        }))?;
        let (sender, answer) = channel();
        let server = self.clone();
        // Waiting here instead lets Esc and the deadline end the wait at once.
        thread::spawn(move || {
            let _ = sender.send(server.post(&body, deadline));
        });
        let answer = loop {
            match answer.recv_timeout(POLL) {
                Ok(answer) => break answer?,
                Err(RecvTimeoutError::Timeout) => check(started, deadline, cancelled)?,
                Err(RecvTimeoutError::Disconnected) => return Err(eyre!("{NAME} stopped")),
            }
        };
        if let Some(running) = running().as_mut() {
            running.used = Instant::now();
        }
        read(&answer, room)
    }

    fn post(&self, body: &[u8], deadline: Duration) -> Result<Vec<u8>> {
        let agent = crate::net::loopback_agent(|config| {
            config
                .timeout_global(Some(deadline))
                .http_status_as_error(false)
        });
        let mut response = agent
            .post(format!("http://{}/v1/chat/completions", self.address))
            .header("Authorization", format!("Bearer {}", self.key))
            .header("Content-Type", "application/json")
            .send(body)
            .wrap_err_with(|| format!("{NAME} stopped"))?;
        let status = response.status().as_u16();
        // The body may repeat the dictation, so an error keeps only its number.
        match status {
            200 => Ok(response.body_mut().read_to_vec()?),
            400 => Err(eyre!("{NAME} can't take a text this long")),
            _ => Err(eyre!("{NAME} failed ({status})")),
        }
    }
}

fn read(answer: &[u8], room: usize) -> Result<String> {
    let answer: Answer =
        serde_json::from_slice(answer).map_err(|_| eyre!("{NAME} gave no answer"))?;
    let choice = answer
        .choices
        .into_iter()
        .next()
        .ok_or_else(|| eyre!("{NAME} gave no answer"))?;
    // Half a translation is worse than none. One token was only a warm-up.
    if choice.finish_reason.as_deref() == Some("length") && room > 1 {
        return Err(eyre!("{NAME} didn't finish"));
    }
    Ok(choice.message.content.unwrap_or_default().trim().to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_answer_is_read_whole_or_not_at_all() {
        let answer = |text: &str, reason: &str| {
            serde_json::to_vec(&json!({
                "choices": [{ "message": { "content": text }, "finish_reason": reason }]
            }))
            .unwrap()
        };
        assert_eq!(read(&answer(" Hi.\n", "stop"), 50).unwrap(), "Hi.");
        assert!(read(&answer("Hi and", "length"), 50).is_err());
        assert!(read(b"{}", 50).is_err());
        assert!(read(br#"{"choices":[]}"#, 50).is_err());
    }

    /// Loads the downloaded model, so only when asked for, like
    /// `live_gemma_writes_english`.
    #[test]
    #[ignore = "runs the downloaded model"]
    fn live_idle_engine_is_unloaded() {
        ready(LOAD, &AtomicBool::new(false)).unwrap();
        want(Some("Write English.".into()));
        let last_used = |ago: Duration| {
            running().as_mut().unwrap().used = Instant::now().checked_sub(ago).unwrap();
            thread::sleep(Duration::from_secs(12));
            running().is_some()
        };
        assert!(last_used(IDLE / 2), "still wanted");
        assert!(!last_used(IDLE), "idle");
    }

    /// For `tests/linux/gemma.sh`, which kills it and looks for the engine.
    #[test]
    #[ignore = "waits to be killed, with the downloaded model loaded"]
    fn live_engine_waits_to_be_killed() {
        ready(LOAD, &AtomicBool::new(false)).unwrap();
        println!("\nready {}", std::process::id());
        thread::sleep(Duration::from_secs(120));
    }

    #[cfg(unix)]
    fn lives(pid: &str) -> bool {
        Command::new("/bin/kill")
            .args(["-0", pid])
            .stderr(Stdio::null())
            .status()
            .unwrap()
            .success()
    }

    /// The engine must never outlive Enbate7, holding gigabytes.
    #[cfg(unix)]
    #[test]
    fn the_engine_ends_when_its_pipe_closes_and_the_shell_when_it_does() {
        let folder = std::env::temp_dir();
        let said = folder.join(format!("enbate7-engine-{}", std::process::id()));
        let mut child = tied_to_us(Path::new("/bin/sh"))
            .args(["-c", r#"echo $$ > "$0"; exec sleep 60"#])
            .arg(&said)
            .stdin(Stdio::piped())
            .spawn()
            .unwrap();
        let started = Instant::now();
        let pid = loop {
            let pid = std::fs::read_to_string(&said).unwrap_or_default();
            if pid.ends_with('\n') {
                break pid.trim().to_owned();
            }
            assert!(started.elapsed() < Duration::from_secs(20));
            thread::sleep(POLL);
        };
        std::fs::remove_file(&said).unwrap();
        assert!(lives(&pid));
        assert!(child.try_wait().unwrap().is_none());
        end(child);
        assert!(!lives(&pid));

        let mut failed = tied_to_us(Path::new("/usr/bin/false"))
            .stdin(Stdio::piped())
            .spawn()
            .unwrap();
        let started = Instant::now();
        let status = loop {
            if let Some(status) = failed.try_wait().unwrap() {
                break status;
            }
            assert!(started.elapsed() < Duration::from_secs(20), "it is noticed");
            thread::sleep(POLL);
        };
        assert!(gave_up(status), "{status}");
    }

    /// Something else may hold the pipe, or the engine may be stuck: deleting
    /// the model must not wait for it forever, nor leave it running.
    #[cfg(unix)]
    #[test]
    fn an_engine_that_outlives_its_pipe_is_killed() {
        let said = std::env::temp_dir().join(format!("enbate7-stuck-{}", std::process::id()));
        let mut child = tied_to_us(Path::new("/bin/sh"))
            .args(["-c", r#"echo $$ > "$0"; exec sleep 40"#])
            .arg(&said)
            .stdin(Stdio::piped())
            .spawn()
            .unwrap();
        let started = Instant::now();
        let pid = loop {
            let pid = std::fs::read_to_string(&said).unwrap_or_default();
            if pid.ends_with('\n') {
                break pid.trim().to_owned();
            }
            assert!(started.elapsed() < Duration::from_secs(20));
            thread::sleep(POLL);
        };
        std::fs::remove_file(&said).unwrap();
        let held = child.stdin.take();
        let started = Instant::now();
        end(child);
        assert!(started.elapsed() < Duration::from_secs(20));
        assert!(!lives(&pid));
        drop(held);
    }

    /// Linux short of memory kills the engine: that isn't the graphics card's
    /// fault, and an abort in its driver is.
    #[cfg(unix)]
    #[test]
    fn only_an_engine_that_ended_by_itself_gave_up() {
        let after = |script: &str| {
            let mut child = tied_to_us(Path::new("/bin/sh"))
                .args(["-c", script])
                .stdin(Stdio::piped())
                .stderr(Stdio::null())
                .spawn()
                .unwrap();
            let input = child.stdin.take();
            let status = child.wait().unwrap();
            drop(input);
            gave_up(status)
        };
        assert!(after("kill -ABRT $$"));
        assert!(after("kill -SEGV $$"));
        assert!(!after("kill -KILL $$"));
        assert!(!after("exit 0"));
    }
}
