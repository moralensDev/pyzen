//! Zero-dependency command-line argument parser and help formatter for `pyzen`.

use std::path::PathBuf;

use pyzen_codegen::OptLevel;
use pyzen_diagnostics::{Diagnostic, codes};

/// Output format for compiler diagnostics.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum OutputFormat {
    /// Human-readable `rustc`-style terminal diagnostics.
    #[default]
    Text,
    /// Machine-readable RFC 8259 JSON array of diagnostics.
    Json,
}

/// ANSI color policy for terminal diagnostic rendering.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ColorChoice {
    /// Enable ANSI colors only when `stderr` is an interactive terminal and `NO_COLOR` is unset.
    #[default]
    Auto,
    /// Force ANSI color escapes on.
    Always,
    /// Disable ANSI color escapes.
    Never,
}

/// Shared diagnostic and optimization flags accepted across compilation subcommands.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CommonOpts {
    /// Explicit optimization override (`None` falls back to `pyzen.toml` or `OptLevel::Speed`).
    pub opt_level: Option<OptLevel>,
    /// Diagnostic output format (`text` or `json`).
    pub format: OutputFormat,
    /// Terminal ANSI color policy.
    pub color: ColorChoice,
}

/// Parsed top-level `pyzen` CLI action.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CliAction {
    /// Display `pyzen <version>`.
    Version,
    /// Display general or subcommand-specific Spanish help text.
    Help(Option<HelpTopic>),
    /// Type-check and verify a `.pyzen` file or project without emitting a binary.
    Check {
        /// Optional path to a `.pyzen` file or project directory (defaults to `./pyzen.toml`).
        target: Option<PathBuf>,
        /// Print verified textual `pyzen-ir` to `stdout`.
        emit_ir: bool,
        /// Common diagnostic and optimization flags.
        common: CommonOpts,
    },
    /// Compile a `.pyzen` file or project into a standalone native executable (or `.o`).
    Build {
        /// Optional path to a `.pyzen` file or project directory (defaults to `./pyzen.toml`).
        target: Option<PathBuf>,
        /// Explicit output path (`-o <path>`).
        output: Option<PathBuf>,
        /// Print verified textual `pyzen-ir` to `stdout`.
        emit_ir: bool,
        /// Emit only the relocatable `.o` object file without linking.
        emit_obj: bool,
        /// Common diagnostic and optimization flags.
        common: CommonOpts,
    },
    /// Compile and immediately execute a `.pyzen` file or project.
    Run {
        /// Optional path to a `.pyzen` file or project directory (defaults to `./pyzen.toml`).
        target: Option<PathBuf>,
        /// Arguments forwarded after `--` to the compiled program.
        program_args: Vec<String>,
        /// Common diagnostic and optimization flags.
        common: CommonOpts,
    },
    /// Scaffold a new Pyzen project directory (`pyzen.toml`, `src/main.pyzen`, `tests/`).
    New {
        /// Path/name of the new project directory to create.
        path: PathBuf,
        /// Common diagnostic flags.
        common: CommonOpts,
    },
    /// Discover, compile, and execute tests in a Pyzen project or test file.
    Test {
        /// Optional test file or project/tests directory (defaults to current project).
        target: Option<PathBuf>,
        /// Common diagnostic and optimization flags.
        common: CommonOpts,
    },
    /// Safely remove generated Pyzen build artifacts (`build/`).
    Clean {
        /// Optional project directory (defaults to current working directory).
        target: Option<PathBuf>,
        /// Common diagnostic flags.
        common: CommonOpts,
    },
    /// Inspect compiler installation, `libpyzen_runtime.a`, system linker, and native execution.
    Doctor {
        /// Common diagnostic flags.
        common: CommonOpts,
    },
}

/// Help topic selector.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HelpTopic {
    /// `pyzen check`
    Check,
    /// `pyzen build`
    Build,
    /// `pyzen run`
    Run,
    /// `pyzen new`
    New,
    /// `pyzen test`
    Test,
    /// `pyzen clean`
    Clean,
    /// `pyzen doctor`
    Doctor,
}

