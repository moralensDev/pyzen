//! Black-box integration tests invoking the real `pyzen` CLI binary (`CARGO_BIN_EXE_pyzen`).

use std::env;
use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};

static TEST_DIR_SEQ: AtomicU64 = AtomicU64::new(0);

fn pyzen_bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_pyzen"))
}

fn make_temp_workspace(prefix: &str) -> PathBuf {
    let seq = TEST_DIR_SEQ.fetch_add(1, Ordering::Relaxed);
    let dir = env::temp_dir().join(format!(
        "pyzen_cli_e2e_{prefix}_{}_{seq}",
        std::process::id()
    ));
    fs::create_dir_all(&dir).expect("create temp test workspace");
    dir
}

fn run_pyzen(cwd: &Path, args: &[&str]) -> Output {
    Command::new(pyzen_bin())
        .args(args)
        .current_dir(cwd)
        .output()
        .expect("spawn pyzen CLI")
}

#[test]
fn version_and_help_commands_succeed_with_spanish_docs() {
    let ws = make_temp_workspace("help");

    let ver = run_pyzen(&ws, &["--version"]);
    assert_eq!(ver.status.code(), Some(0));
    assert_eq!(
        String::from_utf8_lossy(&ver.stdout).trim(),
        format!("pyzen {}", env!("CARGO_PKG_VERSION"))
    );

    for flag in ["--help", "-h"] {
        let help = run_pyzen(&ws, &[flag]);
        assert_eq!(help.status.code(), Some(0));
        let text = String::from_utf8_lossy(&help.stdout);
        assert!(text.contains("COMANDOS:"));
        assert!(text.contains("doctor"));
    }

    for sub in ["check", "build", "run", "new", "test", "clean", "doctor"] {
        let sub_help = run_pyzen(&ws, &["help", sub]);
        assert_eq!(sub_help.status.code(), Some(0));
        assert!(String::from_utf8_lossy(&sub_help.stdout).contains("USO:"));

        let flag_help = run_pyzen(&ws, &[sub, "--help"]);
        assert_eq!(flag_help.status.code(), Some(0));
        assert_eq!(sub_help.stdout, flag_help.stdout);
    }

    let _ = fs::remove_dir_all(&ws);
}

#[test]
fn full_project_lifecycle_new_check_test_build_run_and_clean() {
    let ws = make_temp_workspace("lifecycle");

    // 1. `pyzen new demo_app`
    let created = run_pyzen(&ws, &["new", "demo_app"]);
    assert_eq!(
        created.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&created.stderr)
    );
    let proj_dir = ws.join("demo_app");
    assert!(proj_dir.join("pyzen.toml").is_file());
    assert!(proj_dir.join("src/main.pyzen").is_file());
    assert!(proj_dir.join("tests/smoke_test.pyzen").is_file());

    // Re-running `pyzen new demo_app` on non-empty folder must fail safely with E7003 (exit 1).
    let dup = run_pyzen(&ws, &["new", "demo_app"]);
    assert_eq!(dup.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&dup.stderr).contains("error[E7003]"));

    // 2. `pyzen check` inside project root (reads `pyzen.toml` automatically).
    let chk = run_pyzen(&proj_dir, &["check"]);
    assert_eq!(
        chk.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&chk.stderr)
    );

    // 3. `pyzen test` discovers, compiles, and runs `tests/smoke_test.pyzen`.
    let tst = run_pyzen(&proj_dir, &["test"]);
    assert_eq!(
        tst.status.code(),
        Some(0),
        "stdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&tst.stdout),
        String::from_utf8_lossy(&tst.stderr)
    );
    assert!(String::from_utf8_lossy(&tst.stdout).contains("1 superadas; 0 fallidas"));

    // 4. `pyzen build` emits standalone binary in `demo_app/build/demo_app`.
    let bld = run_pyzen(&proj_dir, &["build"]);
    assert_eq!(
        bld.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&bld.stderr)
    );
    let bin_name = if cfg!(windows) {
        "demo_app.exe"
    } else {
        "demo_app"
    };
    let built_exe = proj_dir.join("build").join(bin_name);
    assert!(built_exe.is_file());

    // Execute generated standalone binary directly with cleared environment!
    let direct = Command::new(&built_exe)
        .current_dir(&ws)
        .env_clear()
        .output()
        .expect("run compiled binary directly");
    assert_eq!(direct.status.code(), Some(0));
    assert_eq!(
        String::from_utf8_lossy(&direct.stdout),
        "Hola desde demo_app!\n"
    );

    // 5. `pyzen run` from project root compiles & runs directly.
    let ran = run_pyzen(&proj_dir, &["run"]);
    assert_eq!(ran.status.code(), Some(0));
    assert_eq!(
        String::from_utf8_lossy(&ran.stdout),
        "Hola desde demo_app!\n"
    );

    // 6. `pyzen clean` removes `build/` safely while keeping `src/` and `pyzen.toml`.
    let cln = run_pyzen(&proj_dir, &["clean"]);
    assert_eq!(cln.status.code(), Some(0));
    assert!(!proj_dir.join("build").exists());
    assert!(proj_dir.join("src/main.pyzen").is_file());

    let _ = fs::remove_dir_all(&ws);
}

