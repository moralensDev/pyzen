//! Phase 9 differential verification harness (`OptLevel::None` / `-O0` vs `OptLevel::Speed` / `-O1`).
//!
//! Verifies that conservative IR optimizations and Cranelift speed optimizations
//! preserve 100% of Pyzen's compile-time diagnostics, standard output, side effects,
//! IEEE-754 floating-point semantics, and runtime trap locations (`E6001`–`E6005`).

use std::env;
use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};

use pyzen_codegen::{
    LinkOptions, OptLevel, compile_source_to_executable_with_opt, compile_source_to_object_with_opt,
};
use pyzen_diagnostics::render;
use pyzen_source::SourceFile;

static DIFF_COUNTER: AtomicU64 = AtomicU64::new(0);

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

fn compile_and_run_at(
    filename: &str,
    pyzen_code: &str,
    opt_level: OptLevel,
    stdin_input: Option<&str>,
) -> Output {
    let seq = DIFF_COUNTER.fetch_add(1, Ordering::Relaxed);
    let tag = match opt_level {
        OptLevel::None => "O0",
        OptLevel::Speed => "O1",
    };
    let run_dir = env::temp_dir().join(format!(
        "pyzen_diff_{tag}_{}_{seq}_{}",
        std::process::id(),
        filename.trim_end_matches(".pyzen")
    ));
    fs::create_dir_all(&run_dir).expect("create isolated /tmp directory");

    let exe_name = if cfg!(windows) { "app.exe" } else { "app" };
    let exe_path = run_dir.join(exe_name);

    let source = SourceFile::new(filename, pyzen_code);
    compile_source_to_executable_with_opt(&source, &exe_path, opt_level, &LinkOptions::default())
        .unwrap_or_else(|diags| {
            let rendered = diags
                .iter()
                .map(|d| render(d, &source))
                .collect::<Vec<_>>()
                .join("\n");
            panic!("failed to compile & link `{filename}` at {opt_level:?}:\n{rendered}");
        });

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

fn assert_o0_and_o1_identical(
    filename: &str,
    code: &str,
    stdin_input: Option<&str>,
    expected_exit: i32,
) -> Output {
    let out_o0 = compile_and_run_at(filename, code, OptLevel::None, stdin_input);
    let out_o1 = compile_and_run_at(filename, code, OptLevel::Speed, stdin_input);

    assert_eq!(
        out_o0.status.code(),
        Some(expected_exit),
        "`{filename}` O0 unexpected exit code {:?}\nstderr:\n{}",
        out_o0.status.code(),
        String::from_utf8_lossy(&out_o0.stderr)
    );
    assert_eq!(
        out_o1.status.code(),
        Some(expected_exit),
        "`{filename}` O1 unexpected exit code {:?}\nstderr:\n{}",
        out_o1.status.code(),
        String::from_utf8_lossy(&out_o1.stderr)
    );
    assert_eq!(
        out_o0.stdout,
        out_o1.stdout,
        "`{filename}` stdout diverged between O0 and O1!\nO0:\n{}\nO1:\n{}",
        String::from_utf8_lossy(&out_o0.stdout),
        String::from_utf8_lossy(&out_o1.stdout)
    );
    assert_eq!(
        out_o0.stderr,
        out_o1.stderr,
        "`{filename}` stderr diverged between O0 and O1!\nO0:\n{}\nO1:\n{}",
        String::from_utf8_lossy(&out_o0.stderr),
        String::from_utf8_lossy(&out_o1.stderr)
    );

    out_o1
}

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
fn differential_o0_vs_o1_on_all_28_valid_examples() {
    let valid_dir = repo_root().join("examples").join("valid");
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

        assert_o0_and_o1_identical(filename, &code, stdin_payload, 0);
        count += 1;
    }

    assert_eq!(count, 28);
}

#[test]
fn differential_o0_vs_o1_on_all_7_runtime_error_examples() {
    let runtime_dir = repo_root().join("examples").join("runtime");
    let mut count = 0usize;

    for entry in fs::read_dir(&runtime_dir).expect("read examples/runtime") {
        let path = entry.expect("dir entry").path();
        if path.extension().and_then(|s| s.to_str()) != Some("pyzen") {
            continue;
        }
        let filename = path
            .file_name()
            .and_then(|s| s.to_str())
            .expect("utf-8 filename");
        let code = fs::read_to_string(&path).expect("read runtime example");

        let out = assert_o0_and_o1_identical(filename, &code, None, 1);
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(stderr.contains(&format!("--> {filename}:")));
        count += 1;
    }

    assert_eq!(count, 7);
}

