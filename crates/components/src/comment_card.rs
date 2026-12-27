//! The comments on some lines of code, drawn under the last of them: one line until it's open,
//! then everything that was said.

use std::rc::Rc;

use gpui::{AnyElement, App, Div, ElementId, Pixels, Stateful, Window, div, prelude::*};
use theme::{ActiveTheme, ColorRole, Dp, IconSize, Typeset, dp};

use crate::{
    Button, ButtonStyle, Callback, DiffRow, Icon, IconName, OnClick as _, Part, Said, callback,
    child_id,
    comment_text::{SaidInFull, after_name, replies},
    height_at, natural_width,
};

/// The space around the card.
const ABOVE: Dp = dp(4.);
const BELOW: Dp = dp(8.);
pub(crate) const RIGHT: Dp = dp(14.);
pub(crate) const WIDEST: Dp = dp(760.);
pub(crate) const PADDING_X: Dp = dp(12.);
pub(crate) const PADDING_Y: Dp = dp(5.);
pub(crate) const BORDER: Dp = dp(1.);

#[derive(IntoElement)]
pub struct CommentCard {
    id: ElementId,
    said: Vec<Said>,
    width: Pixels,
    open: bool,
    current: bool,
    on_click: Option<Callback<()>>,
    /// What changing and deleting it do, when it's yours to change.
    changes: Option<[Callback<()>; 2]>,
    not_sent: bool,
    on_file: bool,
    on_turn: Option<Callback<(usize, Part)>>,
}

impl CommentCard {
    /// A comment and the replies to it, on a page `width` wide.
    pub fn new(
        id: impl Into<ElementId>,
        said: impl IntoIterator<Item = Said>,
        width: Pixels,
    ) -> Self {
        Self {
            id: id.into(),
            said: said.into_iter().collect(),
            width,
            open: false,
            current: false,
            on_click: None,
            changes: None,
            not_sent: false,
            on_file: false,
            on_turn: None,
        }
    }

    pub fn open(mut self, open: bool) -> Self {
        self.open = open;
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
        self.open = true;
        self.changes = Some([callback(on_edit), callback(on_delete)]);
        self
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
        self.on_turn = Some(Rc::new(handler));
        self
    }

    /// How tall it is with the space around it, so a page can place what's under it without
    /// drawing it. Only for while a view draws.
    pub fn height(self, window: &mut Window, cx: &mut App) -> Pixels {
        height_at(self.width, self, window, cx)
    }

    /// What says that it isn't sent, and the buttons that change it.
    fn own_changes(&self, cx: &App) -> Option<Div> {
        let [edit, delete] = self.changes.clone()?;
        let action = |label, handler: Callback<()>| {
            Button::new(child_id(&self.id, label), label)
                .style(ButtonStyle::Quiet)
                .small()
                .on_click(move |window, cx| handler((), window, cx))
        };
        let not_sent = self
            .not_sent
            .then(|| div().debug_selector(|| "not-sent".into()).child("Not sent"));
        let changes = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_2()
            .typeset(cx.density().small)
            .text_color(cx.theme().colors.text_muted)
            .children(not_sent)
            .child(action("Edit", edit))
            .child(action("Delete", delete));
        Some(changes)
    }

    /// Whether `changes` fit beside the name of who wrote it.
    fn has_room_for(&self, changes: impl IntoElement, window: &mut Window, cx: &mut App) -> bool {
        let name = self.said.first().map(|said| said.titled(cx));
        let line = div().flex().gap_2().children(name).child(changes);
        let padding = (PADDING_X * 2.).to_pixels(window.rem_size());
        natural_width(line, window, cx) <= self.inside(window) - padding
    }

    fn inside(&self, window: &Window) -> Pixels {
        width_inside(self.width, window)
    }
}

