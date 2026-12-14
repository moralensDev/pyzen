# Revisión de la séptima entrega (Fase 10 — CLI y Experiencia de Desarrollo)

**Fecha:** 2026-12-14  
**Alcance ejecutado:** Fase 10 (`crates/pyzen-cli` — binario `pyzen` + guía completa `docs/cli.md`).  
**Hito alcanzado:** **Hito D — Lenguaje utilizable** completado al 100 %.  
**Siguiente fase en orden estricto:** Fase 11 — Biblioteca estándar.

---

## 1. Qué se implementó

1. **Nuevo crate `crates/pyzen-cli` (`#![forbid(unsafe_code)]`, 0 dependencias externas):**
   - Analizador de argumentos propio (`args.rs`) con ayuda integrada completa en
     español (`--help`, `-h`, `pyzen help <comando>`, `<comando> --help`) y
     códigos de salida estrictos (`0` éxito, `1` error de compilación/ejecución,
     `2` error de uso `E7001`).
   - Gestor de proyectos y rutas (`project.rs`): soporte de rutas relativas y
     absolutas, lectura sin dependencias de `pyzen.toml` (`[project]` y
     `[build]`), plantillas de proyecto seguro (`pyzen new`), descubrimiento de
     pruebas (`pyzen test`) y marcador `build/.pyzen-artifacts` para borrado
     seguro en `pyzen clean`.
   - Comandos implementados (`lib.rs`, `main.rs`):
     - `pyzen --version` / `-V`
     - `pyzen check` (con `--emit-ir`, `-O0`/`-O1`, `--format text|json`, `--color auto|always|never`)
     - `pyzen build` (con `-o`, `-O0`/`-O1`, `--emit-ir`, `--emit-obj`, `--format`, `--color`)
     - `pyzen run` (compilación temporal limpia, herencia de `stdin`/`stdout`/`stderr` y propagación de código de salida)
     - `pyzen new <proyecto>` (`pyzen.toml`, `.gitignore`, `src/main.pyzen`, `tests/smoke_test.pyzen`)
     - `pyzen test` (compilación y ejecución nativa de `tests/*.pyzen`)
     - `pyzen clean` (eliminación segura verificando `.pyzen-artifacts` o `pyzen.toml`)
     - `pyzen doctor` (verificación de `libpyzen_runtime.a`, enlazador `cc`/`PYZEN_CC` y prueba real extremo a extremo)
2. **Validación estricta de `PYZEN_RUNTIME_LIB` en `crates/pyzen-codegen/src/linker.rs`:**
   - Si el usuario define `PYZEN_RUNTIME_LIB` hacia una ruta inexistente, el
     enlazador y `pyzen doctor` informan inmediatamente del error `E5003` en vez
     de ignorar silenciosamente la variable mal configurada.
3. **Documentación oficial de usuario (`docs/cli.md` y `README.md`):**
   - Guía paso a paso con todos los comandos, banderas, variables de entorno y
     estructura de proyecto `pyzen.toml`.

---

## 2. Criterios de aceptación verificados

- [x] Un usuario nuevo puede crear un proyecto (`pyzen new`), verificarlo
  (`pyzen check`), ejecutar sus pruebas (`pyzen test`), compilarlo
  (`pyzen build`), ejecutar el binario autónomo (`./build/...` o `pyzen run`) y
  limpiarlo (`pyzen clean`) siguiendo únicamente la documentación oficial.
- [x] Probado de caja negra invocando el ejecutable real `pyzen` en
  `crates/pyzen-cli/tests/cli_end_to_end.rs` (rutas relativas y absolutas,
  `stdin` interactivo, errores de compilación/ejecución, salida JSON y ANSI,
  protección de `clean` sobre carpetas ajenas y detección de fallos en `doctor`).

---

## 3. Resultados de `./scripts/test.sh`

- `cargo fmt --all -- --check`: correcto.
- `cargo clippy --workspace --all-targets -- -D warnings`: 0 errores, 0 avisos.
- `cargo build --workspace`: compilación limpia de las 10 crates y del binario `pyzen`.
- `cargo test --workspace`: **115 pruebas ejecutadas, 115 correctas, 0 fallos**.
