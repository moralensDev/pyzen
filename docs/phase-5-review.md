# Revisión de la segunda entrega (Fases 2 a 5 — Frontend y Tipos)

**Fecha:** 2026-12-09  
**Alcance ejecutado:** puntos de atención de arquitectura/semántica + integración
de diagnósticos (Fase 2) + Lexer (Fase 3) + AST y Parser (Fase 4) + Sistema de
tipos y análisis semántico (Fase 5).  
**No ejecutado todavía:** IR propia (Fase 6), backend Cranelift (Fase 7), runtime
y enlazado nativo (Fase 8), optimizador (Fase 9) y CLI `pyzen` (Fase 10).

---

## 1. Qué se implementó

### 1.1. Puntos de atención arquitectónicos y semánticos

1. **Repositorio Git e historial limpio:** inicialización de Git en la rama
   `main` conservando el commit base intacto de las Fases 0 y 1 antes de
   incorporar los nuevos cambios en commits atómicos por fase.
2. **Política de `unsafe` escalable:** cambio de `unsafe_code = "forbid"` a
   `unsafe_code = "deny"` en el `Cargo.toml` raíz, añadiendo
   `#![forbid(unsafe_code)]` explícito en las seis crates del frontend para
   mantener seguridad total en el compilador puro sin bloquear el futuro runtime
   nativo.
3. **Sincronización de CI con `rust-toolchain.toml`:** actualización de
   `.github/workflows/ci.yml` para evitar divergencia de versión duplicada.
4. **Consolidación de crates:** unión de representación de tipos y análisis
   semántico en `pyzen-sema` (y planificación de `pyzen-codegen` unificado con
   enlazado en fases 7-8).
5. **Confirmación y flexibilización de decisiones semánticas de Pyzen 0.1:**
   - `range` admite 1, 2 o 3 argumentos enteros (`ADR-0017`).
   - Lectura segura de variables globales en funciones con verificación estática
     transitiva de asignación definida en llamadas de nivel superior (`ADR-0010`).
   - Mutación en sitio por índice sobre listas `xs[i] = valor` (`ADR-0016`).

### 1.2. Crates implementadas

- `crates/pyzen-lexer`:
  - Reconocimiento de identificadores, palabras clave activas y palabras
    reservadas de Python, literales enteros (`dec`, `0x`, `0o`, `0b` con `_` y
    rango `i64`), flotantes `f64`, cadenas con escapes y comentarios.
  - Manejo de BOM UTF-8, `LF`, `CRLF` y rechazo de `CR` aislado (`E0007`).
  - Continuación implícita dentro de `()` y `[]` y pila de indentación
    (`NEWLINE`, `INDENT`, `DEDENT`, `EOF`, `E0002`, `E0006`).
- `crates/pyzen-ast`:
  - Nodos inmutables con `Span` exacto para declaraciones, asignaciones simples
    e indexadas, bloques, funciones, expresiones y anotaciones de tipo.
- `crates/pyzen-parser`:
  - Descenso recursivo respetando toda la jerarquía de precedencia de
    `docs/grammar.md`.
  - Diagnóstico específico de construcciones Python no admitidas en 0.1 (`E1007`),
    comparaciones encadenadas (`E1003`), destinos de asignación inválidos
    (`E1006`) y anotaciones faltantes (`E1005`), con recuperación por línea y
    bloque.
- `crates/pyzen-sema`:
  - Sistema de tipos estructural (`int`, `float`, `bool`, `str`, `None`,
    `list[T]`, `tuple[...]`, `range` y centinela `Error`).
  - Resolución en múltiples pasadas: firmas de funciones con referencias hacia
    adelante, ejecución simbólica de nivel superior, cuerpos de función,
    propagación contextual para listas vacías `[]` y verificación transitiva de
    lecturas globales.
  - Análisis de flujo conservador para asignación definida (`E2003`), rutas de
    retorno (`E2007`) y código inalcanzable (`W2001`).

---

## 2. Archivos creados o modificados

### Creados