/// How wide a card under some lines is inside its border, on a page `width` wide.
pub(crate) fn width_inside(width: Pixels, window: &Window) -> Pixels {
    let rem = window.rem_size();
    let room = width - (DiffRow::CONTENT_START + RIGHT).to_pixels(rem);
    room.min(WIDEST.to_pixels(rem)) - (BORDER * 2.).to_pixels(rem)
}

/// The handler for the comment at `index` of a thread's.
pub(crate) fn turns(
    handler: &Option<Callback<(usize, Part)>>,
    index: usize,
) -> Option<Callback<Part>> {
    let handler = handler.clone()?;
    Some(Rc::new(move |part, window, cx| {
        handler((index, part), window, cx)
    }))
}

impl RenderOnce for CommentCard {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let inside = self.inside(window);
        let beside = (self.own_changes(cx)).is_none_or(|it| self.has_room_for(it, window, cx));
        let changes = self.own_changes(cx).map(IntoElement::into_any_element);
        let theme = cx.theme();
        let colors = &theme.colors;
        let density = cx.density();
        let id = self.id.clone();
        let (mut beside, under) = match beside {
            true => (changes, None),
            false => (None, changes),
        };
        let mut place = self.on_file.then(|| {
            let icon = Icon::new(IconName::FileText)
                .size(IconSize::Medium)
                .color(colors.text_muted);
            after_name(icon, "on the whole file", cx).into_any_element()
        });
        let rows: Vec<AnyElement> = match self.open {
            true => {
                let said = self.said.into_iter().enumerate();
                said.map(|(index, said)| {
                    let id = child_id(&id, index.to_string());
                    SaidInFull::new(id, said, inside, (PADDING_X, PADDING_X))
                        .when(index % 2 == 1, SaidInFull::stripe)
                        .beside(place.take())
                        .after(beside.take())
                        .on_turn(turns(&self.on_turn, index))
                        .into_any_element()
                })
                .collect()
            }
            false => {
                let replies = replies(&self.said, cx);
                let line = self.said.first().map(|said| {
                    let background: ColorRole = |colors| colors.surface_app;
                    div()
                        .flex()
                        .gap_3()
                        .px(PADDING_X)
                        .py(PADDING_Y)
                        .child(said.brief(child_id(&id, "brief"), true, background, cx))
                        .children(place)
                        .children(replies)
                        .into_any_element()
                });
                line.into_iter().collect()
            }
        };
        div()
            .pt(ABOVE)
            .pb(BELOW)
            .pl(DiffRow::CONTENT_START)
            .pr(RIGHT)
            .font_family(theme.fonts.ui.clone())
            .typeset(density.body)
            .text_color(colors.text)
            .child(
                frame(self.id, self.on_click, cx)
                    .debug_selector(|| "comment-card".into())
                    .max_w(WIDEST)
                    .children(rows)
                    .children(under.map(|changes| div().px(PADDING_X).pb(BELOW).child(changes)))
                    .when(self.current, |card| {
                        card.child(edge(cx).rounded_l(density.radius_md))
                    }),
            )
    }
}

/// The outline around what someone said.
pub(crate) fn frame(id: ElementId, on_click: Option<Callback<()>>, cx: &App) -> Stateful<Div> {
    let colors = &cx.theme().colors;
    div()
        .id(id)
        .relative()
        .w_full()
        .overflow_hidden()
        .rounded(cx.density().radius_md)
        .border_1()
        .border_color(colors.control_outline)
        .bg(colors.surface_app)
        .when(on_click.is_some(), |card| {
            card.hover(|card| card.border_color(colors.text_faint))
        })
        .on_click_callback(on_click)
}

/// The bar down the left of the comment being read.
pub(crate) fn edge(cx: &App) -> Div {
    div()
        .absolute()
        .left_0()
        .top_0()
        .bottom_0()
        .w(dp(4.))
        .bg(cx.theme().colors.accent_solid)
}

#[cfg(feature = "mocks")]
mod mocks;
#[cfg(feature = "mocks")]
pub(crate) use mocks::{mocks, said};
