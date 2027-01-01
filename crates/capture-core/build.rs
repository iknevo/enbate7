use std::path::Path;
use std::process::Command;

/// `screencapturekit` links Swift's runtime, which binaries (tests included) load from these
/// paths.
///
/// Its Swift objects also ask for the static `swiftCompatibility` libraries, which only the
/// toolchain holds and a linker started by Cargo doesn't look for there. Cargo hands the folder
/// named here to every crate that depends on this one, so the app and its tests find it too.
fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("macos") {
        return;
    }
    // `macos_26_0` brings in ScreenCaptureKit classes that macOS 15 lacks;
    // weak-link the framework so binaries (tests included) still load there
    // and take the runtime fallback (#4144).
    println!("cargo:rustc-link-arg=-Wl,-weak_framework,ScreenCaptureKit");
    println!("cargo:rustc-link-arg=-Wl,-rpath,/usr/lib/swift");
    if let Ok(output) = Command::new("xcode-select").arg("-p").output()
        && output.status.success()
        && let Ok(developer_dir) = String::from_utf8(output.stdout)
    {
        for runtime in ["swift-5.5/macosx", "swift/macosx"] {
            let swift_runtime = format!(
                "{}/Toolchains/XcodeDefault.xctoolchain/usr/lib/{runtime}",
                developer_dir.trim()
            );
            println!("cargo:rustc-link-arg=-Wl,-rpath,{swift_runtime}");
        }
        // The Command Line Tools are one toolchain; Xcode keeps its own inside.
        for toolchain in ["usr", "Toolchains/XcodeDefault.xctoolchain/usr"] {
            let libraries = Path::new(developer_dir.trim())
                .join(toolchain)
                .join("lib/swift/macosx");
            if libraries.is_dir() {
                println!("cargo:rustc-link-search=native={}", libraries.display());
            }
        }
    }
}
