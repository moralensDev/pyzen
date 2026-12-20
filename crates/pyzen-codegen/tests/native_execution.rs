//! End-to-end Phase 8 verification: compiles all 30 valid Pyzen examples and
//! all 7 runtime-error examples into standalone native executables linked with
//! `libpyzen_runtime.a`, then executes them from `/tmp` with an empty
//! environment (`env_clear()`) to prove zero dependency on Python or on the
//! compiler's working directory.

use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};

use pyzen_codegen::{LinkOptions, compile_source_to_executable};
use pyzen_diagnostics::render;
use pyzen_source::SourceFile;

static BIN_COUNTER: AtomicU64 = AtomicU64::new(0);

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("workspace root")
        .to_path_buf()
}

fn compile_and_run_standalone(
    filename: &str,
    pyzen_code: &str,
    stdin_input: Option<&str>,
) -> Output {
    let seq = BIN_COUNTER.fetch_add(1, Ordering::Relaxed);
    let run_dir = env::temp_dir().join(format!(
        "pyzen_standalone_{}_{seq}_{}",
        std::process::id(),
        filename.trim_end_matches(".pyzen")
    ));
    fs::create_dir_all(&run_dir).expect("create isolated /tmp directory");

    let exe_name = if cfg!(windows) { "app.exe" } else { "app" };
    let exe_path = run_dir.join(exe_name);

    let source = SourceFile::new(filename, pyzen_code);
    compile_source_to_executable(&source, &exe_path, &LinkOptions::default()).unwrap_or_else(
        |diags| {
            let rendered = diags
                .iter()
                .map(|d| render(d, &source))
                .collect::<Vec<_>>()
                .join("\n");
            panic!("failed to compile & link `{filename}`:\n{rendered}");
        },
    );

    // Run outside the compiler workspace (`/tmp/...`) with a cleared environment
    // so neither Python nor `PATH` nor Cargo env vars are accessible!
    let mut cmd = Command::new(&exe_path);
    cmd.current_dir(&run_dir).env_clear();

    let output = if let Some(input_data) = stdin_input {
        cmd.stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let mut child = cmd.spawn().expect("spawn standalone Pyzen binary");
        if let Some(mut stdin_pipe) = child.stdin.take() {
            stdin_pipe
                .write_all(input_data.as_bytes())
                .expect("write stdin");
        }
        child.wait_with_output().expect("wait standalone binary")
    } else {
        cmd.output().expect("execute standalone Pyzen binary")
    };

    let _ = fs::remove_dir_all(&run_dir);
    output
}

#[test]
fn compiles_and_executes_all_valid_examples_as_standalone_binaries() {
    let valid_dir = repo_root().join("examples").join("valid");

    let exact_expected: BTreeMap<&str, &str> = BTreeMap::from([
        ("hello_world.pyzen", "Hola, Pyzen\n"),
        ("arithmetic.pyzen", "13\n7\n30\n3.3333333333333335\n3\n1\n"),
        ("bool_operators.pyzen", "ok\nok\n"),
        ("builtins.pyzen", "Hola niño\n9\n"),
        ("comments.pyzen", "1\n"),
        (
            "comparisons.pyzen",
            "False\nTrue\nTrue\nTrue\nFalse\nFalse\n",
        ),
        ("conditionals.pyzen", "adulto\n"),
        ("conversions.pyzen", "42.0\n42\n42\n"),
        ("definite_assignment.pyzen", "1\n"),
        ("empty_collections.pyzen", "0\n1\n"),
        ("empty_tuple.pyzen", "0\n"),
        ("factorial.pyzen", "120\n"),
        ("float_literals.pyzen", "1.5\n0.5\n1000.0\n0.0015\n"),
        ("functions.pyzen", "4\n"),
        ("global_read.pyzen", "resultado\n30\n6\n"),
        ("inference.pyzen", "2\n"),
        ("integer_literals.pyzen", "255\n493\n10\n1000000\n"),
        ("lists.pyzen", "3\n10\n25\n30\n0\n"),
        ("loops.pyzen", "0\n1\n2\n0\n1\n0\n1\n2\n6\n"),
        ("multiline_literals.pyzen", "3\n"),
        ("none.pyzen", "none\n"),
        ("pass.pyzen", ""),
        ("range_variable.pyzen", "0\n1\n2\n2\n3\n4\n10\n7\n4\n1\n"),
        ("strings.pyzen", "Hola, Pyzen\n5\ncoincide\n"),
        ("tuple_iteration.pyzen", "1\n2\n3\n"),
        ("tuples.pyzen", "3\n4\nPyzen\n1\n2\n"),
        ("unary.pyzen", "-5\n5\n"),
        ("variables.pyzen", "1\nlisto\nTrue\n"),
        ("classes.pyzen", "30\n31\nAna:31\nTrue\nTrue\n"),
        ("classes_composition.pyzen", "7\n3\n10\n10\nlinea\nvacia\n"),
    ]);

    let mut count = 0usize;
    for entry in fs::read_dir(&valid_dir).expect("read examples/valid") {
        let path = entry.expect("dir entry").path();
        if path.extension().and_then(|s| s.to_str()) != Some("pyzen") {
            continue;
        }
        let filename = path
            .file_name()
            .and_then(|s| s.to_str())
            .expect("utf-8 filename");
        let code = fs::read_to_string(&path).expect("read valid example");

        let stdin_payload = if filename == "builtins.pyzen" {
            Some("Hola niño\r\n")
        } else {
            None
        };

        let out = compile_and_run_standalone(filename, &code, stdin_payload);
        assert_eq!(
            out.status.code(),
            Some(0),
            "valid example `{filename}` failed with {:?}\nstderr:\n{}",
            out.status.code(),
            String::from_utf8_lossy(&out.stderr)
        );

        let actual_stdout = String::from_utf8_lossy(&out.stdout);
        let Some(&expected_stdout) = exact_expected.get(filename) else {
            panic!(
                "missing expected stdout assertion for `{filename}` (actual: {actual_stdout:?})"
            );
        };
        assert_eq!(
            actual_stdout, expected_stdout,
            "stdout mismatch for `{filename}`"
        );
        count += 1;
    }

    assert_eq!(
        count, 30,
        "expected all 30 valid examples to execute natively"
    );
}

