use markdown::{Block, Document};
use model::DiffLine;

use super::*;
use crate::{
    editor,
    reading::lines::{Body, RowKind, Under},
};

/// GitHub, which reaches 3 lines, took the same ones on a file changed like this.
#[test]
fn lines_are_near_a_change_up_to_the_third_unchanged_one() {
    let line = |line| editor::Row::Line {
        line,
        added: line == 5,
        pair: None,
    };
    let body = |lines: std::ops::Range<usize>| Body::Code(lines.map(line).collect());
    let comment = Under {
        file: 0,
        line: Some(DiffLine::New(7)),
        kind: RowKind::Comment(0),
    };
    // The next file's change is right under the last line of this one.
    let lines = Lines::new(&[body(0..12), body(5..6)], [comment]);
    let near = |line| is_near(&lines, lines.row_of(0, DiffLine::New(line)).unwrap(), 3);
    let near: Vec<_> = (0..12).filter(|&line| near(line)).collect();
    assert_eq!(near, (2..=8).collect::<Vec<_>>());
}

fn code(lines: &[DiffLine], diff: &str) -> Code {
    Code {
        lines: lines.to_vec(),
        diff: diff.into(),
    }
}

#[test]
fn a_quote_has_the_lines_as_they_are_whatever_is_in_them() {
    let quoted = |lines: &[&str]| {
        let numbers: Vec<_> = (4..4 + lines.len()).map(DiffLine::New).collect();
        let diff = format!(" above\n+{}", lines.join("\n "));
        let text = quote(&code(&numbers, &diff), Path::new("notes.md")) + "Why?";
        Document::comment(&text)
    };
    for lines in [["```rs", "let a;", "```"], ["  a", "", "- b"]] {
        assert_eq!(quoted(&lines).code[0].text.trim_end(), lines.join("\n"));
    }
    for line in ["let a = `b`;", "`b`", "a``", "a * b * c", "<b>"] {
        let quoted = quoted(&[line]);
        let Block::Paragraph(quote) = &quoted.blocks[0] else {
            panic!("{quoted:?}");
        };
        let [code] = &quote.spans[..] else {
            panic!("{quote:?}");
        };
        assert!(code.style.code);
        assert_eq!(quote.text[code.range.clone()], *line);
    }
}

#[test]
fn a_quote_leaves_out_lines_that_were_removed_unless_all_were() {
    let (old, new) = (DiffLine::Old, DiffLine::New);
    let quote = |lines: &[DiffLine], diff| quote(&code(lines, diff), Path::new("a.rs"));
    let mixed = quote(&[new(3), old(4), new(4)], " fn a() {\n-    b\n+    c");
    assert!(mixed.contains("fn a() {\n    c\n"), "{mixed}");
    assert!(!mixed.contains("    b"), "{mixed}");
    assert!(quote(&[old(4)], "-    b").contains("`b`"));
}
