//! How round the window's top right corner is, which GPUI doesn't say.

use gpui::{Pixels, Window};

/// The corner's radius, or `None` where nothing can say. Only macOS needs an answer: on Linux and
/// Windows the window's own controls come last in the title bar.
pub(crate) fn window_corner(window: &Window) -> Option<Pixels> {
    if window.is_fullscreen() {
        return None;
    }
    #[cfg(target_os = "macos")]
    return appkit::top_right(window);
    #[cfg(not(target_os = "macos"))]
    None
}

#[cfg(target_os = "macos")]
#[expect(
    unsafe_code,
    reason = "it subclasses NSView and calls AppKit by name, which Rust can't check"
)]
mod appkit;
