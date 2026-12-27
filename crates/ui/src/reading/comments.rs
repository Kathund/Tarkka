//! Every comment on the page: the threads others started and the ones you haven't sent.

use std::{collections::BTreeSet, rc::Rc, time::SystemTime};

use components::{CodeLook, Part, Said};
use gpui::{App, Pixels, Task};
use markdown::Document;
use model::{DiffLine, ReviewComment, ReviewPlace, ReviewThread};

use super::{
    follow::Followed,
    lines::{Lines, RowKind, Under},
    measure::Measured,
    page_file::PageFile,
    texts::Moves,
};
use crate::{
    age::age_or_now,
    written::{Replaced, Written},
};

/// Who a comment that isn't sent is from.
const YOU: &str = "You";

/// Names a comment while the page is open.
pub(crate) type CommentId = usize;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Status {
    #[default]
    Unsent,
    OnForge,
}

pub(super) struct Comment {
    pub id: CommentId,
    /// The file it's on, by its place in the list, if it's one of those being read.
    pub file: Option<usize>,
    pub thread: ReviewThread,
    /// One for each of the thread's comments.
    pub written: Vec<Written>,
    pub coloring: Option<Coloring>,
    /// Set while it's new or its lines changed, until it's compared with them and colored.
    uncolored: bool,
    /// How tall its card is, and what that was measured from. `None` once the card has changed.
    pub height: Option<(Measured, Pixels)>,
    /// The parts of each that were opened or closed.
    turned: BTreeSet<(usize, Part)>,
    pub status: Status,
    /// Whether it goes in what's sent or copied.
    pub included: bool,
    /// Whether it's open in the code.
    pub open: bool,
    /// The code it was written on, for one that isn't sent.
    pub code: Option<Code>,
}

/// The lines a comment is on, and how they read as a diff, for once they're gone.
pub(super) struct Code {
    pub lines: Vec<DiffLine>,
    pub diff: String,
}

/// Dropping it ends the work that colors a comment's code.
pub(super) struct Coloring {
    /// The lines its suggestions were compared with.
    pub replaced: Option<Replaced>,
    pub _task: Task<()>,
}

impl Comment {
    /// `None` once the code has changed since, and for one on the whole file.
    pub fn lines(&self) -> Option<(DiffLine, DiffLine)> {
        match self.thread.place {
            ReviewPlace::Lines { first, last } => Some((first, last)),
            ReviewPlace::File | ReviewPlace::Outdated(_) => None,
        }
    }

    /// Goes where its file went, and its lines there. Once any of them changed, it's on old code.
    /// One that's sent stays where the forge has it.
    pub fn follow(&mut self, followed: &Followed, files: &mut [PageFile], cx: &App) {
        let Some(file) = self.file else {
            return;
        };
        self.file = followed.place(file);
        let moves = self.file.and_then(|file| followed.moves(file));
        self.uncolored |= moves.is_some();
        if self.code.is_none() {
            return;
        }
        let Some(file) = self.file else {
            return self.outdate();
        };
        self.thread.path = files[file].file.change.path.clone();
        if let Some(moves) = moves {
            self.follow_lines(moves, &mut files[file], cx);
        }
    }

    /// Goes where its lines went in `file`, the one it's on.
    pub fn follow_lines(&mut self, moves: &Moves, file: &mut PageFile, cx: &App) {
        let Some(code) = &mut self.code else {
            return;
        };
        let Some(lines) = moves.follow_all(&code.lines) else {
            return self.outdate();
        };
        if let (Some(&first), Some(&last)) = (lines.first(), lines.last()) {
            self.thread.place = ReviewPlace::Lines { first, last };
            let shows = |line| file.nearest(line, cx) == Some(line);
            if !(shows(first) && shows(last)) {
                file.reveal_place(&self.thread.place, cx);
            }
        }
        code.lines = lines;
    }

