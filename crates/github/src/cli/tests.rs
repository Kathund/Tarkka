use super::*;

/// What a `Cli` says once `gh` is the shell script `script`.
#[cfg(unix)]
fn asking(script: &str) -> Result<String> {
    let folder = tempfile::tempdir().unwrap();
    // Another process writes it. Linux won't run a file that's open for writing, and a program
    // another test starts meanwhile would inherit it open.
    let written = Command::new("sh")
        .args(["-c", r#"printf '%s' "$1" > "$2" && chmod +x "$2""#, "sh"])
        .arg(format!("#!/bin/sh\n{script}\n"))
        .arg(folder.path().join("gh"))
        .status();
    assert!(written.unwrap().success());
    Cli::looking_in(vec![folder.path().into()]).token()
}

#[cfg(unix)]
#[test]
fn gh_gives_the_token_it_signed_in_with() {
    let script = r#"[ "$*" = "auth token --hostname github.com" ] && echo a-token"#;
    assert_eq!(asking(script).unwrap(), "a-token");
}

#[cfg(unix)]
#[test]
fn a_gh_nobody_signed_in_with_has_no_token() {
    let error = asking("echo 'no oauth token found' >&2; exit 1").unwrap_err();
    let cli = ForgeCli::Installed;
    assert_eq!(error.downcast_ref(), Some(&ForgeProblem::NoToken { cli }));
}

#[cfg(unix)]
#[test]
fn a_gh_too_old_to_give_its_token_asks_for_an_update_instead_of_a_sign_in() {
    let error = asking(r#"echo 'unknown command "token" for "gh auth"' >&2; exit 1"#);
    let error = error.unwrap_err();
    assert!(!error.is::<ForgeProblem>(), "{error}");
}

#[test]
fn without_gh_it_says_so() {
    let empty = tempfile::tempdir().unwrap();
    let error = Cli::looking_in(vec![empty.path().into()]).token();
    let error = error.unwrap_err().downcast().unwrap();
    let ForgeProblem::NoToken { cli } = error else {
        panic!("{error:?}");
    };
    assert!(matches!(cli, ForgeCli::Missing { .. }));
}

#[test]
fn relative_folders_on_the_path_are_never_searched() {
    let folder = env::temp_dir();
    let path = [PathBuf::new(), ".".into(), "bin".into(), folder.clone()];
    assert_eq!(on_path(&env::join_paths(path).unwrap()), [folder]);
}