#[test]
fn clean_refuses_to_delete_unmarked_user_build_directory() {
    let ws = make_temp_workspace("safe_clean");
    let user_build = ws.join("build");
    fs::create_dir_all(&user_build).expect("create user build dir");
    let precious = user_build.join("notas_usuario.txt");
    fs::write(&precious, "no borrar\n").expect("write user file");

    let cln = run_pyzen(&ws, &["clean"]);
    assert_eq!(cln.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&cln.stderr).contains("error[E7003]"));
    assert!(
        precious.is_file(),
        "unmarked user file must never be deleted"
    );

    let _ = fs::remove_dir_all(&ws);
}

#[test]
fn standalone_files_support_custom_output_opt_levels_emit_ir_emit_obj_and_stdin() {
    let ws = make_temp_workspace("single_files");
    let prog = ws.join("calc.pyzen");
    fs::write(
        &prog,
        concat!(
            "nombre: str = input()\n",
            "n: int = 20 + 22\n",
            "print(nombre + \":\" + str(n))\n",
        ),
    )
    .expect("write calc.pyzen");

    // 1. `--emit-ir` under `-O0` vs `-O1`
    let ir_o0 = run_pyzen(&ws, &["check", "calc.pyzen", "--emit-ir", "-O0"]);
    assert_eq!(ir_o0.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&ir_o0.stdout).contains("add.int"));

    let ir_o1 = run_pyzen(&ws, &["check", "calc.pyzen", "--emit-ir", "-O1"]);
    assert_eq!(ir_o1.status.code(), Some(0));
    let ir_o1_text = String::from_utf8_lossy(&ir_o1.stdout);
    assert!(ir_o1_text.contains("const.str \"42\"") || ir_o1_text.contains("const.int 42"));

    // 2. `--emit-obj` with `-o`
    let obj_out = run_pyzen(&ws, &["build", "calc.pyzen", "--emit-obj", "-o", "calc.o"]);
    assert_eq!(obj_out.status.code(), Some(0));
    let obj_meta = fs::metadata(ws.join("calc.o")).expect("calc.o exists");
    assert!(obj_meta.len() > 64);

    // 3. `pyzen build` with absolute source path and explicit `-o`
    let custom_exe = ws.join(if cfg!(windows) {
        "mi_calc.exe"
    } else {
        "mi_calc"
    });
    let bld = run_pyzen(
        &ws,
        &[
            "build",
            prog.to_str().expect("utf8 path"),
            "-o",
            custom_exe.to_str().expect("utf8 out"),
            "-O0",
        ],
    );
    assert_eq!(bld.status.code(), Some(0));
    assert!(custom_exe.is_file());

    // 4. `pyzen run` forwarding piped `stdin` to `input()`
    let mut child = Command::new(pyzen_bin())
        .args(["run", "calc.pyzen"])
        .current_dir(&ws)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn pyzen run");
    if let Some(mut pipe) = child.stdin.take() {
        pipe.write_all("Pyzen\n".as_bytes()).expect("write stdin");
    }
    let run_out = child.wait_with_output().expect("wait pyzen run");
    assert_eq!(run_out.status.code(), Some(0));
    assert_eq!(String::from_utf8_lossy(&run_out.stdout), "Pyzen:42\n");

    // 5. Runtime error propagates exit code `1` and formatted `E6001` diagnostic!
    let bad_rt = ws.join("boom.pyzen");
    fs::write(&bad_rt, "x: int = 10 // 0\nprint(x)\n").expect("write boom.pyzen");
    let boom_out = run_pyzen(&ws, &["run", "boom.pyzen"]);
    assert_eq!(boom_out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&boom_out.stderr).contains("error[E6001]"));

    let _ = fs::remove_dir_all(&ws);
}