#[test]
fn differential_o0_vs_o1_preserves_side_effects_unused_traps_and_float_semantics() {
    // 1. Rich algebraic, constant-folding, CSE, list-mutation, side-effect, and NaN/floor-div program.
    let stress_ok = concat!(
        "FACTOR: int = 6 * 7\n",
        "PREFIJO: str = \"Py\" + \"zen\"\n",
        "def mutar_y_log(xs: list[int], delta: int) -> int:\n",
        "    print(\"efecto:\" + str(delta))\n",
        "    xs[1] = xs[1] + (delta + 0) * 1\n",
        "    return 999\n",
        "\n",
        "def calcular(a: int, b: int, nan_val: float) -> int:\n",
        "    t1: int = (a + b) + (b + a)\n",
        "    t2: int = (a - a) + (b * 0) + (a % 1)\n",
        "    if (a == a) and not (not True):\n",
        "        if nan_val == nan_val:\n",
        "            return -1000\n",
        "        return t1 + t2 + (-7 // 2) + (-7 % 2)\n",
        "    else:\n",
        "        return -2000\n",
        "\n",
        "datos: list[int] = [10, 20, 30]\n",
        "ignorado: int = mutar_y_log(datos, 5)\n",
        "inf_pos: float = 1e308 * 10.0\n",
        "nan_v: float = inf_pos - inf_pos\n",
        "print(PREFIJO + \"-\" + str(FACTOR))\n",
        "print(datos[1])\n",
        "print(calcular(3, 4, nan_v))\n",
        "print(-7.5 // 2.0)\n",
        "print(-7.5 % 2.0)\n",
    );
    let ok_out = assert_o0_and_o1_identical("stress_ok.pyzen", stress_ok, None, 0);
    assert_eq!(
        String::from_utf8_lossy(&ok_out.stdout),
        "efecto:5\nPyzen-42\n25\n11\n-4.0\n0.5\n"
    );

    // 2. Unused trapping operations (even multiplied by 0 or stored to dead locals) MUST still trap identically!
    let trap_cases = [
        (
            "dead_div_zero.pyzen",
            "def f(x: int) -> int:\n    muerto: int = (10 // x) * 0\n    return 1\nprint(f(0))\n",
            "error[E6001]",
        ),
        (
            "dead_const_div_zero.pyzen",
            "muerto: int = 1 // 0\nprint(42)\n",
            "error[E6001]",
        ),
        (
            "dead_overflow.pyzen",
            "muerto: int = 9223372036854775807 + 1\nprint(42)\n",
            "error[E6002]",
        ),
        (
            "dead_neg_min.pyzen",
            "min_i64: int = -9223372036854775807 - 1\nmuerto: int = -min_i64\nprint(42)\n",
            "error[E6002]",
        ),
        (
            "dead_oob_read.pyzen",
            "xs: list[int] = [1, 2]\nmuerto: int = xs[9]\nprint(42)\n",
            "error[E6003]",
        ),
        (
            "dead_zero_range.pyzen",
            "for i in range(0, 10, 0):\n    pass\nprint(42)\n",
            "error[E6001]",
        ),
    ];

    for (name, program, expected_code) in trap_cases {
        let out = assert_o0_and_o1_identical(name, program, None, 1);
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(
            stderr.contains(expected_code),
            "expected `{expected_code}` in `{name}`, got:\n{stderr}"
        );
    }
}

#[test]
fn all_64_invalid_compile_error_cases_fail_identically_under_o0_and_o1() {
    let invalid_dir = repo_root().join("examples").join("invalid");
    let manifest_text =
        fs::read_to_string(invalid_dir.join("cases.toml")).expect("read invalid/cases.toml");
    let cases = parse_cases_manifest(&manifest_text);
    assert!(cases.len() >= 64);

    for case in &cases {
        let path = invalid_dir.join(&case.path);
        let text = fs::read_to_string(&path).expect("read invalid case");
        let source = SourceFile::new(&case.path, text);

        let errs_o0 = compile_source_to_object_with_opt(&source, OptLevel::None)
            .expect_err("invalid case must fail under OptLevel::None");
        let errs_o1 = compile_source_to_object_with_opt(&source, OptLevel::Speed)
            .expect_err("invalid case must fail under OptLevel::Speed");

        let codes_o0: Vec<&str> = errs_o0.iter().map(|d| d.code().as_str()).collect();
        let codes_o1: Vec<&str> = errs_o1.iter().map(|d| d.code().as_str()).collect();
        assert_eq!(
            codes_o0, codes_o1,
            "diagnostic codes differed between O0 and O1 for `{}`",
            case.path
        );
        for expected in &case.codes {
            assert!(
                codes_o1.contains(&expected.as_str()),
                "missing expected diagnostic `{expected}` in `{}` (got {codes_o1:?})",
                case.path
            );
        }
    }
}
