//! The model's file and the engine that runs it: one download, each checked
//! against its pinned SHA-256 before it is used.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};

use color_eyre::eyre::{Result, WrapErr, bail, eyre};

use crate::transcription::models::sha256_hex;

/// One pinned file of the download.
#[derive(Clone, Copy)]
struct Pinned {
    url: &'static str,
    name: &'static str,
    bytes: u64,
    sha256: &'static str,
}

/// Google's Gemma 4 E4B, 4-bit (Apache 2.0).
const MODEL: Pinned = Pinned {
    url: "/unsloth/gemma-4-E4B-it-qat-GGUF/resolve/8c5a9e4fd5482e2be20fe0bf013b4c262a8f4265/gemma-4-E4B-it-qat-UD-Q4_K_XL.gguf",
    name: "gemma-4-E4B-it-qat-UD-Q4_K_XL.gguf",
    bytes: 4_215_695_776,
    sha256: "df0fd4ee07072c607c29a0a1cb4f98918426cca12f45a2776bdd6ee6d09a4de3",
};

/// llama.cpp's own build (MIT). Only for the systems the whole path has been
/// tried on. Linux's runs on the graphics card through Vulkan, or on the
/// processor without one.
const ENGINE: Option<Pinned> = if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
    Some(Pinned {
        url: "https://github.com/ggml-org/llama.cpp/releases/download/b13852/llama-b13852-bin-macos-arm64.tar.gz",
        name: "llama-b13852",
        bytes: 17_993_546,
        sha256: "4c99ede323ea8b9ffcb6a87f809e2f9e343154f82f41163d0eeebd4b9b29337a",
    })
} else if cfg!(all(target_os = "linux", target_arch = "x86_64")) {
    // flake.nix has the same one.
    Some(Pinned {
        url: "https://github.com/ggml-org/llama.cpp/releases/download/b13852/llama-b13852-bin-ubuntu-vulkan-x64.tar.gz",
        name: "llama-b13852",
        bytes: 33_131_723,
        sha256: "708be63c07f224d916753ed9fbb2e8fb47f7959a82ad422c50290dbafcabd54f",
    })
} else {
    None
};
const SERVER: &str = "llama-server";

/// Where this computer's engine comes from.
enum Engine {
    Download(Pinned),
    /// Its program, already here.
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    Included(PathBuf),
}

fn engine() -> Option<&'static Engine> {
    static ENGINE_HERE: OnceLock<Option<Engine>> = OnceLock::new();
    ENGINE_HERE
        .get_or_init(|| {
            // NixOS can't start a downloaded program, so the Nix package
            // brings the engine and says where it is.
            #[cfg(target_os = "linux")]
            if let Some(server) = std::env::var_os("ENBATE7_LLAMA_SERVER") {
                return Some(Engine::Included(server.into()));
            }
            ENGINE.map(Engine::Download)
        })
        .as_ref()
}

/// What it takes while it runs, for the window.
pub(crate) const MEMORY: &str = "4.5 GB";
/// Left free beside the download, for unpacking it and for the computer.
const SPARE: u64 = 500_000_000;

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) enum Status {
    #[default]
    Missing,
    /// How much of it is here, from 0 to 1.
    Downloading(f32),
    Checking,
    Failed(String),
    Ready,
    Deleting,
}

/// A download or a deletion under way, or why the last download stopped.
struct Work {
    status: Option<Status>,
    cancelled: Arc<AtomicBool>,
}

fn work() -> MutexGuard<'static, Option<Work>> {
    static WORK: Mutex<Option<Work>> = Mutex::new(None);
    WORK.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Takes the model's files for `status`, unless something else has them.
fn begin(status: Status) -> Option<Arc<AtomicBool>> {
    let mut work = work();
    let busy = work
        .as_ref()
        .and_then(|work| work.status.as_ref())
        .is_some_and(|status| !matches!(status, Status::Failed(_)));
    if busy {
        return None;
    }
    let cancelled = Arc::new(AtomicBool::new(false));
    *work = Some(Work {
        status: Some(status),
        cancelled: cancelled.clone(),
    });
    Some(cancelled)
}

