//! Integration tests validating `pyzen-lexer` against repository examples.

use std::fs;
use std::path::PathBuf;

use pyzen_diagnostics::render;
use pyzen_lexer::lex;
use pyzen_source::SourceFile;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(|p| p.parent())
        .expect("workspace root")
        .to_path_buf()
}

#[test]
fn lexes_all_valid_examples_without_diagnostics() {
    let valid_dir = repo_root().join("examples").join("valid");
    let mut count = 0usize;

    for entry in fs::read_dir(&valid_dir).expect("read examples/valid") {
        let path = entry.expect("dir entry").path();
        if path.extension().and_then(|s| s.to_str()) != Some("pyzen") {
            continue;
        }
        let text = fs::read_to_string(&path).expect("read example");
        let name = path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("example.pyzen");
        let source = SourceFile::new(name, text);
        let output = lex(&source);
        assert!(
            !output.has_errors(),
            "expected valid lexing for `{name}`, got:\n{}",
            output
                .diagnostics
                .iter()
                .map(|d| render(d, &source))
                .collect::<Vec<_>>()
                .join("\n")
        );
        count += 1;
    }

    assert!(
        count >= 28,
        "expected at least 28 valid examples, got {count}"
    );
}

#[test]
fn detects_documented_lexer_errors_in_invalid_examples() {
    let invalid_dir = repo_root().join("examples").join("invalid");
    let cases = [
        ("invalid_character.pyzen", "E0001"),
        ("invalid_indentation.pyzen", "E0002"),
        ("unterminated_string.pyzen", "E0003"),
        ("invalid_escape.pyzen", "E0004"),
        ("invalid_number.pyzen", "E0005"),
        ("invalid_binary.pyzen", "E0005"),
        ("mixed_indentation.pyzen", "E0006"),
    ];

    for (filename, expected_code) in cases {
        let path = invalid_dir.join(filename);
        let text = fs::read_to_string(&path).expect("read invalid example");
        let source = SourceFile::new(filename, text);
        let output = lex(&source);

        assert!(
            output
                .diagnostics
                .iter()
                .any(|d| d.code().as_str() == expected_code),
            "expected `{expected_code}` in `{filename}`, got: {:?}",
            output.diagnostics
        );

        // Verify diagnostics render cleanly without panicking and include file location.
        for diag in &output.diagnostics {
            let rendered = render(diag, &source);
            assert!(rendered.contains(expected_code));
            assert!(rendered.contains(filename));
        }
    }
}
