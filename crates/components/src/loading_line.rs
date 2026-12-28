//! A spinner and what's being read, where the first line of it will be.

use gpui::{App, ElementId, SharedString, Window, div, prelude::*};
use theme::{ActiveTheme, IconSize, Typeset, dp};

use crate::{Spinner, child_id};

#[derive(IntoElement)]
pub struct LoadingLine {
    id: ElementId,
    label: SharedString,
}

impl LoadingLine {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
        }
    }
}

impl RenderOnce for LoadingLine {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        div()
            .flex()
            .items_center()
            .gap_2()
            .min_h(dp(24.))
            .typeset(cx.density().body)
            .text_color(cx.theme().colors.text_muted)
            .child(Spinner::new(child_id(&self.id, "spinner")).size(IconSize::Large))
            .child(div().min_w_0().child(self.label))
    }
}