fn deleting() -> bool {
    work()
        .as_ref()
        .is_some_and(|work| work.status == Some(Status::Deleting))
}

/// Whether this computer can run it.
pub(crate) fn available() -> bool {
    engine().is_some()
}

/// The download's size, as the window says it.
pub(crate) fn size() -> String {
    let engine = match engine() {
        Some(Engine::Download(engine)) => engine.bytes,
        _ => 0,
    };
    let bytes = MODEL.bytes + engine;
    format!("{:.1} GB", bytes as f64 / 1e9)
}

pub(crate) fn status() -> Status {
    if let Some(status) = work().as_ref().and_then(|work| work.status.clone()) {
        return status;
    }
    match installed() {
        Some(_) => Status::Ready,
        None => Status::Missing,
    }
}

/// The engine's program and the model's file, when both are here to stay.
/// They only get their names once checked.
pub(super) fn installed() -> Option<(PathBuf, PathBuf)> {
    // A dictation begun meanwhile must not start the engine again.
    if deleting() {
        return None;
    }
    let folder = folder().ok()?;
    let server = server(engine()?, &folder);
    let model = folder.join(MODEL.name);
    let whole = fs::metadata(&model).is_ok_and(|file| file.len() == MODEL.bytes);
    (whole && server.is_file()).then_some((server, model))
}

fn server(engine: &Engine, folder: &Path) -> PathBuf {
    match engine {
        Engine::Download(engine) => folder.join(engine.name).join(SERVER),
        Engine::Included(server) => server.clone(),
    }
}

/// Left beside the model once the engine only worked without the graphics
/// card. It holds the version that found out: the next Enbate7 tries again,
/// and so does a new download.
const NO_GPU: &str = "no-gpu";

pub(super) fn gpu_failed() -> bool {
    folder()
        .and_then(|folder| Ok(fs::read_to_string(folder.join(NO_GPU))?))
        .is_ok_and(|version| version == crate::VERSION)
}

pub(super) fn remember_gpu_failed() {
    if let Err(error) =
        folder().and_then(|folder| Ok(fs::write(folder.join(NO_GPU), crate::VERSION)?))
    {
        tracing::warn!(%error, "could not note that the translation model needs the processor");
    }
}

/// All of it lives here and nothing else does.
fn folder() -> Result<PathBuf> {
    Ok(crate::app_paths::models_dir()?.join("translator"))
}

/// Starts the download, or goes on with one that stopped.
pub(crate) fn download() {
    let Some(cancelled) = begin(Status::Downloading(0.0)) else {
        return;
    };
    std::thread::spawn(move || {
        let result = install(&cancelled);
        let mut work = work();
        // A cancelled download may already have a new one in its place.
        if work
            .as_ref()
            .is_none_or(|work| !Arc::ptr_eq(&work.cancelled, &cancelled))
        {
            return;
        }
        *work = match result {
            Err(error) if !cancelled.load(Ordering::Acquire) => {
                tracing::warn!(%error, "the translation model's download failed");
                Some(Work {
                    // The first line is for a person.
                    status: Some(Status::Failed(
                        error.to_string().lines().next().unwrap_or_default().into(),
                    )),
                    cancelled,
                })
            }
            _ => None,
        };
        drop(work);
        // The first load is the slow one, so it isn't left to a dictation.
        if installed().is_some() {
            super::recording_started();
        }
    });
}

/// Stops the download, keeping what is here for the next one.
pub(crate) fn cancel() {
    if let Some(work) = work().as_ref() {
        work.cancelled.store(true, Ordering::Release);
    }
}

/// Removes the model and the engine, behind the window: stopping the engine
/// can take seconds, and so can 4 GB.
pub(crate) fn delete() {
    delete_with(|| {
        super::engine::stop();
        if let Err(error) = folder().and_then(|folder| Ok(fs::remove_dir_all(folder)?)) {
            tracing::warn!(%error, "could not delete the translation model");
        }
    });
}

fn delete_with(remove: impl FnOnce() + Send + 'static) {
    if begin(Status::Deleting).is_none() {
        return;
    }
    std::thread::spawn(move || {
        remove();
        *work() = None;
    });
}

