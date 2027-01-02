//! One still image of a source, through the same filter a recording would use.

use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_core_graphics::{
    CGBitmapContextCreate, CGBlendMode, CGColorSpace, CGContext, CGImage, CGImageAlphaInfo,
    kCGColorSpaceSRGB,
};
use screencapturekit::error::SCError;
use screencapturekit::screenshot_manager::{
    CGImage as SCImage, SCScreenshotConfiguration, SCScreenshotDynamicRange, SCScreenshotManager,
};
use screencapturekit::shareable_content::SCShareableContent;
use screencapturekit::stream::configuration::SCStreamConfiguration;

use crate::error::Error;
use crate::native::Target;
use crate::plan::{Exclusions, Rect, Source, SourcePlan};

/// A screenshot, tightly packed premultiplied sRGB RGBA.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Image {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// Takes one screenshot of `source` with `ScreenCaptureKit`, leaving out `exclude` as a recording
/// would, with its long edge at most `long_edge` pixels (`None`: the source's own pixels). The
/// cursor is drawn only with `cursor`.
///
/// # Errors
///
/// Returns an error for a missing source or permission, a region outside its display, an exclusion
/// that cannot be built, or a failed capture.
pub fn screenshot_with(
    source: &Source,
    exclude: &Exclusions,
    long_edge: Option<u32>,
    cursor: bool,
) -> Result<Image, Error> {
    let content =
        SCShareableContent::get().map_err(|error| Error::ShareableContent(error.to_string()))?;
    let target = Target::find(
        &content,
        SourcePlan {
            source: *source,
            long_edge,
        },
        exclude,
    )?;
    let image = if !matches!(source, Source::Window(_)) {
        match capture_modern(&target, cursor) {
            Ok(Some(image)) => image,
            Ok(None) => capture_legacy(&target, *source, cursor)?,
            Err(error) => {
                tracing::warn!(%error, "captureScreenshot failed, falling back to captureImage");
                capture_legacy(&target, *source, cursor)?
            }
        }
    } else {
        capture_legacy(&target, *source, cursor)?
    };
    let width = u32::try_from(image.width()).map_err(|_| Error::InvalidDimensions)?;
    let height = u32::try_from(image.height()).map_err(|_| Error::InvalidDimensions)?;
    if width == 0 || height == 0 {
        return Err(Error::Screenshot("empty image".into()));
    }
    // SAFETY: ScreenCaptureKit owns a retained CGImage for this entire draw.
    let source = unsafe { &*image.as_ptr().cast::<CGImage>() };
    let rgba = srgb_pixels(source, width, height)?;
    Ok(Image {
        width,
        height,
        rgba,
    })
}

/// Takes one display/region still through macOS 26's `captureScreenshot` API
/// with `ignoreShadows = false` so WindowServer window/panel shadows are
/// preserved (the legacy `captureImage` path drops them on macOS 26+).
///
/// Returns `Ok(None)` on macOS < 26 so the caller falls back cleanly without
/// logging a warning.
fn capture_modern(target: &Target, cursor: bool) -> Result<Option<SCImage>, Error> {
    let config = match SCScreenshotConfiguration::new() {
        Ok(config) => config,
        Err(SCError::FeatureNotAvailable { .. }) => return Ok(None),
        Err(error) => return Err(Error::Screenshot(error.to_string())),
    };
    let config = configure_modern_screenshot(
        config,
        target.width,
        target.height,
        target.source_rect,
        cursor,
    )?;
    let output = SCScreenshotManager::capture_screenshot(&target.filter, &config)
        .map_err(|error| Error::Screenshot(error.to_string()))?;
    output
        .sdr_image()
        .map(Some)
        .ok_or_else(|| Error::Screenshot("captureScreenshot returned no SDR image".into()))
}

/// Configures a macOS 26 screenshot still. `SCScreenshotConfiguration.ignoreShadows`
/// defaults to `true`, so it must be explicitly set to `false` to preserve
/// WindowServer shadows.
fn configure_modern_screenshot(
    config: SCScreenshotConfiguration,
    width: u32,
    height: u32,
    source_rect: Option<Rect>,
    cursor: bool,
) -> Result<SCScreenshotConfiguration, Error> {
    let width = usize::try_from(width).map_err(|_| Error::InvalidDimensions)?;
    let height = usize::try_from(height).map_err(|_| Error::InvalidDimensions)?;
    let config = config
        .with_width(width)
        .with_height(height)
        .with_shows_cursor(cursor)
        .with_ignore_shadows(false)
        .with_ignore_clipping(false)
        .with_include_child_windows(true)
        .with_dynamic_range(SCScreenshotDynamicRange::SDR);
    Ok(match source_rect {
        Some(rect) => config.with_source_rect(screencapturekit::cg::CGRect::new(
            rect.x,
            rect.y,
            rect.width,
            rect.height,
        )),
        None => config,
    })
}

