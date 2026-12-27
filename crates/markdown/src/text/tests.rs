use super::*;

/// Checks what `text` reads as, with its code in brackets.
#[track_caller]
fn assert_reads(text: &str, expected: &str) {
    let read = Text::with_code(text);
    let mut shown = String::new();
    let mut at = 0;
    for span in &read.spans {
        assert!(span.style.code);
        shown += &read.text[at..span.range.start];
        shown += &format!("[{}]", &read.text[span.range.clone()]);
        at = span.range.end;
    }
    assert_eq!(shown + &read.text[at..], expected);
}

#[test]
fn only_code_in_plain_text_is_markdown() {
    assert_reads(
        "`git push --quiet` failed in ~/a_b_c: ! *main* -> `main`",
        "[git push --quiet] failed in ~/a_b_c: ! *main* -> [main]",
    );
}

#[test]
fn backticks_that_do_not_hold_code_stay() {
    for text in [
        "can't open `a' or `b'",
        "one ` alone",
        "```rust",
        "`over\ntwo lines`",
        "a ` b ` c",
    ] {
        assert_reads(text, text);
    }
    assert_reads("can't open `a' in `b`", "can't open `a' in [b]");
}