fn show(cancelled: &Arc<AtomicBool>, status: Status) {
    if let Some(work) = work().as_mut()
        && Arc::ptr_eq(&work.cancelled, cancelled)
    {
        work.status = Some(status);
    }
}

fn install(cancelled: &Arc<AtomicBool>) -> Result<()> {
    let engine = engine().ok_or_else(|| eyre!("There is no build of it for this computer yet"))?;
    let folder = folder()?;
    crate::app_paths::create_private_dir(&folder)?;
    let model = folder.join(MODEL.name);
    let model_url = format!(
        "{}{}",
        crate::transcription::hf_endpoint::endpoint(),
        MODEL.url
    );
    let engine_bytes = match engine {
        Engine::Download(engine) => engine.bytes,
        Engine::Included(_) => 0,
    };
    let total = (MODEL.bytes + engine_bytes) as f32;
    let progress = |bytes: u64| {
        // In steps a person can see, so the window isn't drawn for each piece.
        let part = (bytes as f32 / total * 1000.0).floor() / 1000.0;
        show(cancelled, Status::Downloading(part));
    };

    let mut keep = vec![MODEL.name];
    if let Engine::Download(engine) = engine {
        keep.push(engine.name);
        let program = folder.join(engine.name);
        if !program.join(SERVER).is_file() {
            let archive = folder.join("engine.partial");
            fetch(engine, engine.url, &archive, cancelled, progress)?;
            let unpacked = folder.join("engine");
            if unpacked.exists() {
                fs::remove_dir_all(&unpacked)?;
            }
            fs::create_dir(&unpacked)?;
            unpack(&archive, &unpacked)?;
            fs::rename(unpacked.join(engine.name), &program)
                .wrap_err("the engine's download isn't what was expected")?;
            fs::remove_dir_all(&unpacked)?;
            fs::remove_file(&archive)?;
        }
    }
    // Before the 4 GB, not after.
    #[cfg(target_os = "linux")]
    check_starts(&server(engine, &folder))?;
    if !fs::metadata(&model).is_ok_and(|file| file.len() == MODEL.bytes) {
        let partial = folder.join(format!("{}.partial", MODEL.name));
        fetch(&MODEL, &model_url, &partial, cancelled, |bytes| {
            progress(engine_bytes + bytes);
        })?;
        fs::rename(&partial, &model)?;
    }
    remove_older(&folder, &keep);
    Ok(())
}

/// Downloads `file` to `partial` and checks it. What fails the check is
/// removed, so the next try starts over.
fn fetch(
    file: &Pinned,
    url: &str,
    partial: &Path,
    cancelled: &Arc<AtomicBool>,
    progress: impl FnMut(u64),
) -> Result<()> {
    let have = fs::metadata(partial).map_or(0, |file| file.len());
    if have > file.bytes {
        fs::remove_file(partial)?;
    }
    let needed = file.bytes.saturating_sub(have) + SPARE;
    if let Some(folder) = partial.parent()
        && let Ok(free) = fs2::available_space(folder)
        && free < needed
    {
        bail!(
            "It needs {:.1} GB of free space, and there is {:.1} GB",
            needed as f64 / 1e9,
            free as f64 / 1e9
        );
    }
    crate::net::download(
        &crate::net::Download {
            url,
            user_agent: &format!("enbate7/{}", crate::VERSION),
            size: Some(file.bytes),
            canceled: Some(cancelled),
        },
        partial,
        progress,
    )?;
    show(cancelled, Status::Checking);
    if sha256_hex(partial, Some(cancelled))? != file.sha256 {
        fs::remove_file(partial)?;
        bail!("The download was damaged. Try again");
    }
    Ok(())
}

fn unpack(archive: &Path, into: &Path) -> Result<()> {
    let output = crate::desktop::background_process::command("tar")
        .arg("-xzf")
        .arg(archive)
        .arg("-C")
        .arg(into)
        .stdin(Stdio::null())
        .output()
        .wrap_err("could not unpack the engine")?;
    if !output.status.success() {
        bail!("could not unpack the engine ({})", output.status);
    }
    Ok(())
}

