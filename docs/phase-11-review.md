# Revisión de la octava entrega (Fase 11 — Biblioteca Estándar)

**Fecha:** 2026-12-18  
**Alcance ejecutado:** Fase 11 (ampliación de `pyzen-diagnostics`, `pyzen-sema`,
`pyzen-ir`, `pyzen-codegen`, `pyzen-runtime`, `pyzen-cli` y referencia completa
`docs/stdlib.md`).  
**Siguiente fase en orden estricto:** Fase 12 — Sistema de módulos y proyectos
multimódulo (`import`).

---

## 1. Qué se implementó

Se integraron de extremo a extremo **31 nuevas funciones tipadas** (39 funciones
en total junto a los 8 builtins fundacionales), cubriendo las 10 áreas exigidas
por la Fase 11 del Plan Maestro sin depender de Python:

1. **Consola (`stdout` / `stderr` / `stdin`):** `print`, `eprint` (monomorfizado
   para `int`, `float`, `bool`, `str`) e `input`.
2. **Conversiones y escalares Unicode:** `int`, `float`, `str`, `parse_int`,
   `parse_float`, `ord` y `chr` (manteniendo intacto `E0307` en `int("12")` y
   `float("1.0")`).
3. **Cadenas UTF-8 indexadas por escalares Unicode:** `str_trim`, `str_upper`,
   `str_lower`, `str_starts_with`, `str_ends_with`, `str_contains`, `str_find`,
   `str_replace`, `str_slice`, `str_split` y `str_join`.
4. **Listas dinámicas y tuplas:** `list_push`, `list_pop`, `list_concat`,
   `list_slice` y `tuple_to_list` en `arena.rs` (`#![forbid(unsafe_code)]`) con
   inferencia bidireccional de listas vacías `[]`.
5. **Matemáticas y agregación:** `abs(int|float)`, `min(T, T)`, `max(T, T)`,
   `sum(list[int]|list[float])`, `pow_int`, `pow_float`, `sqrt`, `floor`, `ceil`,
   `round` (*round-half-to-even* idéntico a Python 3), `clamp_int` y
   `clamp_float`.
6. **Manejo de errores:** nuevos códigos estables `E6006` (aserción fallida /
   pánico explícito) y `E6007` (valor/formato inválido en ejecución) con
   `assert_true(cond, msg)` y `panic(msg)`. Plantilla `tests/smoke_test.pyzen` de
   `pyzen new` actualizada para usar `assert_true`.
7. **Acceso básico a archivos:** `file_exists`, `read_file`, `write_file` y
   `append_file` con diagnósticos `E6005` en fallos de E/S.

---

## 2. Criterios de aceptación verificados

- [x] **Firmas 100 % tipadas sin incompatibilidades ocultas:** comprobado en
  `pyzen-sema` y en el verificador interno de IR (`verify_module`), manteniendo
  el 100 % de los 64 casos negativos de `examples/invalid/cases.toml`.
- [x] **Implementación nativa real y pruebas diferenciales `-O0` vs `-O1`:**
  verificado en `crates/pyzen-codegen/tests/stdlib_execution.rs` compilando y
  ejecutando binarios autónomos en `/tmp` con `env_clear()`, incluyendo los 17
  escenarios de error de ejecución (`E6002`, `E6003`, `E6005`, `E6006`, `E6007`).
- [x] **Documentación individual por función:** publicada en `docs/stdlib.md`.

---

## 3. Resultados de `./scripts/test.sh`

- `cargo fmt --all -- --check`: correcto.
- `cargo clippy --workspace --all-targets -- -D warnings`: 0 errores, 0 avisos.
- `cargo build --workspace`: compilación limpia de las 10 crates.
- `cargo test --workspace`: **119 pruebas ejecutadas, 119 correctas, 0 fallos**.
