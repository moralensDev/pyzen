# Revisión de la cuarta entrega (Fase 7 — Backend Cranelift)

**Fecha:** 2026-12-13  
**Alcance ejecutado:** Fase 7 (`crates/pyzen-codegen`) — Traducción de
`pyzen-ir` a Cranelift CLIF y generación de archivos objeto nativos `.o`.  
**Siguiente fase en orden estricto:** Fase 8 — Runtime de arena y enlazado de
ejecutables nativos (`pyzen-runtime` + extensión de `pyzen-codegen`).

---

## 1. Qué se implementó

Siguiendo estrictamente la estrategia de la sección 11 de `Plan_maestro_Pyzen.md`
(*comenzar con tipos primitivos y funciones numéricas antes de cadenas complejas
y colecciones*), `pyzen-codegen` implementa:

1. **Dependencias estables de Cranelift (`0.121.2`) sin `unsafe`:**
   `cranelift-codegen`, `cranelift-frontend`, `cranelift-module`,
   `cranelift-object`, `cranelift-native` y `target-lexicon = "0.13.6"`,
   conservando `#![forbid(unsafe_code)]` en `crates/pyzen-codegen/src/lib.rs`
   (`ADR-0021`).
2. **Puerta obligatoria de verificación previa:** `compile_ir_to_object` y
   `compile_ir_for_target` ejecutan siempre `pyzen_ir::verify_module` antes de
   invocar a Cranelift (rechazando IR inválida con `E4001`–`E4003`) y
   `check_backend_restrictions` (emitiendo `E5001` limpio para `str`, `list[T]`,
   `tuple[...]` y `range`, pendientes del runtime de arena de la Fase 8).
3. **Representación nativa y ABI sin colisiones:**
   - `int` -> `I64`, `float` -> `F64`, `bool` -> `I8`, `None`/`unit` -> `I8` (`void`
     en `pyzen_module_init`).
   - *Mangling* de funciones de usuario (`pyzen_fn_<nombre>`) y slots globales
     en `.bss` (`pyzen_global_<id>_<nombre>`) para evitar colisiones con `main`
     o `libc`.
   - Convención de llamadas estándar de la plataforma (`isa.default_call_conv()`,
     System V AMD64 en Linux `x86-64`) con código independiente de posición
     (`is_pic = true`).
4. **Semántica aritmética y de trampas fiel al 100 %:**
   - Suma, resta, multiplicación y negación `i64` con detección exacta de
     desbordamiento (`E6002`) y llamada fría a `pyzen_rt_trap_overflow(line, col)`.
   - División real `int / int -> float`, división de piso `//` hacia $-\infty$
     y módulo `%` con signo del divisor (semántica de Python), protegiendo tanto
     `divisor == 0` (`E6001`) como `i64::MIN // -1` y `i64::MIN % -1` (`E6002`).
   - División, piso y módulo en `f64` con comprobación de divisor `0.0` (`E6001`).
   - Conversiones `float(int)` y `int(float)` con validación exacta de `NaN`,
     `±inf` y límites IEEE-754 de `i64` (`-2^63 <= x < 2^63`, `E6002`).

---

## 2. Pruebas añadidas y verificación real en CPU

En `crates/pyzen-codegen/src/lib.rs` y `crates/pyzen-codegen/tests/native_execution.rs`:

- Inspección del archivo objeto ELF generado mediante la crate `object`
  (secciones relocalizables, símbolos exportados e importados).
- Prueba negativa verificando que el backend rechaza IR malformada (`E4002`).
- Prueba negativa verificando `E5001` en tipos de arena diferidos a la Fase 8.
- **Compilación a `.o`, enlazado real con `cc` y ejecución en CPU `x86-64`** de:
  - 8 ejemplos del repositorio (`factorial.pyzen`, `functions.pyzen`,
    `arithmetic.pyzen`, `comparisons.pyzen`, `float_literals.pyzen`,
    `integer_literals.pyzen`, `inference.pyzen`, `unary.pyzen`).
  - Semántica de piso con signos negativos (`-7 // 2 == -4`, `-7 % 2 == 1`),
    cortocircuito `and`/`or` sin evaluar `1 // 0`, bucles `while` con
    `continue`/`break` y conversiones `int`/`float`.
  - 5 ejemplos de error en tiempo de ejecución de `examples/runtime/`
    (`division_by_zero`, `modulo_by_zero`, `float_division_by_zero`,
    `integer_overflow`, `int_float_overflow`) más `-i64::MIN` y `i64::MIN // -1`,
    comprobando código de salida `1` y coordenadas exactas `línea:columna`.

---

## 3. Resultados de `./scripts/test.sh`

- `cargo fmt --all -- --check`: correcto.
- `cargo clippy --workspace --all-targets -- -D warnings`: 0 errores, 0 avisos.
- `cargo test --workspace`: **98 pruebas ejecutadas, 98 correctas, 0 fallos**.
- `cargo build --workspace`: compilación limpia de las 8 crates.
