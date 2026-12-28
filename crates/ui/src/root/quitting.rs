//! Closing the last window, which quits: it saves the edits that Auto saving hasn't yet, and asks
//! first about those that quitting would lose, then about the comments and reviews it would.

pub(super) mod comments;

use std::path::Path;

use components::WarningDialog;
use futures::future;
use gpui::{AnyElement, App, Context, Entity, SharedString, Window};
use model::{Document, Projects, UnsavedWorktree};
use settings::Scope;

use self::comments::Unsent;
use super::Tarkka;
use crate::{
    editor::{SAVE, SaveMode},
    popover::{self, ClosePopover, Popover, PopoverHost},
    project::unsaved_files::UnsavedFiles,
    shortcut::shortcut,
    view_callback,
};

/// What the dialog asks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Quitting {
    /// Whether to save the edits under Manual saving.
    Unsaved,
    /// Whether to quit though edits couldn't be saved. Once the user gave up those under Manual
    /// saving, it's only about the ones under Auto.
    Failed { gave_up_manual: bool },
    /// Whether to copy the comments and reviews that weren't sent.
    Comments,
    /// Whether to quit now that these are copied.
    Copied(Unsent),
}

impl PopoverHost<Quitting> for Tarkka {
    fn popover(&mut self) -> &mut Popover<Quitting> {
        &mut self.quitting
    }
}

/// Closes the window, unless it has to ask or save first.
pub(crate) fn close_window(window: &mut Window, cx: &mut App) {
    if may_close(window, cx) {
        window.remove_window();
    }
}

/// Whether the window can close now. When it can't, it saves or asks, and closes once that's done.
pub(super) fn may_close(window: &mut Window, cx: &mut App) -> bool {
    match window.root::<Tarkka>().flatten() {
        Some(tarkka) => tarkka.update(cx, |tarkka, cx| tarkka.may_close(window, cx)),
        None => true,
    }
}

/// Saves what Auto saving hasn't yet when the app quits in a way that closes no window first, such
/// as from the macOS Dock. It can't ask about the edits under Manual saving, so those are lost.
pub fn save_on_quit(projects: Entity<Projects>, cx: &mut App) {
    cx.on_app_quit(move |cx| {
        let unsaved = projects.read(cx).every_unsaved_file(cx).into_iter();
        let auto = unsaved.filter(|it| !saves_by_hand(it, cx));
        let saves = auto.flat_map(|it| it.files);
        let saves: Vec<_> = saves
            .map(|document| document.read(cx).save_at_quit(cx))
            .collect();
        async move {
            future::join_all(saves).await;
        }
    })
    .detach();
}

fn saves_by_hand(unsaved: &UnsavedWorktree, cx: &App) -> bool {
    let scope = unsaved.project.map_or(Scope::Everywhere, Scope::Project);
    SAVE.get_in(scope, cx) == SaveMode::Manual
}

fn files(unsaved: Vec<UnsavedWorktree>) -> Vec<Entity<Document>> {
    unsaved.into_iter().flat_map(|it| it.files).collect()
}

impl Tarkka {
    fn may_close(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        // The projects keep unsaved edits, so another window can still open them, and the last one
        // asks about them.
        if cx.windows().len() > 1 {
            return true;
        }
        let unsaved = self.projects.read(cx).every_unsaved_file(cx);
        let (manual, auto): (Vec<_>, Vec<_>) =
            unsaved.into_iter().partition(|it| saves_by_hand(it, cx));
        if !manual.is_empty() {
            self.ask_before_quitting(Quitting::Unsaved, window, cx);
        } else if !auto.is_empty() {
            self.save_and_close(files(auto), false, window, cx);
        } else {
            return !self.ask_about_comments(window, cx);
        }
        false
    }

    /// Closes the window, unless it has to ask about comments. Nothing else is left to ask about.
    fn close_past_files(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.ask_about_comments(window, cx) {
            window.remove_window();
        }
    }

    pub(super) fn ask_before_quitting(
        &mut self,
        asking: Quitting,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // It can be minimized, and closed from the taskbar.
        window.activate_window();
        self.open_popover(asking, window, cx);
    }

    /// Closes the window once `documents` are saved, or asks again about those that can't be.
    fn save_and_close(
        &mut self,
        documents: Vec<Entity<Document>>,
        gave_up_manual: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let saves = documents
            .into_iter()
            .map(|document| document.update(cx, |document, cx| document.saved(cx)));
        let saves = future::join_all(saves.collect::<Vec<_>>());
        cx.spawn_in(window, async move |this, cx| {
            saves.await;
            this.update_in(cx, |this, window, cx| {
                let failed = Quitting::Failed { gave_up_manual };
                if !this.asked_about(failed, cx).is_empty() {
                    this.ask_before_quitting(failed, window, cx);
                } else if gave_up_manual {
                    this.close_past_files(window, cx);
                // Something may have been typed meanwhile.
                } else if this.may_close(window, cx) {
                    window.remove_window();
                }
            })
            .ok();
        })
        .detach();
    }

