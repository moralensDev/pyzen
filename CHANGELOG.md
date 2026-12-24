# Changelog

Todos los cambios relevantes de Pyzen se documentan en este archivo.

El formato sigue [Keep a Changelog](https://keepachangelog.com/es-ES/1.1.0/)
y el proyecto utiliza versionado semántico.

## [Unreleased]

## [0.1.0] - 2026-12-24

### Añadido

- Documentación final completa de usuario y mantenimiento (Fase 18 — **Plan Maestro v0.1.0 completado**):
  - Los 9 documentos obligatorios completados, auditados frente al código real y
    enlazados desde `docs/INDEX.md`: Manual del lenguaje
    (`docs/language-manual.md` + `docs/language-spec.md`), Manual del compilador
    (`docs/compiler-architecture.md`), Guía de instalación
    (`docs/installation.md`), Guía de proyectos (`docs/projects-guide.md`),
    Referencia de la CLI (`docs/cli.md`), Referencia de la biblioteca estándar
    (`docs/stdlib.md`), Guía de VS Code (`docs/vscode-guide.md`), Guía de
    contribución (`docs/contributing-guide.md` + `CONTRIBUTING.md`) y Guía de
    compatibilidad (`docs/compatibility.md`), más `docs/phase-18-review.md`.
  - Inclusión de los manuales oficiales dentro de `share/pyzen/docs/` en el
    paquete de distribución `.tar.gz` con verificación `SHA-256`.
- Instalación y distribución verificada para Linux `x86-64` (Fase 17 — **Hito E completado**):
  - Descubrimiento autónomo de `libpyzen_runtime.a` en `<prefijo>/lib/pyzen/`
    con resolución de enlaces simbólicos en `pyzen-codegen`, aislando el
    fallback de desarrollo al árbol del repositorio.
  - Empaquetador reproducible `scripts/package-release.sh` que genera
    `pyzen-v0.1.0-x86_64-unknown-linux-gnu.tar.gz`, su suma externa `.sha256` y
    el manifiesto interno `MANIFEST.sha256` con compilador, runtime, biblioteca
    estándar, extensión de VS Code, integración de PyCharm, ejemplos, guía de
    instalación y notas de versión.
  - Instalador/actualizador `scripts/install-dist.sh` (con verificación SHA-256
    obligatoria, `--verify`, `--prefix`, `--install-vscode`, `--dry-run` y
    `pyzen doctor`) y desinstalador seguro `scripts/uninstall-dist.sh`.
  - Suite extremo a extremo `scripts/test-dist.sh` en entorno limpio fuera del
    repositorio, integrada en CI (`.github/workflows/ci.yml`), más workflow de
    publicación `.github/workflows/release.yml`, `docs/installation.md`,
    `docs/release-notes-v0.1.0.md` y `docs/phase-17-review.md`.
- Guía dedicada de clases `docs/classes.md`, enrutamiento multimódulo por
  archivo en la extensión de VS Code y autodetección de versión en el instalador
  de PyCharm.

- Integración con PyCharm (Fase 16):
  - Bundle TextMate para PyCharm 2026.2 reutilizando la gramática de la
    extensión de VS Code (formato de bundle compatible, verificado contra los
    bundles propios del IDE).
  - `editors/pycharm-pyzen/install.sh` con registro seguro en
    `options/textmate.xml` (copia `.bak`), `--dry-run`, `--no-register` y
    `--uninstall`; instrucciones de External Tools para
    `check`/`build`/`run` y diagnósticos navegables.
  - Prueba del instalador sobre un directorio de configuración temporal.
- Integración con VS Code (Fase 15):
  - Extensión en `editors/vscode-pyzen/`: gramática TextMate para `.pyzen`,
    configuración del lenguaje, diagnósticos desde `pyzen check --format json`
    (con conversión de posiciones y etiquetas relacionadas), comandos
    `Check`/`Build`/`Run`/`Test Project`, ir a definición, hover, esquema de
    símbolos y formateo básico.
  - Ajustes `pyzen.compilerPath`, `pyzen.diagnostics.enabled/onOpen/onSave`.
  - Pruebas con `node:test` (sin dependencias): lógica pura, metadatos,
    gramática y contrato JSON real con el compilador.
- Pruebas completas y estabilidad (Fase 14):
  - Fuzzing determinista del frontend (`crates/pyzen-cli/tests/stability.rs`):
    prefijos del corpus, mutaciones con caracteres multibyte, truncados y
    fuentes aleatorias. Invariantes: sin pánicos, etiquetas dentro del fuente y
    bajada a IR verificada siempre que el frontend esté limpio.
  - Límites de anidamiento (64 niveles) y de operaciones por expresión (512) en
    `pyzen-parser`, que eliminan desbordamientos de pila reales detectados por
    el fuzzing (`E1007` en lugar de abortar).
  - Prueba diferencial contra CPython en los ejemplos válidos con semántica
    compartida (omitida si no hay `python3`).
  - Validación de ubicación de cada etiqueta en los casos inválidos y estrés de
    la arena con handles arbitrarios.
  - `scripts/bench.sh` y línea base reproducible en `docs/performance.md`.
- Clases y POO (Fase 13):
  - `class Nombre:` con campos tipados (`campo: Tipo`), métodos de instancia
    (`def m(self, ...) -> Tipo:`) y `pass`; rechazo explícito de herencia,
    clases anidadas, decoradores y valores por defecto (`E1007`).
  - Tipos nominales de clase (`Type::Class`, `ClassId`), anotaciones locales,
    importadas y cualificadas (`modelos.Usuario`), construcción
    `Clase(...)` / `mod.Clase(...)`, métodos y acceso/mutación de campos
    (`obj.campo`, `self.campo`) con despacho estático.
  - Comprobaciones nuevas: `E2013` (campo no inicializado en todas las rutas de
    `__init__`), `E0318` (miembro desconocido) y `E0319` (`self` ausente o mal
    anotado), además de visibilidad `_` (`E2011`).
  - IR con `IrType::Class` e instrucciones verificadas `ObjectNew`,
    `ObjectGet` y `ObjectSet`; objetos en la arena del runtime
    (`pyzen_rt_object_new/get/set`, `E6003`/`E6004`) con empaquetado por tipo de
    campo.
  - 2 ejemplos válidos nuevos, 12 casos inválidos, prueba de integración
    multimódulo y revisión completa en `docs/phase-13-review.md`.
- Sistema de módulos, paquetes locales y proyectos multimódulo (Fase 12):
  - Sintaxis de importación de nivel superior `import a.b [as alias]` y
    `from a.b import simbolo [as alias], ...` (incluidas listas entre
    paréntesis) junto con referencias calificadas `mod.CONST` y
    `pkg.mod.funcion(...)` en `pyzen-ast` y `pyzen-parser`, rechazando
    explícitamente `from m import *`, importaciones relativas e importaciones
    dentro de bloques (`E1007`).
  - Resolución determinista de grafos multimódulo (`ModuleResolver`,
    `FileSystemResolver`, `InMemoryResolver`, `check_module_graph`) en
    `pyzen-sema` con detección de módulos inexistentes (`E2009`), detección de
    ciclos de importación con reporte exacto de la cadena (`E2010`), privacidad
    por prefijo `_` (`E2011`), colisiones de nombres importados (`E2002`) y
    aislamiento de submódulos internos por dependencia (`dep.submod`).
  - Bajada unificada en orden topológico (`lower_and_optimize_checked_modules`)
    en `pyzen-ir`, mangling ASCII libre de colisiones en `pyzen-codegen`
    (`pyzen_mfn_...`, `pyzen_mglobal_...`) y `SourceFile` compuesto con
    desplazamiento de `Span`s para que los errores de ejecución (`E6001`–`E6007`)
    señalen el módulo y la línea exacta de origen.
  - Soporte de `[dependencies]` locales en `pyzen.toml` con validación SemVer
    `MAYOR.MENOR.PARCHE` (`E2012`), archivo de bloqueo determinista `pyzen.lock`
    (`fnv1a64`), caché incremental `build/.pyzen-cache` en `pyzen build`,
    proyecto de ejemplo `examples/projects/calculadora/`, guía oficial
    `docs/modules.md` y suite de integración
    `crates/pyzen-cli/tests/multimodule_projects.rs`.
- Biblioteca estándar nativa tipada (Fase 11):
  - 31 nuevas funciones tipadas integradas de extremo a extremo en `pyzen-sema`,
    `pyzen-ir` (incluido verificador y plegado constante), `pyzen-codegen` y
    `pyzen-runtime` (`stdlib.rs` y `arena.rs`, `#![forbid(unsafe_code)]`):
    consola (`eprint`), conversiones y escalares Unicode (`parse_int`,
    `parse_float`, `ord`, `chr`), cadenas UTF-8 (`str_trim`, `str_upper`,
    `str_lower`, `str_starts_with`, `str_ends_with`, `str_contains`, `str_find`,
    `str_replace`, `str_slice`, `str_split`, `str_join`), listas dinámicas y
    tuplas (`list_push`, `list_pop`, `list_concat`, `list_slice`,
    `tuple_to_list`), matemáticas y utilidades (`abs`, `min`, `max`, `sum`,
    `pow_int`, `pow_float`, `sqrt`, `floor`, `ceil`, `round`, `clamp_int`,
    `clamp_float`), manejo de errores (`assert_true`, `panic`, nuevos códigos
    `E6006` y `E6007`) y acceso básico a archivos (`file_exists`, `read_file`,
    `write_file`, `append_file`).
  - Referencia oficial `docs/stdlib.md` y batería diferencial `-O0` vs `-O1` en
    `crates/pyzen-codegen/tests/stdlib_execution.rs`.
- CLI `pyzen` y experiencia de desarrollo en `crates/pyzen-cli` (Fase 10 — **Hito D completado**):
  - Binario `pyzen` sin dependencias externas (`#![forbid(unsafe_code)]`) con
    los comandos `--version`, `--help`/`help`, `check`, `build`, `run`, `new`,
    `test`, `clean` y `doctor`.
  - Soporte de proyectos iniciales con `pyzen.toml`, archivos sueltos con rutas
    relativas o absolutas, selección `-O0`/`-O1`, inspección `--emit-ir`,
    emisión `--emit-obj`, salida de diagnósticos `--format text|json` y
    `--color auto|always|never`, borrado seguro con marcador `.pyzen-artifacts`
    y códigos de salida estables `0`/`1`/`2`.
  - Guía completa de usuario en `docs/cli.md` y pruebas de integración de caja
    negra en `crates/pyzen-cli/tests/cli_end_to_end.rs`.
- Optimizador conservador de IR y niveles `O0`/`O1` configurables (Fase 9):
  - `pyzen_ir::optimize_module`, `OptLevel` (`None`, `Speed`) y `OptStats`:
    propagación de constantes, reenvío local *store-to-load*, evaluación de
    constantes consciente de trampas (`E6001`/`E6002`), simplificación
    algebraica exacta respetando IEEE-754 (`NaN`), CSE local conmutativa,
    plegado de ramas, fusión de bloques lineales, eliminación de bloques
    inalcanzables y DCE estrictamente pura con reverificación completa de IR.
  - Integración de `OptLevel` en `pyzen-codegen` (`*_with_opt`) sincronizada con
    el nivel de optimización del backend Cranelift (`none` frente a `speed`).
  - Suite diferencial `crates/pyzen-codegen/tests/differential_opt.rs`
    comparando `O0` frente a `O1` sobre los 28 ejemplos válidos, los 7 errores
    de ejecución, los 64 errores estáticos de `examples/invalid/cases.toml` y
    casos límite de efectos secundarios, trampas muertas y `NaN`.
- `pyzen-runtime` y enlazador autónomo en `pyzen-codegen` (Fase 8):
  - Biblioteca estática nativa (`libpyzen_runtime.a`) sin dependencias externas,
    con arena de proceso basada en handles seguros de 64 bits y detección de OOM
    (`E6004`).
  - Soporte nativo completo de cadenas UTF-8 (`+`, comparaciones, `len` en
    escalares Unicode, `str(...)`, `input()`), listas mutables por índice con
    verificación de límites (`E6003`), tuplas heterogéneas y `range(1..3 args)`.
  - Renderizado de diagnósticos de ejecución `E6001`–`E6005` en `stderr` con
    línea, columna y subrayado `^` usando metadatos incrustados en `.rodata`.
  - `compile_source_to_executable` y `link_executable` (`E5003`), verificados
    compilando y ejecutando los **28 ejemplos válidos** y los **7 ejemplos de
    runtime** como binarios independientes en `/tmp` con entorno vacío (sin
    Python).
- `pyzen-codegen` (Fase 7): backend nativo con Cranelift (`0.121.2`) y
  `#![forbid(unsafe_code)]` que traduce `pyzen-ir` verificada a archivos objeto
  relocalizables `.o` (ELF/COFF/Mach-O) para tipos primitivos (`int`, `float`,
  `bool`, `None`), funciones, recursión, variables globales, flujo de control,
  división entera/módulo con semántica de piso de Python y trampas exactas de
  división por cero (`E6001`) y desbordamiento `i64` (`E6002`), más rechazo
  limpio `E5001` para tipos de arena diferidos a la Fase 8.
- Cierre completo de `pyzen-diagnostics` (Fase 2): serialización JSON RFC 8259
  sin dependencias externas (`render_json`, `render_json_array`) para editores y
  soporte opcional de colores ANSI (`render_ansi`, `Renderer::with_ansi`).
- `pyzen-ir` (Fase 6): representación intermedia propia basada en bloques
  básicos (CFG) e instrucciones monomórficas, traducción completa de Pyzen 0.1
  (incluidos `and`/`or` con cortocircuito y bucles `for` sobre `range`,
  `list[T]` y `tuple` homogéneas), formato textual determinista y verificador
  interno (`E4001`, `E4002`, `E4003`) validado contra todos los ejemplos.
- Gobernanza Open Source estricta (`GOVERNANCE.md`, `CODE_OF_CONDUCT.md`,
  `SECURITY.md`, plantillas obligatorias de PR e Issues en `.github/`), resumen
  técnico ejecutivo en inglés (`docs/TECHNICAL_OVERVIEW_EN.md`) y guía de
  difusión (`docs/OPEN_SOURCE_STRATEGY_AND_OUTREACH.md`).
- Inicialización del repositorio Git con historial limpio por fases.
- Confirmación de las decisiones semánticas de Pyzen 0.1 en `docs/decisions.md`
  y `docs/pending-decisions.md`:
  - `range` de 1 a 3 argumentos enteros (`stop`, `start, stop`, `start, stop, step`).
  - Lectura segura de variables globales (de módulo) dentro de funciones,
    verificando estáticamente la asignación definida transitiva en llamadas de
    nivel superior (`E2003`).
  - Mutabilidad en sitio por índice sobre `list[T]` (`xs[i] = valor`).
- `pyzen-lexer` (Fase 3): análisis léxico UTF-8, BOM opcional, comentarios,
  continuación implícita en `()`/`[]`, pila de indentación `INDENT`/`DEDENT` y
  validación de literales enteros/flotantes/cadenas.
- `pyzen-ast` y `pyzen-parser` (Fase 4): AST inmutable con `Span`, parser por
  descenso recursivo con precedencia completa, asignación indexada y
  recuperación de errores por instrucción.
- `pyzen-sema` (Fase 5): consolidación del sistema de tipos y análisis
  semántico, inferencia local, tablas de símbolos, builtins, análisis de
  asignación definida, código inalcanzable (`W2001`) y rutas de retorno (`E2007`).
- Harness de conformidad extremo a extremo en
  `crates/pyzen-sema/tests/examples_harness.rs` validando los 28 ejemplos
  válidos, los 64 casos inválidos de `examples/invalid/cases.toml` y los 7
  casos de `examples/runtime/cases.toml`.
- Especificación inicial del lenguaje Pyzen (Fase 0), gramática EBNF,
  `pyzen-source`, `pyzen-diagnostics`, scripts y CI.

### Cambiado

- El tipo es obligatorio en la primera asignación de cada variable
  (`E0320_MISSING_TYPE_ANNOTATION`): se elimina la inferencia implícita
  (`x = 1` deja de ser válido; debe escribirse `x: int = 1`). Las
  reasignaciones conservan el tipo declarado y la variable de un `for` sigue
  siendo la única que se infiere. Actualizados especificación, gramática,
  ejemplos, pruebas y diagnósticos.
- Consolidación arquitectónica del workspace (`pyzen-sema` une `types` y `sema`;
  `unsafe_code = "deny"` a nivel workspace con `#![forbid(unsafe_code)]` en todas
  las crates del frontend).
- Sincronización de `.github/workflows/ci.yml` para tomar la versión de Rust
  directamente de `rust-toolchain.toml`.

### Limitaciones conocidas

- No hay herencia ni polimorfismo entre clases, y la extensión de VS Code aún
  no incluye Language Server Protocol.
