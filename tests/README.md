# Estrategia de pruebas

## 1. Estado actual

Las pruebas implementadas viven en cada crate:

- `crates/pyzen-source/src/` y `tests/` (spans, líneas UTF-8 y `CRLF`).
- `crates/pyzen-diagnostics/src/` y `tests/` (códigos estables y renderizado).
- `crates/pyzen-lexer/src/` y `tests/` (tokens, literales, indentación y errores léxicos).
- `crates/pyzen-ast/src/` (nodos sintácticos y operadores).
- `crates/pyzen-parser/src/` y `tests/` (precedencia, bloques, asignación indexada y recuperación).
- `crates/pyzen-sema/src/` y `tests/examples_harness.rs` (tipos, ámbitos, globales, flujo y validación completa de `examples/`).
- `crates/pyzen-ir/src/` y `tests/ir_examples.rs` (bajada a IR, optimizador conservador `OptLevel::None`/`OptLevel::Speed`, formato textual, verificador interno de IR y validación de todos los ejemplos válidos y de runtime).
- `crates/pyzen-codegen/src/`, `tests/native_execution.rs`, `tests/differential_opt.rs` y `tests/stdlib_execution.rs` (emisión ELF `.o` con Cranelift en `O0` y `O1`, enlazado estático con `libpyzen_runtime.a`, ejecución autónoma en `/tmp` sin Python, equivalencia diferencial `O0` frente a `O1` y validación completa de la biblioteca estándar de Fase 11 y sus diagnósticos `E6001`–`E6007`).
- `crates/pyzen-runtime/src/` (pruebas unitarias de la arena de handles de 64 bits y formateo canónico de valores).
- `crates/pyzen-cli/src/`, `tests/cli_end_to_end.rs` y `tests/multimodule_projects.rs` (pruebas unitarias del parser CLI / `pyzen.toml` / `[dependencies]` SemVer y pruebas de caja negra del ejecutable `pyzen`: ciclo `new` -> `check` -> `test` -> `build` -> `run` -> `clean`, proyectos multimódulo en `-O0`/`-O1`, dependencias locales con `pyzen.lock`, caché incremental `build/.pyzen-cache`, atribución de errores al módulo de origen `E2009`–`E2012`/`E6001`, `doctor`, JSON/ANSI y códigos de salida `0`/`1`/`2`).

Este directorio `tests/` de la raíz se reserva para:

- Fixtures de integración del lenguaje.
- Casos de compilación y ejecución.
- Pruebas diferenciales con Python.
- Pruebas de regresión de programas completos.

Cargo no ejecuta automáticamente un directorio `tests/` en la raíz de un
workspace virtual. Por eso las pruebas actuales están dentro de cada crate y
`scripts/test.sh` ejecuta `cargo test --workspace`.

## 2. Comandos

```bash
cargo test --workspace
./scripts/test.sh
```

`scripts/test.sh` ejecuta:

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo build --workspace
```

## 3. Categorías futuras

### Unitarias

- Lexer: cada token y cada error.
- Parser: precedencia, bloques y recuperación.
- Tipos: cada regla positiva y negativa.
- Diagnósticos: formato y ubicación.
- IR: verificador.
- Optimizador: conservación de semántica.
- Backend: generación y ejecución.

### Integración

Compilar y ejecutar programas completos, comparando salida, código de salida y
errores.

### Negativas

Cada código de diagnóstico debe tener al menos un caso que lo provoque y
compruebe la ubicación.

### Regresión

Cada error corregido se conserva como prueba.

### Diferenciales

Cuando exista un subconjunto compatible con Python, se compararán programas
equivalentes. Las diferencias intencionales se documentarán.

### Rendimiento

Se medirán por separado:

- Tiempo de compilación.
- Tiempo de ejecución.
- Memoria consumida.
- Tamaño de los ejecutables.
- Rendimiento del runtime.

No se usarán microbenchmarks como única evidencia.

## 4. Fixtures

Los ejemplos de `examples/` son la primera fuente de fixtures:

- `examples/valid/` debe compilar y ejecutar.
- `examples/invalid/` debe fallar con los códigos de `cases.toml`.
- `examples/runtime/` debe fallar en ejecución con los códigos de `cases.toml`.

`crates/pyzen-sema/tests/examples_harness.rs` valida automáticamente todos los
manifiestos, comprueba la coherencia con los encabezados `# Esperado:` y
detecta archivos huérfanos en `examples/invalid/`.

## 5. Reglas

- No se eliminan pruebas para ocultar errores.
- No se reduce la cobertura para hacer pasar una fase.
- No se declara una fase terminada con pruebas fallando.
- Las pruebas deben ser deterministas y no depender de la red.
- Las pruebas de runtime no deben depender del directorio de trabajo.