    /// Its lines changed or went, so it keeps the code as it was.
    pub fn outdate(&mut self) {
        if let Some(code) = self.code.take() {
            self.thread.place = ReviewPlace::Outdated(code.diff);
        }
    }

    pub fn said(&self) -> impl Iterator<Item = Said> {
        let comments = self.thread.comments.iter().zip(&self.written).enumerate();
        comments.map(|(index, (comment, written))| {
            let turned = self.turned.iter().filter(|(of, _)| *of == index);
            Said::new(comment.author.clone(), written.document.clone())
                .look(written.look.clone())
                .turned(turned.map(|(_, part)| *part).collect())
        })
    }

    /// The same with how long before `now` each was said, where the forge knows it.
    pub fn said_by(&self, now: SystemTime) -> impl Iterator<Item = Said> {
        let comments = self.thread.comments.iter().zip(self.said());
        comments.map(move |(comment, said)| match &comment.on_forge {
            Some(known) => said.age(age_or_now(now, known.at)),
            None => said,
        })
    }

    pub fn is_on_file(&self) -> bool {
        self.thread.place == ReviewPlace::File
    }

    /// The row it goes under. `None` when its lines don't show.
    fn row(&self, lines: &Lines) -> Option<usize> {
        let file = self.file?;
        if self.is_on_file() {
            return Some(lines.header(file));
        }
        let (_, last) = self.lines()?;
        lines.row_of(file, last)
    }

    pub fn toggle(&mut self) {
        self.open = !self.open;
        self.height = None;
    }

    pub fn sent(&mut self) {
        self.status = Status::OnForge;
        self.open = false;
        self.height = None;
    }

    pub fn turn(&mut self, turned: (usize, Part)) {
        self.height = None;
        if !self.turned.remove(&turned) {
            self.turned.insert(turned);
        }
    }

    pub fn set_looks(&mut self, looks: Vec<(usize, Vec<CodeLook>)>) {
        for (index, look) in looks {
            self.written[index].look = Rc::from(look);
        }
    }

    pub fn text(&self) -> String {
        let texts: Vec<_> = (self.thread.comments.iter())
            .map(|comment| comment.text.as_str())
            .collect();
        texts.join("\n")
    }

    pub fn is_by(&self, person: &str) -> bool {
        let mut comments = self.thread.comments.iter();
        comments.any(|comment| comment.author == person)
    }
}

#[derive(Default)]
pub(super) struct Comments {
    /// By id.
    all: Vec<Comment>,
    /// In the order the page has them.
    order: Vec<CommentId>,
    next: CommentId,
    /// What the address of a number such as `#12` starts with, when it's known.
    pub issues: Option<String>,
}

impl Comments {
    pub fn get(&self, id: CommentId) -> Option<&Comment> {
        self.place(id).map(|at| &self.all[at])
    }

    pub fn get_mut(&mut self, id: CommentId) -> Option<&mut Comment> {
        self.place(id).map(|at| &mut self.all[at])
    }

    pub fn iter_mut(&mut self) -> impl Iterator<Item = &mut Comment> {
        self.all.iter_mut()
    }

    fn place(&self, id: CommentId) -> Option<usize> {
        self.all
            .binary_search_by_key(&id, |comment| comment.id)
            .ok()
    }

    /// A copy includes the thread unless it's resolved.
    pub fn add_thread(&mut self, file: Option<usize>, thread: ReviewThread) {
        let included = !thread.resolved;
        self.add(file, thread, Status::OnForge, included);
    }

    /// The comment isn't sent yet.
    pub fn write(
        &mut self,
        file: usize,
        path: std::path::PathBuf,
        (first, last): (DiffLine, DiffLine),
        code: Option<Code>,
        text: String,
    ) -> CommentId {
        let place = ReviewPlace::Lines { first, last };
        let thread = ReviewThread::local(path, place, vec![ReviewComment::local(YOU, text)]);
        let comment = self.add_unsent(Some(file), thread, true);
        comment.code = code;
        comment.id
    }

