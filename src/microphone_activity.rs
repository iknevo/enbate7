//! Which applications hold the microphone, and which call apps and
//! browsers they are. Applications are keyed by macOS bundle identifiers;
//! the Linux and Windows adapters name processes by executable, which
//! [`canonical_bundle_id`](ActiveMicrophoneApplication::canonical_bundle_id)
//! maps to the same keys.

#[cfg(target_os = "macos")]
use std::ffi::c_void;
#[cfg(target_os = "macos")]
use std::mem::size_of;
#[cfg(target_os = "macos")]
use std::ptr::NonNull;

#[cfg(target_os = "macos")]
use color_eyre::eyre::Result;
#[cfg(target_os = "macos")]
use color_eyre::eyre::eyre;
#[cfg(target_os = "macos")]
use objc2_app_kit::NSRunningApplication;
#[cfg(target_os = "macos")]
use objc2_core_audio::{
    AudioObjectGetPropertyData, AudioObjectGetPropertyDataSize, AudioObjectID,
    AudioObjectPropertyAddress, AudioObjectPropertyScope, AudioObjectPropertySelector,
    kAudioDevicePropertyDeviceUID, kAudioHardwarePropertyProcessObjectList,
    kAudioObjectPropertyElementMain, kAudioObjectPropertyScopeGlobal,
    kAudioObjectPropertyScopeInput, kAudioObjectSystemObject, kAudioProcessPropertyBundleID,
    kAudioProcessPropertyDevices, kAudioProcessPropertyIsRunningInput,
    kAudioProcessPropertyIsRunningOutput, kAudioProcessPropertyPID,
};
#[cfg(target_os = "macos")]
use objc2_core_foundation::{CFRetained, CFString};
#[cfg(target_os = "macos")]
use objc2_foundation::NSString;

mod catalog;
#[cfg(any(test, target_os = "macos"))]
use catalog::canonical_application_name;
#[cfg(target_os = "macos")]
use catalog::is_helper_bundle_id;
pub(crate) use catalog::{canonical_bundle_id_for, is_browser_id};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ActiveMicrophoneApplication {
    pub pid: i32,
    pub bundle_id: String,
    pub name: String,
}

impl ActiveMicrophoneApplication {
    pub fn is_browser(&self) -> bool {
        is_browser_id(self.canonical_bundle_id())
    }

    pub fn canonical_bundle_id(&self) -> Option<&'static str> {
        canonical_bundle_id_for(&self.bundle_id, Some(&self.name))
    }

    fn dedup_key(&self) -> &str {
        self.canonical_bundle_id().unwrap_or(&self.bundle_id)
    }
}

/// One entry per application: a call app's helpers and windows hold the
/// microphone as one.
fn deduplicated(
    mut applications: Vec<ActiveMicrophoneApplication>,
) -> Vec<ActiveMicrophoneApplication> {
    applications.sort_by(|left, right| left.dedup_key().cmp(right.dedup_key()));
    applications.dedup_by(|left, right| left.dedup_key() == right.dedup_key());
    applications
}

/// One of the browsers Enbate7 knows, or one of their audio helpers.
#[cfg(test)]
fn browser_bundle(bundle_id: &str, name: Option<&str>) -> bool {
    is_browser_id(canonical_bundle_id_for(bundle_id, name))
}

#[cfg(target_os = "macos")]
/// Which browser processes to hear.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum BrowserProcesses {
    /// Only those with open output; unknown counts as open.
    Playing,
    All,
}

#[cfg(target_os = "macos")]
impl BrowserProcesses {
    fn includes(self, running_output: Option<bool>) -> bool {
        match self {
            Self::Playing => running_output.unwrap_or(true),
            Self::All => true,
        }
    }
}

#[cfg(target_os = "macos")]
/// The Core Audio process objects of the running browsers, Enbate7 excluded.
pub(crate) fn browser_process_objects(which: BrowserProcesses) -> Result<Vec<AudioObjectID>> {
    Ok(browser_processes(which)?
        .into_iter()
        .map(|(object, _)| object)
        .collect())
}

#[cfg(target_os = "macos")]
/// The running browsers, Enbate7 excluded, each once by the bundle ID a media
/// command reaches it by: the browser's canonical one, or a Safari web app's
/// own, whose media session is the web app's rather than Safari's (#4063).
pub(crate) fn browser_applications(which: BrowserProcesses) -> Result<Vec<String>> {
    let mut applications: Vec<_> = browser_processes(which)?
        .into_iter()
        .map(|(_, application)| application)
        .collect();
    applications.sort_unstable();
    applications.dedup();
    Ok(applications)
}

