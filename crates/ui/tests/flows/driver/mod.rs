//! What a flow drives: the app it starts, its windows, and the keys it presses.

mod app;
mod keys;
mod window;

pub use app::App;
pub use keys::Key;
pub use window::{Area, Window};

/// `n` window pixels, the unit [`Window::bounds`] measures in, which a flow's zoom never scales.
#[expect(
    clippy::disallowed_methods,
    reason = "flows place the pointer in window pixels"
)]
pub fn px(n: f32) -> gpui::Pixels {
    gpui::px(n)
}

/// `path`, written with `/`, as this system writes a path the app joins from its parts. A path the
/// app shows as Git gave it keeps its `/` on Windows too.
pub fn joined(path: &str) -> String {
    path.replace('/', std::path::MAIN_SEPARATOR_STR)
}
