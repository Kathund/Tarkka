//! A line that stands for comments, with the last thing said in them, until it's clicked.

use gpui::{App, ElementId, Pixels, SharedString, Window, div, prelude::*};
use theme::{ActiveTheme, ColorRole, Density, Dp, IconSize, Typeset, dp};

use super::{Spacing, Thread};
use crate::{
    Callback, Icon, IconName, OnClick as _, Said, callback, child_id,
    hover::{TracksHover as _, hover_state},
};

/// How far it goes past what's under it on each side, so its text is in line with that.
const OVERHANG: Dp = dp(10.);

#[derive(IntoElement)]
pub struct ThreadFold {
    id: ElementId,
    label: SharedString,
    last: Option<(SharedString, Said)>,
    on_click: Callback<()>,
}

impl ThreadFold {
    /// Without `last` it's open: the comments show under it.
    pub fn new(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        last: Option<Said>,
        on_click: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            last: last.map(|said| (said.author(), said)),
            on_click: callback(on_click),
        }
    }

    pub fn height(density: &Density) -> Dp {
        density.body.line_height + dp(12.)
    }
}

impl RenderOnce for ThreadFold {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let hovered = hover_state(&self.id, window, cx);
        let colors = &cx.theme().colors;
        let density = cx.density();
        let background: ColorRole = match *hovered.read(cx) {
            true => |colors| colors.surface_hover,
            false => |colors| colors.surface_app,
        };
        let icon = match self.last {
            Some(_) => IconName::ChevronRight,
            None => IconName::ChevronDown,
        };
        let last = self.last.map(|(author, said)| {
            let line = Spacing {
                left: dp(0.),
                right: dp(0.),
                line: dp(0.),
                after_text: dp(12.),
            };
            // Its one line has the same width whatever this says.
            let said = Thread::new(child_id(&self.id, "last"), [said], Pixels::ZERO)
                .named(false)
                .spacing(line)
                .behind(background);
            div()
                .flex()
                .flex_1()
                .min_w_0()
                .gap_2()
                .child(
                    div()
                        .flex_none()
                        .max_w(dp(160.))
                        .overflow_hidden()
                        .child(author),
                )
                .child(div().flex_1().min_w_0().child(said))
        });
        div()
            .id(self.id)
            .debug_selector(|| "thread-fold".into())
            .flex()
            .items_center()
            .gap_2()
            .h(Self::height(density))
            .mx(-OVERHANG)
            .px(OVERHANG)
            .rounded(density.radius_md)
            .bg(background(colors))
            .typeset(density.body)
            .text_color(colors.text_muted)
            .whitespace_nowrap()
            .track_hover(hovered)
            .on_click_callback(Some(self.on_click))
            .child(
                Icon::new(icon)
                    .size(IconSize::Small)
                    .color(colors.text_faint),
            )
            .child(
                div()
                    .flex_none()
                    .text_color(colors.text_strong)
                    .child(self.label),
            )
            .children(last)
    }
}
