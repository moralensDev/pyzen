# Revisión de la primera entrega

**Fecha:** 2026-10-25  
**Alcance ejecutado:** Fase 0 (especificación) + preparación de la Fase 1
(workspace de Rust y sistema de pruebas).  
**No ejecutado:** lexer, parser, sistema de tipos, IR, backend, runtime, CLI.

## 1. Qué se ha implementado

### 1.1. Fase 0 — Especificación

- Especificación del lenguaje en `docs/language-spec.md`.
- Gramática formal EBNF en `docs/grammar.md`.
- Reglas de tipos, inferencia, ámbitos, asignación definida y retornos en
  `docs/type-system.md`.
- Modelo de memoria propuesto (arena) en `docs/memory-model.md`.
- Contrato del runtime en `docs/runtime.md`.
- Sistema de diagnósticos y catálogo de códigos en `docs/diagnostics.md`.
- Arquitectura del compilador en `docs/compiler-architecture.md`.
- Compatibilidad con Python y diferencias intencionales en
  `docs/compatibility.md`.
- Roadmap y estado de fases en `docs/roadmap.md`.
- Plan de soporte de editores en `docs/editor-support.md`.
- Decisiones de diseño (ADR) en `docs/decisions.md`.
- Contradicciones y decisiones pendientes en `docs/pending-decisions.md`.
- Ejemplos válidos, inválidos y de error de runtime en `examples/`.

### 1.2. Fase 1 — Workspace y pruebas

- Workspace de Cargo con dos crates reales:
  - `pyzen-source`: `SourceFile`, `Span`, `LineIndex`, `LineCol`.
  - `pyzen-diagnostics`: `Diagnostic`, `Severity`, `Label`, catálogo de códigos
    y renderizado en terminal.
- Toolchain fijada en `rust-toolchain.toml`.
- Perfiles de desarrollo y release en `Cargo.toml`.
- Lints de workspace (`unsafe_code = "forbid"`, `missing_docs = "warn"`,
  `clippy::all = "warn"`).
- Pruebas unitarias y de integración.
- Scripts `scripts/build.sh` y `scripts/test.sh`.
- Workflow de CI `.github/workflows/ci.yml`.
- README, CONTRIBUTING, CHANGELOG y LICENSE.

## 2. Archivos creados

```text
Cargo.toml
Cargo.lock
rust-toolchain.toml
rustfmt.toml
.gitignore
README.md
CONTRIBUTING.md
CHANGELOG.md
LICENSE
.github/workflows/ci.yml
docs/language-spec.md
docs/grammar.md
docs/type-system.md
docs/compiler-architecture.md
docs/memory-model.md
docs/runtime.md
docs/diagnostics.md
docs/compatibility.md
docs/roadmap.md
docs/editor-support.md
docs/decisions.md
docs/pending-decisions.md
docs/phase-0-review.md
examples/README.md
examples/valid/*.pyzen
examples/invalid/*.pyzen
examples/invalid/cases.toml
examples/runtime/*.pyzen
examples/runtime/cases.toml
crates/pyzen-source/Cargo.toml
crates/pyzen-source/src/lib.rs
crates/pyzen-source/src/span.rs
crates/pyzen-source/src/line_index.rs
crates/pyzen-source/src/source.rs
crates/pyzen-source/tests/source_file.rs
crates/pyzen-diagnostics/Cargo.toml
crates/pyzen-diagnostics/src/lib.rs
crates/pyzen-diagnostics/src/code.rs
crates/pyzen-diagnostics/src/diagnostic.rs
crates/pyzen-diagnostics/src/render.rs
crates/pyzen-diagnostics/tests/render.rs
tests/README.md
scripts/build.sh
scripts/test.sh
```

No se modificó ningún archivo previo del proyecto porque el directorio solo
contenía `PLAN_MAESTRO.md` y `Plan_maestro_Pyzen.md`.

## 3. Contradicciones del plan

Detalle completo en `docs/pending-decisions.md`. Resumen:

| ID | Contradicción | Resolución |
| --- | --- | --- |
| C-01 | El plan menciona `PLAN_MAESTRO_PYZEN.md`; el archivo es `Plan_maestro_Pyzen.md` | Se leyó el archivo real |
| C-02 | La primera entrega del plan pide lexer/parser; `PLAN_MAESTRO.md` pide solo Fase 0 + preparación de Fase 1 | Se siguió `PLAN_MAESTRO.md`; lexer/parser quedan para fases 3/4 |
| C-03 | "Superset de Python" frente a subconjunto tipado | Se documenta como subconjunto tipado |
| C-04 | El alcance incluye listas/tuplas; el backend empieza por primitivos | Se separa "especificado" de "implementado" |
| C-05 | Se pide definir excepciones; no están en el alcance inicial | Sin excepciones de usuario en 0.1 |
| C-06 | Se pide definir memoria en Fase 0; la decisión se pide en Fase 8 | Arena propuesta para 0.1 |
| C-07 | `None` como tipo frente a `NoneType` y opcionales | Tipo unitario, sin opcionales |
| C-08 | `tests/` raíz no lo ejecuta Cargo en un workspace virtual | Pruebas en cada crate; raíz para fixtures futuros |
| C-09 | `pyzen test` es ambiguo | Se pospone a Fase 10/12 |
| C-10 | No se especifica licencia | MIT propuesta |
| C-11 | Idioma de diagnósticos no especificado | Español propuesto |
| C-12 | La estructura propone `pyzen/`; el directorio es `pyzen-ecosystem/` | Se usa el directorio actual |
| C-13 | Se propone `examples/classes.pyzen`; clases son Fase 13 | No se crea todavía |
| C-14 | Se pide un programa analizable sin parser | Los ejemplos son la base; la prueba llega con el parser |

