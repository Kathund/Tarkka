//! A comment on the code as one line of a card, after where it is.

use gpui::{App, ElementId, Pixels, SharedString, Window, div, prelude::*};
use theme::{ActiveTheme, ColorRole, Dp, Typeset, dp};

use super::{Spacing, Thread, ThreadCard};
use crate::{
    Avatar, Callback, OnClick as _, Said, callback, child_id,
    comment_text::BESIDE,
    hover::{TracksHover as _, hover_state},
};

/// Where the text of the card starts, which these are in line with.
const LEFT: Dp = dp(ThreadCard::SPACING.left.0 + Avatar::SIZE.0 + BESIDE.0);
const GAP: Dp = dp(10.);

#[derive(IntoElement)]
pub struct ThreadRow {
    id: ElementId,
    place: SharedString,
    said: Vec<Said>,
    on_click: Option<Callback<()>>,
}

impl ThreadRow {
    /// A comment and the replies to it, on `place`, such as "hold.rs:10".
    pub fn new(
        id: impl Into<ElementId>,
        place: impl Into<SharedString>,
        said: impl IntoIterator<Item = Said>,
    ) -> Self {
        Self {
            id: id.into(),
            place: place.into(),
            said: said.into_iter().collect(),
            on_click: None,
        }
    }

    pub fn on_click(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(callback(handler));
        self
    }
}

impl RenderOnce for ThreadRow {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let hovered = hover_state(&self.id, window, cx);
        let theme = cx.theme();
        let colors = &theme.colors;
        // Known here, and not only to the line's style, since the text fades into it.
        let background: ColorRole = match *hovered.read(cx) {
            true => |colors| colors.surface_hover,
            false => |colors| colors.surface_app,
        };
        let line = Spacing {
            left: dp(0.),
            right: dp(0.),
            line: dp(0.),
            after_text: GAP,
        };
        // Its one line has the same width whatever this says.
        let thread = Thread::new(child_id(&self.id, "thread"), self.said, Pixels::ZERO)
            .named(false)
            .spacing(line)
            .behind(background);
        let place = div()
            .flex_none()
            .max_w_1_2()
            .overflow_hidden()
            .font_family(theme.fonts.code.clone())
            .typeset(cx.density().small)
            .text_color(colors.text_muted)
            .child(self.place);
        div()
            .id(self.id)
            .debug_selector(|| "thread-row".into())
            .flex()
            .items_center()
            .gap(GAP)
            .pl(LEFT)
            .pr(ThreadCard::SPACING.right)
            .py(ThreadCard::SPACING.line)
            .whitespace_nowrap()
            .bg(background(colors))
            .track_hover(hovered)
            .on_click_callback(self.on_click)
            .child(place)
            .child(div().flex_1().min_w_0().child(thread))
    }
}