#[test]
fn diagnostics_support_json_ansi_and_strict_exit_codes_0_1_2() {
    let ws = make_temp_workspace("diags");

    // Usage errors MUST return exit code `2` and `E7001`.
    for bad_args in [
        &["comando_inexistente"][..],
        &["check", "--bandera-falsa"][..],
        &["new"][..],
        &["build", "a.pyzen", "--opt-level", "99"][..],
    ] {
        let out = run_pyzen(&ws, bad_args);
        assert_eq!(
            out.status.code(),
            Some(2),
            "expected exit 2 for {bad_args:?}, got {:?}",
            out.status.code()
        );
        assert!(String::from_utf8_lossy(&out.stderr).contains("error[E7001]"));
    }

    // Missing file returns exit code `1` and `E7002`.
    let missing = run_pyzen(&ws, &["check", "no_existe.pyzen"]);
    assert_eq!(missing.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&missing.stderr).contains("error[E7002]"));

    // Type error returns exit code `1` in text, ANSI, and RFC 8259 JSON formats.
    let bad_ty = ws.join("bad_type.pyzen");
    fs::write(&bad_ty, "edad: int = \"veinte\"\n").expect("write bad_type.pyzen");

    let txt = run_pyzen(&ws, &["check", "bad_type.pyzen", "--color", "never"]);
    assert_eq!(txt.status.code(), Some(1));
    let txt_err = String::from_utf8_lossy(&txt.stderr);
    assert!(txt_err.contains("error[E0301]"));
    assert!(!txt_err.contains("\x1b["));

    let ansi = run_pyzen(&ws, &["check", "bad_type.pyzen", "--color", "always"]);
    assert_eq!(ansi.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&ansi.stderr).contains("\x1b["));

    let json = run_pyzen(&ws, &["check", "bad_type.pyzen", "--format", "json"]);
    assert_eq!(json.status.code(), Some(1));
    let json_err = String::from_utf8_lossy(&json.stderr);
    assert!(json_err.trim_start().starts_with('['));
    assert!(json_err.contains("\"code\":\"E0301\""));
    assert!(json_err.contains("\"file\":\"bad_type.pyzen\""));

    let _ = fs::remove_dir_all(&ws);
}

#[test]
fn doctor_verifies_healthy_installation_and_detects_broken_toolchain() {
    let ws = make_temp_workspace("doctor");

    // 1. Healthy host environment -> exit 0.
    let ok_doc = run_pyzen(&ws, &["doctor"]);
    assert_eq!(
        ok_doc.status.code(),
        Some(0),
        "stdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&ok_doc.stdout),
        String::from_utf8_lossy(&ok_doc.stderr)
    );
    let doc_stdout = String::from_utf8_lossy(&ok_doc.stdout);
    assert!(doc_stdout.contains("[OK] Runtime nativo"));
    assert!(doc_stdout.contains("[OK] Enlazador del sistema"));
    assert!(doc_stdout.contains("[OK] Prueba extremo a extremo"));

    // 2. Broken `PYZEN_CC` -> detected cleanly with exit 1 and `E5003`.
    let bad_cc = Command::new(pyzen_bin())
        .arg("doctor")
        .current_dir(&ws)
        .env("PYZEN_CC", "/nonexistent/pyzen_missing_cc_driver")
        .output()
        .expect("run pyzen doctor with broken PYZEN_CC");
    assert_eq!(bad_cc.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&bad_cc.stdout).contains("[FALLO] Enlazador del sistema"));
    assert!(String::from_utf8_lossy(&bad_cc.stderr).contains("error[E5003]"));

    // 3. Broken `PYZEN_RUNTIME_LIB` -> detected cleanly with exit 1 and `E5003`.
    let bad_rt = Command::new(pyzen_bin())
        .arg("doctor")
        .current_dir(&ws)
        .env("PYZEN_RUNTIME_LIB", "/nonexistent/libpyzen_runtime.a")
        .output()
        .expect("run pyzen doctor with broken PYZEN_RUNTIME_LIB");
    assert_eq!(bad_rt.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&bad_rt.stdout).contains("[FALLO] Runtime nativo"));
    assert!(String::from_utf8_lossy(&bad_rt.stderr).contains("error[E5003]"));

    let _ = fs::remove_dir_all(&ws);
}
