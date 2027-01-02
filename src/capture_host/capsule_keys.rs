//! The keys the capsule takes while it is on screen, which of them each of its
//! states takes, and the grab that holds them.

use std::sync::atomic::{AtomicU8, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

/// The keys the capsule takes while it is on screen: it never takes focus, so
/// these never reach the app in front.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CapsuleKeys {
    /// The picker: the capture shortcut ([`CapsuleKey::Shortcut`]) and Escape.
    Picker,
    /// A finished capture with Labs › Shortcut pastes a capture: the capture
    /// shortcut alone, which pastes it.
    Shortcut,
}

/// A key the capsule gets.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CapsuleKey {
    /// The capture shortcut: the picker records what it is on, and a finished
    /// capture is pasted.
    Shortcut,
    /// Only the macOS listener hands the capsule Escape.
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    Escape,
}

pub(super) fn takes(keys: CapsuleKeys, key: CapsuleKey) -> bool {
    match keys {
        CapsuleKeys::Picker => true,
        CapsuleKeys::Shortcut => key == CapsuleKey::Shortcut,
    }
}

/// What an [`OnCapsuleKey`] does with one key.
type OnCapsuleKey = Arc<dyn Fn(CapsuleKey) + Send + Sync>;

struct KeyGrab {
    id: u64,
    keys: CapsuleKeys,
    on_key: OnCapsuleKey,
}

static GRAB: Mutex<Option<KeyGrab>> = Mutex::new(None);
static GRABS: AtomicU64 = AtomicU64::new(0);
/// [`GRAB`]'s keys for the tap, without its lock: 0 none, then
/// [`CapsuleKeys::code`].
static GRAB_KEYS: AtomicU8 = AtomicU8::new(0);

impl CapsuleKeys {
    /// The tap's lock-free reading of these keys, in [`GRAB_KEYS`].
    fn code(self) -> u8 {
        match self {
            Self::Picker => 1,
            Self::Shortcut => 2,
        }
    }
}

fn grab() -> MutexGuard<'static, Option<KeyGrab>> {
    GRAB.lock().unwrap_or_else(|error| error.into_inner())
}

/// The capsule takes `keys` until the guard drops; [`CapsuleKeyGrab::set`]
/// changes them. Each key goes to `on_key` on the listener's thread: it must
/// not block. A newer grab replaces an older one.
pub fn take_keys(
    keys: CapsuleKeys,
    on_key: impl Fn(CapsuleKey) + Send + Sync + 'static,
) -> CapsuleKeyGrab {
    let id = GRABS.fetch_add(1, Ordering::Relaxed) + 1;
    *grab() = Some(KeyGrab {
        id,
        keys,
        on_key: Arc::new(on_key),
    });
    GRAB_KEYS.store(keys.code(), Ordering::Release);
    CapsuleKeyGrab(id)
}

/// The capsule's keys; see [`take_keys`].
#[must_use = "the capsule lets the keys go when this drops"]
pub struct CapsuleKeyGrab(u64);

impl CapsuleKeyGrab {
    pub fn set(&self, keys: CapsuleKeys) {
        let mut grab = grab();
        if let Some(current) = grab.as_mut().filter(|grab| grab.id == self.0) {
            current.keys = keys;
            GRAB_KEYS.store(keys.code(), Ordering::Release);
        }
    }
}

impl Drop for CapsuleKeyGrab {
    fn drop(&mut self) {
        let mut grab = grab();
        if grab.as_ref().is_some_and(|grab| grab.id == self.0) {
            *grab = None;
            GRAB_KEYS.store(0, Ordering::Release);
        }
    }
}

/// Whether the capsule's picker is open.
pub fn picking() -> bool {
    GRAB_KEYS.load(Ordering::Acquire) == CapsuleKeys::Picker.code()
}

/// Whether a finished capture takes the capture shortcut.
pub fn suggesting() -> bool {
    GRAB_KEYS.load(Ordering::Acquire) == CapsuleKeys::Shortcut.code()
}

/// Hands `key` to the capsule if its keys include it; false otherwise.
pub fn capsule_key(key: CapsuleKey) -> bool {
    let on_key = grab()
        .as_ref()
        .filter(|grab| takes(grab.keys, key))
        .map(|grab| grab.on_key.clone());
    on_key.map(|on_key| on_key(key)).is_some()
}
