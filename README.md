# Pyzen

Pyzen es un lenguaje de programación con sintaxis de Python, tipado estático
obligatorio y compilación a ejecutables nativos. El compilador se implementa en
Rust y el backend previsto utiliza Cranelift.

> **Estado actual: Hitos A y B completados (Fases 0 a 5 — Frontend completo y sistema de tipos).**
> El compilador ya dispone de lexer con indentación, AST, parser con
> recuperación de errores y comprobador estático de tipos y flujo (`pyzen-sema`),
> verificando automáticamente los ejemplos válidos e inválidos de `examples/`.
> Todavía **no** están implementados la IR propia (Fase 6), el backend Cranelift
> (Fase 7), el runtime nativo (Fase 8) ni la CLI `pyzen` (Fase 10).

## Qué contiene el repositorio

- Especificación del lenguaje 0.1, gramática formal EBNF y sistema de tipos con
  decisiones semánticas confirmadas.
- Suite de conformidad en `examples/` (28 programas válidos, 64 inválidos con
  código esperado en `cases.toml` y 7 casos de error en tiempo de ejecución).
- Workspace de Cargo con seis crates del frontend reales, sin dependencias
  externas y con `#![forbid(unsafe_code)]`:
  - `pyzen-source`: archivos fuente, spans y conversión de offsets a línea/columna.
  - `pyzen-diagnostics`: modelo estructurado de diagnósticos y renderizado en terminal.
  - `pyzen-lexer`: análisis léxico UTF-8, literales numéricos/cadenas y pila `INDENT`/`DEDENT`.
  - `pyzen-ast`: nodos sintácticos con `Span`.
  - `pyzen-parser`: parser por descenso recursivo, precedencia y recuperación de errores.
  - `pyzen-sema`: tipos estáticos, ámbitos, lectura verificada de globales, mutación de listas por índice, asignación definida y análisis de retornos.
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

## Licencia

MIT. Consulta [LICENSE](LICENSE).