#[cfg(target_os = "macos")]
/// Each browser process object with the bundle ID of its browser, or of the
/// Safari web app it plays for.
fn browser_processes(which: BrowserProcesses) -> Result<Vec<(AudioObjectID, String)>> {
    objc2::rc::autoreleasepool(|_| {
        let own_pid = std::process::id() as i32;
        let process_objects = property_vec::<AudioObjectID>(
            kAudioObjectSystemObject as AudioObjectID,
            kAudioHardwarePropertyProcessObjectList,
        )?;
        let web_apps = std::cell::OnceCell::new();
        Ok(process_objects
            .into_iter()
            .filter_map(|process_object| {
                let pid = property_value::<i32>(process_object, kAudioProcessPropertyPID).ok()?;
                let bundle_id = property_cf_string(process_object, kAudioProcessPropertyBundleID)?;
                // Safari and its web apps play through a WebKit process told
                // apart only by its name.
                let webkit_gpu = bundle_id.eq_ignore_ascii_case("com.apple.WebKit.GPU");
                let name = webkit_gpu
                    .then(|| running_application_info(pid))
                    .flatten()
                    .and_then(|(_, name)| name);
                let application = match canonical_bundle_id_for(&bundle_id, name.as_deref())
                    .filter(|&application| is_browser_id(Some(application)))
                {
                    Some(application) => application.to_owned(),
                    None if webkit_gpu => catalog::safari_web_app_for(
                        name.as_deref()?,
                        web_apps.get_or_init(safari_web_apps),
                    )?
                    .to_owned(),
                    None => return None,
                };
                (pid != own_pid
                    && which.includes(
                        property_value::<u32>(process_object, kAudioProcessPropertyIsRunningOutput)
                            .ok()
                            .map(|running| running != 0),
                    ))
                .then_some((process_object, application))
            })
            .collect())
    })
}

#[cfg(target_os = "macos")]
/// The running Safari web apps by (bundle ID, name).
fn safari_web_apps() -> Vec<(String, String)> {
    objc2_app_kit::NSWorkspace::sharedWorkspace()
        .runningApplications()
        .iter()
        .filter_map(|application| {
            let bundle_id = application.bundleIdentifier()?.to_string();
            let prefix = catalog::SAFARI_WEB_APP_PREFIX;
            let is_web_app = bundle_id
                .get(..prefix.len())
                .is_some_and(|start| start.eq_ignore_ascii_case(prefix));
            let name = application.localizedName()?.to_string();
            is_web_app.then_some((bundle_id, name))
        })
        .collect()
}

#[cfg(target_os = "macos")]
/// Whether any Core Audio process other than Enbate7 reports active output right
/// now, including CLI tools and daemons without a bundle identifier. `None`
/// when Core Audio's process list cannot be read.
pub(crate) fn any_other_process_running_output() -> Option<bool> {
    let own_pid = std::process::id() as i32;
    let process_objects = property_vec::<AudioObjectID>(
        kAudioObjectSystemObject as AudioObjectID,
        kAudioHardwarePropertyProcessObjectList,
    )
    .ok()?;
    for process_object in process_objects {
        if property_value::<i32>(process_object, kAudioProcessPropertyPID).ok() == Some(own_pid) {
            continue;
        }
        if property_value::<u32>(process_object, kAudioProcessPropertyIsRunningOutput)
            .is_ok_and(|running| running != 0)
        {
            return Some(true);
        }
    }
    Some(false)
}

#[cfg(target_os = "macos")]
/// The process IDs recording from the input device `uid`, read from Core
/// Audio's process metadata: devices only, never audio samples. Enbate7's own
/// process is included; a caller that records excludes itself. A failed
/// per-process read, including a listed device's UID, fails the whole call,
/// so a dropped pid is never mistaken for an app that stopped recording.
pub(crate) fn input_recorders(uid: &str) -> Result<Vec<i32>> {
    objc2::rc::autoreleasepool(|_| {
        let process_objects = property_vec::<AudioObjectID>(
            kAudioObjectSystemObject as AudioObjectID,
            kAudioHardwarePropertyProcessObjectList,
        )?;
        let mut pids = Vec::new();
        for process_object in process_objects {
            let recording =
                property_value::<u32>(process_object, kAudioProcessPropertyIsRunningInput)?;
            if recording == 0 {
                continue;
            }
            let devices = property_vec_in::<AudioObjectID>(
                process_object,
                kAudioProcessPropertyDevices,
                kAudioObjectPropertyScopeInput,
            )?;
            let mut records_uid = false;
            for device in devices {
                let device_uid = property_cf_string(device, kAudioDevicePropertyDeviceUID)
                    .ok_or_else(|| {
                        eyre!("could not read a recording process's input device uid")
                    })?;
                if device_uid == uid {
                    records_uid = true;
                    break;
                }
            }
            if !records_uid {
                continue;
            }
            let pid = property_value::<i32>(process_object, kAudioProcessPropertyPID)?;
            pids.push(pid);
        }
        Ok(pids)
    })
}

#[cfg(target_os = "macos")]
static CALL_HOST: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);

/// Keep a shared call daemon attached to its host across focus changes.
#[cfg(target_os = "macos")]
fn call_host_bundle() -> Option<String> {
    let mut host = CALL_HOST.lock().unwrap_or_else(|e| e.into_inner());
    if host
        .as_deref()
        .is_some_and(|id| running_application_by_bundle_id(id).is_none())
    {
        *host = None;
    }
    host.get_or_insert_with(|| {
        frontmost_bundle_id()
            .filter(|id| matches!(id.as_str(), FACETIME_BUNDLE_ID | PHONE_BUNDLE_ID))
            .unwrap_or_else(|| FACETIME_BUNDLE_ID.into())
    });
    host.clone()
}

#[cfg(target_os = "macos")]
fn display_name(bundle_id: &str, localized_name: Option<String>) -> String {
    if !is_helper_bundle_id(bundle_id)
        && let Some(name) = localized_name.as_ref().filter(|name| !name.is_empty())
    {
        return name.clone();
    }
    if let Some(canonical) = canonical_bundle_id_for(bundle_id, localized_name.as_deref())
        && let Some(name) = canonical_application_name(canonical)
    {
        return name.to_string();
    }
    localized_name
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| bundle_id.to_string())
}

