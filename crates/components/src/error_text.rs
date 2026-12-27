//! What an error says, in the code font, with an outline around the commands in it.

use gpui::{App, IntoElement, RenderOnce, SharedString, Window, div, prelude::*};
use markdown::Text;
use theme::ActiveTheme;

use crate::prose::Prose;

/// Takes its size and color from what it's in.
#[derive(IntoElement)]
pub(crate) struct ErrorText(pub SharedString);

impl RenderOnce for ErrorText {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        div()
            .font_family(cx.theme().fonts.code.clone())
            .child(Prose::new("error", Text::with_code(&self.0)).outlined())
    }
}
