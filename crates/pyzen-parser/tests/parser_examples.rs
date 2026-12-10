//! Integration tests validating `pyzen-parser` against repository examples.

use std::fs;
use std::path::PathBuf;

use pyzen_diagnostics::render;
use pyzen_parser::parse;
use pyzen_source::SourceFile;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(|p| p.parent())
        .expect("workspace root")
        .to_path_buf()
}

#[test]
fn parses_all_valid_and_runtime_examples_without_syntax_errors() {
    for subdir in ["valid", "runtime"] {
        let dir = repo_root().join("examples").join(subdir);
        let mut count = 0usize;

        for entry in fs::read_dir(&dir).expect("read examples subdir") {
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
            let output = parse(&source);
            assert!(
                !output.has_errors(),
                "expected clean parse for `{subdir}/{name}`, got:\n{}",
                output
                    .diagnostics
                    .iter()
                    .map(|d| render(d, &source))
                    .collect::<Vec<_>>()
                    .join("\n")
            );
            assert!(
                !output.program.statements.is_empty(),
                "`{subdir}/{name}` should contain at least one statement"
            );
            count += 1;
        }

        assert!(count > 0);
    }
}

#[test]
fn detects_documented_parser_errors_in_invalid_examples() {
    let invalid_dir = repo_root().join("examples").join("invalid");
    let cases = [
        ("chained_comparison.pyzen", "E1003"),
        ("class_not_supported.pyzen", "E1007"),
        ("expression_statement.pyzen", "E1003"),
        ("import_not_supported.pyzen", "E1007"),
        ("invalid_assignment_target.pyzen", "E1006"),
        ("missing_parameter_type.pyzen", "E1005"),
        ("missing_return_annotation.pyzen", "E1005"),
        ("semicolon.pyzen", "E1001"),
    ];

    for (filename, expected_code) in cases {
        let path = invalid_dir.join(filename);
        let text = fs::read_to_string(&path).expect("read invalid example");
        let source = SourceFile::new(filename, text);
        let output = parse(&source);

        assert!(
            output
                .diagnostics
                .iter()
                .any(|d| d.code().as_str() == expected_code),
            "expected `{expected_code}` in `{filename}`, got: {:?}",
            output.diagnostics
        );
    }
}
