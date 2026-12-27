//! A comment on the code as a row of a card, after where it is, which opens to all that was said.

use gpui::{
    AnyElement, App, Div, ElementId, Pixels, SharedString, Stateful, Window, div, prelude::*,
};
use theme::{ActiveTheme, ColorRole, Dp, IconSize, Typeset, dp};

use super::{Spacing, Thread, ThreadCard};
use crate::{
    Avatar, Callback, Icon, IconName, OnClick as _, Part, Said, callback, child_id,
    comment_text::BESIDE,
    hover::{TracksHover as _, hover_state},
};

/// Where the text of the card starts, which these are in line with.
pub(super) const LEFT: Dp = dp(ThreadCard::SPACING.left.0 + Avatar::SIZE.0 + BESIDE.0);
const RIGHT: Dp = ThreadCard::SPACING.right;
const GAP: Dp = dp(10.);

#[derive(IntoElement)]
pub struct ThreadRow {
    id: ElementId,
    place: SharedString,
    thread: Thread,
    width: Pixels,
    resolved: bool,
    open: bool,
    code: Option<AnyElement>,
    end: Option<AnyElement>,
    on_click: Option<Callback<()>>,
}

impl ThreadRow {
    /// A comment and the replies to it, on `place`, such as "hold.rs:10", in a card `width` wide.
    pub fn new(
        id: impl Into<ElementId>,
        place: impl Into<SharedString>,
        said: impl IntoIterator<Item = Said>,
        width: Pixels,
    ) -> Self {
        let id = id.into();
        Self {
            thread: Thread::new(child_id(&id, "thread"), said, width).named(false),
            id,
            place: place.into(),
            width,
            resolved: false,
            open: false,
            code: None,
            end: None,
            on_click: None,
        }
    }

    /// Grays its one line.
    pub fn resolved(mut self, resolved: bool) -> Self {
        self.resolved = resolved;
        self
    }

    pub fn open(mut self, open: bool) -> Self {
        self.open = open;
        self
    }

    /// What it's on, over everything that was said once it's open.
    pub fn code(mut self, code: impl IntoElement) -> Self {
        self.code = Some(code.into_any_element());
        self
    }

    /// Goes at the right of the line with the place, once it's open.
    pub fn end(mut self, end: impl IntoElement) -> Self {
        self.end = Some(end.into_any_element());
        self
    }

    /// Called when the line with the place is clicked.
    pub fn on_click(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(callback(handler));
        self
    }

    /// Called with a part of one of the comments that was clicked, and which comment it's in.
    pub fn on_turn(
        mut self,
        handler: impl Fn((usize, Part), &mut Window, &mut App) + 'static,
    ) -> Self {
        self.thread = self.thread.on_turn(handler);
        self
    }
}

/// The line that opens or closes it, after an arrow or another icon.
pub(super) fn head(id: ElementId, icon: IconName, cx: &App) -> Stateful<Div> {
    let colors = &cx.theme().colors;
    div()
        .id(id)
        .flex()
        .items_center()
        .gap(GAP)
        .pl(LEFT)
        .pr(RIGHT)
        .py(ThreadCard::SPACING.line)
        .whitespace_nowrap()
        .child(
            Icon::new(icon)
                .size(IconSize::Small)
                .color(colors.text_faint),
        )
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
        let open = self.open;
        let icon = match open {
            true => IconName::ChevronDown,
            false => IconName::ChevronRight,
        };
        let place = div()
            .flex_none()
            .max_w_1_2()
            .overflow_hidden()
            .font_family(theme.fonts.code.clone())
            .typeset(cx.density().small)
            .text_color(match self.resolved && !open {
                true => colors.text_faint,
                false => colors.text_muted,
            })
            .child(self.place);
        let head = head(self.id, icon, cx)
            .debug_selector(|| "thread-row".into())
            .bg(background(colors))
            .when(self.resolved && !open, |head| {
                head.text_color(colors.text_faint)
            })
            .track_hover(hovered)
            .on_click_callback(self.on_click)
            .child(place);
        if !open {
            let line = Spacing {
                left: dp(0.),
                right: dp(0.),
                line: dp(0.),
                after_text: GAP,
            };
            let thread = self.thread.spacing(line).behind(background);
            return head
                .child(div().flex_1().min_w_0().child(thread))
                .into_any_element();
        };
        let border = (ThreadCard::BORDER * 2.).to_pixels(window.rem_size());
        let spacing = Spacing {
            left: LEFT,
            ..ThreadCard::SPACING
        };
        let thread = (self.thread)
            .open(true)
            .spacing(spacing)
            .width(self.width - border);
        div()
            .child(head.child(div().flex_1()).children(self.end))
            .children((self.code).map(|code| div().pl(LEFT).pr(RIGHT).pb_1().child(code)))
            .child(thread)
            .into_any_element()
    }
}
