//! End-to-end frontend conformance harness over the entire `examples/` suite.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use pyzen_diagnostics::render;
use pyzen_sema::check;
use pyzen_source::SourceFile;

#[derive(Debug)]
struct ManifestCase {
    path: String,
    codes: Vec<String>,
}

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("workspace root")
        .to_path_buf()
}

/// Minimal parser for `examples/*/cases.toml` (`[[case]]`, `path = "..."`, `codes = [...]`).
fn parse_cases_manifest(manifest_text: &str) -> Vec<ManifestCase> {
    let mut cases = Vec::new();
    let mut current_path: Option<String> = None;
    let mut current_codes: Option<Vec<String>> = None;

    for raw_line in manifest_text.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line == "[[case]]" {
            if let (Some(path), Some(codes)) = (current_path.take(), current_codes.take()) {
                cases.push(ManifestCase { path, codes });
            }
            continue;
        }
        if let Some(rest) = line.strip_prefix("path") {
            let value = rest
                .trim()
                .strip_prefix('=')
                .expect("`=` after path")
                .trim()
                .trim_matches('"');
            current_path = Some(value.to_owned());
        } else if let Some(rest) = line.strip_prefix("codes") {
            let list_str = rest
                .trim()
                .strip_prefix('=')
                .expect("`=` after codes")
                .trim()
                .trim_start_matches('[')
                .trim_end_matches(']');
            let codes = list_str
                .split(',')
                .map(|item| item.trim().trim_matches('"').to_owned())
                .filter(|s| !s.is_empty())
                .collect();
            current_codes = Some(codes);
        }
    }

    if let (Some(path), Some(codes)) = (current_path, current_codes) {
        cases.push(ManifestCase { path, codes });
    }

    cases
}

#[test]
fn all_valid_examples_pass_full_frontend_with_zero_diagnostics() {
    let valid_dir = repo_root().join("examples").join("valid");
    let mut checked = 0usize;

    for entry in fs::read_dir(&valid_dir).expect("read examples/valid") {
        let path = entry.expect("dir entry").path();
        if path.extension().and_then(|s| s.to_str()) != Some("pyzen") {
            continue;
        }
        let filename = path
            .file_name()
            .and_then(|s| s.to_str())
            .expect("utf-8 filename");
        let text = fs::read_to_string(&path).expect("read valid example");
        let source = SourceFile::new(filename, text);
        let output = check(&source);

        assert!(
            output.diagnostics.is_empty(),
            "valid example `{filename}` produced unexpected diagnostics:\n{}",
            output
                .diagnostics
                .iter()
                .map(|d| render(d, &source))
                .collect::<Vec<_>>()
                .join("\n")
        );
        checked += 1;
    }

    assert_eq!(checked, 30, "expected all 30 valid examples to be checked");
}

#[test]
fn all_invalid_examples_fail_with_exact_expected_diagnostic_codes() {
    let invalid_dir = repo_root().join("examples").join("invalid");
    let manifest_text =
        fs::read_to_string(invalid_dir.join("cases.toml")).expect("read invalid/cases.toml");
    let cases = parse_cases_manifest(&manifest_text);
    assert!(
        cases.len() >= 64,
        "expected at least 64 invalid cases, found {}",
        cases.len()
    );

    let mut manifest_files = BTreeSet::new();

    for case in &cases {
        assert!(
            manifest_files.insert(case.path.clone()),
            "duplicate entry `{}` in invalid/cases.toml",
            case.path
        );

        let file_path = invalid_dir.join(&case.path);
        let text = fs::read_to_string(&file_path)
            .unwrap_or_else(|e| panic!("failed to read `{}`: {e}", case.path));

        // Ensure `# Esperado: EXXXX` header comment stays consistent with `cases.toml`.
        let first_line = text.lines().next().unwrap_or("");
        for expected_code in &case.codes {
            assert!(
                first_line.contains(expected_code),
                "`{}` header `{first_line}` does not mention expected code `{expected_code}`",
                case.path
            );
        }

        let source = SourceFile::new(case.path.clone(), text);
        let output = check(&source);
        assert!(
            output.has_errors(),
            "invalid example `{}` unexpectedly succeeded without errors",
            case.path
        );

        let emitted_codes: Vec<&str> = output
            .diagnostics
            .iter()
            .map(|d| d.code().as_str())
            .collect();

        for expected_code in &case.codes {
            assert!(
                emitted_codes.contains(&expected_code.as_str()),
                "invalid example `{}` expected code `{expected_code}`, but emitted {emitted_codes:?}:\n{}",
                case.path,
                output
                    .diagnostics
                    .iter()
                    .map(|d| render(d, &source))
                    .collect::<Vec<_>>()
                    .join("\n")
            );
        }

        // Every emitted diagnostic must render cleanly with file location and
        // every label must point at a valid, ordered range inside the source.
        for diag in &output.diagnostics {
            let rendered = render(diag, &source);
            assert!(rendered.contains(&case.path));
            for label in diag.labels() {
                let span = label.span();
                assert!(
                    span.start() <= span.end(),
                    "inverted label span {span:?} in `{}`",
                    case.path
                );
                assert!(
                    span.end() <= source.text().len(),
                    "label span {span:?} out of bounds ({} bytes) in `{}`",
                    source.text().len(),
                    case.path
                );
            }
        }
    }

    // Verify there are no orphan `.pyzen` files in `examples/invalid/`.
    for entry in fs::read_dir(&invalid_dir).expect("read examples/invalid") {
        let path = entry.expect("dir entry").path();
        if path.extension().and_then(|s| s.to_str()) != Some("pyzen") {
            continue;
        }
        let filename = path
            .file_name()
            .and_then(|s| s.to_str())
            .expect("utf-8 filename");
        assert!(
            manifest_files.contains(filename),
            "orphan invalid example `{filename}` is missing from `examples/invalid/cases.toml`"
        );
    }
}

#[test]
fn all_runtime_error_examples_are_statically_valid_in_frontend() {
    let runtime_dir = repo_root().join("examples").join("runtime");
    let manifest_text =
        fs::read_to_string(runtime_dir.join("cases.toml")).expect("read runtime/cases.toml");
    let cases = parse_cases_manifest(&manifest_text);
    assert_eq!(cases.len(), 7);

    for case in &cases {
        let text = fs::read_to_string(runtime_dir.join(&case.path)).expect("read runtime example");
        let source = SourceFile::new(case.path.clone(), text);
        let output = check(&source);
        assert!(
            !output.has_errors(),
            "runtime example `{}` should compile cleanly through frontend, got:\n{}",
            case.path,
            output
                .diagnostics
                .iter()
                .map(|d| render(d, &source))
                .collect::<Vec<_>>()
                .join("\n")
        );
    }
}