/// Parses command-line arguments (excluding `argv[0]`) into a [`CliAction`].
///
/// # Errors
///
/// Returns an `E7001` CLI usage [`Diagnostic`] (intended for exit code `2`) on invalid arguments.
pub fn parse_args(args: &[String]) -> Result<CliAction, Diagnostic> {
    let Some(first) = args.first().map(String::as_str) else {
        return Ok(CliAction::Help(None));
    };

    match first {
        "--version" | "-V" | "version" => {
            if args.len() > 1 {
                return Err(usage_error(
                    "`--version` no acepta argumentos adicionales",
                    "ejecuta únicamente `pyzen --version`",
                ));
            }
            Ok(CliAction::Version)
        }
        "--help" | "-h" => Ok(CliAction::Help(None)),
        "help" => {
            if let Some(sub) = args.get(1) {
                if args.len() > 2 {
                    return Err(usage_error(
                        "demasiados argumentos para `pyzen help`",
                        "usa `pyzen help <comando>`",
                    ));
                }
                let topic = parse_help_topic(sub)?;
                Ok(CliAction::Help(Some(topic)))
            } else {
                Ok(CliAction::Help(None))
            }
        }
        "check" => parse_check(&args[1..]),
        "build" => parse_build(&args[1..]),
        "run" => parse_run(&args[1..]),
        "new" => parse_new(&args[1..]),
        "test" => parse_test(&args[1..]),
        "clean" => parse_clean(&args[1..]),
        "doctor" => parse_doctor(&args[1..]),
        other if other.starts_with('-') => Err(usage_error(
            format!("opción global desconocida `{other}`"),
            "ejecuta `pyzen --help` para consultar los comandos y opciones disponibles",
        )),
        other => Err(usage_error(
            format!("subcomando desconocido `{other}`"),
            "comandos válidos: `check`, `build`, `run`, `new`, `test`, `clean`, `doctor`",
        )),
    }
}

fn parse_help_topic(name: &str) -> Result<HelpTopic, Diagnostic> {
    match name {
        "check" => Ok(HelpTopic::Check),
        "build" => Ok(HelpTopic::Build),
        "run" => Ok(HelpTopic::Run),
        "new" => Ok(HelpTopic::New),
        "test" => Ok(HelpTopic::Test),
        "clean" => Ok(HelpTopic::Clean),
        "doctor" => Ok(HelpTopic::Doctor),
        other => Err(usage_error(
            format!("no existe ayuda para el comando desconocido `{other}`"),
            "comandos válidos: `check`, `build`, `run`, `new`, `test`, `clean`, `doctor`",
        )),
    }
}

fn parse_check(rest: &[String]) -> Result<CliAction, Diagnostic> {
    let mut target: Option<PathBuf> = None;
    let mut emit_ir = false;
    let mut common = CommonOpts::default();
    let mut idx = 0usize;

    while idx < rest.len() {
        let arg = rest[idx].as_str();
        if matches!(arg, "--help" | "-h") {
            return Ok(CliAction::Help(Some(HelpTopic::Check)));
        }
        if arg == "--emit-ir" {
            emit_ir = true;
            idx += 1;
            continue;
        }
        if let Some(consumed) = try_parse_common_flag(rest, idx, &mut common)? {
            idx += consumed;
            continue;
        }
        if arg.starts_with('-') {
            return Err(usage_error(
                format!("opción desconocida `{arg}` para `pyzen check`"),
                "ejecuta `pyzen check --help` para ver las opciones admitidas",
            ));
        }
        if target.is_some() {
            return Err(usage_error(
                format!("argumento posicional inesperado `{arg}` en `pyzen check`"),
                "indica como máximo un archivo `.pyzen` o directorio de proyecto",
            ));
        }
        target = Some(PathBuf::from(arg));
        idx += 1;
    }

    Ok(CliAction::Check {
        target,
        emit_ir,
        common,
    })
}