    /// The files that `asking` is about.
    fn asked_about(&self, asking: Quitting, cx: &App) -> Vec<UnsavedWorktree> {
        let mut unsaved = self.projects.read(cx).every_unsaved_file(cx);
        match asking {
            Quitting::Unsaved => unsaved.retain(|it| saves_by_hand(it, cx)),
            Quitting::Failed { gave_up_manual } => {
                unsaved.retain(|it| !(gave_up_manual && saves_by_hand(it, cx)));
                for it in &mut unsaved {
                    it.files.retain(|file| file.read(cx).failed_to_save());
                }
                unsaved.retain(|it| !it.files.is_empty());
            }
            Quitting::Comments | Quitting::Copied(_) => unsaved.clear(),
        }
        unsaved
    }

    pub(super) fn save_then_quit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        PopoverHost::<Quitting>::close_popover(self, window, cx);
        let unsaved = self.projects.read(cx).every_unsaved_file(cx);
        self.save_and_close(files(unsaved), false, window, cx);
    }

    fn quit_without_saving(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        PopoverHost::<Quitting>::close_popover(self, window, cx);
        let mut unsaved = self.projects.read(cx).every_unsaved_file(cx);
        unsaved.retain(|it| !saves_by_hand(it, cx));
        self.save_and_close(files(unsaved), true, window, cx);
    }

    fn quit_without_failed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        PopoverHost::<Quitting>::close_popover(self, window, cx);
        self.close_past_files(window, cx);
    }

    /// Names `worktree`: its project, and its folder too when it isn't the main one.
    fn place(&self, worktree: &Path, cx: &App) -> SharedString {
        let folder = name(worktree);
        let projects = self.projects.read(cx);
        let project = projects.project_at(worktree);
        match project.and_then(|id| projects.project(id)) {
            None => folder,
            Some(project) if project.repository.root == worktree => project.name.clone(),
            Some(project) => format!("{}, {folder}", project.name).into(),
        }
    }

    pub(super) fn quit_dialog(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let (&asking, opened) = self.quitting.shown()?;
        let dialog = match asking {
            Quitting::Unsaved | Quitting::Failed { .. } => self.files_dialog(asking, cx)?,
            Quitting::Comments => self.comments_dialog(cx)?,
            Quitting::Copied(unsent) => comments::copied_dialog(unsent),
        };
        let dialog = dialog
            .cancel_keys(shortcut(&ClosePopover, cx))
            .on_cancel(popover::dismiss::<Quitting, _>(cx));
        let scope = self.scope();
        Some(popover::modal::<Quitting, _>(
            dialog, opened, scope, window, cx,
        ))
    }

    fn files_dialog(&self, asking: Quitting, cx: &mut Context<Self>) -> Option<WarningDialog> {
        let unsaved = self.asked_about(asking, cx);
        let shown = self.shown_worktree(cx).map(|(_, worktree)| worktree);
        let elsewhere = unsaved.iter().any(|it| Some(&*it.worktree) != shown);
        let places = unsaved.iter().map(|it| {
            let paths = it.files.iter().map(|file| file.read(cx).path().to_owned());
            (
                elsewhere.then(|| self.place(&it.worktree, cx)),
                paths.collect(),
            )
        });
        let files = UnsavedFiles::in_places(places.collect())?;

        Some(match asking {
            Quitting::Unsaved => files
                .ask_to_save("quit", "quitting", None)
                .on_confirm(view_callback(cx, Self::save_then_quit))
                .on_discard("Don't save", view_callback(cx, Self::quit_without_saving)),
            _ => {
                let title = format!("Quit without saving {}?", files.which);
                let mut text = format!(
                    "{} edits couldn't be saved, and quitting now loses them.",
                    files.their
                );
                // A write that failed says why in its own notice.
                let mut documents = unsaved.iter().flat_map(|it| &it.files);
                if documents.all(|file| file.read(cx).has_conflict()) {
                    text += match files.several() {
                        false => " The file changed on disk since it was opened.",
                        true => " The files changed on disk since they were opened.",
                    };
                }
                files
                    .dialog("quit", title, text, "Quit without saving")
                    .on_confirm(view_callback(cx, Self::quit_without_failed))
            }
        })
    }
}

/// The last part of `path`.
fn name(path: &Path) -> SharedString {
    let name = path.file_name().unwrap_or(path.as_os_str());
    name.to_string_lossy().into_owned().into()
}
