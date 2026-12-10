# Pyzen

Pyzen es un lenguaje de programación con sintaxis de Python, tipado estático
obligatorio y compilación a ejecutables nativos. El compilador se implementa en
Rust y el backend previsto utiliza Cranelift.

> **Estado actual: primera entrega (Fase 0 + preparación de la Fase 1).**
> Todavía **no** existe un lexer, un parser, un comprobador de tipos ni un
> backend funcional. Los ejemplos de `examples/` describen el lenguaje
> especificado, no programas que el compilador pueda ejecutar hoy.

## Qué contiene esta entrega

- Especificación inicial del lenguaje y de su sistema de tipos.
- Gramática formal en EBNF.
- Catálogo de decisiones de diseño y decisiones pendientes.
- Ejemplos válidos, inválidos y de error en tiempo de ejecución.
- Workspace de Cargo con dos crates fundacionales reales y probadas:
  - `pyzen-source`: archivos fuente, spans y conversión de offsets a línea/columna.
  - `pyzen-diagnostics`: modelo estructurado de diagnósticos y renderizado en terminal.
- Sistema de pruebas, scripts reproducibles e integración continua.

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
docs/                      Especificación, gramática y decisiones
crates/pyzen-source/       Archivos fuente, spans y líneas
crates/pyzen-diagnostics/  Diagnósticos estructurados y renderizado
examples/                  Programas de ejemplo del lenguaje especificado
tests/                     Estrategia y futuros fixtures de integración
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
- [Decisiones pendientes y contradicciones](docs/pending-decisions.md)
- [Revisión de la Fase 0](docs/phase-0-review.md)

## Licencia

MIT. Consulta [LICENSE](LICENSE).