fn parse_build(rest: &[String]) -> Result<CliAction, Diagnostic> {
    let mut target: Option<PathBuf> = None;
    let mut output: Option<PathBuf> = None;
    let mut emit_ir = false;
    let mut emit_obj = false;
    let mut common = CommonOpts::default();
    let mut idx = 0usize;

    while idx < rest.len() {
        let arg = rest[idx].as_str();
        if matches!(arg, "--help" | "-h") {
            return Ok(CliAction::Help(Some(HelpTopic::Build)));
        }
        if matches!(arg, "-o" | "--output") {
            let Some(val) = rest.get(idx + 1) else {
                return Err(usage_error(
                    format!("falta la ruta de salida después de `{arg}`"),
                    "ejemplo: `pyzen build main.pyzen -o mi_programa`",
                ));
            };
            output = Some(PathBuf::from(val));
            idx += 2;
            continue;
        }
        if let Some(val) = arg.strip_prefix("--output=") {
            if val.is_empty() {
                return Err(usage_error(
                    "la ruta en `--output=` no puede estar vacía",
                    "ejemplo: `pyzen build main.pyzen --output=mi_programa`",
                ));
            }
            output = Some(PathBuf::from(val));
            idx += 1;
            continue;
        }
        if arg == "--emit-ir" {
            emit_ir = true;
            idx += 1;
            continue;
        }
        if arg == "--emit-obj" {
            emit_obj = true;
            idx += 1;
            continue;
        }
        if let Some(consumed) = try_parse_common_flag(rest, idx, &mut common)? {
            idx += consumed;
            continue;
        }
        if arg.starts_with('-') {
            return Err(usage_error(
                format!("opción desconocida `{arg}` para `pyzen build`"),
                "ejecuta `pyzen build --help` para ver las opciones admitidas",
            ));
        }
        if target.is_some() {
            return Err(usage_error(
                format!("argumento posicional inesperado `{arg}` en `pyzen build`"),
                "indica como máximo un archivo `.pyzen` o directorio de proyecto",
            ));
        }
        target = Some(PathBuf::from(arg));
        idx += 1;
    }

    Ok(CliAction::Build {
        target,
        output,
        emit_ir,
        emit_obj,
        common,
    })
}

fn parse_run(rest: &[String]) -> Result<CliAction, Diagnostic> {
    let mut target: Option<PathBuf> = None;
    let mut program_args = Vec::new();
    let mut common = CommonOpts::default();
    let mut idx = 0usize;

    while idx < rest.len() {
        let arg = rest[idx].as_str();
        if arg == "--" {
            program_args.extend_from_slice(&rest[idx + 1..]);
            break;
        }
        if matches!(arg, "--help" | "-h") {
            return Ok(CliAction::Help(Some(HelpTopic::Run)));
        }
        if let Some(consumed) = try_parse_common_flag(rest, idx, &mut common)? {
            idx += consumed;
            continue;
        }
        if arg.starts_with('-') {
            return Err(usage_error(
                format!("opción desconocida `{arg}` para `pyzen run`"),
                "usa `--` antes de los argumentos destinados al programa compilado",
            ));
        }
        if target.is_some() {
            return Err(usage_error(
                format!("argumento posicional inesperado `{arg}` en `pyzen run`"),
                "usa `pyzen run archivo.pyzen -- <args>` si deseas pasar argumentos al programa",
            ));
        }
        target = Some(PathBuf::from(arg));
        idx += 1;
    }

    Ok(CliAction::Run {
        target,
        program_args,
        common,
    })
}

fn parse_new(rest: &[String]) -> Result<CliAction, Diagnostic> {
    let mut path: Option<PathBuf> = None;
    let mut common = CommonOpts::default();
    let mut idx = 0usize;

    while idx < rest.len() {
        let arg = rest[idx].as_str();
        if matches!(arg, "--help" | "-h") {
            return Ok(CliAction::Help(Some(HelpTopic::New)));
        }
        if let Some(consumed) = try_parse_common_flag(rest, idx, &mut common)? {
            idx += consumed;
            continue;
        }
        if arg.starts_with('-') {
            return Err(usage_error(
                format!("opción desconocida `{arg}` para `pyzen new`"),
                "uso: `pyzen new <nombre_proyecto>`",
            ));
        }
        if path.is_some() {
            return Err(usage_error(
                format!("argumento adicional inesperado `{arg}` en `pyzen new`"),
                "uso: `pyzen new <nombre_proyecto>`",
            ));
        }
        path = Some(PathBuf::from(arg));
        idx += 1;
    }

    let Some(project_path) = path else {
        return Err(usage_error(
            "falta el nombre o ruta del proyecto en `pyzen new`",
            "ejemplo: `pyzen new mi_proyecto`",
        ));
    };

    Ok(CliAction::New {
        path: project_path,
        common,
    })
}

fn parse_test(rest: &[String]) -> Result<CliAction, Diagnostic> {
    let mut target: Option<PathBuf> = None;
    let mut common = CommonOpts::default();
    let mut idx = 0usize;

    while idx < rest.len() {
        let arg = rest[idx].as_str();
        if matches!(arg, "--help" | "-h") {
            return Ok(CliAction::Help(Some(HelpTopic::Test)));
        }
        if let Some(consumed) = try_parse_common_flag(rest, idx, &mut common)? {
            idx += consumed;
            continue;
        }
        if arg.starts_with('-') {
            return Err(usage_error(
                format!("opción desconocida `{arg}` para `pyzen test`"),
                "ejecuta `pyzen test --help` para ver las opciones admitidas",
            ));
        }
        if target.is_some() {
            return Err(usage_error(
                format!("argumento posicional inesperado `{arg}` en `pyzen test`"),
                "indica como máximo un archivo de prueba o directorio",
            ));
        }
        target = Some(PathBuf::from(arg));
        idx += 1;
    }

    Ok(CliAction::Test { target, common })
}

