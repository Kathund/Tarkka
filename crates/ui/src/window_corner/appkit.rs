//! Asks AppKit for the corner. From macOS 27 on, a view can have corners that follow its
//! container's and read back their radii, so a hidden view that fills the window reads the
//! window's. Older versions have no public way to tell.
//!
//! `objc2-app-kit` has no bindings for this yet, so the calls are by name.

use gpui::{Pixels, Window, px};
use objc2::{
    MainThreadMarker, MainThreadOnly, available, class, define_class, msg_send, rc::Retained,
    runtime::AnyObject,
};
use objc2_app_kit::{NSAutoresizingMaskOptions, NSView};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};

define_class!(
    // SAFETY: NSView can be subclassed, and this adds no state and no `Drop`.
    #[unsafe(super(NSView))]
    #[name = "TarkkaWindowCorners"]
    struct WindowCorners;

    impl WindowCorners {
        #[unsafe(method_id(cornerConfiguration))]
        fn corner_configuration(&self) -> Option<Retained<AnyObject>> {
            // SAFETY: AppKit declares both as class methods that return an object from macOS 27
            // on, and `top_right` makes no view on an older one.
            unsafe {
                let radius: Retained<AnyObject> =
                    msg_send![class!(NSViewCornerRadius), containerConcentricRadius];
                msg_send![class!(NSViewCornerConfiguration), configurationWithRadius: &*radius]
            }
        }
    }
);

pub(super) fn top_right(window: &Window) -> Option<Pixels> {
    // Looking the classes up wouldn't do: macOS 26 has some of them privately, without the rest.
    if !available!(macos = 27.0) {
        return None;
    }
    let main_thread = MainThreadMarker::new()?;
    let handle = HasWindowHandle::window_handle(window).ok()?;
    let RawWindowHandle::AppKit(handle) = handle.as_raw() else {
        return None;
    };
    // SAFETY: the handle holds the window's NSView, which outlives this borrow of the window.
    let view = unsafe { handle.ns_view.cast::<NSView>().as_ref() };
    let corners = corners_in(view, main_thread);
    // SAFETY: AppKit declares these as properties of NSView and NSViewCornerRadii from macOS 27
    // on, which was checked above.
    let radius: f64 = unsafe {
        let radii: Option<Retained<AnyObject>> = msg_send![&*corners, effectiveCornerRadii];
        msg_send![&*radii?, topRight]
    };
    #[expect(
        clippy::disallowed_methods,
        reason = "macOS rounds its windows in window pixels"
    )]
    Some(px(radius as f32))
}

/// The hidden view in `view`, added the first time.
fn corners_in(view: &NSView, main_thread: MainThreadMarker) -> Retained<WindowCorners> {
    let views = view.subviews();
    let mut views = (0..views.count()).map(|index| views.objectAtIndex(index));
    if let Some(corners) = views.find_map(|view| view.downcast().ok()) {
        return corners;
    }
    // SAFETY: `initWithFrame:` is NSView's designated initializer.
    let corners: Retained<WindowCorners> =
        unsafe { msg_send![WindowCorners::alloc(main_thread), initWithFrame: view.bounds()] };
    corners.setHidden(true);
    corners.setAutoresizingMask(
        NSAutoresizingMaskOptions::ViewWidthSizable | NSAutoresizingMaskOptions::ViewHeightSizable,
    );
    view.addSubview(&corners);
    corners
}
