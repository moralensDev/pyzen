//! Command-line interface and developer workflow driver for the Pyzen compiler (Phase 10).
//!
//! Implements the `pyzen` terminal tool (`--version`, `--help`, `check`, `build`, `run`,
//! `new`, `test`, `clean`, and `doctor`) with structured diagnostics (`text`, ANSI, and
//! RFC 8259 `json`) and deterministic exit codes (`0` success, `1` compile/runtime error,
//! `2` CLI usage error).

#![forbid(unsafe_code)]

pub mod args;
pub mod project;

use std::env;
use std::fs;
use std::io::{self, IsTerminal, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::sync::atomic::{AtomicU64, Ordering};

use pyzen_codegen::{
    LinkOptions, OptLevel, compile_ir_to_object_with_opt, compile_modules_to_executable_with_opt,
    compile_source_to_executable_with_opt, resolve_runtime_archive,
};
use pyzen_diagnostics::{Diagnostic, codes, render, render_ansi, render_json, render_json_array};
use pyzen_ir::{format_module, lower_and_optimize_checked_modules};
use pyzen_sema::{ModuleDiagnostic, check_module_graph};
use pyzen_source::SourceFile;

use crate::args::{CliAction, ColorChoice, CommonOpts, OutputFormat, parse_args, render_help};
use crate::project::{
    BUILD_CACHE_FILENAME, BUILD_MARKER_FILENAME, MANIFEST_FILENAME,
    compute_incremental_fingerprint, create_module_resolver, discover_tests,
    ensure_marked_build_dir, resolve_target, scaffold_new_project,
};

/// Exit code `0`: command completed successfully.
pub const EXIT_OK: u8 = 0;
/// Exit code `1`: compilation, verification, I/O, doctor, or runtime failure.
pub const EXIT_ERROR: u8 = 1;
/// Exit code `2`: invalid CLI invocation (`E7001`).
pub const EXIT_USAGE: u8 = 2;

static RUN_SEQ: AtomicU64 = AtomicU64::new(0);

/// Entry point invoked by `src/main.rs`.
#[must_use]
pub fn main_entry() -> ExitCode {
    let raw_args: Vec<String> = env::args().skip(1).collect();
    let cwd = env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let stderr_is_tty = io::stderr().is_terminal();

    let mut stdout = io::stdout();
    let mut stderr = io::stderr();
    let code = execute_with_io(&raw_args, &cwd, stderr_is_tty, &mut stdout, &mut stderr);
    ExitCode::from(code)
}

/// Executes a `pyzen` CLI invocation using explicit working directory and output streams.
pub fn execute_with_io(
    raw_args: &[String],
    cwd: &Path,
    stderr_is_tty: bool,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> u8 {
    let action = match parse_args(raw_args) {
        Ok(act) => act,
        Err(diag) => {
            emit_cli_diagnostics(&[diag], None, &CommonOpts::default(), stderr_is_tty, stderr);
            return EXIT_USAGE;
        }
    };

    match action {
        CliAction::Version => {
            let _ = writeln!(stdout, "pyzen {}", env!("CARGO_PKG_VERSION"));
            EXIT_OK
        }
        CliAction::Help(topic) => {
            let _ = write!(stdout, "{}", render_help(topic));
            EXIT_OK
        }
        CliAction::Check {
            target,
            emit_ir,
            common,
        } => cmd_check(
            cwd,
            target.as_deref(),
            emit_ir,
            &common,
            stderr_is_tty,
            stdout,
            stderr,
        ),
        CliAction::Build {
            target,
            output,
            emit_ir,
            emit_obj,
            common,
        } => cmd_build(
            cwd,
            target.as_deref(),
            output.as_deref(),
            emit_ir,
            emit_obj,
            &common,
            stderr_is_tty,
            stdout,
            stderr,
        ),
        CliAction::Run {
            target,
            program_args,
            common,
        } => cmd_run(
            cwd,
            target.as_deref(),
            &program_args,
            &common,
            stderr_is_tty,
            stderr,
        ),
        CliAction::New { path, common } => {
            cmd_new(cwd, &path, &common, stderr_is_tty, stdout, stderr)
        }
        CliAction::Test { target, common } => cmd_test(
            cwd,
            target.as_deref(),
            &common,
            stderr_is_tty,
            stdout,
            stderr,
        ),
        CliAction::Clean { target, common } => cmd_clean(
            cwd,
            target.as_deref(),
            &common,
            stderr_is_tty,
            stdout,
            stderr,
        ),
        CliAction::Doctor { common } => cmd_doctor(&common, stderr_is_tty, stdout, stderr),
    }
}

fn cmd_check(
    cwd: &Path,
    target: Option<&Path>,
    emit_ir: bool,
    common: &CommonOpts,
    stderr_is_tty: bool,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> u8 {
    let resolved = match resolve_target(cwd, target) {
        Ok(res) => res,
        Err(diag) => {
            let code = exit_code_for_diag(&diag);
            emit_cli_diagnostics(&[diag], None, common, stderr_is_tty, stderr);
            return code;
        }
    };

    let source = match load_source_file(&resolved.source_path, &resolved.display_name) {
        Ok(src) => src,
        Err(diag) => {
            emit_cli_diagnostics(&[diag], None, common, stderr_is_tty, stderr);
            return EXIT_ERROR;
        }
    };

    let mut resolver = create_module_resolver(&resolved, cwd);
    let graph = check_module_graph(
        source.clone(),
        Some(&resolved.entry_module_name),
        &mut resolver,
    );
    if graph.has_errors() {
        emit_module_diagnostics(&graph.diagnostics, common, stderr_is_tty, stderr);
        return EXIT_ERROR;
    }

    let opt_level = common.opt_level.unwrap_or(resolved.default_opt);
    let (ir_module, bundle_src) =
        match lower_and_optimize_checked_modules(&graph.modules, opt_level) {
            Ok(pair) => pair,
            Err(ir_diags) => {
                let mut all = graph.diagnostics;
                for d in ir_diags {
                    all.push(ModuleDiagnostic {
                        source: source.clone(),
                        diagnostic: d,
                    });
                }
                emit_module_diagnostics(&all, common, stderr_is_tty, stderr);
                return EXIT_ERROR;
            }
        };
    let _ = bundle_src;

    if !graph.diagnostics.is_empty() || common.format == OutputFormat::Json {
        emit_module_diagnostics(&graph.diagnostics, common, stderr_is_tty, stderr);
    }

    if emit_ir {
        let _ = write!(stdout, "{}", format_module(&ir_module));
    }

    EXIT_OK
}

#[allow(clippy::too_many_arguments)]
fn cmd_build(
    cwd: &Path,
    target: Option<&Path>,
    output: Option<&Path>,
    emit_ir: bool,
    emit_obj: bool,
    common: &CommonOpts,
    stderr_is_tty: bool,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> u8 {
    let resolved = match resolve_target(cwd, target) {
        Ok(res) => res,
        Err(diag) => {
            let code = exit_code_for_diag(&diag);
            emit_cli_diagnostics(&[diag], None, common, stderr_is_tty, stderr);
            return code;
        }
    };

    let source = match load_source_file(&resolved.source_path, &resolved.display_name) {
        Ok(src) => src,
        Err(diag) => {
            emit_cli_diagnostics(&[diag], None, common, stderr_is_tty, stderr);
            return EXIT_ERROR;
        }
    };

    let mut resolver = create_module_resolver(&resolved, cwd);
    let graph = check_module_graph(
        source.clone(),
        Some(&resolved.entry_module_name),
        &mut resolver,
    );
    if graph.has_errors() {
        emit_module_diagnostics(&graph.diagnostics, common, stderr_is_tty, stderr);
        return EXIT_ERROR;
    }

    let opt_level = common.opt_level.unwrap_or(resolved.default_opt);
    let out_path = match determine_build_output_path(cwd, &resolved, output, emit_obj) {
        Ok(p) => p,
        Err(diag) => {
            emit_cli_diagnostics(&[diag], Some(&source), common, stderr_is_tty, stderr);
            return EXIT_ERROR;
        }
    };

    let cache_dir = resolved.build_root.join("build");
    let cache_path = cache_dir.join(BUILD_CACHE_FILENAME);
    let loaded_files = resolver.loaded_files();
    let fingerprint =
        compute_incremental_fingerprint(&resolved, &loaded_files, opt_level, emit_obj, &out_path);

    if !emit_ir
        && out_path.is_file()
        && fs::read_to_string(&cache_path)
            .ok()
            .is_some_and(|saved| saved.trim() == fingerprint)
    {
        if !graph.diagnostics.is_empty() || common.format == OutputFormat::Json {
            emit_module_diagnostics(&graph.diagnostics, common, stderr_is_tty, stderr);
        }
        let shown = out_path.strip_prefix(cwd).unwrap_or(&out_path);
        let _ = writeln!(stdout, "Compilado (sin cambios): {}", shown.display());
        return EXIT_OK;
    }

    let (ir_module, bundle_src) =
        match lower_and_optimize_checked_modules(&graph.modules, opt_level) {
            Ok(pair) => pair,
            Err(diags) => {
                let mut all = graph.diagnostics;
                for d in diags {
                    all.push(ModuleDiagnostic {
                        source: source.clone(),
                        diagnostic: d,
                    });
                }
                emit_module_diagnostics(&all, common, stderr_is_tty, stderr);
                return EXIT_ERROR;
            }
        };

    if emit_obj {
        let obj_bytes = match compile_ir_to_object_with_opt(
            &ir_module,
            Some(&bundle_src),
            bundle_src.name(),
            opt_level,
        ) {
            Ok(b) => b,
            Err(diags) => {
                let mut all = graph.diagnostics;
                for d in diags {
                    all.push(ModuleDiagnostic {
                        source: bundle_src.clone(),
                        diagnostic: d,
                    });
                }
                emit_module_diagnostics(&all, common, stderr_is_tty, stderr);
                return EXIT_ERROR;
            }
        };
        if let Some(parent) = out_path.parent()
            && !parent.as_os_str().is_empty()
            && let Err(err) = fs::create_dir_all(parent)
        {
            let diag = Diagnostic::error(
                codes::E7003_FILE_IO_ERROR,
                format!("no se pudo crear `{}`: {err}", parent.display()),
            );
            emit_cli_diagnostics(&[diag], Some(&source), common, stderr_is_tty, stderr);
            return EXIT_ERROR;
        }
        if let Err(err) = fs::write(&out_path, obj_bytes) {
            let diag = Diagnostic::error(
                codes::E7003_FILE_IO_ERROR,
                format!(
                    "no se pudo escribir el archivo objeto `{}`: {err}",
                    out_path.display()
                ),
            );
            emit_cli_diagnostics(&[diag], Some(&source), common, stderr_is_tty, stderr);
            return EXIT_ERROR;
        }
    } else if let Err(diags) = compile_modules_to_executable_with_opt(
        &graph.modules,
        &out_path,
        opt_level,
        &LinkOptions::default(),
    ) {
        let mut all = graph.diagnostics;
        for d in diags {
            all.push(ModuleDiagnostic {
                source: bundle_src.clone(),
                diagnostic: d,
            });
        }
        emit_module_diagnostics(&all, common, stderr_is_tty, stderr);
        return EXIT_ERROR;
    }

    if cache_dir.is_dir() {
        let _ = fs::write(&cache_path, format!("{fingerprint}\n"));
    }

    if !graph.diagnostics.is_empty() || common.format == OutputFormat::Json {
        emit_module_diagnostics(&graph.diagnostics, common, stderr_is_tty, stderr);
    }

    if emit_ir {
        let _ = write!(stdout, "{}", format_module(&ir_module));
    } else {
        let shown = out_path.strip_prefix(cwd).unwrap_or(&out_path);
        let _ = writeln!(stdout, "Compilado: {}", shown.display());
    }

    EXIT_OK
}

fn determine_build_output_path(
    cwd: &Path,
    resolved: &project::ResolvedTarget,
    explicit_output: Option<&Path>,
    emit_obj: bool,
) -> Result<PathBuf, Diagnostic> {
    if let Some(out) = explicit_output {
        return Ok(if out.is_absolute() {
            out.to_path_buf()
        } else {
            cwd.join(out)
        });
    }

    let build_dir = resolved.build_root.join("build");
    ensure_marked_build_dir(&build_dir)?;

    if emit_obj {
        let stem = resolved
            .binary_name
            .strip_suffix(".exe")
            .unwrap_or(&resolved.binary_name);
        Ok(build_dir.join(format!("{stem}.o")))
    } else {
        Ok(build_dir.join(&resolved.binary_name))
    }
}

fn cmd_run(
    cwd: &Path,
    target: Option<&Path>,
    program_args: &[String],
    common: &CommonOpts,
    stderr_is_tty: bool,
    stderr: &mut dyn Write,
) -> u8 {
    let resolved = match resolve_target(cwd, target) {
        Ok(res) => res,
        Err(diag) => {
            let code = exit_code_for_diag(&diag);
            emit_cli_diagnostics(&[diag], None, common, stderr_is_tty, stderr);
            return code;
        }
    };

    let source = match load_source_file(&resolved.source_path, &resolved.display_name) {
        Ok(src) => src,
        Err(diag) => {
            emit_cli_diagnostics(&[diag], None, common, stderr_is_tty, stderr);
            return EXIT_ERROR;
        }
    };

    let mut resolver = create_module_resolver(&resolved, cwd);
    let graph = check_module_graph(
        source.clone(),
        Some(&resolved.entry_module_name),
        &mut resolver,
    );
    if graph.has_errors() {
        emit_module_diagnostics(&graph.diagnostics, common, stderr_is_tty, stderr);
        return EXIT_ERROR;
    }
    if !graph.diagnostics.is_empty() {
        emit_module_diagnostics(&graph.diagnostics, common, stderr_is_tty, stderr);
    }

    let opt_level = common.opt_level.unwrap_or(resolved.default_opt);
    let seq = RUN_SEQ.fetch_add(1, Ordering::Relaxed);
    let temp_dir = env::temp_dir().join(format!("pyzen_cli_run_{}_{seq}", std::process::id()));
    if let Err(err) = fs::create_dir_all(&temp_dir) {
        let diag = Diagnostic::error(
            codes::E7003_FILE_IO_ERROR,
            format!(
                "no se pudo preparar el directorio temporal `{}`: {err}",
                temp_dir.display()
            ),
        );
        emit_cli_diagnostics(&[diag], Some(&source), common, stderr_is_tty, stderr);
        return EXIT_ERROR;
    }

    let exe_path = temp_dir.join(&resolved.binary_name);
    if let Err(diags) = compile_modules_to_executable_with_opt(
        &graph.modules,
        &exe_path,
        opt_level,
        &LinkOptions::default(),
    ) {
        let _ = fs::remove_dir_all(&temp_dir);
        emit_cli_diagnostics(&diags, Some(&source), common, stderr_is_tty, stderr);
        return EXIT_ERROR;
    }

    let status_res = Command::new(&exe_path)
        .args(program_args)
        .current_dir(cwd)
        .status();
    let _ = fs::remove_dir_all(&temp_dir);

    match status_res {
        Ok(status) => status
            .code()
            .and_then(|c| u8::try_from(c.clamp(0, 255)).ok())
            .unwrap_or(EXIT_ERROR),
        Err(err) => {
            let diag = Diagnostic::error(
                codes::E7003_FILE_IO_ERROR,
                format!("no se pudo ejecutar el binario compilado: {err}"),
            );
            emit_cli_diagnostics(&[diag], Some(&source), common, stderr_is_tty, stderr);
            EXIT_ERROR
        }
    }
}

fn cmd_new(
    cwd: &Path,
    raw_path: &Path,
    common: &CommonOpts,
    stderr_is_tty: bool,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> u8 {
    let target_dir = if raw_path.is_absolute() {
        raw_path.to_path_buf()
    } else {
        cwd.join(raw_path)
    };

    match scaffold_new_project(&target_dir) {
        Ok(project_name) => {
            let shown = target_dir.strip_prefix(cwd).unwrap_or(&target_dir);
            let _ = writeln!(
                stdout,
                "Proyecto Pyzen `{project_name}` creado en `{}`",
                shown.display()
            );
            EXIT_OK
        }
        Err(diag) => {
            let code = exit_code_for_diag(&diag);
            emit_cli_diagnostics(&[diag], None, common, stderr_is_tty, stderr);
            code
        }
    }
}

fn cmd_test(
    cwd: &Path,
    target: Option<&Path>,
    common: &CommonOpts,
    stderr_is_tty: bool,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> u8 {
    let (build_root, test_files) = match discover_tests(cwd, target) {
        Ok(res) => res,
        Err(diag) => {
            let code = exit_code_for_diag(&diag);
            emit_cli_diagnostics(&[diag], None, common, stderr_is_tty, stderr);
            return code;
        }
    };

    if test_files.is_empty() {
        let _ = writeln!(stdout, "0 pruebas encontradas.");
        return EXIT_OK;
    }

    let opt_level = common.opt_level.unwrap_or(OptLevel::Speed);
    let seq = RUN_SEQ.fetch_add(1, Ordering::Relaxed);
    let temp_dir = env::temp_dir().join(format!("pyzen_cli_test_{}_{seq}", std::process::id()));
    if let Err(err) = fs::create_dir_all(&temp_dir) {
        let diag = Diagnostic::error(
            codes::E7003_FILE_IO_ERROR,
            format!("no se pudo crear `{}`: {err}", temp_dir.display()),
        );
        emit_cli_diagnostics(&[diag], None, common, stderr_is_tty, stderr);
        return EXIT_ERROR;
    }

    let project_ctx = if build_root.join(MANIFEST_FILENAME).is_file() {
        match resolve_target(&build_root, None) {
            Ok(res) => Some(res),
            Err(diag) => {
                emit_cli_diagnostics(&[diag], None, common, stderr_is_tty, stderr);
                return EXIT_ERROR;
            }
        }
    } else {
        None
    };

    let mut passed = 0usize;
    let mut failed = 0usize;

    for (idx, test_path) in test_files.iter().enumerate() {
        let label = test_path
            .strip_prefix(&build_root)
            .or_else(|_| test_path.strip_prefix(cwd))
            .unwrap_or(test_path)
            .to_string_lossy()
            .into_owned();

        let source = match load_source_file(test_path, &label) {
            Ok(src) => src,
            Err(diag) => {
                let _ = writeln!(stdout, "prueba {label} ... FALLO (lectura)");
                emit_cli_diagnostics(&[diag], None, common, stderr_is_tty, stderr);
                failed += 1;
                continue;
            }
        };

        let mut resolver = if let Some(ref proj) = project_ctx {
            create_module_resolver(proj, &build_root)
        } else {
            let fallback_root = test_path.parent().unwrap_or(&build_root).to_path_buf();
            pyzen_sema::FileSystemResolver::new(fallback_root, build_root.clone())
        };
        let test_stem = test_path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("test");
        let graph = check_module_graph(source.clone(), Some(test_stem), &mut resolver);
        if graph.has_errors() {
            let _ = writeln!(stdout, "prueba {label} ... FALLO (compilación)");
            emit_module_diagnostics(&graph.diagnostics, common, stderr_is_tty, stderr);
            failed += 1;
            continue;
        }

        let exe_path = temp_dir.join(project::exe_filename(&format!("test_bin_{idx}")));
        if let Err(diags) = compile_modules_to_executable_with_opt(
            &graph.modules,
            &exe_path,
            opt_level,
            &LinkOptions::default(),
        ) {
            let _ = writeln!(stdout, "prueba {label} ... FALLO (compilación)");
            emit_cli_diagnostics(&diags, Some(&source), common, stderr_is_tty, stderr);
            failed += 1;
            continue;
        }

        match Command::new(&exe_path).current_dir(&build_root).output() {
            Ok(out) if out.status.success() => {
                let _ = writeln!(stdout, "prueba {label} ... ok");
                passed += 1;
            }
            Ok(out) => {
                let _ = writeln!(stdout, "prueba {label} ... FALLO (ejecución)");
                if !out.stderr.is_empty() {
                    let _ = stderr.write_all(&out.stderr);
                }
                failed += 1;
            }
            Err(err) => {
                let _ = writeln!(stdout, "prueba {label} ... FALLO ({err})");
                failed += 1;
            }
        }
    }

    let _ = fs::remove_dir_all(&temp_dir);
    let _ = writeln!(
        stdout,
        "\nResultado de pruebas: {}. {passed} superadas; {failed} fallidas.",
        if failed == 0 { "ok" } else { "FALLO" }
    );

    if failed == 0 { EXIT_OK } else { EXIT_ERROR }
}

fn cmd_clean(
    cwd: &Path,
    target: Option<&Path>,
    common: &CommonOpts,
    stderr_is_tty: bool,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> u8 {
    let root = match target {
        None => cwd.to_path_buf(),
        Some(rel) => {
            if rel.is_absolute() {
                rel.to_path_buf()
            } else {
                cwd.join(rel)
            }
        }
    };

    if !root.exists() {
        let diag = Diagnostic::error(
            codes::E7002_FILE_NOT_FOUND,
            format!("no existe el directorio `{}`", root.display()),
        );
        emit_cli_diagnostics(&[diag], None, common, stderr_is_tty, stderr);
        return EXIT_ERROR;
    }

    let build_dir = root.join("build");
    if !build_dir.exists() {
        let _ = writeln!(stdout, "Limpio: no existen artefactos en `build/`.");
        return EXIT_OK;
    }

    let is_safe_pyzen_build =
        build_dir.join(BUILD_MARKER_FILENAME).is_file() || root.join(MANIFEST_FILENAME).is_file();

    if !is_safe_pyzen_build {
        let diag = Diagnostic::error(
            codes::E7003_FILE_IO_ERROR,
            format!(
                "se omitió borrar `{}` porque no contiene `{BUILD_MARKER_FILENAME}` ni `{MANIFEST_FILENAME}`",
                build_dir.display()
            ),
        )
        .with_help(
            "Pyzen solo elimina directorios `build/` creados por `pyzen build` para proteger tus archivos",
        );
        emit_cli_diagnostics(&[diag], None, common, stderr_is_tty, stderr);
        return EXIT_ERROR;
    }

    if let Err(err) = fs::remove_dir_all(&build_dir) {
        let diag = Diagnostic::error(
            codes::E7003_FILE_IO_ERROR,
            format!("no se pudo eliminar `{}`: {err}", build_dir.display()),
        );
        emit_cli_diagnostics(&[diag], None, common, stderr_is_tty, stderr);
        return EXIT_ERROR;
    }

    let shown = build_dir.strip_prefix(cwd).unwrap_or(&build_dir);
    let _ = writeln!(stdout, "Eliminado: {}", shown.display());
    EXIT_OK
}

fn cmd_doctor(
    common: &CommonOpts,
    stderr_is_tty: bool,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> u8 {
    let _ = writeln!(
        stdout,
        "Pyzen Doctor — diagnóstico de instalación (pyzen {} en {}-{})",
        env!("CARGO_PKG_VERSION"),
        env::consts::OS,
        env::consts::ARCH
    );

    let mut all_ok = true;
    let mut diagnostics = Vec::new();

    // 1. Runtime static archive check.
    let link_opts = LinkOptions::default();
    match resolve_runtime_archive(&link_opts) {
        Ok(rt_path) => {
            let _ = writeln!(stdout, "  [OK] Runtime nativo: {}", rt_path.display());
        }
        Err(diag) => {
            let _ = writeln!(
                stdout,
                "  [FALLO] Runtime nativo (`libpyzen_runtime.a`) no encontrado"
            );
            diagnostics.push(diag);
            all_ok = false;
        }
    }

    // 2. System C compiler / linker driver check.
    let driver = env::var("PYZEN_CC")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "cc".to_owned());

    match Command::new(&driver).arg("--version").output() {
        Ok(out) if out.status.success() => {
            let first_line = String::from_utf8_lossy(&out.stdout)
                .lines()
                .next()
                .unwrap_or(&driver)
                .trim()
                .to_owned();
            let _ = writeln!(
                stdout,
                "  [OK] Enlazador del sistema (`{driver}`): {first_line}"
            );
        }
        Ok(out) => {
            let _ = writeln!(
                stdout,
                "  [FALLO] Enlazador del sistema (`{driver}`) devolvió estado {:?}",
                out.status.code()
            );
            diagnostics.push(
                Diagnostic::error(
                    codes::E5003_LINK_FAILURE,
                    format!("el enlazador `{driver}` no respondió correctamente a `--version`"),
                )
                .with_help("instala `gcc` o `clang`, o configura `PYZEN_CC`"),
            );
            all_ok = false;
        }
        Err(err) => {
            let _ = writeln!(
                stdout,
                "  [FALLO] Enlazador del sistema (`{driver}`) no disponible: {err}"
            );
            diagnostics.push(
                Diagnostic::error(
                    codes::E5003_LINK_FAILURE,
                    format!("no se encontró un enlazador nativo ejecutable (`{driver}`): {err}"),
                )
                .with_help("instala `gcc` o `clang` en tu sistema o define la variable `PYZEN_CC`"),
            );
            all_ok = false;
        }
    }

    // 3. End-to-end Cranelift + Linker + Native Execution smoke test.
    if all_ok {
        let seq = RUN_SEQ.fetch_add(1, Ordering::Relaxed);
        let temp_dir = env::temp_dir().join(format!("pyzen_doctor_{}_{seq}", std::process::id()));
        let _ = fs::create_dir_all(&temp_dir);
        let exe_path = temp_dir.join(project::exe_filename("doctor_probe"));
        let probe_src = SourceFile::new("doctor_probe.pyzen", "print(40 + 2)\n");

        match compile_source_to_executable_with_opt(
            &probe_src,
            &exe_path,
            OptLevel::Speed,
            &link_opts,
        ) {
            Ok(()) => match Command::new(&exe_path).current_dir(&temp_dir).output() {
                Ok(out) if out.status.success() && out.stdout == b"42\n" => {
                    let _ = writeln!(
                        stdout,
                        "  [OK] Prueba extremo a extremo (Cranelift -> enlace -> ejecución nativa)"
                    );
                }
                Ok(out) => {
                    let _ = writeln!(
                        stdout,
                        "  [FALLO] El binario de prueba terminó con estado {:?}",
                        out.status.code()
                    );
                    all_ok = false;
                }
                Err(err) => {
                    let _ = writeln!(
                        stdout,
                        "  [FALLO] No se pudo ejecutar el binario nativo de prueba: {err}"
                    );
                    all_ok = false;
                }
            },
            Err(mut diags) => {
                let _ = writeln!(
                    stdout,
                    "  [FALLO] Falló la compilación nativa de verificación"
                );
                diagnostics.append(&mut diags);
                all_ok = false;
            }
        }
        let _ = fs::remove_dir_all(&temp_dir);
    }

    if !diagnostics.is_empty() {
        emit_cli_diagnostics(&diagnostics, None, common, stderr_is_tty, stderr);
    }

    if all_ok {
        let _ = writeln!(
            stdout,
            "\nEstado: entorno listo para compilar y ejecutar Pyzen."
        );
        EXIT_OK
    } else {
        let _ = writeln!(
            stdout,
            "\nEstado: se detectaron problemas en la instalación."
        );
        EXIT_ERROR
    }
}

fn load_source_file(path: &Path, display_name: &str) -> Result<SourceFile, Diagnostic> {
    if !path.exists() {
        return Err(Diagnostic::error(
            codes::E7002_FILE_NOT_FOUND,
            format!("no se encontró el archivo `{}`", path.display()),
        ));
    }
    if path.is_dir() {
        return Err(Diagnostic::error(
            codes::E7003_FILE_IO_ERROR,
            format!(
                "`{}` es un directorio, se esperaba un archivo `.pyzen`",
                path.display()
            ),
        ));
    }
    let text = fs::read_to_string(path).map_err(|err| {
        Diagnostic::error(
            codes::E7003_FILE_IO_ERROR,
            format!(
                "no se pudo leer `{}` como texto UTF-8 válido: {err}",
                path.display()
            ),
        )
    })?;
    Ok(SourceFile::new(display_name, text))
}

fn exit_code_for_diag(diag: &Diagnostic) -> u8 {
    if diag.code() == codes::E7001_CLI_USAGE {
        EXIT_USAGE
    } else {
        EXIT_ERROR
    }
}

fn emit_cli_diagnostics(
    diagnostics: &[Diagnostic],
    source: Option<&SourceFile>,
    common: &CommonOpts,
    stderr_is_tty: bool,
    stderr: &mut dyn Write,
) {
    let fallback_source;
    let src_ref = if let Some(s) = source {
        s
    } else {
        fallback_source = SourceFile::new("", "");
        &fallback_source
    };

    match common.format {
        OutputFormat::Json => {
            let _ = writeln!(stderr, "{}", render_json_array(diagnostics, src_ref));
        }
        OutputFormat::Text => {
            let use_ansi = match common.color {
                ColorChoice::Always => true,
                ColorChoice::Never => false,
                ColorChoice::Auto => stderr_is_tty && env::var_os("NO_COLOR").is_none(),
            };
            for diag in diagnostics {
                let formatted = if use_ansi {
                    render_ansi(diag, src_ref)
                } else {
                    render(diag, src_ref)
                };
                let _ = write!(stderr, "{formatted}");
            }
        }
    }
}

fn emit_module_diagnostics(
    diagnostics: &[ModuleDiagnostic],
    common: &CommonOpts,
    stderr_is_tty: bool,
    stderr: &mut dyn Write,
) {
    match common.format {
        OutputFormat::Json => {
            let items: Vec<String> = diagnostics
                .iter()
                .map(|md| render_json(&md.diagnostic, &md.source))
                .collect();
            let _ = writeln!(stderr, "[{}]", items.join(","));
        }
        OutputFormat::Text => {
            let use_ansi = match common.color {
                ColorChoice::Always => true,
                ColorChoice::Never => false,
                ColorChoice::Auto => stderr_is_tty && env::var_os("NO_COLOR").is_none(),
            };
            for md in diagnostics {
                let formatted = if use_ansi {
                    render_ansi(&md.diagnostic, &md.source)
                } else {
                    render(&md.diagnostic, &md.source)
                };
                let _ = write!(stderr, "{formatted}");
            }
        }
    }
}
