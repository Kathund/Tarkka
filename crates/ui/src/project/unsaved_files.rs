//! How a dialog names the files whose edits it offers to save.

use std::path::{Path, PathBuf};

use components::{DialogFiles, WarningDialog};
use gpui::{ElementId, SharedString};

pub(crate) struct UnsavedFiles {
    /// "row.rs", or "2 files".
    pub which: String,
    /// Whose edits they are: "Its" or "Their".
    pub their: &'static str,
    /// "Save", or "Save both".
    save: String,
    /// The one file's path, and empty for several.
    subject: SharedString,
    /// Empty for one file.
    listed: Vec<DialogFiles>,
}

impl UnsavedFiles {
    /// `None` when there are none.
    pub fn new(paths: Vec<PathBuf>) -> Option<Self> {
        Self::in_places(vec![(None, paths)])
    }

    /// Files by the place they're in, which is named when it's given.
    pub fn in_places(places: Vec<(Option<SharedString>, Vec<PathBuf>)>) -> Option<Self> {
        let count = places.iter().map(|(_, paths)| paths.len()).sum();
        let save = match count {
            0 => return None,
            1 => {
                let mut files = places
                    .iter()
                    .flat_map(|(place, paths)| paths.iter().map(move |path| (place, path)));
                let (place, path) = files.next()?;
                let shown = path.display();
                return Some(Self {
                    which: name(path),
                    their: "Its",
                    save: "Save".into(),
                    subject: match place {
                        Some(place) => format!("{place}: {shown}").into(),
                        None => shown.to_string().into(),
                    },
                    listed: Vec::new(),
                });
            }
            2 => "Save both".to_owned(),
            count => format!("Save all {count}"),
        };
        let listed = places.into_iter().map(|(place, paths)| DialogFiles {
            place,
            files: paths
                .iter()
                .map(|path| {
                    let folder = path.parent().unwrap_or(Path::new(""));
                    (name(path).into(), folder.display().to_string().into())
                })
                .collect(),
        });
        Some(Self {
            which: format!("{count} files"),
            their: "Their",
            save,
            subject: SharedString::default(),
            listed: listed.collect(),
        })
    }

    pub fn several(&self) -> bool {
        !self.listed.is_empty()
    }

    /// Asks whether to save them before `doing` something, such as "closing". The answer that saves
    /// them names what comes next as `then`, as in "Save and commit", when it's given.
    pub fn ask_to_save(
        self,
        id: impl Into<ElementId>,
        doing: &str,
        then: Option<&str>,
    ) -> WarningDialog {
        let title = format!("Save {} before {doing}?", self.which);
        let confirm = match then {
            Some(then) => format!("Save and {then}"),
            None => self.save.clone(),
        };
        self.dialog(id, title, "", confirm)
    }

    /// A dialog about them, as [`WarningDialog::new`] makes one.
    pub fn dialog(
        self,
        id: impl Into<ElementId>,
        title: impl Into<SharedString>,
        text: impl Into<SharedString>,
        confirm: impl Into<SharedString>,
    ) -> WarningDialog {
        WarningDialog::new(id, title, self.subject, text, confirm).files(self.listed)
    }
}

fn name(path: &Path) -> String {
    let name = path.file_name().unwrap_or(path.as_os_str());
    name.to_string_lossy().into_owned()
}
