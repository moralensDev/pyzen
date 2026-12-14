//! Native executable linking combining Cranelift `.o` files with `libpyzen_runtime.a`.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

use pyzen_diagnostics::{Diagnostic, codes};

static TEMP_SEQ: AtomicU64 = AtomicU64::new(0);

/// Configuration options for native executable linking.
#[derive(Clone, Debug, Default)]
pub struct LinkOptions {
    /// Explicit path to `libpyzen_runtime.a` (`pyzen_runtime.lib` on MSVC).
    /// When `None`, discovered automatically via `PYZEN_RUNTIME_LIB` or relative to `current_exe()`.
    pub runtime_archive: Option<PathBuf>,
    /// Explicit C compiler / linker driver (defaults to `PYZEN_CC` or `"cc"`).
    pub linker_driver: Option<String>,
}

/// Links `object_bytes` (which must contain an exported `main` calling `pyzen_rt_run_main`)
/// together with `libpyzen_runtime.a` and required OS system libraries to produce a
/// standalone native executable at `output_executable`.
pub fn link_executable(
    object_bytes: &[u8],
    output_executable: &Path,
    options: &LinkOptions,
) -> Result<(), Vec<Diagnostic>> {
    let runtime_lib = resolve_runtime_archive(options).map_err(|d| vec![d])?;

    if let Some(parent) = output_executable.parent()
        && !parent.as_os_str().is_empty()
        && let Err(err) = fs::create_dir_all(parent)
    {
        return Err(vec![Diagnostic::error(
            codes::E7003_FILE_IO_ERROR,
            format!(
                "no se pudo crear el directorio de salida `{}`: {err}",
                parent.display()
            ),
        )]);
    }

    let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let temp_obj = env::temp_dir().join(format!("pyzen_obj_{}_{seq}.o", std::process::id()));
    fs::write(&temp_obj, object_bytes).map_err(|err| {
        vec![Diagnostic::error(
            codes::E7003_FILE_IO_ERROR,
            format!(
                "no se pudo escribir el archivo objeto temporal `{}`: {err}",
                temp_obj.display()
            ),
        )]
    })?;

    let driver = options
        .linker_driver
        .clone()
        .or_else(|| env::var("PYZEN_CC").ok())
        .unwrap_or_else(|| "cc".to_owned());

    let mut cmd = Command::new(&driver);
    cmd.arg(&temp_obj).arg(&runtime_lib);

    if cfg!(target_os = "linux") {
        cmd.arg("-Wl,--gc-sections")
            .arg("-lpthread")
            .arg("-ldl")
            .arg("-lm");
    } else if cfg!(target_os = "macos") {
        cmd.arg("-Wl,-dead_strip").arg("-lSystem").arg("-lm");
    }

    cmd.arg("-o").arg(output_executable);

    let output_res = cmd.output();
    let _ = fs::remove_file(&temp_obj);

    let output = output_res.map_err(|err| {
        vec![
            Diagnostic::error(
                codes::E5003_LINK_FAILURE,
                format!("no se pudo ejecutar el enlazador del sistema `{driver}`: {err}"),
            )
            .with_help(
                "instala un compilador/enlazador C estándar (`gcc` o `clang`) o define `PYZEN_CC`",
            ),
        ]
    })?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(vec![Diagnostic::error(
            codes::E5003_LINK_FAILURE,
            format!(
                "el enlazador `{driver}` falló con estado {:?}: {}",
                output.status.code(),
                stderr.trim()
            ),
        )]);
    }

    Ok(())
}

/// Locates `libpyzen_runtime.a` without relying on the current working directory.
pub fn resolve_runtime_archive(options: &LinkOptions) -> Result<PathBuf, Diagnostic> {
    if let Some(ref explicit) = options.runtime_archive {
        if explicit.is_file() {
            return Ok(explicit.clone());
        }
        return Err(Diagnostic::error(
            codes::E5003_LINK_FAILURE,
            format!(
                "no se encontró la biblioteca de runtime especificada `{}`",
                explicit.display()
            ),
        ));
    }

    if let Ok(env_path) = env::var("PYZEN_RUNTIME_LIB")
        && !env_path.trim().is_empty()
    {
        let candidate = PathBuf::from(&env_path);
        if candidate.is_file() {
            return Ok(candidate);
        }
        return Err(Diagnostic::error(
            codes::E5003_LINK_FAILURE,
            format!(
                "la variable `PYZEN_RUNTIME_LIB` apunta a un archivo inexistente `{}`",
                candidate.display()
            ),
        )
        .with_help(
            "corrige `PYZEN_RUNTIME_LIB` o elimínala para usar la detección automática del runtime",
        ));
    }

    let archive_name = if cfg!(target_env = "msvc") {
        "pyzen_runtime.lib"
    } else {
        "libpyzen_runtime.a"
    };

    // Search relative to the currently running executable (`/proc/self/exe`),
    // which works regardless of the user's current working directory!
    if let Ok(exe_path) = env::current_exe() {
        let mut dir_opt = exe_path.parent();
        for _ in 0..4 {
            if let Some(dir) = dir_opt {
                for candidate in [
                    dir.join(archive_name),
                    dir.join("lib").join(archive_name),
                    dir.join("deps").join(archive_name),
                ] {
                    if candidate.is_file() {
                        return Ok(candidate);
                    }
                }
                dir_opt = dir.parent();
            }
        }
    }

    // Development fallback: build `pyzen-runtime` staticlib inside the workspace if Cargo
    // ran a single-crate test target (`cargo test -p pyzen-codegen`) before building the workspace.
    let workspace_manifest = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .map(|root| root.join("Cargo.toml"));

    if let Some(manifest) = workspace_manifest
        && manifest.is_file()
    {
        let cargo_bin = env::var("CARGO").unwrap_or_else(|_| "cargo".to_owned());
        let status = Command::new(cargo_bin)
            .arg("build")
            .arg("--manifest-path")
            .arg(&manifest)
            .arg("-p")
            .arg("pyzen-runtime")
            .arg("--lib")
            .status();

        if status.is_ok_and(|s| s.success())
            && let Some(root) = manifest.parent()
        {
            for profile in ["debug", "release"] {
                let built = root.join("target").join(profile).join(archive_name);
                if built.is_file() {
                    return Ok(built);
                }
            }
        }
    }

    Err(Diagnostic::error(
        codes::E5003_LINK_FAILURE,
        format!("no se encontró `{archive_name}` para enlazar el ejecutable de Pyzen"),
    )
    .with_help(
        "compila el workspace con `cargo build --workspace` o configura `PYZEN_RUNTIME_LIB`",
    ))
}