#[test]
fn executes_all_7_runtime_error_examples_with_formatted_diagnostics_and_exit_1() {
    let runtime_dir = repo_root().join("examples").join("runtime");
    let cases = [
        ("division_by_zero.pyzen", "error[E6001]"),
        ("float_division_by_zero.pyzen", "error[E6001]"),
        ("modulo_by_zero.pyzen", "error[E6001]"),
        ("integer_overflow.pyzen", "error[E6002]"),
        ("int_float_overflow.pyzen", "error[E6002]"),
        ("index_out_of_bounds.pyzen", "error[E6003]"),
        ("negative_index.pyzen", "error[E6003]"),
    ];

    for (filename, expected_header) in cases {
        let code = fs::read_to_string(runtime_dir.join(filename)).expect("read runtime example");
        let out = compile_and_run_standalone(filename, &code, None);

        assert_eq!(
            out.status.code(),
            Some(1),
            "`{filename}` must terminate with exit code 1"
        );

        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(
            stderr.contains(expected_header),
            "expected `{expected_header}` in stderr for `{filename}`, got:\n{stderr}"
        );
        assert!(
            stderr.contains(&format!("--> {filename}:")),
            "expected embedded source location `--> {filename}:` in stderr, got:\n{stderr}"
        );
        assert!(
            stderr.contains('^'),
            "expected source underline caret `^` in runtime diagnostic, got:\n{stderr}"
        );
    }
}

#[test]
fn handles_input_eof_nested_collections_string_comparisons_and_zero_range_step() {
    // 1. `input()` at EOF returns `""` without throwing EOFError.
    let eof_prog = "s: str = input()\nprint(len(s))\nprint(s == \"\")\n";
    let eof_out = compile_and_run_standalone("eof_input.pyzen", eof_prog, Some(""));
    assert_eq!(eof_out.status.code(), Some(0));
    assert_eq!(String::from_utf8_lossy(&eof_out.stdout), "0\nTrue\n");

    // 2. Nested mutable lists of tuples & strings, plus lexicographical Unicode string comparisons.
    let complex_prog = concat!(
        "matriz: list[list[str]] = [[\"b\", \"a\"], [\"c\"]]\n",
        "matriz[0][1] = \"z\"\n",
        "par: tuple[float, bool, str] = (2.5, True, matriz[0][1])\n",
        "print(par[0])\n",
        "print(par[1])\n",
        "print(par[2])\n",
        "print(\"abc\" < \"abd\")\n",
        "print(str(True) + \"-\" + str(123) + \"-\" + str(4.0))\n",
    );
    let complex_out = compile_and_run_standalone("complex.pyzen", complex_prog, None);
    assert_eq!(complex_out.status.code(), Some(0));
    assert_eq!(
        String::from_utf8_lossy(&complex_out.stdout),
        "2.5\nTrue\nz\nTrue\nTrue-123-4.0\n"
    );

    // 3. `range(0, 5, 0)` (zero step) aborts cleanly with `E6001`.
    let zero_step = "for i in range(0, 5, 0):\n    print(i)\n";
    let zero_out = compile_and_run_standalone("zero_step.pyzen", zero_step, None);
    assert_eq!(zero_out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&zero_out.stderr).contains("error[E6001]"));
}
