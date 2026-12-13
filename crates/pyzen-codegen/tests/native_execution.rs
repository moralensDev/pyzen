//! End-to-end Phase 7 verification: compiles Pyzen programs to real native `.o`
//! object files via Cranelift, links them with the system C toolchain (`cc`),
//! and executes the generated machine code to verify exact Python/Pyzen semantics.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};

use object::Object;
use pyzen_codegen::write_source_object_file;
use pyzen_diagnostics::render;
use pyzen_source::SourceFile;

static TEST_COUNTER: AtomicU64 = AtomicU64::new(0);

const MINIMAL_C_HARNESS: &str = r#"
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>

extern void pyzen_module_init(void);

void pyzen_rt_print_int(int64_t v) {
    printf("%lld\n", (long long)v);
}

void pyzen_rt_print_float(double v) {
    printf("%.6g\n", v);
}

void pyzen_rt_print_bool(uint8_t v) {
    printf("%s\n", v ? "True" : "False");
}

void pyzen_rt_trap_div_zero(uint32_t line, uint32_t col) {
    fprintf(stderr, "TRAP[E6001]:%u:%u\n", line, col);
    exit(1);
}

void pyzen_rt_trap_overflow(uint32_t line, uint32_t col) {
    fprintf(stderr, "TRAP[E6002]:%u:%u\n", line, col);
    exit(1);
}

int main(void) {
    pyzen_module_init();
    return 0;
}
"#;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("workspace root")
        .to_path_buf()
}

fn compile_and_run_native(name: &str, pyzen_code: &str) -> Output {
    let id = TEST_COUNTER.fetch_add(1, Ordering::Relaxed);
    let tmp_dir = repo_root()
        .join("target")
        .join("codegen-test-tmp")
        .join(format!("{}_{}_{}", std::process::id(), id, name));
    fs::create_dir_all(&tmp_dir).expect("create test workdir");

    let obj_path = tmp_dir.join("module.o");
    let c_path = tmp_dir.join("harness.c");
    let bin_path = tmp_dir.join("program_bin");

    let source = SourceFile::new(format!("{name}.pyzen"), pyzen_code);
    write_source_object_file(&source, &obj_path).unwrap_or_else(|diags| {
        let msg = diags
            .iter()
            .map(|d| render(d, &source))
            .collect::<Vec<_>>()
            .join("\n");
        panic!("Cranelift object compilation failed for `{name}`:\n{msg}");
    });

    // Verify the generated `.o` file is a valid native relocatable object file.
    let raw_obj = fs::read(&obj_path).expect("read generated .o");
    let parsed_obj = object::File::parse(&*raw_obj).expect("parse generated .o");
    assert_eq!(parsed_obj.kind(), object::ObjectKind::Relocatable);

    fs::write(&c_path, MINIMAL_C_HARNESS).expect("write C harness");

    let link_status = Command::new("cc")
        .arg(&obj_path)
        .arg(&c_path)
        .arg("-lm")
        .arg("-o")
        .arg(&bin_path)
        .status()
        .expect("invoke system `cc` linker");
    assert!(link_status.success(), "linking `.o` with `cc` failed");

    let output = Command::new(&bin_path)
        .output()
        .expect("execute compiled native binary");

    let _ = fs::remove_dir_all(&tmp_dir);
    output
}

