# Revisión de la sexta entrega (Fase 9 — Optimizaciones Conservadoras)

**Fecha:** 2026-12-14  
**Alcance ejecutado:** Fase 9 (`crates/pyzen-ir/src/opt.rs`, integración `OptLevel` `None`/`Speed` en `crates/pyzen-codegen`, y pruebas diferenciales `O0` frente a `O1`).  
**Siguiente fase en orden estricto:** Fase 10 — CLI `pyzen` y experiencia de desarrollo (`crates/pyzen-cli`).

---

## 1. Qué se implementó

1. **Optimizador conservador de IR (`crates/pyzen-ir/src/opt.rs`, `#![forbid(unsafe_code)]`):**
   - `OptLevel` (`None` para depuración `-O0`, `Speed` por defecto `-O1`), `OptStats` y `optimize_module(&mut IrModule, OptLevel)` con reverificación obligatoria mediante `verify_module` antes y después de optimizar.
   - **Propagación de constantes y reenvío store-to-load / carga redundante local:** propaga constantes en temporales, variables locales y globales en la entrada del módulo, y reutiliza valores cargados o almacenados previamente dentro del mismo bloque básico.
   - **Evaluación de constantes consciente de trampas:** evalúa aritmética entera (`checked_add`, `checked_sub`, `checked_mul`, `checked_neg`), división entera y módulo con semántica de piso de Python (`-7 // 2 == -4`, `-7 % 2 == 1`), flotantes, concatenación de cadenas, comparaciones y builtins puros (`len("niño") == 4`, `float(int)`, `int(float)` en rango, `str(int)`, `str(bool)`), dejando intacta cualquier expresión que provocaría `E6001` (división/módulo por cero) o `E6002` (desbordamiento `i64` o conversión `float -> int` fuera de rango).
   - **Simplificación algebraica exacta:** `x + 0 -> x`, `0 + x -> x`, `x - 0 -> x`, `x - x -> 0`, `x * 1 -> x`, `1 * x -> x`, `x * 0 -> 0`, `x // 1 -> x`, `x % 1 -> 0`, `s + "" -> s`, `"" + s -> s`, `not (not b) -> b`, y comparaciones reflexivas en dominios no flotantes (`a == a -> True`, preservando `f == f` en `float` por `NaN != NaN` IEEE-754).
   - **Eliminación local de subexpresiones comunes (CSE):** reutiliza cálculos deterministas y conmutativos dentro de cada bloque básico (`(a + b) + (b + a)` calcula `add.int` una sola vez).
   - **Simplificación de CFG:** plegado de saltos condicionales constantes (`br True/False -> jmp`), redirección de bloques trampolín vacíos, eliminación de bloques básicos inalcanzables y fusión de bloques lineales con único predecesor (colapsando cadenas `and`/`or` constantes).
   - **Eliminación de instrucciones muertas estrictamente puras (DCE):** barrido hacia atrás que elimina únicamente instrucciones sin efectos observables y sin posibilidad de trampa; jamás elimina `print`, `input`, llamadas a funciones, escrituras en memoria, indexación de listas ni aritmética capaz de disparar `E6001`–`E6005`.
   - Corrección adicional en `crates/pyzen-ir/src/lower.rs`: asignación perezosa del bloque `merge_bb` en `if/elif/else` para evitar bloques huérfanos cuando todas las ramas retornan tras condiciones con cortocircuito `and`/`or`.
2. **Niveles `O0` / `O1` en `crates/pyzen-codegen` (`#![forbid(unsafe_code)]`):**
   - Reexportación de `OptLevel` y `OptStats`, y funciones `compile_source_to_object_with_opt`, `write_source_object_file_with_opt`, `compile_source_to_executable_with_opt`, `compile_ir_to_object_with_opt` y `compile_ir_for_target_with_opt`.
   - Sincronización entre el pipeline de `pyzen-ir` y `opt_level` de Cranelift (`"none"` en `OptLevel::None` frente a `"speed"` en `OptLevel::Speed`).

---

## 2. Criterios de aceptación verificados

- [x] **Preservación al 100 % de la semántica:** pruebas diferenciales automáticas (`crates/pyzen-codegen/tests/differential_opt.rs`) compilan y ejecutan los **28 ejemplos válidos** y los **7 ejemplos de error en ejecución** en ambos niveles (`OptLevel::None` y `OptLevel::Speed`), comprobando identidad exacta byte a byte en código de salida, `stdout` y diagnósticos `stderr` (`E6001`–`E6003` con línea, columna y subrayado `^`).
- [x] **Conservación de efectos secundarios, trampas e IEEE-754:** verificado con llamadas cuyo retorno se ignora, mutaciones `xs[i] = ...`, comparaciones con `NaN` (`nan == nan` es `False`), división/módulo negativo en `int` y `float`, y expresiones muertas con trampa (`(10 // 0) * 0`, `i64::MAX + 1`, `-i64::MIN`, `xs[9]`, `range(0, 10, 0)`).
- [x] **Invarianza de errores de compilación:** los **64 casos inválidos** de `examples/invalid/cases.toml` fallan con exactamente los mismos códigos diagnósticos tanto en `OptLevel::None` como en `OptLevel::Speed`.
- [x] **Honestidad de rendimiento:** no se realizan afirmaciones comparativas frente a C/C++/Rust/Java sin benchmarks reproducibles.

---

## 3. Resultados de `./scripts/test.sh`

- `cargo fmt --all -- --check`: correcto.
- `cargo clippy --workspace --all-targets -- -D warnings`: 0 errores, 0 avisos.
- `cargo build --workspace`: compilación limpia de las 9 crates.
- `cargo test --workspace`: **107 pruebas ejecutadas, 107 correctas, 0 fallos** (incluidos doctests).
