//! Whether an unpacked program is, byte for byte, the one in its release file.
//! Enbate7's release key signs that file, not what comes out of it, so an update
//! that was unpacked days ago is compared with the file again before it is used.
//! The file is read where it is: nothing is unpacked a second time.

use std::fs::{self, File};
use std::io::{BufReader, Read};
#[cfg(any(windows, all(test, target_os = "macos")))]
use std::io::{Seek, SeekFrom};
use std::path::Path;
use std::time::Instant;

use color_eyre::eyre::{Result, bail, ensure, eyre};
use sha2::{Digest, Sha256};

/// Heap-allocated: this much would overflow Windows' main-thread stack.
const CHUNK: usize = 256 * 1024;

/// Fails once `until` has passed, for a launch that must not wait longer.
fn in_time(until: Option<Instant>) -> Result<()> {
    ensure!(
        until.is_none_or(|until| Instant::now() < until),
        "checking it took too long"
    );
    Ok(())
}

pub fn sha256(path: &Path, until: Option<Instant>) -> Result<String> {
    let mut file = File::open(path)?;
    let mut digest = Sha256::new();
    let mut buffer = vec![0; CHUNK];
    loop {
        in_time(until)?;
        let read = file.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        digest.update(&buffer[..read]);
    }
    Ok(digest
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect())
}

/// Fails unless `program` is what `archive`, a release file for this system,
/// holds as `name`.
pub fn compare(archive: &Path, name: &str, program: &Path, until: Option<Instant>) -> Result<()> {
    #[cfg(windows)]
    let (packed, size) = in_zip(File::open(archive)?, name)?;
    #[cfg(not(windows))]
    let (packed, size) = in_tar(File::open(archive)?, name)?;
    compare_with(packed, size, program, until)
}

fn compare_with(
    mut packed: impl Read,
    size: u64,
    program: &Path,
    until: Option<Instant>,
) -> Result<()> {
    let different = || eyre!("the unpacked program is not the one in the release");
    if fs::metadata(program)?.len() != size {
        return Err(different());
    }
    let mut unpacked = File::open(program)?;
    let (mut expected, mut found) = (vec![0; CHUNK], vec![0; CHUNK]);
    let mut left = size;
    loop {
        in_time(until)?;
        let read = packed.read(&mut expected)?;
        if read == 0 {
            break;
        }
        left = left.checked_sub(read as u64).ok_or_else(different)?;
        unpacked.read_exact(&mut found[..read])?;
        if expected[..read] != found[..read] {
            return Err(different());
        }
    }
    if left != 0 {
        return Err(different());
    }
    Ok(())
}

/// The plain file `name` in a `.tar.gz`, and its size.
#[cfg(not(windows))]
fn in_tar(archive: File, name: &str) -> Result<(impl Read, u64)> {
    const BLOCK: usize = 512;
    let text = |field: &[u8]| {
        let end = field
            .iter()
            .position(|&byte| byte == 0)
            .unwrap_or(field.len());
        String::from_utf8_lossy(&field[..end]).trim().to_owned()
    };
    let mut files = flate2::read::MultiGzDecoder::new(BufReader::new(archive));
    loop {
        let mut header = [0; BLOCK];
        files.read_exact(&mut header)?;
        if header[0] == 0 {
            bail!("the release has no {name}");
        }
        let size = u64::from_str_radix(&text(&header[124..136]), 8)?;
        if text(&header[..100]) == name && matches!(header[156], b'0' | 0) {
            return Ok((files.take(size), size));
        }
        let padded = size
            .checked_next_multiple_of(BLOCK as u64)
            .ok_or_else(|| eyre!("the release is damaged"))?;
        std::io::copy(&mut files.by_ref().take(padded), &mut std::io::sink())?;
    }
}

