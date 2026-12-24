# Pyzen

> **English readers / International compiler engineers:** See [**Technical Architecture & Language Overview (English)**](docs/TECHNICAL_OVERVIEW_EN.md) and [**Project Governance**](GOVERNANCE.md).

Pyzen es un lenguaje de programación con sintaxis de Python, tipado estático
obligatorio y compilación a ejecutables nativos. El compilador se implementa en
Rust y el backend previsto utiliza Cranelift.

> **Estado actual: Fases 0 a 18 completadas (Plan Maestro v0.1.0 completado en Linux `x86-64`) — Compilador AOT optimizador, CLI `pyzen`, Biblioteca Estándar, Módulos, Clases, Estabilidad, Editores, Distribución verificada `SHA-256` y Documentación final completa.**
> Ya puedes instalar Pyzen desde cero en cualquier equipo Linux `x86-64` con el
> paquete verificable `.tar.gz` ([docs/installation.md](docs/installation.md)),
> crear proyectos multimódulo con `pyzen.toml` y `pyzen.lock`
> ([docs/projects-guide.md](docs/projects-guide.md)), usar las 39 funciones
> tipadas de la biblioteca estándar ([docs/stdlib.md](docs/stdlib.md)), definir
> clases con campos tipados y `self` ([docs/classes.md](docs/classes.md)),
> trabajar desde VS Code ([docs/vscode-guide.md](docs/vscode-guide.md)) y
> compilar ejecutables nativos autónomos sin depender de Python ni de Rust.

## Qué contiene el repositorio

- Especificación del lenguaje 0.1, gramática formal EBNF, sistema de tipos con
  decisiones semánticas confirmadas y resumen ejecutivo en inglés
  ([docs/TECHNICAL_OVERVIEW_EN.md](docs/TECHNICAL_OVERVIEW_EN.md)).
- Gobernanza Open Source estricta ([GOVERNANCE.md](GOVERNANCE.md),
  [CONTRIBUTING.md](CONTRIBUTING.md), [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md),
  [SECURITY.md](SECURITY.md) y plantillas obligatorias de PR/Issues).
- Suite de conformidad en `examples/` (30 programas válidos, 77 inválidos con
  código esperado en `cases.toml`, 7 casos de error en tiempo de ejecución y el
  proyecto multimódulo `examples/projects/calculadora/`).
- Workspace de Cargo con diez crates reales (las nueve crates del compilador y CLI
  con `#![forbid(unsafe_code)]`, y `pyzen-runtime` aislando únicamente la frontera
  FFI `extern "C"`):
  - `pyzen-source`: archivos fuente, spans y conversión de offsets a línea/columna.
  - `pyzen-diagnostics`: modelo estructurado, renderizado en terminal (plano/ANSI) y serialización JSON RFC 8259.
  - `pyzen-lexer`: análisis léxico UTF-8, literales numéricos/cadenas y pila `INDENT`/`DEDENT`.
  - `pyzen-ast`: nodos sintácticos con `Span`.
  - `pyzen-parser`: parser por descenso recursivo, precedencia y recuperación de errores.
  - `pyzen-sema`: tipos estáticos, ámbitos, clases (campos, métodos, `self`), resolución de grafos multimódulo (`import` / `from ... import ...`), detección de ciclos (`E2010`), visibilidad privada `_` (`E2011`), lectura verificada de globales, mutación de listas por índice, asignación definida y análisis de retornos.
  - `pyzen-ir`: representación intermedia CFG monomórfica, traducción desde el AST tipado, optimizador conservador (`OptLevel::None` / `OptLevel::Speed`: propagación/plegado de constantes consciente de trampas, simplificación algebraica, CSE local, simplificación de CFG y DCE pura), impresor textual y verificador interno (`E4001`–`E4003`).
  - `pyzen-codegen`: backend Cranelift (`0.121.2`) completo con soporte `O0`/`O1` y enlazador de ejecutables nativos autónomos (`E5001`–`E5003`).
  - `pyzen-runtime`: biblioteca estática (`libpyzen_runtime.a`) con arena segura de handles de 64 bits (`E6004`), objetos de clase y biblioteca estándar completa (cadenas UTF-8, listas dinámicas, tuplas, `range`, matemáticas, aserciones `E6006`, validaciones de valor `E6007` y archivos/consola `E6005`) con diagnósticos de ejecución `E6001`–`E6007`.
  - `pyzen-cli`: ejecutable de terminal `pyzen` (`--version`, `check`, `build`, `run`, `new`, `test`, `clean`, `doctor`) con soporte `pyzen.toml`, dependencias locales `[dependencies]` (`E2012`), `pyzen.lock`, caché incremental `build/.pyzen-cache`, `--emit-ir`, `-O0`/`-O1` y diagnósticos por módulo en texto, ANSI o JSON.
- Sistema de pruebas unitarias y de conformidad, scripts reproducibles e integración continua.

## Requisitos

- Linux x86-64 (primera plataforma objetivo).
- `rustup` con la toolchain fijada en `rust-toolchain.toml` (Rust 1.99.1).
- Componentes `rustfmt` y `clippy`.

Instalación de Rust desde cero:

```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y \
  --profile minimal --default-toolchain 1.99.1 \
  --component rustfmt --component clippy
source "$HOME/.cargo/env"
```

