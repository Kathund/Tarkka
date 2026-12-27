//! How far along reading the list is: the bar beside the title, the button that reads it again and
//! the line under the rows.

use std::time::Duration;

use components::{Animate as _, IconButton, IconName, Spinner};
use gpui::{Animation, AnyElement, App, Context, Div, EntityId, Task, div, prelude::*, relative};
use theme::{ActiveTheme, Dp, Typeset, dp};

use super::page::Page;
use crate::view_callback;

/// How long the bar stays once everything is read, fading as it goes.
const LEAVES_AFTER: Duration = Duration::from_millis(250);
const TRACK: Dp = dp(56.);

pub(super) struct ReadingBar {
    /// The list it's for, since the page can move to another.
    list: EntityId,
    read: usize,
    total: usize,
    /// Takes it off, once everything is read.
    leaving: Option<Task<()>>,
}

/// Like [`components::Activity`], except that the text goes under the bar where there's no room
/// beside it.
fn progress(read: usize, total: usize, narrow: bool, cx: &App) -> Div {
    let colors = &cx.theme().colors;
    let says = format!("{read} of {total}");
    let part = relative(read as f32 / total.max(1) as f32);
    let fill = div().h_full().w(part).rounded_full().bg(colors.text_muted);
    div()
        .debug_selector(|| format!("reading:{says}"))
        .flex()
        .flex_wrap()
        .items_center()
        .gap_x_2()
        .gap_y_1()
        .max_w_full()
        .when(!narrow, |bar| bar.pl_2())
        .typeset(cx.density().small)
        .text_color(colors.text_muted)
        .child(
            div()
                .w(TRACK)
                .max_w_full()
                .h(dp(3.))
                .rounded_full()
                .bg(colors.surface_selected)
                .child(fill),
        )
        .child(div().flex_none().whitespace_nowrap().child(says))
}

impl Page {
    /// A list read in one part never has a bar, since it's all there by the time any of it is.
    pub(super) fn follow_reading(&mut self, cx: &mut Context<Self>) {
        let entity = self.finder.read(cx).list();
        let (id, list) = (entity.entity_id(), entity.read(cx));
        self.bar.take_if(|bar| bar.list != id);
        if let Some(read) = list.progress() {
            self.bar = Some(ReadingBar {
                list: id,
                read,
                total: list.total(),
                leaving: None,
            });
        } else if list.is_reading() || list.unread().is_some() {
            self.bar = None;
        } else if let Some(bar) = self.bar.as_mut().filter(|bar| bar.leaving.is_none()) {
            bar.read = bar.total;
            bar.leaving = Some(cx.spawn(async move |page, cx| {
                cx.background_executor().timer(LEAVES_AFTER).await;
                page.update(cx, |page, cx| {
                    page.bar = None;
                    cx.notify();
                })
                .ok();
            }));
        }
    }

    /// The bar while the list is read, then the button that reads it again. Neither shows while
    /// "Try again" does.
    pub(super) fn reading(&self, narrow: bool, cx: &Context<Self>) -> Option<AnyElement> {
        if let Some(reading) = &self.bar {
            let bar = progress(reading.read, reading.total, narrow, cx);
            return Some(match reading.leaving {
                Some(_) => bar
                    .animate("reading", Animation::new(LEAVES_AFTER), |bar, delta| {
                        bar.opacity(1. - delta)
                    })
                    .into_any_element(),
                None => bar.into_any_element(),
            });
        }
        let list = self.finder.read(cx).list().read(cx);
        (list.pulls().is_some() && list.unread().is_none()).then(|| {
            IconButton::new("read-again", IconName::RefreshCw)
                .tooltip("Refresh")
                .busy(list.is_reading())
                .on_click(view_callback(cx, |page: &mut Self, _, cx| page.read(cx)))
                .into_any_element()
        })
    }

    /// How many are still to come, or `None` when nothing is bringing them.
    pub(super) fn on_the_way(&self, cx: &Context<Self>) -> Option<Div> {
        let list = self.finder.read(cx).list().read(cx);
        let missing = list.missing();
        (list.is_reading() && missing > 0).then(|| {
            div()
                .flex()
                .items_center()
                .justify_center()
                .gap_2()
                .typeset(cx.density().small)
                .text_color(cx.theme().colors.text_faint)
                .child(Spinner::new("more-on-the-way"))
                .child(format!("{missing} more on the way"))
        })
    }
}