fn parse_clean(rest: &[String]) -> Result<CliAction, Diagnostic> {
    let mut target: Option<PathBuf> = None;
    let mut common = CommonOpts::default();
    let mut idx = 0usize;

    while idx < rest.len() {
        let arg = rest[idx].as_str();
        if matches!(arg, "--help" | "-h") {
            return Ok(CliAction::Help(Some(HelpTopic::Clean)));
        }
        if let Some(consumed) = try_parse_common_flag(rest, idx, &mut common)? {
            idx += consumed;
            continue;
        }
        if arg.starts_with('-') {
            return Err(usage_error(
                format!("opción desconocida `{arg}` para `pyzen clean`"),
                "uso: `pyzen clean [directorio]`",
            ));
        }
        if target.is_some() {
            return Err(usage_error(
                format!("argumento adicional inesperado `{arg}` en `pyzen clean`"),
                "uso: `pyzen clean [directorio]`",
            ));
        }
        target = Some(PathBuf::from(arg));
        idx += 1;
    }

    Ok(CliAction::Clean { target, common })
}

fn parse_doctor(rest: &[String]) -> Result<CliAction, Diagnostic> {
    let mut common = CommonOpts::default();
    let mut idx = 0usize;

    while idx < rest.len() {
        let arg = rest[idx].as_str();
        if matches!(arg, "--help" | "-h") {
            return Ok(CliAction::Help(Some(HelpTopic::Doctor)));
        }
        if let Some(consumed) = try_parse_common_flag(rest, idx, &mut common)? {
            idx += consumed;
            continue;
        }
        return Err(usage_error(
            format!("argumento inesperado `{arg}` para `pyzen doctor`"),
            "uso: `pyzen doctor`",
        ));
    }

    Ok(CliAction::Doctor { common })
}

fn try_parse_common_flag(
    rest: &[String],
    idx: usize,
    common: &mut CommonOpts,
) -> Result<Option<usize>, Diagnostic> {
    let arg = rest[idx].as_str();
    match arg {
        "-O0" => {
            common.opt_level = Some(OptLevel::None);
            Ok(Some(1))
        }
        "-O1" | "-O" => {
            common.opt_level = Some(OptLevel::Speed);
            Ok(Some(1))
        }
        "--opt-level" => {
            let Some(val) = rest.get(idx + 1) else {
                return Err(usage_error(
                    "falta el nivel después de `--opt-level`",
                    "valores válidos: `0` (`none`) o `1` (`speed`)",
                ));
            };
            common.opt_level = Some(parse_opt_level(val)?);
            Ok(Some(2))
        }
        "--format" => {
            let Some(val) = rest.get(idx + 1) else {
                return Err(usage_error(
                    "falta el formato después de `--format`",
                    "valores válidos: `text` o `json`",
                ));
            };
            common.format = parse_format(val)?;
            Ok(Some(2))
        }
        "--json" => {
            common.format = OutputFormat::Json;
            Ok(Some(1))
        }
        "--color" => {
            let Some(val) = rest.get(idx + 1) else {
                return Err(usage_error(
                    "falta el modo después de `--color`",
                    "valores válidos: `auto`, `always` o `never`",
                ));
            };
            common.color = parse_color(val)?;
            Ok(Some(2))
        }
        _ => {
            if let Some(val) = arg.strip_prefix("--opt-level=") {
                common.opt_level = Some(parse_opt_level(val)?);
                return Ok(Some(1));
            }
            if let Some(val) = arg.strip_prefix("--format=") {
                common.format = parse_format(val)?;
                return Ok(Some(1));
            }
            if let Some(val) = arg.strip_prefix("--color=") {
                common.color = parse_color(val)?;
                return Ok(Some(1));
            }
            Ok(None)
        }
    }
}

