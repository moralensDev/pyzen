# Pyzen

> **English readers / International compiler engineers:** See [**Technical Architecture & Language Overview (English)**](docs/TECHNICAL_OVERVIEW_EN.md) and [**Project Governance**](GOVERNANCE.md).

Pyzen es un lenguaje de programación con sintaxis de Python, tipado estático
obligatorio y compilación a ejecutables nativos. El compilador se implementa en
Rust y el backend previsto utiliza Cranelift.

> **Estado actual: Fases 0 a 7 completadas (Frontend completo, IR verificada y Backend Cranelift emitiendo archivos objeto `.o`).**
> El compilador dispone de diagnósticos estructurados (terminal, ANSI y JSON),
> lexer con indentación, AST, parser con recuperación, comprobador estático de
> tipos y flujo (`pyzen-sema`), representación intermedia CFG con verificador
> (`pyzen-ir`) y backend nativo Cranelift (`pyzen-codegen`) generando archivos
> objeto `.o` reales y probados en CPU para tipos primitivos (`int`, `float`,
> `bool`, `None`), funciones, recursión y flujo de control.
> Todavía **no** están implementados el runtime nativo completo con arena y
> enlazado autónomo (Fase 8), las optimizaciones (Fase 9) ni la CLI `pyzen` (Fase 10).

## Qué contiene el repositorio

- Especificación del lenguaje 0.1, gramática formal EBNF, sistema de tipos con
  decisiones semánticas confirmadas y resumen ejecutivo en inglés
  ([docs/TECHNICAL_OVERVIEW_EN.md](docs/TECHNICAL_OVERVIEW_EN.md)).
- Gobernanza Open Source estricta ([GOVERNANCE.md](GOVERNANCE.md),
  [CONTRIBUTING.md](CONTRIBUTING.md), [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md),
  [SECURITY.md](SECURITY.md) y plantillas obligatorias de PR/Issues).
- Suite de conformidad en `examples/` (28 programas válidos, 64 inválidos con
  código esperado en `cases.toml` y 7 casos de error en tiempo de ejecución).
- Workspace de Cargo con ocho crates reales con `#![forbid(unsafe_code)]` (las
  siete primeras sin dependencias externas; `pyzen-codegen` sobre Cranelift):
  - `pyzen-source`: archivos fuente, spans y conversión de offsets a línea/columna.
  - `pyzen-diagnostics`: modelo estructurado, renderizado en terminal (plano/ANSI) y serialización JSON RFC 8259.
  - `pyzen-lexer`: análisis léxico UTF-8, literales numéricos/cadenas y pila `INDENT`/`DEDENT`.
  - `pyzen-ast`: nodos sintácticos con `Span`.
  - `pyzen-parser`: parser por descenso recursivo, precedencia y recuperación de errores.
  - `pyzen-sema`: tipos estáticos, ámbitos, lectura verificada de globales, mutación de listas por índice, asignación definida y análisis de retornos.
  - `pyzen-ir`: representación intermedia CFG monomórfica, traducción desde el AST tipado, impresor textual y verificador interno (`E4001`–`E4003`).
  - `pyzen-codegen`: backend Cranelift (`0.121.2`) que traduce `pyzen-ir` verificada a archivos objeto nativos `.o` con aritmética `i64` comprobada (`E6001`/`E6002`).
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

## Compilar y probar

```bash
# Compilar todo el workspace.
cargo build --workspace

# Ejecutar todas las pruebas.
cargo test --workspace

# Comprobaciones de calidad completas (formato, Clippy, pruebas y build).
./scripts/test.sh
```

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
crates/pyzen-codegen/      Backend Cranelift y emisión de archivos objeto (.o)
examples/                  Suite de conformidad del lenguaje (valid/invalid/runtime)
tests/                     Estrategia de pruebas y futuros fixtures nativos
scripts/                   Build y comprobaciones reproducibles
.github/workflows/         Integración continua
```

## Documentación

- [Especificación del lenguaje](docs/language-spec.md)
- [Gramática formal](docs/grammar.md)
- [Sistema de tipos](docs/type-system.md)
- [Arquitectura del compilador](docs/compiler-architecture.md)
- [Modelo de memoria](docs/memory-model.md)
- [Runtime](docs/runtime.md)
- [Diagnósticos](docs/diagnostics.md)
- [Compatibilidad con Python](docs/compatibility.md)
- [Roadmap](docs/roadmap.md)
- [Decisiones de diseño](docs/decisions.md)
- [Decisiones pendientes y confirmadas](docs/pending-decisions.md)
- [Revisión de la Fase 0](docs/phase-0-review.md)
- [Revisión de las Fases 2-5 (Frontend y Tipos)](docs/phase-5-review.md)
- [Revisión de la Fase 6 e integración JSON/Open Source](docs/phase-6-review.md)
- [Revisión de la Fase 7 (Backend Cranelift)](docs/phase-7-review.md)
- [Technical Overview (English)](docs/TECHNICAL_OVERVIEW_EN.md)
- [Estrategia Open Source y difusión técnica](docs/OPEN_SOURCE_STRATEGY_AND_OUTREACH.md)

## Licencia

MIT. Consulta [LICENSE](LICENSE).