#[test]
fn compiles_all_primitive_repository_examples_to_valid_objects_and_runs_them() {
    let valid_dir = repo_root().join("examples").join("valid");
    let expected_outputs = [
        ("factorial.pyzen", "120\n"),
        ("functions.pyzen", "4\n"),
        ("inference.pyzen", "2\n"),
        ("integer_literals.pyzen", "255\n493\n10\n1000000\n"),
        ("unary.pyzen", "-5\n5\n"),
        (
            "comparisons.pyzen",
            "False\nTrue\nTrue\nTrue\nFalse\nFalse\n",
        ),
        ("arithmetic.pyzen", "13\n7\n30\n3.33333\n3\n1\n"),
        ("float_literals.pyzen", "1.5\n0.5\n1000\n0.0015\n"),
    ];

    for (filename, expected_stdout) in expected_outputs {
        let code = fs::read_to_string(valid_dir.join(filename)).expect("read valid example");
        let out = compile_and_run_native(filename.trim_end_matches(".pyzen"), &code);
        assert!(
            out.status.success(),
            "`{filename}` exited with {:?}: stderr={}",
            out.status.code(),
            String::from_utf8_lossy(&out.stderr)
        );
        assert_eq!(
            String::from_utf8_lossy(&out.stdout),
            expected_stdout,
            "unexpected native stdout for `{filename}`"
        );
    }
}

#[test]
fn executes_python_floor_division_modulo_loops_short_circuit_and_conversions() {
    let code = concat!(
        "print(-7 // 2)\n",
        "print(-7 % 2)\n",
        "print(7 // -2)\n",
        "print(7 % -2)\n",
        "print(-7 // -2)\n",
        "print(-7 % -2)\n",
        // Short-circuit `and` / `or` must NOT evaluate `1 // 0`!
        "print(False and (1 // 0 == 0))\n",
        "print(True or (1 // 0 == 0))\n",
        // `while` loop with `continue` and `break` + `None` comparison
        "acc: int = 0\n",
        "i: int = 0\n",
        "while i < 10:\n",
        "    i = i + 1\n",
        "    if i % 2 == 0:\n",
        "        continue\n",
        "    if i > 7:\n",
        "        break\n",
        "    acc = acc + i\n",
        "print(acc)\n",
        // Float floor-div, mod, and int/float conversions
        "print(int(-3.9))\n",
        "print(float(25) / 2.0)\n",
        "n: None = None\n",
        "print(n == None)\n",
    );

    let out = compile_and_run_native("semantics", code);
    assert!(out.status.success());
    assert_eq!(
        String::from_utf8_lossy(&out.stdout),
        concat!(
            "-4\n", "1\n", "-4\n", "-1\n", "3\n", "-1\n", "False\n", "True\n",
            "16\n", // 1 + 3 + 5 + 7
            "-3\n", "12.5\n", "True\n",
        )
    );
}

#[test]
fn triggers_exact_runtime_traps_on_overflow_and_division_by_zero_examples() {
    let runtime_dir = repo_root().join("examples").join("runtime");
    let cases = [
        ("division_by_zero.pyzen", "TRAP[E6001]:4:7"),
        ("modulo_by_zero.pyzen", "TRAP[E6001]:4:7"),
        ("float_division_by_zero.pyzen", "TRAP[E6001]:4:7"),
        ("integer_overflow.pyzen", "TRAP[E6002]:3:5"),
        ("int_float_overflow.pyzen", "TRAP[E6002]:3:15"),
    ];

    for (filename, expected_trap) in cases {
        let code = fs::read_to_string(runtime_dir.join(filename)).expect("read runtime example");
        let out = compile_and_run_native(filename.trim_end_matches(".pyzen"), &code);
        assert_eq!(
            out.status.code(),
            Some(1),
            "`{filename}` should exit with status 1"
        );
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(
            stderr.contains(expected_trap),
            "expected `{expected_trap}` for `{filename}`, got stderr: `{stderr}`"
        );
    }

    // Also verify `i64::MIN // -1` and `-i64::MIN` trap cleanly with E6002 instead of SIGFPE!
    for min_overflow in [
        "m: int = -9223372036854775807 - 1\nprint(-m)\n",
        "m: int = -9223372036854775807 - 1\nprint(m // -1)\n",
        "a: int = 4000000000000\nprint(a * a)\n",
    ] {
        let out = compile_and_run_native("min_overflow", min_overflow);
        assert_eq!(out.status.code(), Some(1));
        assert!(String::from_utf8_lossy(&out.stderr).contains("TRAP[E6002]"));
    }
}
