//! The comments on some lines of code, drawn under the last of them: one line until it's open,
//! then everything that was said.

use gpui::{App, Div, ElementId, Pixels, Window, div, prelude::*};
use theme::{ActiveTheme, Dp, IconSize, Typeset, dp};

use crate::{
    Button, ButtonStyle, Callback, DiffRow, Icon, IconName, Part, Said, Thread, ThreadCard,
    callback, child_id, height_at,
};

/// The space around the card.
const ABOVE: Dp = dp(4.);
const BELOW: Dp = dp(8.);
pub(crate) const RIGHT: Dp = dp(14.);
pub(crate) const WIDEST: Dp = dp(760.);

#[derive(IntoElement)]
pub struct CommentCard {
    id: ElementId,
    thread: Thread,
    width: Pixels,
    current: bool,
    on_click: Option<Callback<()>>,
    /// What changing and deleting it do, when it's yours to change.
    changes: Option<[Callback<()>; 2]>,
    not_sent: bool,
    on_file: bool,
}

impl CommentCard {
    /// A comment and the replies to it, on a page `width` wide.
    pub fn new(
        id: impl Into<ElementId>,
        said: impl IntoIterator<Item = Said>,
        width: Pixels,
    ) -> Self {
        let id = id.into();
        Self {
            thread: Thread::new(id.clone(), said, width),
            id,
            width,
            current: false,
            on_click: None,
            changes: None,
            not_sent: false,
            on_file: false,
        }
    }

    pub fn open(mut self, open: bool) -> Self {
        self.thread = self.thread.open(open);
        self
    }

    /// Whether it's the one being read in the list of comments.
    pub fn current(mut self, current: bool) -> Self {
        self.current = current;
        self
    }

    pub fn on_click(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(callback(handler));
        self
    }

    /// Makes it one of your own that you can change, which is always open.
    pub fn changeable(
        mut self,
        on_edit: impl Fn(&mut Window, &mut App) + 'static,
        on_delete: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        self.changes = Some([callback(on_edit), callback(on_delete)]);
        self.open(true)
    }

    /// Says that one you can change isn't sent yet, for where it can be.
    pub fn not_sent(mut self) -> Self {
        self.not_sent = true;
        self
    }

    /// Says that it's on the whole file, for one that isn't under a line.
    pub fn on_file(mut self, on_file: bool) -> Self {
        self.on_file = on_file;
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

    /// How tall it is with the space around it, so a page can place what's under it without
    /// drawing it. Only for while a view draws.
    pub fn height(self, window: &mut Window, cx: &mut App) -> Pixels {
        height_at(self.width, self, window, cx)
    }
}

/// How wide a card under some lines is, on a page `width` wide.
fn card_width(width: Pixels, window: &Window) -> Pixels {
    let rem = window.rem_size();
    let room = width - (DiffRow::CONTENT_START + RIGHT).to_pixels(rem);
    room.min(WIDEST.to_pixels(rem))
}

/// The same inside its border.
pub(crate) fn width_inside(width: Pixels, window: &Window) -> Pixels {
    card_width(width, window) - (ThreadCard::BORDER * 2.).to_pixels(window.rem_size())
}

/// What says that it isn't sent, and the buttons that change it.
fn own_changes(id: &ElementId, [edit, delete]: [Callback<()>; 2], not_sent: bool, cx: &App) -> Div {
    let action = |label, handler: Callback<()>| {
        Button::new(child_id(id, label), label)
            .style(ButtonStyle::Quiet)
            .small()
            .on_click(move |window, cx| handler((), window, cx))
    };
    let not_sent = not_sent.then(|| div().debug_selector(|| "not-sent".into()).child("Not sent"));
    div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap_2()
        .typeset(cx.density().small)
        .text_color(cx.theme().colors.text_muted)
        .children(not_sent)
        .child(action("Edit", edit))
        .child(action("Delete", delete))
}

impl RenderOnce for CommentCard {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let Self {
            id,
            thread,
            not_sent,
            ..
        } = self;
        let thread = thread
            .width(card_width(self.width, window))
            .when(self.on_file, |thread| {
                let icon = Icon::new(IconName::FileText)
                    .size(IconSize::Medium)
                    .color(theme.colors.text_muted);
                thread.mark(icon, "on the whole file")
            })
            .when_some(self.changes, |thread, changes| {
                thread.actions(move |cx| own_changes(&id, changes.clone(), not_sent, cx))
            });
        div()
            .pt(ABOVE)
            .pb(BELOW)
            .pl(DiffRow::CONTENT_START)
            .pr(RIGHT)
            .font_family(theme.fonts.ui.clone())
            .child(
                div()
                    .debug_selector(|| "comment-card".into())
                    .max_w(WIDEST)
                    .child(
                        ThreadCard::new(thread).current(self.current).when_some(
                            self.on_click,
                            |card, handler| {
                                card.on_click(move |window, cx| handler((), window, cx))
                            },
                        ),
                    ),
            )
    }
}

#[cfg(feature = "mocks")]
mod mocks;
#[cfg(feature = "mocks")]
pub(crate) use mocks::mocks;
