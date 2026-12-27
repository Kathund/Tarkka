//! What the page says while there's no list to show: that it's being read, or why it can't be and
//! what to do about it.

use components::{IconName, LoadingLine, Problem};
use gpui::{Context, Div, SharedString, Window, div, prelude::*};
use model::{PullRequestList, Unread};

use super::page::{Page, centered};
use crate::{
    is_narrow,
    sign_in::{self, can_try_again},
    view_callback,
};

const ID: &str = "pull-requests-unread";

impl Page {
    pub(super) fn nothing_read(&self, window: &Window, cx: &Context<Self>) -> Div {
        let list = self.finder.read(cx).list().read(cx);
        let narrow = is_narrow(window);
        let says = match list.unread() {
            None => LoadingLine::new("reading-pull-requests", "Reading pull requests")
                .into_any_element(),
            Some(unread) => {
                let problem = self.explained(unread, list, narrow, cx);
                problem.narrow(narrow).into_any_element()
            }
        };
        let says = centered().pt_3().pb_5().child(says);
        let says = says.when(narrow, |says| says.px_2());
        let scrolls = div().id(ID).size_full().overflow_y_scroll();
        div().flex_1().min_h_0().child(scrolls.child(says))
    }

    fn explained(
        &self,
        unread: &Unread,
        list: &PullRequestList,
        narrow: bool,
        cx: &Context<Self>,
    ) -> Problem {
        let (problem, again) = match unread {
            Unread::Failed(why) => {
                let problem = Problem::new(ID, title(unread, list)).error(why.clone());
                (problem, true)
            }
            Unread::NotOnForge => {
                let problem = Problem::new(ID, title(unread, list))
                    .detail(where_it_is(list))
                    .mark(IconName::GitPullRequest, |colors| colors.text_muted);
                (problem, false)
            }
            Unread::Problem(problem) => {
                let sign_in = self.sign_in.read(cx);
                let (repository, now) = (list.repository(), self.now(cx));
                let explained = sign_in.explain("the list", problem, repository, now, narrow, cx);
                (explained, can_try_again(problem))
            }
        };
        match again {
            true => problem.on_retry(view_callback(cx, |page: &mut Self, _, cx| page.read(cx))),
            false => problem,
        }
    }
}

/// Such as "Can't reach GitHub", which what that leaves can follow.
pub(super) fn title(unread: &Unread, list: &PullRequestList) -> SharedString {
    match unread {
        Unread::NotOnForge => "This project isn't on GitHub".into(),
        Unread::Failed(_) => "Couldn't read pull requests".into(),
        Unread::Problem(problem) => sign_in::title(problem, list.repository()),
    }
}

fn where_it_is(list: &PullRequestList) -> String {
    match &list.hosts()[..] {
        [] => {
            let at = match list.is_local() {
                true => "It has no remotes",
                false => "Its remote is a folder",
            };
            format!("{at}. Tarkka reads pull requests from github.com.")
        }
        [host] => format!("Its remote is on {host}, which Tarkka doesn't support yet."),
        [hosts @ .., last] => format!(
            "Its remotes are on {} and {last}, which Tarkka doesn't support yet.",
            hosts.join(", ")
        ),
    }
}