#[cfg(target_os = "macos")]
const FACETIME_BUNDLE_ID: &str = "com.apple.FaceTime";
#[cfg(target_os = "macos")]
const PHONE_BUNDLE_ID: &str = "com.apple.mobilephone";

#[cfg(all(test, target_os = "macos"))]
fn resolve_application_with(
    pid: i32,
    audio_bundle_id: Option<String>,
    lookup_running_app: impl FnMut(i32) -> Option<(String, Option<String>)>,
    lookup_parent_pid: impl FnMut(i32) -> Option<i32>,
    lookup_running_by_bundle: impl FnMut(&str) -> Option<(i32, String)>,
) -> Option<ActiveMicrophoneApplication> {
    resolve_application_with_frontmost(
        pid,
        audio_bundle_id,
        lookup_running_app,
        lookup_parent_pid,
        lookup_running_by_bundle,
        || None,
    )
}

#[cfg(target_os = "macos")]
fn resolve_application_with_frontmost(
    pid: i32,
    audio_bundle_id: Option<String>,
    mut lookup_running_app: impl FnMut(i32) -> Option<(String, Option<String>)>,
    mut lookup_parent_pid: impl FnMut(i32) -> Option<i32>,
    mut lookup_running_by_bundle: impl FnMut(&str) -> Option<(i32, String)>,
    lookup_frontmost_bundle: impl FnOnce() -> Option<String>,
) -> Option<ActiveMicrophoneApplication> {
    let direct = lookup_running_app(pid);
    if let Some((ref bundle_id, ref name)) = direct
        && !is_helper_bundle_id(bundle_id)
    {
        return Some(ActiveMicrophoneApplication {
            pid,
            name: display_name(bundle_id, name.clone()),
            bundle_id: bundle_id.clone(),
        });
    }

    // Chromium and Electron run microphone input in a sandboxed utility
    // process (`audio.mojom.AudioService`) that does not register with
    // LaunchServices, so `NSRunningApplication(processIdentifier:)` returns
    // nil for the helper PID while its parent process is the host browser/app.
    let mut current_pid = pid;
    for _ in 0..4 {
        let Some(parent) = lookup_parent_pid(current_pid) else {
            break;
        };
        if let Some((parent_bundle, parent_name)) = lookup_running_app(parent)
            && !is_helper_bundle_id(&parent_bundle)
            && audio_bundle_id.as_deref().is_none_or(|audio_bundle| {
                is_helper_bundle_id(audio_bundle)
                    || audio_bundle.eq_ignore_ascii_case(&parent_bundle)
                    || (canonical_bundle_id_for(audio_bundle, None).is_some()
                        && canonical_bundle_id_for(audio_bundle, None)
                            == canonical_bundle_id_for(&parent_bundle, parent_name.as_deref()))
            })
        {
            return Some(ActiveMicrophoneApplication {
                pid: parent,
                name: display_name(&parent_bundle, parent_name),
                bundle_id: parent_bundle,
            });
        }
        current_pid = parent;
    }

    // FaceTime and the Phone app (Wi-Fi Calling, calls relayed from iPhone)
    // both run call audio through `avconferenced`. Attribute it to whichever
    // of them is running, preferring the frontmost one when both are.
    if audio_bundle_id.as_deref() == Some("com.apple.avconferenced") {
        let facetime = lookup_running_by_bundle(FACETIME_BUNDLE_ID);
        let phone = lookup_running_by_bundle(PHONE_BUNDLE_ID);
        let (bundle_id, (host_pid, host_name)) = match (facetime, phone) {
            (Some(facetime), Some(phone)) => {
                if lookup_frontmost_bundle()
                    .is_some_and(|front| front.eq_ignore_ascii_case(PHONE_BUNDLE_ID))
                {
                    (PHONE_BUNDLE_ID, phone)
                } else {
                    (FACETIME_BUNDLE_ID, facetime)
                }
            }
            (Some(facetime), None) => (FACETIME_BUNDLE_ID, facetime),
            (None, Some(phone)) => (PHONE_BUNDLE_ID, phone),
            (None, None) => return None,
        };
        return Some(ActiveMicrophoneApplication {
            pid: host_pid,
            bundle_id: bundle_id.into(),
            name: host_name,
        });
    }

    let (bundle_id, localized_name) = match (direct, audio_bundle_id) {
        (Some((bundle_id, name)), _) => (bundle_id, name),
        (None, Some(bundle_id)) => (bundle_id, None),
        (None, None) => return None,
    };

    if is_helper_bundle_id(&bundle_id)
        && let Some(canonical) = canonical_bundle_id_for(&bundle_id, localized_name.as_deref())
        && let Some((host_pid, host_name)) = lookup_running_by_bundle(canonical)
    {
        return Some(ActiveMicrophoneApplication {
            pid: host_pid,
            bundle_id: canonical.into(),
            name: host_name,
        });
    }

    Some(ActiveMicrophoneApplication {
        pid,
        name: display_name(&bundle_id, localized_name),
        bundle_id,
    })
}

#[cfg(target_os = "macos")]
fn running_application_info(pid: i32) -> Option<(String, Option<String>)> {
    let application = NSRunningApplication::runningApplicationWithProcessIdentifier(pid)?;
    let bundle_id = application.bundleIdentifier()?.to_string();
    if bundle_id.is_empty() {
        return None;
    }
    let name = application.localizedName().map(|name| name.to_string());
    Some((bundle_id, name))
}