/// Whether this Linux has what the engine needs, in words that say what to do.
#[cfg(target_os = "linux")]
fn check_starts(server: &Path) -> Result<()> {
    let output = crate::desktop::background_process::command(server)
        .arg("--version")
        .stdin(Stdio::null())
        .output();
    let said = match output {
        Ok(output) if output.status.success() => return Ok(()),
        Ok(output) => String::from_utf8_lossy(&output.stderr).into_owned(),
        Err(error) => error.to_string(),
    };
    tracing::warn!(%said, "the translation model's engine can't start");
    match missing_library(&said) {
        Some(library) => bail!("It needs {library}. Install that on this computer, then try again"),
        None => bail!("The program that runs it can't start on this computer"),
    }
}

/// The library the system's loader said it couldn't find.
#[cfg(any(target_os = "linux", test))]
fn missing_library(said: &str) -> Option<&str> {
    let (_, rest) = said.split_once("error while loading shared libraries: ")?;
    let (library, _) = rest.split_once(": cannot open shared object file")?;
    Some(library)
}

/// Whatever an earlier Enbate7 used instead of `keep`.
fn remove_older(folder: &Path, keep: &[&str]) {
    let Ok(entries) = fs::read_dir(folder) else {
        return;
    };
    for entry in entries.flatten() {
        if keep.iter().any(|name| entry.file_name() == *name) {
            continue;
        }
        let path = entry.path();
        let removed = if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
            fs::remove_dir_all(&path)
        } else {
            fs::remove_file(&path)
        };
        if let Err(error) = removed {
            tracing::warn!(%error, path = %path.display(), "could not remove an older translation model");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_older_engine_and_model_go_and_the_current_ones_stay() {
        let folder =
            std::env::temp_dir().join(format!("enbate7-translator-{}", std::process::id()));
        fs::create_dir_all(folder.join("llama-old/sub")).unwrap();
        fs::create_dir_all(folder.join("llama-new")).unwrap();
        for file in ["old.gguf", "new.gguf", "llama-old/sub/lib"] {
            fs::write(folder.join(file), "x").unwrap();
        }
        remove_older(&folder, &["llama-new", "new.gguf"]);
        let mut left: Vec<_> = fs::read_dir(&folder)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        left.sort();
        fs::remove_dir_all(&folder).unwrap();
        assert_eq!(left, ["llama-new", "new.gguf"]);
    }

    #[test]
    fn deleting_holds_neither_the_window_nor_a_second_press() {
        let (finish, wait) = std::sync::mpsc::channel::<()>();
        delete_with(move || wait.recv().unwrap());
        assert_eq!(status(), Status::Deleting);
        assert!(installed().is_none(), "no dictation starts it again");
        delete_with(|| panic!("it is already being deleted"));
        assert!(begin(Status::Downloading(0.0)).is_none());
        assert_eq!(status(), Status::Deleting);
        finish.send(()).unwrap();
        let started = std::time::Instant::now();
        while deleting() {
            assert!(started.elapsed() < std::time::Duration::from_secs(10));
            std::thread::yield_now();
        }
        assert!(begin(Status::Downloading(0.0)).is_some());
        *work() = None;
    }

    #[test]
    fn a_missing_library_is_named() {
        let said = "/x/llama-server: error while loading shared libraries: libgomp.so.1: cannot open shared object file: No such file or directory\n";
        assert_eq!(missing_library(said), Some("libgomp.so.1"));
        let newer = "error while loading shared libraries: /x/libggml.so.1: file too short";
        assert_eq!(missing_library(newer), None);
        assert_eq!(missing_library("Illegal instruction"), None);
    }

    /// The Nix package pins the same engine, so what is tried is what runs.
    #[test]
    fn the_nix_package_brings_the_same_engine() {
        let flake = include_str!("../../../flake.nix");
        let engine = ENGINE.map(|engine| engine.name).unwrap_or("llama-b13852");
        let version = engine.strip_prefix("llama-").unwrap();
        assert!(flake.contains(&format!("engineVersion = \"{version}\"")));
    }

    #[test]
    fn the_window_says_the_whole_size() {
        assert_eq!(size(), "4.2 GB");
        assert!(MODEL.url.starts_with('/'), "it is on Hugging Face");
    }
}