> **Si `cargo build` se queja de una versión antigua de `rustc`** (por ejemplo
> 1.75.0 instalada por el sistema): comprueba `which -a rustc`. `~/.cargo/bin`
> debe aparecer antes que `/usr/bin`. Añade al inicio de tu shell:
> `export PATH="$HOME/.cargo/bin:$PATH"`. El proyecto fija la toolchain en
> `rust-toolchain.toml`, pero un `rustc` del sistema puede tener prioridad por
> el orden de `PATH`.

## Compilar y probar

```bash
# Compilar todo el workspace.
cargo build --workspace

# Ejecutar todas las pruebas.
cargo test --workspace

# Comprobaciones de calidad completas (formato, Clippy, pruebas y build).
./scripts/test.sh
```

## Uso rápido de la CLI `pyzen`

```bash
# Verificar el entorno nativo (runtime + enlazador del sistema)
./target/debug/pyzen doctor

# Crear, comprobar, probar, compilar y ejecutar un proyecto nuevo
./target/debug/pyzen new mi_proyecto
cd mi_proyecto
../target/debug/pyzen check
../target/debug/pyzen test
../target/debug/pyzen build
./build/mi_proyecto
```

Consulta la guía completa de comandos y opciones en [docs/cli.md](docs/cli.md).

Si `cargo` no está en `PATH`:

```bash
export PATH="$HOME/.cargo/bin:$PATH"
```

## Estructura del repositorio

```text
Cargo.toml                 Workspace de Cargo
rust-toolchain.toml        Toolchain reproducible
docs/                      Especificación, gramática, ADRs y revisiones
crates/pyzen-source/       Archivos fuente, spans y líneas
crates/pyzen-diagnostics/  Diagnósticos estructurados y renderizado
crates/pyzen-lexer/        Lexer con pila de indentación y literales
crates/pyzen-ast/          Árbol de sintaxis abstracta (AST)
crates/pyzen-parser/       Parser recursivo con recuperación de errores
crates/pyzen-sema/         Tipos estáticos, ámbitos y análisis de flujo
crates/pyzen-ir/           IR propia con bloques básicos y verificador interno
crates/pyzen-codegen/      Backend Cranelift y enlazador de ejecutables
crates/pyzen-runtime/      Runtime nativo estático y arena de memoria
crates/pyzen-cli/          Interfaz de línea de comandos `pyzen` y gestor de proyectos
editors/vscode-pyzen/      Extensión de VS Code (sintaxis, diagnósticos, comandos)
editors/pycharm-pyzen/     Bundle TextMate e instalador para PyCharm
examples/                  Suite de conformidad del lenguaje (valid/invalid/runtime)
tests/                     Estrategia de pruebas y futuros fixtures nativos
scripts/                   Build y comprobaciones reproducibles
.github/workflows/         Integración continua
```

## Documentación

Consulta el [**Índice general de documentación (`docs/INDEX.md`)**](docs/INDEX.md) para acceder a todos los manuales, especificaciones, ADRs y revisiones de fase.

### Los 9 manuales y guías oficiales

1. [Manual del lenguaje](docs/language-manual.md) ([especificación formal](docs/language-spec.md))
2. [Manual del compilador](docs/compiler-architecture.md)
3. [Guía de instalación, actualización y verificación](docs/installation.md)
4. [Guía de proyectos (`pyzen new`, `pyzen.toml`, `pyzen test`)](docs/projects-guide.md)
5. [Referencia de la CLI `pyzen`](docs/cli.md)
6. [Referencia de la biblioteca estándar](docs/stdlib.md)
7. [Guía de VS Code](docs/vscode-guide.md) ([integración con PyCharm](editors/pycharm-pyzen/README.md))
8. [Guía de contribución](docs/contributing-guide.md) ([resumen en `CONTRIBUTING.md`](CONTRIBUTING.md))
9. [Guía de compatibilidad con Python](docs/compatibility.md)

### Referencias adicionales y revisiones

- [Notas de versión v0.1.0](docs/release-notes-v0.1.0.md)
- [Módulos y paquetes (`pyzen.lock`)](docs/modules.md) · [Clases y POO](docs/classes.md) · [Gramática EBNF](docs/grammar.md) · [Sistema de tipos](docs/type-system.md)
- [Modelo de memoria](docs/memory-model.md) · [Runtime](docs/runtime.md) · [Diagnósticos](docs/diagnostics.md) · [Rendimiento](docs/performance.md)
- [Roadmap](docs/roadmap.md) · [Decisiones de diseño (ADRs)](docs/decisions.md) · [Decisiones confirmadas](docs/pending-decisions.md)
- Revisiones por fase: [Fase 0](docs/phase-0-review.md) · [Fases 2-5](docs/phase-5-review.md) · [Fase 6](docs/phase-6-review.md) · [Fase 7](docs/phase-7-review.md) · [Fase 8](docs/phase-8-review.md) · [Fase 9](docs/phase-9-review.md) · [Fase 10](docs/phase-10-review.md) · [Fase 11](docs/phase-11-review.md) · [Fase 12](docs/phase-12-review.md) · [Fase 13](docs/phase-13-review.md) · [Fase 14](docs/phase-14-review.md) · [Fase 15](docs/phase-15-review.md) · [Fase 16](docs/phase-16-review.md) · [Fase 17](docs/phase-17-review.md) · [Fase 18](docs/phase-18-review.md)
- [Technical Overview (English)](docs/TECHNICAL_OVERVIEW_EN.md) · [Estrategia Open Source y difusión técnica](docs/OPEN_SOURCE_STRATEGY_AND_OUTREACH.md)

## Licencia

MIT. Consulta [LICENSE](LICENSE).
