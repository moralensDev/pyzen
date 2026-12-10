//! Integration tests for the public `pyzen-source` API.

use pyzen_source::{LineCol, SourceFile, Span};

#[test]
fn locates_a_unicode_source_position() {
    let file = SourceFile::new("ejemplo.pyzen", "edad: int = 20\nnombre: str = \"ñ\"\n");

    let offset = file.text().find("20").expect("20 is present");
    assert_eq!(file.line_col(offset), Some(LineCol::new(0, 12)));
    assert_eq!(file.slice(Span::new(offset, offset + 2)), Some("20"));

    let name_offset = file.text().find('ñ').expect("ñ is present");
    let position = file.line_col(name_offset).expect("valid boundary");
    assert_eq!(position.line, 1);
    assert_eq!(position.column, 15);
    assert_eq!(position.display_line(), 2);
    assert_eq!(position.display_column(), 16);
}

#[test]
fn exposes_line_text_without_crlf() {
    let file = SourceFile::new("crlf.pyzen", "uno\r\ndos\r\n");
    assert_eq!(file.line_index().line_count(), 3);
    assert_eq!(file.line_text(0), Some("uno"));
    assert_eq!(file.line_text(1), Some("dos"));
    assert_eq!(file.line_text(2), Some(""));
    assert_eq!(file.line_col(5), Some(LineCol::new(1, 0)));
}

#[test]
fn rejects_offsets_inside_multibyte_characters() {
    let file = SourceFile::new("unicode.pyzen", "ñ");
    assert_eq!(file.line_col(1), None);
    assert_eq!(file.slice(Span::new(0, 1)), None);
    assert_eq!(file.slice(Span::new(0, 2)), Some("ñ"));
}

#[test]
fn cloned_files_share_the_same_view() {
    let file = SourceFile::new("main.pyzen", "abc");
    let copy = file.clone();
    assert_eq!(copy.name(), "main.pyzen");
    assert_eq!(copy.text(), "abc");
    assert_eq!(copy.line_col(3), Some(LineCol::new(0, 3)));
}