    pub fn add_unsent(
        &mut self,
        file: Option<usize>,
        thread: ReviewThread,
        included: bool,
    ) -> &mut Comment {
        self.add(file, thread, Status::Unsent, included)
    }

    /// In the order they were written.
    pub fn into_unsent(self) -> impl Iterator<Item = Comment> {
        let all = self.all.into_iter();
        all.filter(|comment| comment.status == Status::Unsent)
    }

    fn add(
        &mut self,
        file: Option<usize>,
        thread: ReviewThread,
        status: Status,
        included: bool,
    ) -> &mut Comment {
        let id = self.next;
        self.next += 1;
        let written = thread.comments.iter();
        let written = written.map(|comment| match &self.issues {
            Some(issues) => Document::comment_in(&comment.text, issues),
            None => Document::comment(&comment.text),
        });
        let written = written.map(Written::new);
        let open = status == Status::Unsent || thread.place == ReviewPlace::File;
        self.all.push(Comment {
            id,
            file,
            written: written.collect(),
            coloring: None,
            uncolored: true,
            height: None,
            turned: BTreeSet::new(),
            thread,
            status,
            included,
            open,
            code: None,
        });
        self.all.last_mut().expect("it was just added")
    }

    /// The comments count as colored from then on.
    pub fn take_uncolored(&mut self) -> Vec<CommentId> {
        let all = self.all.iter_mut();
        let uncolored = all.filter_map(|it| std::mem::take(&mut it.uncolored).then_some(it.id));
        uncolored.collect()
    }

    pub fn remove(&mut self, id: CommentId) -> Option<Comment> {
        Some(self.all.remove(self.place(id)?))
    }

    pub fn restore(&mut self, mut comment: Comment) {
        // Its lines may have changed since, or it was removed before it had its colors.
        comment.coloring = None;
        comment.uncolored = true;
        let at = self.all.partition_point(|other| other.id < comment.id);
        self.all.insert(at, comment);
    }

    pub fn put_in_order(&mut self, lines: &Lines) {
        let mut comments: Vec<_> = self.all.iter().collect();
        comments.sort_by_cached_key(|comment| {
            let row = comment.row(lines);
            // Those with no lines to show go last, together with others on their file.
            (row.is_none(), row, comment.thread.path.clone(), comment.id)
        });
        self.order = comments.into_iter().map(|comment| comment.id).collect();
    }

    fn in_order(&self) -> impl Iterator<Item = &Comment> {
        self.order.iter().filter_map(|&id| self.get(id))
    }

    /// In the order the page has them.
    pub fn unsent(&self) -> impl Iterator<Item = &Comment> {
        self.in_order()
            .filter(|comment| comment.status == Status::Unsent)
    }

    /// In the order the page has them. Leaves out the ones that aren't sent.
    pub fn unresolved(&self) -> impl Iterator<Item = &Comment> {
        self.in_order()
            .filter(|comment| comment.status == Status::OnForge && !comment.thread.resolved)
    }

    pub fn resolved(&self) -> impl Iterator<Item = &Comment> {
        self.in_order().filter(|comment| comment.thread.resolved)
    }

    /// Counts those waiting to be resolved or sent.
    pub fn waiting_on(&self, file: usize) -> usize {
        let on_file = |comment: &&Comment| comment.file == Some(file) && !comment.thread.resolved;
        self.all.iter().filter(on_file).count()
    }

    /// Leaves out resolved ones, which are only in the list.
    pub fn rows(&self) -> impl Iterator<Item = Under> {
        self.all.iter().filter_map(|comment| {
            let line = comment.lines().map(|(_, last)| last);
            let shows = !comment.thread.resolved && (line.is_some() || comment.is_on_file());
            shows.then_some(Under {
                file: comment.file?,
                line,
                kind: RowKind::Comment(comment.id),
            })
        })
    }
}