/// Takes one still through the legacy `capture_image` path. Used before
/// macOS 26 and for single-window stills, which ignore the window shadow to
/// stay pixel-exact 1:1 with `window.frame`.
fn capture_legacy(target: &Target, source: Source, cursor: bool) -> Result<SCImage, Error> {
    let mut config = target.configure(SCStreamConfiguration::new().with_shows_cursor(cursor));
    if matches!(source, Source::Window(_)) {
        // Keep single-window screenshots pixel-exact 1:1 with `window.frame`
        // rather than shrinking window + drop shadow into `window.frame`.
        config = config
            .with_ignores_shadows_single_window(true)
            .map_err(|error| Error::ConfigureStream(error.to_string()))?;
    }
    SCScreenshotManager::capture_image(&target.filter, &config)
        .map_err(|error| Error::Screenshot(error.to_string()))
}

/// The bridge's rgba_data renders into uncalibrated DeviceRGB. Convert while
/// the source still carries its color space, before cropping or compositing.
fn srgb_pixels(image: &CGImage, width: u32, height: u32) -> Result<Vec<u8>, Error> {
    let stride = width as usize * 4;
    let len = stride
        .checked_mul(height as usize)
        .ok_or(Error::InvalidDimensions)?;
    let mut pixels = vec![0; len];
    // SAFETY: Core Graphics exports this immutable color space name on macOS.
    let space = CGColorSpace::with_name(Some(unsafe { kCGColorSpaceSRGB }))
        .ok_or_else(|| Error::Screenshot("sRGB unavailable".into()))?;
    // SAFETY: each row holds width RGBA8 pixels. The context is dropped
    // before the buffer is read, moved or released.
    let context = unsafe {
        CGBitmapContextCreate(
            pixels.as_mut_ptr().cast(),
            width as usize,
            height as usize,
            8,
            stride,
            Some(&space),
            CGImageAlphaInfo::PremultipliedLast.0,
        )
    }
    .ok_or_else(|| Error::Screenshot("could not create sRGB bitmap".into()))?;
    let bounds = CGRect::new(CGPoint::ZERO, CGSize::new(width.into(), height.into()));
    CGContext::set_blend_mode(Some(&context), CGBlendMode::Copy);
    CGContext::draw_image(Some(&context), bounds, Some(image));
    drop(context);
    Ok(pixels)
}

#[test]
fn modern_screenshot_configuration_keeps_shadows_and_passes_region_rect() {
    let base = match SCScreenshotConfiguration::new() {
        Ok(config) => config,
        Err(SCError::FeatureNotAvailable { .. }) => return,
        Err(error) => panic!("SCScreenshotConfiguration::new failed: {error}"),
    };
    let region = Rect {
        x: 12.0,
        y: 34.0,
        width: 400.0,
        height: 300.0,
    };
    let config = configure_modern_screenshot(base, 800, 600, Some(region), true).unwrap();
    let rect = config.source_rect();
    assert!(!config.ignore_shadows());
    assert!(config.include_child_windows());
    assert_eq!(config.dynamic_range(), Ok(SCScreenshotDynamicRange::SDR));
    assert_eq!(
        (
            rect.origin.x,
            rect.origin.y,
            rect.size.width,
            rect.size.height
        ),
        (12.0, 34.0, 400.0, 300.0)
    );
}

#[test]
fn screenshot_converts_display_p3_to_srgb() {
    use objc2_core_graphics::{CGBitmapContextCreateImage, kCGColorSpaceDisplayP3};
    // Set raw P3 components: set_rgb_fill_color takes DeviceRGB and would
    // convert the test color before it even reaches the screenshot path.
    let mut pixel = [204u8, 102, 51, 255];
    // SAFETY: the four-byte buffer outlives the 1x1 RGBA8 bitmap context.
    let context = unsafe {
        let space = CGColorSpace::with_name(Some(kCGColorSpaceDisplayP3)).unwrap();
        CGBitmapContextCreate(
            pixel.as_mut_ptr().cast(),
            1,
            1,
            8,
            4,
            Some(&space),
            CGImageAlphaInfo::PremultipliedLast.0,
        )
        .unwrap()
    };
    let image = CGBitmapContextCreateImage(Some(&context)).unwrap();
    let result = srgb_pixels(&image, 1, 1).unwrap();
    // Merely relabeling the original would leave [204, 102, 51].
    for (actual, expected) in result.iter().zip([219, 94, 31, 255]) {
        assert!(actual.abs_diff(expected) <= 3, "{result:?}");
    }
}
