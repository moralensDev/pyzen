# Changelog

Todos los cambios relevantes de Pyzen se documentan en este archivo.

El formato sigue [Keep a Changelog](https://keepachangelog.com/es-ES/1.1.0/)
y el proyecto utiliza versionado semántico.

## [Unreleased]

### Añadido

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

- Consolidación arquitectónica del workspace (`pyzen-sema` une `types` y `sema`;
  `unsafe_code = "deny"` a nivel workspace con `#![forbid(unsafe_code)]` en todas
  las crates del frontend).
- Sincronización de `.github/workflows/ci.yml` para tomar la versión de Rust
  directamente de `rust-toolchain.toml`.

### Limitaciones conocidas

- Todavía no existen `pyzen-ir` (Fase 6), `pyzen-codegen` con Cranelift (Fase 7),
  `pyzen-runtime` (Fase 8) ni la CLI `pyzen` (Fase 10).
- Los ejemplos son verificados estáticamente por el frontend completo, pero aún
  no se compilan a ejecutables nativos.
