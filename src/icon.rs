//! `NSApplication`'s icon image.

/// The bytes are not an image the system reads.
pub const NOT_AN_IMAGE: &str = "the icon is not an image";
/// Not macOS, or not on its main thread.
pub const UNAVAILABLE: &str = "the app's icon cannot be changed here";

/// Makes the image in `bytes` the running app's icon. Main thread.
#[cfg(target_os = "macos")]
pub fn set(bytes: &[u8]) -> Result<(), &'static str> {
    use objc2::{AnyThread, MainThreadMarker};
    use objc2_app_kit::{NSApplication, NSImage};
    use objc2_foundation::NSData;

    let main_thread = MainThreadMarker::new().ok_or(UNAVAILABLE)?;
    let image = NSImage::initWithData(NSImage::alloc(), &NSData::with_bytes(bytes)).ok_or(NOT_AN_IMAGE)?;
    // SAFETY: the setter is unsafe only because it might not take `None`; this passes an image.
    unsafe { NSApplication::sharedApplication(main_thread).setApplicationIconImage(Some(&image)) };
    Ok(())
}

#[cfg(not(target_os = "macos"))]
pub fn set(_bytes: &[u8]) -> Result<(), &'static str> {
    Err(UNAVAILABLE)
}