/// The file `name` in a `.zip`, and its size.
#[cfg(any(windows, all(test, target_os = "macos")))]
fn in_zip(mut archive: File, name: &str) -> Result<(Box<dyn Read>, u64)> {
    const END: usize = 22;
    const CENTRAL: usize = 46;
    const LOCAL: u64 = 30;
    let damaged = || eyre!("the release is damaged");
    let u16_at = |bytes: &[u8], at: usize| -> Result<u16> {
        let bytes = bytes.get(at..at + 2).ok_or_else(damaged)?;
        Ok(u16::from_le_bytes([bytes[0], bytes[1]]))
    };
    let u32_at = |bytes: &[u8], at: usize| -> Result<u32> {
        let bytes = bytes.get(at..at + 4).ok_or_else(damaged)?;
        Ok(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
    };
    // The last record says where the list of files is; a comment may follow it.
    let length = archive.metadata()?.len();
    let tail = length.min((END + usize::from(u16::MAX)) as u64);
    archive.seek(SeekFrom::Start(length - tail))?;
    let mut end = Vec::new();
    archive.by_ref().take(tail).read_to_end(&mut end)?;
    let at = end
        .windows(4)
        .rposition(|bytes| bytes == b"PK\x05\x06")
        .ok_or_else(damaged)?;
    let (listed, start) = (u32_at(&end, at + 12)?, u32_at(&end, at + 16)?);
    archive.seek(SeekFrom::Start(u64::from(start)))?;
    let mut list = Vec::new();
    archive
        .by_ref()
        .take(u64::from(listed))
        .read_to_end(&mut list)?;
    let mut entry = &list[..];
    while !entry.is_empty() {
        if !entry.starts_with(b"PK\x01\x02") {
            return Err(damaged());
        }
        let named = usize::from(u16_at(entry, 28)?);
        if entry.get(CENTRAL..CENTRAL + named) != Some(name.as_bytes()) {
            let next =
                CENTRAL + named + usize::from(u16_at(entry, 30)?) + usize::from(u16_at(entry, 32)?);
            entry = entry.get(next..).ok_or_else(damaged)?;
            continue;
        }
        let method = u16_at(entry, 10)?;
        let packed = u64::from(u32_at(entry, 20)?);
        let size = u64::from(u32_at(entry, 24)?);
        let local = u64::from(u32_at(entry, 42)?);
        archive.seek(SeekFrom::Start(local))?;
        let mut header = Vec::new();
        archive.by_ref().take(LOCAL).read_to_end(&mut header)?;
        let skipped = u64::from(u16_at(&header, 26)?) + u64::from(u16_at(&header, 28)?);
        archive.seek(SeekFrom::Start(local + LOCAL + skipped))?;
        let packed = BufReader::new(archive).take(packed);
        return match method {
            0 => Ok((Box::new(packed), size)),
            8 => Ok((Box::new(flate2::read::DeflateDecoder::new(packed)), size)),
            _ => Err(eyre!(
                "the release is packed in a way Enbate7 does not read"
            )),
        };
    }
    bail!("the release has no {name}")
}

/// Packed by the same tools that pack a release.
#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::process::Command;
    use std::time::Duration;

    /// A folder with `enbate7/enbate7`, about a megabyte that doesn't repeat, and
    /// a licence beside it.
    fn files(name: &str) -> (PathBuf, PathBuf) {
        let root =
            std::env::temp_dir().join(format!("enbate7-contents-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("enbate7")).unwrap();
        fs::write(root.join("enbate7/LICENSE"), "words ".repeat(300)).unwrap();
        let mut state = 7_u64;
        let bytes: Vec<u8> = (0..1_000_003)
            .map(|_| {
                state = state
                    .wrapping_mul(6_364_136_223_846_793_005)
                    .wrapping_add(1);
                (state >> 60) as u8
            })
            .collect();
        let program = root.join("enbate7/enbate7");
        fs::write(&program, bytes).unwrap();
        (root, program)
    }

    fn run(program: &str, arguments: &[&str], folder: &Path) {
        let status = Command::new(program)
            .args(arguments)
            .current_dir(folder)
            .status()
            .unwrap();
        assert!(status.success());
    }

    /// Whether `program` passes as what `open` finds, as it is and then with
    /// one byte changed, one added and one missing.
    fn only_the_same_bytes_pass(program: &Path, compare: impl Fn() -> Result<()>) {
        compare().unwrap();
        let bytes = fs::read(program).unwrap();
        let mut changed = bytes.clone();
        *changed.last_mut().unwrap() ^= 1;
        for other in [&changed[..], &bytes[1..], &[&bytes[..], b"x"].concat()[..]] {
            fs::write(program, other).unwrap();
            assert!(compare().is_err());
        }
        fs::write(program, bytes).unwrap();
        compare().unwrap();
    }

    #[test]
    fn only_the_program_in_a_linux_release_passes() {
        let (root, program) = files("tar");
        run("tar", &["-czf", "release", "enbate7"], &root);
        let archive = root.join("release");
        only_the_same_bytes_pass(&program, || {
            super::compare(&archive, "enbate7/enbate7", &program, None)
        });
        assert!(super::compare(&archive, "enbate7/other", &program, None).is_err());
        fs::write(&archive, "not an archive").unwrap();
        assert!(super::compare(&archive, "enbate7/enbate7", &program, None).is_err());
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn only_the_program_in_a_windows_release_passes() {
        for (name, how) in [("deflated", "-qr"), ("stored", "-qr0")] {
            let (root, program) = files(name);
            run("zip", &[how, "../release.zip", "."], &root.join("enbate7"));
            let archive = root.join("release.zip");
            let compare = |name: &str| {
                let (packed, size) = in_zip(File::open(&archive)?, name)?;
                compare_with(packed, size, &program, None)
            };
            only_the_same_bytes_pass(&program, || compare("enbate7"));
            assert!(compare("other").is_err());
            let whole = fs::read(&archive).unwrap();
            for cut in [0, 3, 21, whole.len() / 2, whole.len() - 3] {
                fs::write(&archive, &whole[..cut]).unwrap();
                assert!(compare("enbate7").is_err(), "{cut} bytes of it");
            }
            let _ = fs::remove_dir_all(root);
        }
    }

    #[test]
    fn a_check_ends_when_its_time_is_up() {
        let (root, program) = files("late");
        run("tar", &["-czf", "release", "enbate7"], &root);
        let archive = root.join("release");
        let (past, later) = (Instant::now(), Instant::now() + Duration::from_secs(60));
        assert!(sha256(&program, Some(past)).is_err());
        assert!(super::compare(&archive, "enbate7/enbate7", &program, Some(past)).is_err());
        assert!(super::compare(&archive, "enbate7/enbate7", &program, Some(later)).is_ok());
        assert_eq!(
            sha256(&program, Some(later)).unwrap(),
            crate::transcription::models::sha256_hex(&program, None).unwrap()
        );
        let _ = fs::remove_dir_all(root);
    }
}
