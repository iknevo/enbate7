//! The model's file and the engine that runs it: one download, each checked
//! against its pinned SHA-256 before it is used.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use color_eyre::eyre::{Result, WrapErr, bail, eyre};

use crate::transcription::models::sha256_hex;

/// One pinned file of the download.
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
/// tried on.
const ENGINE: Option<Pinned> = if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
    Some(Pinned {
        url: "https://github.com/ggml-org/llama.cpp/releases/download/b13852/llama-b13852-bin-macos-arm64.tar.gz",
        name: "llama-b13852",
        bytes: 17_993_546,
        sha256: "4c99ede323ea8b9ffcb6a87f809e2f9e343154f82f41163d0eeebd4b9b29337a",
    })
} else {
    None
};
const SERVER: &str = "llama-server";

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
}

/// A download under way, or why the last one stopped.
struct Work {
    status: Option<Status>,
    cancelled: Arc<AtomicBool>,
}

fn work() -> MutexGuard<'static, Option<Work>> {
    static WORK: Mutex<Option<Work>> = Mutex::new(None);
    WORK.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Whether this computer can run it.
pub(crate) fn available() -> bool {
    ENGINE.is_some()
}

/// The download's size, as the window says it.
pub(crate) fn size() -> String {
    let bytes = MODEL.bytes + ENGINE.map_or(0, |engine| engine.bytes);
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

/// The engine's program and the model's file, when both are here. They only
/// get their names once checked.
pub(super) fn installed() -> Option<(PathBuf, PathBuf)> {
    let folder = folder().ok()?;
    let server = folder.join(ENGINE?.name).join(SERVER);
    let model = folder.join(MODEL.name);
    let whole = fs::metadata(&model).is_ok_and(|file| file.len() == MODEL.bytes);
    (whole && server.is_file()).then_some((server, model))
}

/// All of it lives here and nothing else does.
fn folder() -> Result<PathBuf> {
    Ok(crate::app_paths::models_dir()?.join("translator"))
}

/// Starts the download, or goes on with one that stopped.
pub(crate) fn download() {
    let cancelled = Arc::new(AtomicBool::new(false));
    {
        let mut work = work();
        let busy = work
            .as_ref()
            .and_then(|work| work.status.as_ref())
            .is_some_and(|status| !matches!(status, Status::Failed(_)));
        if busy {
            return;
        }
        *work = Some(Work {
            status: Some(Status::Downloading(0.0)),
            cancelled: cancelled.clone(),
        });
    }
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

/// Removes the model and the engine.
pub(crate) fn delete() {
    super::engine::stop();
    if let Err(error) = folder().and_then(|folder| Ok(fs::remove_dir_all(folder)?)) {
        tracing::warn!(%error, "could not delete the translation model");
    }
}

fn show(cancelled: &Arc<AtomicBool>, status: Status) {
    if let Some(work) = work().as_mut()
        && Arc::ptr_eq(&work.cancelled, cancelled)
    {
        work.status = Some(status);
    }
}

fn install(cancelled: &Arc<AtomicBool>) -> Result<()> {
    let engine = ENGINE.ok_or_else(|| eyre!("There is no build of it for this computer yet"))?;
    let folder = folder()?;
    crate::app_paths::create_private_dir(&folder)?;
    let model = folder.join(MODEL.name);
    let model_url = format!(
        "{}{}",
        crate::transcription::hf_endpoint::endpoint(),
        MODEL.url
    );
    let total = (MODEL.bytes + engine.bytes) as f32;
    let progress = |bytes: u64| {
        // In steps a person can see, so the window isn't drawn for each piece.
        let part = (bytes as f32 / total * 1000.0).floor() / 1000.0;
        show(cancelled, Status::Downloading(part));
    };

    let program = folder.join(engine.name);
    if !program.join(SERVER).is_file() {
        let archive = folder.join("engine.partial");
        fetch(&engine, engine.url, &archive, cancelled, progress)?;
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
    if !fs::metadata(&model).is_ok_and(|file| file.len() == MODEL.bytes) {
        let partial = folder.join(format!("{}.partial", MODEL.name));
        fetch(&MODEL, &model_url, &partial, cancelled, |bytes| {
            progress(engine.bytes + bytes);
        })?;
        fs::rename(&partial, &model)?;
    }
    remove_older(&folder, &[engine.name, MODEL.name]);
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
    fn the_window_says_the_whole_size() {
        assert_eq!(size(), "4.2 GB");
        assert!(MODEL.url.starts_with('/'), "it is on Hugging Face");
    }
}
