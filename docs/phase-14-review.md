# Revisión de la Fase 14 — Pruebas completas y estabilidad

**Estado:** completada. Suite completa en verde y endurecimiento frente a entradas adversas.

## 1. Alcance implementado

Las categorías del plan maestro quedan cubiertas así:

| Categoría | Cobertura |
| --- | --- |
| Unitarias | Tests inline en cada crate (`lexer`, `parser`, `ast`, `sema`, `diagnostics`, `ir`, `opt`, `codegen`, `runtime`, `cli`). |
| Integración | `examples/` (30 válidos ejecutados como binarios nativos, 77 inválidos, 7 de runtime) y proyectos multimódulo reales en `pyzen-cli`. |
| Negativas | `examples/invalid/cases.toml`: código esperado **y** validación de que cada etiqueta del diagnóstico apunta a un rango ordenado dentro del fuente. |
| Regresión | Los 30 válidos, 77 inválidos y 7 de runtime se conservan como suite de conformidad; los límites nuevos del parser tienen tests propios. |
| Diferenciales | `crates/pyzen-codegen/tests/differential_python.rs` compara `stdout` y código de salida con CPython en todos los ejemplos válidos cuya semántica es compartida (29; `empty_tuple.pyzen` se excluye por usar `tuple[]`, sintaxis exclusiva de Pyzen). Se omite automáticamente si no hay `python3`. |
| Rendimiento | `scripts/bench.sh` mide por separado frontend, compilación nativa, tamaño del ejecutable, tiempo de ejecución y memoria pico. Línea base en `docs/performance.md`. |

## 2. Estabilidad y fuzzing

- `crates/pyzen-cli/tests/stability.rs`: PRNG determinista (sin dependencias
  externas) que ejercita el API público con:
  - todos los prefijos de todos los ejemplos del corpus,
  - 300 mutaciones por ejemplo (sustitución, inserción, borrado, duplicación y
    truncado, incluidos caracteres multibyte),
  - 2000 fuentes aleatorias.
- Invariantes comprobados en cada entrada: ninguna fase hace panic; toda
  etiqueta de diagnóstico está dentro del fuente y con `start <= end`; el
  diagnóstico siempre se puede renderizar; **si el frontend no reporta errores,
  la bajada a IR verificada siempre tiene éxito**.
- `pyzen-runtime`: estrés con handles e índices arbitrarios sobre la arena
  (listas y objetos) comprobando que nunca hace panic.

## 3. Fallo real encontrado y corregido

El fuzzing detectó desbordamientos de pila con entradas adversariales muy
anidadas o con cadenas de operadores gigantes (por ejemplo 5000 paréntesis,
50000 `and` o 50000 `not`):

- `pyzen-parser` ahora limita el anidamiento sintáctico a 64 niveles
  (expresiones, bloques y tipos) y las operaciones compuestas por instrucción a
  512 nodos, emitiendo `E1007` con ubicación exacta en lugar de recursar sin
  límite.
- Las cadenas unarias de `not`, `+` y `-` y el anidamiento de bloques se
  procesan de forma iterativa o con contador.
- Tests de regresión: `rejects_excessive_nesting_and_operator_chains_without_panicking`.

## 4. Verificación

- `cargo fmt --all -- --check`.
- `cargo clippy --workspace --all-targets -- -D warnings`.
- `cargo build --workspace`.
- `cargo test --workspace` (incluye fuzzing determinista, diferencial con
  CPython y ejecución nativa).

## 5. Limitaciones conocidas

- El fuzzing es por mutación determinista, no dirigido por cobertura (no se
  añade `cargo-fuzz`/libFuzzer para mantener el workspace sin dependencias
  pesadas y reproducible).
- La prueba diferencial cubre ejemplos de un archivo; los proyectos multimódulo
  se cubren con sus propias pruebas de integración.
- Las cifras de rendimiento son de una sola máquina y sirven para detectar
  regresiones, no como afirmación absoluta.