#[cfg(target_os = "macos")]
pub(crate) fn running_application_by_bundle_id(bundle_id: &str) -> Option<(i32, String)> {
    let candidates = NSRunningApplication::runningApplicationsWithBundleIdentifier(
        &NSString::from_str(bundle_id),
    );
    let application = candidates.firstObject()?;
    let pid = application.processIdentifier();
    let name = application
        .localizedName()
        .map(|name| name.to_string())
        .filter(|name| !name.is_empty())
        .or_else(|| canonical_application_name(bundle_id).map(str::to_string))
        .unwrap_or_else(|| bundle_id.to_string());
    Some((pid, name))
}

#[cfg(target_os = "macos")]
fn frontmost_bundle_id() -> Option<String> {
    objc2::rc::autoreleasepool(|_| {
        let application = objc2_app_kit::NSWorkspace::sharedWorkspace().frontmostApplication()?;
        Some(application.bundleIdentifier()?.to_string())
    })
}

#[cfg(target_os = "macos")]
fn parent_pid(pid: i32) -> Option<i32> {
    if pid <= 1 {
        return None;
    }
    let mut info: libc::proc_bsdinfo = unsafe { std::mem::zeroed() };
    let size = size_of::<libc::proc_bsdinfo>() as libc::c_int;
    let written = unsafe {
        libc::proc_pidinfo(
            pid,
            libc::PROC_PIDTBSDINFO,
            0,
            (&raw mut info).cast::<c_void>(),
            size,
        )
    };
    if written != size {
        return None;
    }
    let ppid = i32::try_from(info.pbi_ppid).ok()?;
    (ppid > 1 && ppid != pid).then_some(ppid)
}

#[cfg(target_os = "macos")]
/// AppKit returns these lookups autoreleased. A plain thread has no pool to
/// drain them, so each call would otherwise keep every `NSRunningApplication`
/// it touched for the life of the process.
pub fn active_microphone_applications() -> Result<Vec<ActiveMicrophoneApplication>> {
    objc2::rc::autoreleasepool(|_| inspect_microphone_applications(None))
}

#[cfg(target_os = "macos")]
pub(crate) fn applications_using_input(
    device: AudioObjectID,
) -> Result<Vec<ActiveMicrophoneApplication>> {
    objc2::rc::autoreleasepool(|_| inspect_microphone_applications(Some(device)))
}

#[cfg(target_os = "macos")]
fn inspect_microphone_applications(
    device: Option<AudioObjectID>,
) -> Result<Vec<ActiveMicrophoneApplication>> {
    let process_objects = property_vec::<AudioObjectID>(
        kAudioObjectSystemObject as AudioObjectID,
        kAudioHardwarePropertyProcessObjectList,
    )?;
    let mut applications = Vec::new();
    let mut shared_call_active = false;
    for process_object in process_objects {
        let shared = property_cf_string(process_object, kAudioProcessPropertyBundleID).as_deref()
            == Some("com.apple.avconferenced");
        if shared {
            shared_call_active |= [
                kAudioProcessPropertyIsRunningInput,
                kAudioProcessPropertyIsRunningOutput,
            ]
            .into_iter()
            .any(|property| {
                property_value::<u32>(process_object, property).map_or(true, |running| running != 0)
            });
        }
        let Ok(is_running_input) =
            property_value::<u32>(process_object, kAudioProcessPropertyIsRunningInput)
        else {
            continue;
        };
        if is_running_input == 0
            || device.is_some_and(|id| {
                !property_vec_in::<AudioObjectID>(
                    process_object,
                    kAudioProcessPropertyDevices,
                    kAudioObjectPropertyScopeInput,
                )
                .is_ok_and(|devices| devices.contains(&id))
            })
        {
            continue;
        }
        let Ok(pid) = property_value::<i32>(process_object, kAudioProcessPropertyPID) else {
            continue;
        };
        let audio_bundle_id = property_cf_string(process_object, kAudioProcessPropertyBundleID);
        let Some(application) = resolve_application_with_frontmost(
            pid,
            audio_bundle_id,
            running_application_info,
            parent_pid,
            running_application_by_bundle_id,
            call_host_bundle,
        ) else {
            continue;
        };
        if shared {
            *CALL_HOST.lock().unwrap_or_else(|e| e.into_inner()) =
                Some(application.bundle_id.clone());
        }
        applications.push(application);
    }
    if !shared_call_active {
        *CALL_HOST.lock().unwrap_or_else(|e| e.into_inner()) = None;
    }
    Ok(deduplicated(applications))
}

#[cfg(target_os = "macos")]
fn property_address(selector: AudioObjectPropertySelector) -> AudioObjectPropertyAddress {
    property_address_in(selector, kAudioObjectPropertyScopeGlobal)
}

#[cfg(target_os = "macos")]
fn property_address_in(
    selector: AudioObjectPropertySelector,
    scope: AudioObjectPropertyScope,
) -> AudioObjectPropertyAddress {
    AudioObjectPropertyAddress {
        mSelector: selector,
        mScope: scope,
        mElement: kAudioObjectPropertyElementMain,
    }
}

