//! Phase 14 differential testing against CPython.
//!
//! Pyzen is a typed subset of Python syntax, so every valid example whose
//! semantics are intentionally shared must produce identical `stdout` and exit
//! status under CPython and under the native Pyzen compiler. Intentional
//! differences are listed in [`documented_exclusion`].
//!
//! The test is skipped when `python3` is not installed; the compiler itself
//! never depends on Python.

use std::env;
use std::fs;
use std::io::Write as _;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};

use pyzen_codegen::{LinkOptions, compile_source_to_executable};
use pyzen_source::SourceFile;

static BIN_COUNTER: AtomicU64 = AtomicU64::new(0);

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(std::path::Path::parent)
        .expect("workspace root")
        .to_path_buf()
}

fn python3_available() -> bool {
    Command::new("python3")
        .arg("--version")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

fn run_with_stdin(mut cmd: Command, stdin_input: Option<&str>) -> Output {
    if let Some(input_data) = stdin_input {
        cmd.stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let mut child = cmd.spawn().expect("spawn process");
        if let Some(mut pipe) = child.stdin.take() {
            pipe.write_all(input_data.as_bytes()).expect("write stdin");
        }
        child.wait_with_output().expect("wait process")
    } else {
        cmd.output().expect("execute process")
    }
}

fn run_pyzen(filename: &str, code: &str, stdin_input: Option<&str>) -> Output {
    let seq = BIN_COUNTER.fetch_add(1, Ordering::Relaxed);
    let run_dir = env::temp_dir().join(format!(
        "pyzen_diff_{}_{seq}_{}",
        std::process::id(),
        filename.trim_end_matches(".pyzen")
    ));
    fs::create_dir_all(&run_dir).expect("create temp dir");
    let exe = run_dir.join(if cfg!(windows) { "app.exe" } else { "app" });

    let source = SourceFile::new(filename, code);
    compile_source_to_executable(&source, &exe, &LinkOptions::default())
        .unwrap_or_else(|diags| panic!("failed to compile `{filename}`: {diags:?}"));

    let mut cmd = Command::new(&exe);
    cmd.current_dir(&run_dir).env_clear();
    let out = run_with_stdin(cmd, stdin_input);
    let _ = fs::remove_dir_all(&run_dir);
    out
}

fn run_python(filename: &str, code: &str, stdin_input: Option<&str>) -> Output {
    let seq = BIN_COUNTER.fetch_add(1, Ordering::Relaxed);
    let run_dir = env::temp_dir().join(format!(
        "pyzen_cpython_{}_{seq}_{}",
        std::process::id(),
        filename.trim_end_matches(".pyzen")
    ));
    fs::create_dir_all(&run_dir).expect("create temp dir");
    let script = run_dir.join("program.py");
    fs::write(&script, code).expect("write python script");

    let mut cmd = Command::new("python3");
    cmd.arg(&script).current_dir(&run_dir);
    let out = run_with_stdin(cmd, stdin_input);
    let _ = fs::remove_dir_all(&run_dir);
    out
}

/// Valid examples intentionally not compared against CPython, with the reason.
fn documented_exclusion(filename: &str) -> Option<&'static str> {
    match filename {
        // `tuple[]` (empty tuple type) is Pyzen-only syntax; Python rejects it.
        "empty_tuple.pyzen" => Some("anotación `tuple[]` no válida en Python"),
        _ => None,
    }
}

#[test]
fn pyzen_and_cpython_agree_on_valid_examples() {
    if !python3_available() {
        eprintln!("python3 no disponible: prueba diferencial omitida");
        return;
    }

    let valid_dir = repo_root().join("examples").join("valid");
    let mut compared = 0usize;
    let mut excluded = Vec::new();

    for entry in fs::read_dir(&valid_dir).expect("read examples/valid") {
        let path = entry.expect("dir entry").path();
        if path.extension().and_then(|s| s.to_str()) != Some("pyzen") {
            continue;
        }
        let filename = path
            .file_name()
            .and_then(|s| s.to_str())
            .expect("utf-8 filename");
        if let Some(reason) = documented_exclusion(filename) {
            excluded.push((filename.to_owned(), reason));
            continue;
        }
        let code = fs::read_to_string(&path).expect("read valid example");
        let stdin_input = if filename == "builtins.pyzen" {
            Some("Hola niño\n")
        } else {
            None
        };

        let py = run_python(filename, &code, stdin_input);
        let pz = run_pyzen(filename, &code, stdin_input);

        assert_eq!(
            pz.status.code(),
            py.status.code(),
            "exit status mismatch for `{filename}`\npyzen stderr:\n{}\npython stderr:\n{}",
            String::from_utf8_lossy(&pz.stderr),
            String::from_utf8_lossy(&py.stderr)
        );
        assert_eq!(
            String::from_utf8_lossy(&pz.stdout),
            String::from_utf8_lossy(&py.stdout),
            "stdout mismatch for `{filename}`"
        );
        compared += 1;
    }

    assert!(
        compared >= 25,
        "expected at least 25 differentially compared examples, got {compared} (excluded: {excluded:?})"
    );
}
