//! What the page says while there's no list to show: that it's being read, or why it can't be and
//! what to do about it.

use components::{PanelMessage, ProblemCard};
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
        let room = div().flex_1().min_h_0();
        match list.unread() {
            None => room.child(PanelMessage::loading(
                "reading-pull-requests",
                "Reading pull requests",
            )),
            Some(unread) => {
                let narrow = is_narrow(window);
                let card = self.explained(unread, list, narrow, cx).narrow(narrow);
                let card = centered().pt_2().pb_5().child(card);
                let card = card.when(narrow, |card| card.px_2());
                let scrolls = div().id(ID).size_full().overflow_y_scroll();
                room.child(scrolls.child(card))
            }
        }
    }

    fn explained(
        &self,
        unread: &Unread,
        list: &PullRequestList,
        narrow: bool,
        cx: &Context<Self>,
    ) -> ProblemCard {
        let (card, again) = match unread {
            Unread::Failed(why) => {
                let card = ProblemCard::new(ID, title(unread, list)).error(why.clone());
                (card, true)
            }
            Unread::NotOnForge => {
                let card = ProblemCard::new(ID, title(unread, list)).detail(where_it_is(list));
                (card, false)
            }
            Unread::Problem(problem) => {
                let sign_in = self.sign_in.read(cx);
                let (repository, now) = (list.repository(), self.now(cx));
                let card = sign_in.card("the list", problem, repository, now, narrow, cx);
                (card, can_try_again(problem))
            }
        };
        match again {
            true => card.on_retry(view_callback(cx, |page: &mut Self, _, cx| page.read(cx))),
            false => card,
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
    let at = match &list.hosts()[..] {
        [] if list.is_local() => "It has no remotes".into(),
        [] => "Its remote is a folder".into(),
        [host] => format!("Its remote is on {host}"),
        [hosts @ .., last] => format!("Its remotes are on {} and {last}", hosts.join(", ")),
    };
    format!("{at}. Tarkka reads pull requests from github.com.")
}