#[cfg(target_os = "macos")]
fn property_value<T: Copy + Default>(
    object: AudioObjectID,
    selector: AudioObjectPropertySelector,
) -> Result<T> {
    let mut value = T::default();
    let mut size = size_of::<T>() as u32;
    let mut address = property_address(selector);
    let status = unsafe {
        AudioObjectGetPropertyData(
            object,
            NonNull::from(&mut address),
            0,
            std::ptr::null(),
            NonNull::from(&mut size),
            NonNull::from(&mut value).cast::<c_void>(),
        )
    };
    if status == 0 && size as usize == size_of::<T>() {
        Ok(value)
    } else {
        Err(eyre!(
            "CoreAudio property {selector:#x} failed with status {status} and size {size}"
        ))
    }
}

#[cfg(target_os = "macos")]
fn property_vec<T: Copy + Default>(
    object: AudioObjectID,
    selector: AudioObjectPropertySelector,
) -> Result<Vec<T>> {
    property_vec_in(object, selector, kAudioObjectPropertyScopeGlobal)
}

#[cfg(target_os = "macos")]
fn property_vec_in<T: Copy + Default>(
    object: AudioObjectID,
    selector: AudioObjectPropertySelector,
    scope: AudioObjectPropertyScope,
) -> Result<Vec<T>> {
    let mut address = property_address_in(selector, scope);
    let mut size = 0;
    let status = unsafe {
        AudioObjectGetPropertyDataSize(
            object,
            NonNull::from(&mut address),
            0,
            std::ptr::null(),
            NonNull::from(&mut size),
        )
    };
    if status != 0 {
        return Err(eyre!(
            "CoreAudio property size {selector:#x} failed with status {status}"
        ));
    }
    if !(size as usize).is_multiple_of(size_of::<T>()) {
        return Err(eyre!(
            "CoreAudio property {selector:#x} had invalid size {size}"
        ));
    }
    let mut values = vec![T::default(); size as usize / size_of::<T>()];
    if values.is_empty() {
        return Ok(values);
    }
    let status = unsafe {
        AudioObjectGetPropertyData(
            object,
            NonNull::from(&mut address),
            0,
            std::ptr::null(),
            NonNull::from(&mut size),
            NonNull::new(values.as_mut_ptr().cast::<c_void>())
                .ok_or_else(|| eyre!("CoreAudio returned a null output buffer"))?,
        )
    };
    if status == 0 {
        values.truncate(size as usize / size_of::<T>());
        Ok(values)
    } else {
        Err(eyre!(
            "CoreAudio property {selector:#x} failed with status {status}"
        ))
    }
}

