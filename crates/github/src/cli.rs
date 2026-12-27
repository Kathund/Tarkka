//! Finds `gh`, GitHub's own command line tool, and asks it for the token it signed in with.

use std::{
    env,
    ffi::OsStr,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

use anyhow::{Context as _, Result, bail};
use model::{ForgeCli, ForgeProblem};

#[derive(Debug)]
pub(crate) struct Cli {
    /// Where programs might be, in the order to try.
    folders: Vec<PathBuf>,
}

impl Cli {
    pub(crate) fn from_env() -> Self {
        let mut folders = on_path(&env::var_os("PATH").unwrap_or_default());
        folders.extend(install_folders());
        Self::looking_in(folders)
    }

    pub(crate) fn looking_in(folders: Vec<PathBuf>) -> Self {
        Self { folders }
    }

    /// Looks for `gh` and asks it again each time, so installing it or signing in is enough for
    /// the next read to work.
    pub(crate) fn token(&self) -> Result<String> {
        let Some(gh) = self.program("gh") else {
            let cli = ForgeCli::Missing {
                install: self.install_command(),
            };
            return Err(ForgeProblem::NoToken { cli }.into());
        };
        let output = command(&gh)
            .args(["auth", "token", "--hostname", "github.com"])
            .output()
            .context("couldn't start `gh`")?;
        let token = String::from_utf8_lossy(&output.stdout).trim().to_owned();
        if output.status.success() && !token.is_empty() {
            return Ok(token);
        }
        // Without this, signing in would seem to change nothing. Ubuntu 22.04 installs such a `gh`.
        if String::from_utf8_lossy(&output.stderr).contains("unknown command") {
            bail!("`gh` is too old to share its sign-in, so update it to 2.17 or newer");
        }
        let cli = ForgeCli::Installed;
        Err(ForgeProblem::NoToken { cli }.into())
    }

    fn install_command(&self) -> Option<&'static str> {
        if cfg!(windows) {
            Some("winget install GitHub.cli")
        } else if cfg!(target_os = "macos") && self.program("brew").is_some() {
            Some("brew install gh")
        } else {
            None
        }
    }

    fn program(&self, name: &str) -> Option<PathBuf> {
        let name = format!("{name}{}", env::consts::EXE_SUFFIX);
        let paths = self.folders.iter().map(|folder| folder.join(&name));
        paths.into_iter().find(|path| runnable(path))
    }
}

/// The folders on `path`, without the relative ones, which would run whatever is in the folder
/// Tarkka started from.
fn on_path(path: &OsStr) -> Vec<PathBuf> {
    env::split_paths(path)
        .filter(|folder| folder.is_absolute())
        .collect()
}

/// An app opened from the Dock gets launchd's `PATH`, which has none of these.
#[cfg(target_os = "macos")]
fn install_folders() -> Vec<PathBuf> {
    ["/opt/homebrew/bin", "/usr/local/bin", "/opt/local/bin"]
        .map(PathBuf::from)
        .into()
}

/// Where its installer puts it, which the `PATH` lacks until Tarkka is opened again.
#[cfg(windows)]
fn install_folders() -> Vec<PathBuf> {
    let programs = env::var_os("ProgramFiles");
    let folder = programs.map(|programs| PathBuf::from(programs).join("GitHub CLI"));
    folder.into_iter().collect()
}

#[cfg(not(any(target_os = "macos", windows)))]
fn install_folders() -> Vec<PathBuf> {
    Vec::new()
}

/// A file that could be a program: on Unix one with an execute bit, on Windows any file.
fn runnable(path: &Path) -> bool {
    let Ok(metadata) = path.metadata() else {
        return false;
    };
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        metadata.is_file() && metadata.permissions().mode() & 0o111 != 0
    }
    #[cfg(not(unix))]
    metadata.is_file()
}

fn command(program: &Path) -> Command {
    let mut command = Command::new(program);
    command
        .env("GH_PROMPT_DISABLED", "1")
        .env("GH_NO_UPDATE_NOTIFIER", "1")
        .stdin(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt as _;
        // Without it, every call flashes a console window.
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    command
}

#[cfg(test)]
mod tests;