- `crates/pyzen-lexer/Cargo.toml`
- `crates/pyzen-lexer/src/lib.rs`
- `crates/pyzen-lexer/src/token.rs`
- `crates/pyzen-lexer/src/scanner.rs`
- `crates/pyzen-lexer/tests/lexer_examples.rs`
- `crates/pyzen-ast/Cargo.toml`
- `crates/pyzen-ast/src/lib.rs`
- `crates/pyzen-parser/Cargo.toml`
- `crates/pyzen-parser/src/lib.rs`
- `crates/pyzen-parser/src/parser.rs`
- `crates/pyzen-parser/tests/parser_examples.rs`
- `crates/pyzen-sema/Cargo.toml`
- `crates/pyzen-sema/src/lib.rs`
- `crates/pyzen-sema/src/types.rs`
- `crates/pyzen-sema/src/checker.rs`
- `crates/pyzen-sema/tests/examples_harness.rs`
- `examples/valid/global_read.pyzen`
- `examples/invalid/global_unbound_in_call.pyzen`
- `examples/invalid/invalid_assignment_target.pyzen`
- `examples/invalid/list_index_assign_type.pyzen`
- `examples/invalid/tuple_index_assign.pyzen`
- `docs/phase-5-review.md`

### Modificados

- `Cargo.toml`, `Cargo.lock`, `.github/workflows/ci.yml`
- `crates/pyzen-source/src/lib.rs`, `crates/pyzen-diagnostics/src/lib.rs`
- `README.md`, `CHANGELOG.md`, `tests/README.md`, `examples/README.md`
- `docs/decisions.md`, `docs/pending-decisions.md`, `docs/language-spec.md`,
  `docs/grammar.md`, `docs/type-system.md`, `docs/memory-model.md`,
  `docs/compiler-architecture.md`, `docs/compatibility.md`,
  `docs/diagnostics.md`, `docs/roadmap.md`
- `examples/valid/lists.pyzen`, `examples/valid/range_variable.pyzen`,
  `examples/invalid/range_extra_args.pyzen`, `examples/invalid/cases.toml`

---

## 3. Comandos ejecutados y resultados

Ejecutados en `/home/alens-james/pyzen-ecosystem`:

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo build --workspace
./scripts/test.sh
```

Resultados verificados:

- `cargo fmt --all -- --check`: sin diferencias.
- `cargo clippy --workspace --all-targets -- -D warnings`: 0 errores, 0 avisos.
- `cargo test --workspace`: **83 pruebas ejecutadas, 83 correctas, 0 fallos**
  (unitarias, integración, harness de conformidad sobre `examples/` y doctests).
- `cargo build --workspace`: compilación limpia de las 6 crates.

---

## 4. Criterios de aceptación cumplidos

- **Fase 2 (Diagnósticos en frontend):** ubicación exacta, sin pánicos internos,
  códigos estables verificados por pruebas en todas las fases del frontend.
- **Fase 3 (Lexer):** pruebas por categoría de token, detección de literales y
  caracteres inválidos, pila de indentación coherente con espacios/tabs/saltos.
- **Fase 4 (Parser y AST):** AST para todos los ejemplos válidos y de runtime,
  diagnósticos precisos para inválidos, precedencia probada y recuperación entre
  instrucciones independientes.
- **Fase 5 (Sistema de tipos):** incompatibilidades detectadas estáticamente,
  inferencia local segura, tipos fijos, ámbitos locales y lectura verificada de
  globales, firmas comprobadas y cobertura completa de los 28 casos válidos,
  64 casos inválidos y 7 casos de runtime.

---

## 5. Limitaciones restantes y próximos pasos

- Pyzen todavía no genera código máquina ni ejecutables nativos.
- La salida de diagnósticos aún no incluye formato JSON ni colores ANSI
  (previstos para la CLI en Fase 10 y soporte de editores en Fase 15).
- **Siguiente paso recomendado:** implementar `pyzen-ir` (Fase 6) con bloques
  básicos, representación textual y verificador interno a partir del AST y del
  `SemanticModel` producido por `pyzen-sema`.