#[cfg(target_os = "macos")]
fn property_cf_string(
    object: AudioObjectID,
    selector: AudioObjectPropertySelector,
) -> Option<String> {
    let mut raw: *const CFString = std::ptr::null();
    let mut size = size_of::<*const CFString>() as u32;
    let mut address = property_address(selector);
    let status = unsafe {
        AudioObjectGetPropertyData(
            object,
            NonNull::from(&mut address),
            0,
            std::ptr::null(),
            NonNull::from(&mut size),
            NonNull::from(&mut raw).cast::<c_void>(),
        )
    };
    if status != 0 || size as usize != size_of::<*const CFString>() {
        return None;
    }
    let ptr = NonNull::new(raw.cast_mut())?;
    let cf_string = unsafe { CFRetained::from_raw(ptr) };
    let value = cf_string.to_string();
    (!value.is_empty()).then_some(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(target_os = "macos")]
    fn physical_footprint() -> u64 {
        let mut info: libc::rusage_info_v4 = unsafe { std::mem::zeroed() };
        let status = unsafe {
            libc::proc_pid_rusage(
                std::process::id() as i32,
                libc::RUSAGE_INFO_V4,
                (&raw mut info).cast(),
            )
        };
        assert_eq!(status, 0);
        info.ri_phys_footprint
    }

    /// Polls from a thread without an autorelease
    /// pool. Run alone: footprint is process-wide.
    #[cfg(target_os = "macos")]
    #[test]
    #[ignore = "measures process footprint; needs another app using the microphone"]
    fn polling_microphone_activity_does_not_accumulate_running_applications() {
        std::thread::spawn(|| {
            assert!(
                !active_microphone_applications().unwrap().is_empty(),
                "an app must be using the microphone"
            );
            let before = physical_footprint();
            for _ in 0..20_000 {
                active_microphone_applications().unwrap();
            }
            let grown = physical_footprint().saturating_sub(before);
            println!("footprint grew {} KB over 20,000 polls", grown / 1024);
            assert!(grown < 2 * 1024 * 1024, "grew {grown} bytes");
        })
        .join()
        .unwrap();
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn resolves_unregistered_chromium_and_electron_audio_helpers_to_their_host_apps() {
        // Brave's sandboxed `audio.mojom.AudioService` helper is not registered in
        // `NSRunningApplication`, reports `com.brave.Browser.helper` to CoreAudio,
        // and is a child of the main `Brave Browser` process.
        let brave = resolve_application_with(
            2352,
            Some("com.brave.Browser.helper".into()),
            |pid| match pid {
                1592 => Some(("com.brave.Browser".into(), Some("Brave Browser".into()))),
                _ => None,
            },
            |pid| (pid == 2352).then_some(1592),
            |_| None,
        )
        .unwrap();
        assert_eq!(
            brave,
            ActiveMicrophoneApplication {
                pid: 1592,
                bundle_id: "com.brave.Browser".into(),
                name: "Brave Browser".into(),
            }
        );
        assert!(brave.is_browser());
        assert_eq!(brave.canonical_bundle_id(), Some("com.brave.Browser"));

        // Slack's audio utility process behaves the same way.
        let slack = resolve_application_with(
            31807,
            Some("com.tinyspeck.slackmacgap.helper".into()),
            |pid| match pid {
                31782 => Some(("com.tinyspeck.slackmacgap".into(), Some("Slack".into()))),
                _ => None,
            },
            |pid| (pid == 31807).then_some(31782),
            |_| None,
        )
        .unwrap();
        assert_eq!(
            slack,
            ActiveMicrophoneApplication {
                pid: 31782,
                bundle_id: "com.tinyspeck.slackmacgap".into(),
                name: "Slack".into(),
            }
        );
        assert!(!slack.is_browser());
        assert_eq!(
            slack.canonical_bundle_id(),
            Some("com.tinyspeck.slackmacgap")
        );
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn resolves_helper_bundle_ids_when_parent_lookup_is_unavailable() {
        let chrome = resolve_application_with(
            4100,
            Some("com.google.Chrome.helper".into()),
            |_| None,
            |_| None,
            |bundle| (bundle == "com.google.Chrome").then_some((4000, "Google Chrome".into())),
        )
        .unwrap();
        assert_eq!(
            chrome,
            ActiveMicrophoneApplication {
                pid: 4000,
                bundle_id: "com.google.Chrome".into(),
                name: "Google Chrome".into(),
            }
        );

        let zoom = resolve_application_with(
            9010,
            Some("us.zoom.CptHost".into()),
            |_| Some(("us.zoom.CptHost".into(), Some("CptHost".into()))),
            |_| None,
            |bundle| (bundle == "us.zoom.xos").then_some((9000, "zoom.us".into())),
        )
        .unwrap();
        assert_eq!(
            zoom,
            ActiveMicrophoneApplication {
                pid: 9000,
                bundle_id: "us.zoom.xos".into(),
                name: "zoom.us".into(),
            }
        );
        assert_eq!(zoom.canonical_bundle_id(), Some("us.zoom.xos"));

        // Hyphenated and foreign-namespace helpers resolve to their host apps.
        let dingtalk = resolve_application_with(
            9110,
            Some("com.alibaba.DingTalk-Helper".into()),
            |_| {
                Some((
                    "com.alibaba.DingTalk-Helper".into(),
                    Some("DingTalk Helper".into()),
                ))
            },
            |_| None,
            |bundle| (bundle == "com.alibaba.DingTalkMac").then_some((9100, "DingTalk".into())),
        )
        .unwrap();
        assert_eq!(
            dingtalk.canonical_bundle_id(),
            Some("com.alibaba.DingTalkMac")
        );
        assert_eq!(dingtalk.name, "DingTalk");

        let feishu = resolve_application_with(
            9210,
            Some("com.bytedance.lark.helper".into()),
            |_| None,
            |pid| (pid == 9210).then_some(9200),
            |_| None,
        );
        assert_eq!(
            feishu.unwrap().canonical_bundle_id(),
            Some("com.electron.lark")
        );
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn attributes_safari_webkit_gpu_and_facetime_avconferenced_only_when_active() {
        let safari = resolve_application_with(
            7100,
            Some("com.apple.WebKit.GPU".into()),
            |_| {
                Some((
                    "com.apple.WebKit.GPU".into(),
                    Some("Safari Graphics and Media".into()),
                ))
            },
            |_| None,
            |bundle| (bundle == "com.apple.Safari").then_some((7000, "Safari".into())),
        )
        .unwrap();
        assert_eq!(safari.canonical_bundle_id(), Some("com.apple.Safari"));
        assert!(safari.is_browser());

        let non_safari_webkit = resolve_application_with(
            7200,
            Some("com.apple.WebKit.GPU".into()),
            |_| {
                Some((
                    "com.apple.WebKit.GPU".into(),
                    Some("Mail Graphics and Media".into()),
                ))
            },
            |_| None,
            |_| Some((7000, "Safari".into())),
        )
        .unwrap();
        assert_eq!(non_safari_webkit.canonical_bundle_id(), None);

        let facetime = resolve_application_with(
            8100,
            Some("com.apple.avconferenced".into()),
            |_| None,
            |_| None,
            |bundle| (bundle == "com.apple.FaceTime").then_some((8000, "FaceTime".into())),
        )
        .unwrap();
        assert_eq!(facetime.canonical_bundle_id(), Some("com.apple.FaceTime"));
        assert_eq!(facetime.name, "FaceTime");

        assert!(
            resolve_application_with(
                8100,
                Some("com.apple.avconferenced".into()),
                |_| None,
                |_| None,
                |_| None,
            )
            .is_none()
        );
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn attributes_avconferenced_to_phone_when_phone_hosts_the_call() {
        let running = |facetime: bool| {
            move |bundle: &str| match bundle {
                "com.apple.mobilephone" => Some((8200, "Phone".to_string())),
                "com.apple.FaceTime" if facetime => Some((8000, "FaceTime".to_string())),
                _ => None,
            }
        };
        let resolve = |facetime: bool, front: Option<&str>| {
            resolve_application_with_frontmost(
                8100,
                Some("com.apple.avconferenced".into()),
                |_| None,
                |_| None,
                running(facetime),
                || front.map(str::to_string),
            )
            .unwrap()
        };

        let phone_only = resolve(false, None);
        assert_eq!(
            phone_only.canonical_bundle_id(),
            Some("com.apple.mobilephone")
        );
        assert_eq!((phone_only.pid, phone_only.name.as_str()), (8200, "Phone"));

        let both_phone_front = resolve(true, Some("com.apple.mobilephone"));
        assert_eq!(
            both_phone_front.canonical_bundle_id(),
            Some("com.apple.mobilephone")
        );

        let both_other_front = resolve(true, Some("com.apple.Safari"));
        assert_eq!(
            both_other_front.canonical_bundle_id(),
            Some("com.apple.FaceTime")
        );
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn a_pause_taps_only_browsers_with_open_output() {
        assert!(BrowserProcesses::Playing.includes(Some(true)));
        assert!(!BrowserProcesses::Playing.includes(Some(false)));
        assert!(BrowserProcesses::Playing.includes(None));
        assert!(BrowserProcesses::All.includes(Some(false)));
    }

    #[test]
    fn a_helper_process_belongs_to_the_app_its_bundle_id_names() {
        for (bundle_id, canonical) in [
            ("com.google.Chrome.helper.Renderer", "com.google.Chrome"),
            ("us.zoom.CptHost", "us.zoom.xos"),
            ("com.microsoft.teams2.helper", "com.microsoft.teams2"),
            ("app.zen-browser.zen-gpu-helper", "app.zen-browser.zen"),
        ] {
            assert_eq!(
                canonical_bundle_id_for(bundle_id, None),
                Some(canonical),
                "{bundle_id}"
            );
        }
    }

    #[test]
    fn browser_bundles_include_helpers() {
        assert!(browser_bundle("com.brave.Browser.helper", None));
        assert!(browser_bundle("com.google.Chrome.helper", None));
        assert!(browser_bundle("net.imput.helium.helper", None));
        assert!(browser_bundle("com.ardia.browser.helper", None));
        assert!(browser_bundle("at.studio.AsideBrowser.helper", None));
        assert!(browser_bundle("company.thebrowser.dia.helper", None));
        assert!(browser_bundle("dev.serafim.fast.core", None));
        assert!(!browser_bundle("dev.serafim.faster", None));
        assert!(browser_bundle("app.zen-browser.zen", None));
        assert!(browser_bundle("app.zen-browser.plugincontainer", None));
        assert!(browser_bundle(
            "com.apple.WebKit.GPU",
            Some("Safari Graphics and Media")
        ));
        assert!(!browser_bundle(
            "com.apple.WebKit.GPU",
            Some("Mail Graphics and Media")
        ));
        assert!(!browser_bundle("com.spotify.client", None));
        assert!(!browser_bundle("com.kitlangton.hex2", None));
    }

    #[test]
    fn canonical_bundle_matching_covers_supported_apps_and_variants() {
        for (bundle_id, name, expected, browser) in [
            ("us.zoom.xos", "zoom.us", Some("us.zoom.xos"), false),
            ("us.zoom.CptHost", "CptHost", Some("us.zoom.xos"), false),
            (
                "com.microsoft.teams2",
                "Microsoft Teams",
                Some("com.microsoft.teams2"),
                false,
            ),
            (
                "com.microsoft.teams2.helper",
                "Microsoft Teams Helper",
                Some("com.microsoft.teams2"),
                false,
            ),
            (
                "com.tinyspeck.slackmacgap.helper",
                "Slack Helper",
                Some("com.tinyspeck.slackmacgap"),
                false,
            ),
            (
                "com.brave.Browser.beta",
                "Brave Browser Beta",
                Some("com.brave.Browser"),
                true,
            ),
            (
                "com.google.Chrome.canary",
                "Google Chrome Canary",
                Some("com.google.Chrome"),
                true,
            ),
            (
                "org.mozilla.plugincontainer",
                "plugin-container",
                Some("org.mozilla.firefox"),
                true,
            ),
            (
                "com.microsoft.edgemac.helper",
                "Microsoft Edge Helper",
                Some("com.microsoft.edgemac"),
                true,
            ),
            (
                "company.thebrowser.Browser",
                "Arc",
                Some("company.thebrowser.Browser"),
                true,
            ),
            (
                "company.thebrowser.browser.helper",
                "Browser Helper",
                Some("company.thebrowser.Browser"),
                true,
            ),
            (
                "company.thebrowser.dia",
                "Dia",
                Some("company.thebrowser.dia"),
                true,
            ),
            (
                "company.thebrowser.dia.helper",
                "Dia Helper",
                Some("company.thebrowser.dia"),
                true,
            ),
            (
                "at.studio.AsideBrowser",
                "Aside",
                Some("at.studio.AsideBrowser"),
                true,
            ),
            (
                "at.studio.AsideBrowser.helper",
                "Aside Helper",
                Some("at.studio.AsideBrowser"),
                true,
            ),
            ("net.imput.helium", "Helium", Some("net.imput.helium"), true),
            (
                "net.imput.helium.helper",
                "Helium Helper",
                Some("net.imput.helium"),
                true,
            ),
            (
                "net.imput.helium.helper.Renderer",
                "Helium Helper (Renderer)",
                Some("net.imput.helium"),
                true,
            ),
            (
                "com.ardia.browser",
                "Ardia",
                Some("com.ardia.browser"),
                true,
            ),
            (
                "com.ardia.browser.helper",
                "Ardia Helper",
                Some("com.ardia.browser"),
                true,
            ),
            (
                "app.zen-browser.zen",
                "Zen",
                Some("app.zen-browser.zen"),
                true,
            ),
            (
                "app.zen-browser.plugincontainer",
                "plugin-container",
                Some("app.zen-browser.zen"),
                true,
            ),
            (
                "app.zen-browser.zen-gpu-helper",
                "Zen GPU Helper",
                Some("app.zen-browser.zen"),
                true,
            ),
            (
                "app.zen-browser.zen-media-plugin-helper",
                "Zen Media Plugin Helper",
                Some("app.zen-browser.zen"),
                true,
            ),
            ("anomaly.hex", "Enbate7", None, false),
            ("zoom", "Zoom", Some("us.zoom.xos"), false),
            (
                "ms-teams.exe",
                "ms-teams",
                Some("com.microsoft.teams2"),
                false,
            ),
            (
                "Slack.exe",
                "Slack",
                Some("com.tinyspeck.slackmacgap"),
                false,
            ),
            ("chrome", "Google Chrome", Some("com.google.Chrome"), true),
            ("firefox.exe", "Firefox", Some("org.mozilla.firefox"), true),
            // Zen on Linux: the Flatpak and tarball launcher binary, then the
            // tarball's real `zen-bin`; content processes run the same one.
            ("zen", "Zen", Some("app.zen-browser.zen"), true),
            ("zen-bin", "Zen", Some("app.zen-browser.zen"), true),
            (
                "msedge.exe",
                "Microsoft Edge",
                Some("com.microsoft.edgemac"),
                true,
            ),
            ("vivaldi-bin", "Vivaldi", Some("com.vivaldi.Vivaldi"), true),
            ("vivaldi.exe", "Vivaldi", Some("com.vivaldi.Vivaldi"), true),
            ("helium", "Helium", Some("net.imput.helium"), true),
            ("helium-browser", "Helium", Some("net.imput.helium"), true),
            ("helium.exe", "Helium", Some("net.imput.helium"), true),
            ("ardia", "ardia", Some("com.ardia.browser"), true),
            (
                "com.vivaldi.Vivaldi.helper",
                "Vivaldi Helper",
                Some("com.vivaldi.Vivaldi"),
                true,
            ),
            ("spotify", "Spotify", None, false),
        ] {
            let app = ActiveMicrophoneApplication {
                pid: 100,
                bundle_id: bundle_id.into(),
                name: name.into(),
            };
            assert_eq!(app.canonical_bundle_id(), expected, "bundle {bundle_id}");
            assert_eq!(app.is_browser(), browser, "browser {bundle_id}");
        }
        // The names the pause and a browser call show for them.
        assert_eq!(
            canonical_application_name("com.ardia.browser"),
            Some("Ardia")
        );
        assert_eq!(
            canonical_application_name("app.zen-browser.zen"),
            Some("Zen")
        );
    }

    #[test]
    fn more_call_app_bundle_variants_and_executables_canonicalize() {
        for (bundle_id, expected) in [
            (
                "org.whispersystems.signal-desktop",
                "org.whispersystems.signal-desktop",
            ),
            (
                "org.whispersystems.signal-desktop.helper.Renderer",
                "org.whispersystems.signal-desktop",
            ),
            ("ru.keepcoder.Telegram", "ru.keepcoder.Telegram"),
            ("com.tdesktop.Telegram", "ru.keepcoder.Telegram"),
            ("com.tdesktop.Telegram.helper", "ru.keepcoder.Telegram"),
            ("org.telegram.desktop", "ru.keepcoder.Telegram"),
            ("com.tencent.xinWeChat", "com.tencent.xinWeChat"),
            ("jp.naver.line.mac", "jp.naver.line.mac"),
            ("com.webex.meetingmanager", "com.webex.meetingmanager"),
            ("com.cisco.webexmeetingsapp", "com.webex.meetingmanager"),
            ("Cisco-Systems.Spark", "com.webex.meetingmanager"),
            ("Cisco-Systems.Spark.helper", "com.webex.meetingmanager"),
            ("im.riot.app", "im.riot.app"),
            ("com.apple.mobilephone", "com.apple.mobilephone"),
            ("Signal.exe", "org.whispersystems.signal-desktop"),
            ("signal-desktop", "org.whispersystems.signal-desktop"),
            ("Telegram.exe", "ru.keepcoder.Telegram"),
            ("telegram-desktop", "ru.keepcoder.Telegram"),
            ("Element.exe", "im.riot.app"),
            ("element-desktop", "im.riot.app"),
            ("webex", "com.webex.meetingmanager"),
            ("CiscoCollabHost.exe", "com.webex.meetingmanager"),
            ("ciscocollabhost", "com.webex.meetingmanager"),
            ("WeChat.exe", "com.tencent.xinWeChat"),
            ("Weixin.exe", "com.tencent.xinWeChat"),
            ("LINE.exe", "jp.naver.line.mac"),
            ("app.tuple.app", "app.tuple.app"),
            ("app.tuple.app.helper.Renderer", "app.tuple.app"),
            ("app.tuple.app-Triggers", "app.tuple.app"),
            ("app.tuple.sidekick", "app.tuple.app"),
            ("app.tuple.webcam-capturer", "app.tuple.app"),
            ("Tuple.exe", "app.tuple.app"),
            ("tuple", "app.tuple.app"),
        ] {
            assert_eq!(
                canonical_bundle_id_for(bundle_id, None),
                Some(expected),
                "{bundle_id}"
            );
        }
        assert_eq!(
            canonical_application_name("ru.keepcoder.Telegram"),
            Some("Telegram")
        );
        assert_eq!(
            canonical_application_name("jp.naver.line.mac"),
            Some("LINE")
        );
        assert_eq!(canonical_application_name("app.tuple.app"), Some("Tuple"));
    }
}
