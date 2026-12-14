# Revisión de la quinta entrega (Fase 8 — Runtime y Ejecutables Nativos)

**Fecha:** 2026-12-13  
**Alcance ejecutado:** Fase 8 (`crates/pyzen-runtime` + ampliación completa y
enlazador en `crates/pyzen-codegen`).  
**Siguiente fase en orden estricto:** Fase 9 — Optimizaciones conservadoras
sobre `pyzen-ir`.

---

## 1. Qué se implementó

1. **`crates/pyzen-runtime` (`libpyzen_runtime.a`):**
   - **Arena de proceso segura (`arena.rs`, `#![forbid(unsafe_code)]`):** gestiona
     `str`, `list[T]`, `tuple[...]` y `range` mediante handles enteros de 64 bits
     (`u64`) con centinela vacío en `0` y reserva comprobada (`try_reserve` ->
     `E6004` en caso de agotamiento de memoria).
   - **Formateo canónico (`format.rs`, `#![forbid(unsafe_code)]`):** enteros con
     signo, booleanos `True`/`False` y flotantes IEEE-754 con `.0` cuando el
     valor es entero, `inf`, `-inf` y `NaN`.
   - **Diagnósticos de ejecución enriquecidos (`trap.rs`, `#![forbid(unsafe_code)]`):**
     renderiza errores `E6001`–`E6005` en `stderr` reutilizando `pyzen-diagnostics`
     con los metadatos de archivo fuente incrustados en `.rodata`, terminando con
     código de salida `1`.
   - **Superficie FFI mínima (`lib.rs`):** aisla `unsafe` exclusivamente en los
     puntos de entrada `extern "C"` llamados por el código máquina generado.
2. **Ampliación completa de `crates/pyzen-codegen` (`#![forbid(unsafe_code)]`):**
   - Soporte nativo en Cranelift del 100 % de las instrucciones y tipos de
     `pyzen-ir` (literales de cadena en `.rodata`, concatenación, comparación
     lexicográfica Unicode, listas mutables por índice, tuplas heterogéneas,
     `range(1..3 args)`, `len`, `str(...)`, `input()`).
   - Generación de `main` C e incrustación de metadatos de fuente en `.rodata`
     para ejecutables independientes.
   - **Enlazador (`linker.rs`):** localiza `libpyzen_runtime.a` respecto al
     binario en ejecución (`/proc/self/exe`, sin depender del directorio de
     trabajo) o `PYZEN_RUNTIME_LIB`, invoca al driver del sistema (`cc` /
     `PYZEN_CC`) con `-Wl,--gc-sections -lpthread -ldl -lm` y reporta `E5003`
     estructurado ante cualquier fallo de enlazado.

---

## 2. Criterios de aceptación verificados

- [x] **Ejecución sin Python instalado:** los binarios generados se ejecutan con
  `env_clear()` (sin `PATH` ni `PYTHONPATH`) dependiendo únicamente de las
  bibliotecas estándar del sistema operativo (`libc`, `libm`, `libpthread`,
  `libdl`).
- [x] **Independencia del directorio del compilador:** todos los binarios de
  prueba se copian y ejecutan con `current_dir` en subdirectorios aislados de
  `/tmp`.
- [x] **Salida estándar, entrada estándar y errores de ejecución:** probados con
  los **28 ejemplos válidos** (incluido `builtins.pyzen` con `stdin` UTF-8 y
  `CRLF`, más comportamiento en EOF) y los **7 ejemplos de runtime** (`E6001`,
  `E6002`, `E6003` con ubicación `archivo:línea:columna` y subrayado `^`).

---

## 3. Resultados de `./scripts/test.sh`

- `cargo fmt --all -- --check`: correcto.
- `cargo clippy --workspace --all-targets -- -D warnings`: 0 errores, 0 avisos.
- `cargo build --workspace`: compilación limpia de las 9 crates (incluida
  `libpyzen_runtime.a`).
- `cargo test --workspace`: **100 pruebas ejecutadas, 100 correctas, 0 fallos**.