fn parse_opt_level(raw: &str) -> Result<OptLevel, Diagnostic> {
    match raw {
        "0" | "none" => Ok(OptLevel::None),
        "1" | "speed" => Ok(OptLevel::Speed),
        other => Err(usage_error(
            format!("nivel de optimización no válido `{other}`"),
            "usa `0` (`none`, modo depuración) o `1` (`speed`, optimización conservadora)",
        )),
    }
}

fn parse_format(raw: &str) -> Result<OutputFormat, Diagnostic> {
    match raw {
        "text" => Ok(OutputFormat::Text),
        "json" => Ok(OutputFormat::Json),
        other => Err(usage_error(
            format!("formato de diagnóstico no válido `{other}`"),
            "usa `--format text` o `--format json`",
        )),
    }
}

fn parse_color(raw: &str) -> Result<ColorChoice, Diagnostic> {
    match raw {
        "auto" => Ok(ColorChoice::Auto),
        "always" => Ok(ColorChoice::Always),
        "never" => Ok(ColorChoice::Never),
        other => Err(usage_error(
            format!("modo de color no válido `{other}`"),
            "usa `--color auto`, `--color always` o `--color never`",
        )),
    }
}

pub(crate) fn usage_error(message: impl Into<String>, help: impl Into<String>) -> Diagnostic {
    Diagnostic::error(codes::E7001_CLI_USAGE, message).with_help(help)
}