## 4. Criterios de aceptación

### 4.1. Fase 0

- [x] Existe una especificación escrita.
- [x] Existe una gramática documentada.
- [x] Cada construcción admitida tiene ejemplos.
- [x] Las restricciones de tipos están documentadas.
- [x] Las características excluidas están identificadas.
- [x] No hay contradicciones conocidas entre gramática y ejemplos.
- [x] Las contradicciones del plan están registradas.

### 4.2. Fase 1

| Criterio | Comando | Resultado |
| --- | --- | --- |
| Build del workspace | `cargo build --workspace` | Correcto |
| Pruebas del workspace | `cargo test --workspace` | 47 pruebas correctas |
| Formato | `cargo fmt --all -- --check` | Correcto |
| Clippy | `cargo clippy --workspace --all-targets -- -D warnings` | Sin avisos |
| CI | `.github/workflows/ci.yml` | Configurado con las mismas comprobaciones |
| Instalación | README | Documentada para rustup y toolchain fijada |

## 5. Comandos ejecutados y resultados

Todos los comandos se ejecutaron realmente en
`/home/alens-james/pyzen-ecosystem`.

```text
rustc --version
cargo --version
rustfmt --version
cargo clippy --version
```

Resultado inicial: `cargo`, `rustfmt` y `clippy` no estaban disponibles en
`PATH`. Se instaló la toolchain con `rustup-init` (perfil mínimo, componentes
`rustfmt` y `clippy`) y se fijó la versión 1.99.1.

```text
cargo fmt --all
cargo check --workspace --all-targets
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all -- --check
cargo build --workspace
./scripts/test.sh
```

Resultados:

- `cargo check --workspace --all-targets`: correcto.
- `cargo test --workspace`: 47 pruebas correctas, 0 fallos.
  - `pyzen-source`: 21 unitarias + 4 de integración + 1 doctest.
  - `pyzen-diagnostics`: 17 unitarias + 3 de integración + 1 doctest.
- `cargo clippy --workspace --all-targets -- -D warnings`: sin avisos.
- `cargo fmt --all -- --check`: correcto.
- `cargo build --workspace`: correcto.
- `./scripts/test.sh`: correcto (formato, Clippy, pruebas y build).

También se validaron los manifiestos de ejemplos con Python:

```text
valid: 27 archivos, sin encabezados de error
invalid: 60 casos, 60 archivos, sin huérfanos, códigos válidos
runtime: 7 casos, 7 archivos, sin huérfanos, códigos válidos
```

## 6. Pruebas añadidas

### `pyzen-source`

- Spans: construcción, longitud, contención, unión, formato y rechazo de rangos
  invertidos.
- Líneas: archivo vacío, una línea, varias líneas, salto final, CRLF, Unicode,
  offsets fuera de rango y límites de carácter.
- `SourceFile`: nombre, texto, span, slicing, línea/columna, archivo vacío,
  clon y `Debug` sin volcar el texto completo.
- Integración: posición Unicode, CRLF, offsets dentro de caracteres multibyte y
  clones.

### `pyzen-diagnostics`

- Códigos: formato, comparación y prefijos del catálogo.
- Diagnósticos: construcción, etiquetas primarias/secundarias, notas, ayuda,
  severidades y ausencia de etiqueta primaria.
- Renderizado: error completo, etiquetas múltiples en la misma línea, Unicode,
  CRLF, etiquetas multilínea, notas/ayuda sin etiquetas, span vacío, spans fuera
  de rango, tabuladores y números de línea de varios dígitos.
- Integración: error de tipo completo, varios diagnósticos y datos
  estructurados.

## 7. Limitaciones que permanecen

- No hay lexer.
- No hay parser ni AST.
- No hay comprobador de tipos.
- No hay IR ni verificador.
- No hay backend Cranelift.
- No hay runtime ni enlazador.
- No hay CLI `pyzen`.
- No hay biblioteca estándar.
- No hay módulos, clases, excepciones ni editores.
- Los ejemplos no son ejecutables.
- El renderizador de diagnósticos no tiene color, JSON ni etiquetas multilínea
  completas.
- El ancho de columnas usa escalares Unicode, no ancho de pantalla; caracteres
  anchos o combinados pueden desalinear.
- La arena de memoria es una propuesta, no una implementación.
- Varias decisiones semánticas están pendientes de confirmación.

## 8. Qué queda pendiente antes de avanzar

1. Confirmar o ajustar las decisiones pendientes de
   `docs/pending-decisions.md`, especialmente:
   - conversiones implícitas,
   - ámbito y acceso a globales,
   - modelo de memoria,
   - excepciones,
   - semántica de enteros,
   - mutabilidad de listas,
   - formas de `range`.
2. Completar la Fase 2 integrando diagnósticos con el lexer.
3. Implementar el lexer (Fase 3) con pruebas de indentación y UTF-8.
4. Implementar el AST y el parser (Fase 4).
5. Implementar el sistema de tipos (Fase 5).

No se declara terminada ninguna fase posterior a la Fase 1. La Fase 2 está
parcialmente preparada, pero no cumple aún sus criterios de aceptación
completos.

## 9. Honestidad sobre el estado

- No se afirma que Pyzen compile programas.
- No se afirma que los ejemplos se ejecuten.
- No se afirma que exista un backend.
- No se afirma que la memoria esté gestionada con liberación.
- No se afirma compatibilidad completa con Python.
- No se afirma que la Fase 2 esté terminada.

La base es compilable, está formateada, pasa Clippy y tiene pruebas reales. Eso
es lo que se puede verificar en esta entrega.
