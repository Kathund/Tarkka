//! For you: the pull requests with something to do with the person looking, in groups.

use components::IconName;
use gpui::{Context, Div, FontWeight, Pixels, SharedString, Window, div, prelude::*};
use model::PullRequestSummary;
use theme::{ActiveTheme, Density, Dp, HAIRLINE, IconSize, Typeset, dp};

use super::{
    look::{AMBER, BLUE, Look, YOURS},
    page::{Page, centered, nothing, wheel_layer},
    row::RowId,
};

/// Between groups, and over the first.
const GAP: Dp = dp(20.);

struct Group<'a> {
    /// The same whichever other groups show.
    index: usize,
    name: &'static str,
    look: Look,
    /// Each pull request, with the name of the file the person's branch changes too.
    pulls: Vec<(&'a PullRequestSummary, Option<SharedString>)>,
}

impl Group<'_> {
    fn row(&self, pull: &PullRequestSummary) -> RowId {
        RowId {
            group: self.index,
            number: pull.number,
        }
    }
}

fn heading_height(density: &Density) -> Dp {
    density.row_height + dp(12.)
}

impl Page {
    fn grouped<'a>(&self, cx: &'a Context<Self>) -> Vec<Group<'a>> {
        let finder = self.finder.read(cx);
        let Some(pulls) = finder.pulls(cx) else {
            return Vec::new();
        };
        let nearby = (finder.nearby(cx)).map(|(pull, file)| (pull, Some(file.clone())));
        let yours = pulls.open.iter().filter(|pull| pull.author == pulls.me);
        let groups = [
            Group {
                index: 0,
                name: "Needs your review",
                look: Look::new(IconName::Eye, AMBER),
                pulls: pulls.wanted().map(|pull| (pull, None)).collect(),
            },
            Group {
                index: 1,
                name: "Recommended",
                look: Look::new(IconName::LocateFixed, BLUE),
                pulls: nearby.collect(),
            },
            Group {
                index: 2,
                name: "Yours",
                look: YOURS,
                pulls: yours.map(|pull| (pull, None)).collect(),
            },
        ];
        (groups.into_iter())
            .filter(|group| !group.pulls.is_empty())
            .collect()
    }

    /// Each group's rows, with how far their tops are from the list's.
    fn tops(groups: &[Group], window: &Window, cx: &Context<Self>) -> Vec<(RowId, Pixels)> {
        let (density, rem) = (cx.density(), window.rem_size());
        let row_height = Self::row_height(density).to_pixels(rem);
        let heading = HAIRLINE + heading_height(density).to_pixels(rem);
        let mut top = GAP.to_pixels(rem);
        let mut rows = Vec::new();
        for group in groups {
            top += heading;
            for (pull, _) in &group.pulls {
                rows.push((group.row(pull), top));
                top += row_height;
            }
            top += HAIRLINE + GAP.to_pixels(rem);
        }
        rows
    }

    pub(super) fn groups(&mut self, window: &Window, cx: &Context<Self>) -> Div {
        let groups = self.grouped(cx);
        let tops = Self::tops(&groups, window, cx);
        self.groups_held
            .hold(tops, self.hovered_row, true, &self.groups_glide);
        let empty = groups.is_empty();
        let groups = groups
            .iter()
            .map(|group| centered().child(self.group(group, cx)));
        let list = div()
            .id("for-you")
            .flex()
            .flex_col()
            .gap(GAP)
            .size_full()
            .py(GAP)
            .overflow_hidden()
            .track_scroll(self.groups_glide.handle())
            .children(groups)
            .when(empty, |list| {
                let whole = self.finder.read(cx).list().read(cx).is_whole();
                list.child(nothing(
                    match whole {
                        true => "Nothing needs you right now",
                        false => "Nothing needs you yet",
                    },
                    cx,
                ))
            })
            .children(self.on_the_way(cx));
        div()
            .relative()
            .flex_1()
            .min_h_0()
            .child(list)
            .child(wheel_layer(&self.groups_glide, cx))
    }

    fn group(&self, group: &Group, cx: &Context<Self>) -> Div {
        let colors = &cx.theme().colors;
        let density = cx.density();
        let shares_files = group.pulls.iter().any(|(_, file)| file.is_some());
        let title = div()
            .flex()
            .items_center()
            .gap(dp(10.))
            .child(group.look.icon(colors).size(IconSize::Large))
            .child(
                div()
                    .typeset(density.body)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(colors.text_strong)
                    .child(group.name),
            );
        let last = group.pulls.len() - 1;
        // A corner of the frame's own radius would leave a gap inside its border.
        let corner = density.radius_lg - dp(1.);
        let rows = group.pulls.iter().enumerate().map(|(at, (pull, file))| {
            self.row(group.row(pull), at % 2 == 1, pull, file.clone(), cx)
                .when(at == last, |row| row.rounded_b(corner))
        });
        div()
            .flex()
            .flex_none()
            .flex_col()
            .overflow_hidden()
            .rounded(density.radius_lg)
            .border_1()
            .border_color(colors.border)
            .child(
                self.headings(group.index, title, shares_files, cx)
                    .h(heading_height(density))
                    .pl_6()
                    .rounded_t(corner)
                    .border_b_1()
                    .border_color(colors.border),
            )
            .children(rows)
    }
}