/// Returns the formatted Spanish help message for the whole CLI or a specific [`HelpTopic`].
#[must_use]
pub const fn render_help(topic: Option<HelpTopic>) -> &'static str {
    match topic {
        None => concat!(
            "Pyzen — Compilador nativo AOT con sintaxis de Python y tipado estático\n\n",
            "USO:\n",
            "  pyzen <COMANDO> [OPCIONES] [ARGUMENTOS]\n\n",
            "COMANDOS:\n",
            "  check   Comprueba la sintaxis y los tipos sin generar un ejecutable\n",
            "  build   Compila un archivo `.pyzen` o proyecto a un ejecutable nativo\n",
            "  run     Compila y ejecuta inmediatamente un programa o proyecto Pyzen\n",
            "  new     Crea un proyecto inicial de Pyzen (`pyzen.toml`, `src/`, `tests/`)\n",
            "  test    Compila y ejecuta las pruebas del proyecto (`tests/*_test.pyzen`)\n",
            "  clean   Elimina de forma segura el directorio `build/` generado\n",
            "  doctor  Verifica la instalación del compilador, runtime y enlazador nativo\n",
            "  help    Muestra ayuda general o de un comando (`pyzen help build`)\n\n",
            "OPCIONES GLOBALES:\n",
            "  -h, --help       Muestra esta ayuda\n",
            "  -V, --version    Muestra la versión instalada de `pyzen`\n\n",
            "OPCIONES COMUNES DE COMPILACIÓN:\n",
            "  -O0 / -O1, --opt-level <0|1>  Nivel de optimización (`0` depuración, `1` velocidad)\n",
            "  --format <text|json>          Formato de diagnósticos (`text` por defecto, `json` para IDE)\n",
            "  --color <auto|always|never>   Colores ANSI en diagnósticos de terminal\n\n",
            "CÓDIGOS DE SALIDA:\n",
            "  0  Éxito\n",
            "  1  Error de compilación, verificación o ejecución\n",
            "  2  Error de uso de la línea de comandos (`E7001`)\n",
        ),
        Some(HelpTopic::Check) => concat!(
            "Comprueba la sintaxis, los tipos y el flujo sin generar el ejecutable final.\n\n",
            "USO:\n",
            "  pyzen check [ARCHIVO.pyzen | DIRECTORIO] [OPCIONES]\n\n",
            "OPCIONES:\n",
            "  --emit-ir                     Imprime la representación intermedia (`pyzen-ir`) verificada\n",
            "  -O0 / -O1, --opt-level <0|1>  Nivel de optimización al inspeccionar `--emit-ir`\n",
            "  --format <text|json>          Formato de salida de diagnósticos\n",
            "  --color <auto|always|never>   Control de colores ANSI\n",
        ),
        Some(HelpTopic::Build) => concat!(
            "Compila un archivo `.pyzen` o proyecto `pyzen.toml` a código máquina nativo.\n\n",
            "USO:\n",
            "  pyzen build [ARCHIVO.pyzen | DIRECTORIO] [OPCIONES]\n\n",
            "OPCIONES:\n",
            "  -o, --output <RUTA>           Ruta del ejecutable (o archivo `.o` con `--emit-obj`)\n",
            "  -O0 / -O1, --opt-level <0|1>  `0` sin optimización (depuración), `1` optimizado (por defecto)\n",
            "  --emit-ir                     Imprime la IR verificada en salida estándar\n",
            "  --emit-obj                    Genera únicamente el archivo objeto relocalizable (`.o`)\n",
            "  --format <text|json>          Formato de salida de diagnósticos\n",
            "  --color <auto|always|never>   Control de colores ANSI\n",
        ),
        Some(HelpTopic::Run) => concat!(
            "Compila y ejecuta un programa o proyecto Pyzen heredando entrada/salida estándar.\n\n",
            "USO:\n",
            "  pyzen run [ARCHIVO.pyzen | DIRECTORIO] [OPCIONES] [-- <ARGS...>]\n\n",
            "OPCIONES:\n",
            "  -O0 / -O1, --opt-level <0|1>  Nivel de optimización (`1` por defecto)\n",
            "  --format <text|json>          Formato de salida de diagnósticos de compilación\n",
            "  --color <auto|always|never>   Control de colores ANSI\n",
        ),
        Some(HelpTopic::New) => concat!(
            "Crea un nuevo proyecto inicial de Pyzen con estructura estándar.\n\n",
            "USO:\n",
            "  pyzen new <DIRECTORIO>\n\n",
            "ESTRUCTURA GENERADA:\n",
            "  pyzen.toml              Configuración del proyecto (`name`, `version`, `entry`)\n",
            "  .gitignore              Excluye `/build/`\n",
            "  src/main.pyzen          Punto de entrada inicial tipado\n",
            "  tests/smoke_test.pyzen  Prueba ejecutable inicial para `pyzen test`\n",
        ),
        Some(HelpTopic::Test) => concat!(
            "Descubre, compila y ejecuta las pruebas del proyecto (`tests/*_test.pyzen` o `tests/test_*.pyzen`).\n\n",
            "USO:\n",
            "  pyzen test [ARCHIVO_O_DIRECTORIO] [OPCIONES]\n\n",
            "OPCIONES:\n",
            "  -O0 / -O1, --opt-level <0|1>  Nivel de optimización al compilar cada prueba\n",
            "  --format <text|json>          Formato de diagnósticos de compilación\n",
            "  --color <auto|always|never>   Control de colores ANSI\n",
        ),
        Some(HelpTopic::Clean) => concat!(
            "Elimina de forma segura el directorio `build/` generado por Pyzen.\n\n",
            "USO:\n",
            "  pyzen clean [DIRECTORIO]\n",
        ),
        Some(HelpTopic::Doctor) => concat!(
            "Verifica el estado del compilador `pyzen`, la biblioteca `libpyzen_runtime.a`,\n",
            "el enlazador C del sistema (`cc` / `PYZEN_CC`) y una compilación nativa real.\n\n",
            "USO:\n",
            "  pyzen doctor\n",
        ),
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use pyzen_codegen::OptLevel;

    use super::{CliAction, ColorChoice, OutputFormat, parse_args};

    fn vec_str(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| (*s).to_owned()).collect()
    }

    #[test]
    fn parses_equals_syntax_and_forwarded_run_arguments() {
        let act = parse_args(&vec_str(&[
            "build",
            "app.pyzen",
            "--output=bin/app",
            "--opt-level=0",
            "--format=json",
            "--color=always",
            "--emit-ir",
        ]))
        .expect("valid build args");

        match act {
            CliAction::Build {
                target,
                output,
                emit_ir,
                emit_obj,
                common,
            } => {
                assert_eq!(target, Some(PathBuf::from("app.pyzen")));
                assert_eq!(output, Some(PathBuf::from("bin/app")));
                assert!(emit_ir);
                assert!(!emit_obj);
                assert_eq!(common.opt_level, Some(OptLevel::None));
                assert_eq!(common.format, OutputFormat::Json);
                assert_eq!(common.color, ColorChoice::Always);
            }
            other => panic!("unexpected action: {other:?}"),
        }

        let run_act = parse_args(&vec_str(&["run", "app.pyzen", "-O1", "--", "--flag", "x"]))
            .expect("valid run args");
        match run_act {
            CliAction::Run {
                target,
                program_args,
                common,
            } => {
                assert_eq!(target, Some(PathBuf::from("app.pyzen")));
                assert_eq!(program_args, vec!["--flag", "x"]);
                assert_eq!(common.opt_level, Some(OptLevel::Speed));
            }
            other => panic!("unexpected action: {other:?}"),
        }
    }
}
