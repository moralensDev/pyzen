# Guía de contribución a Pyzen

Esta guía define las reglas de ingeniería del proyecto, cómo configurar el
entorno de desarrollo, cómo añadir nuevas características de extremo a extremo
sin romper las invariantes de seguridad del compilador y cómo ejecutar todas las
capas de pruebas.

---

## 1. Reglas innegociables de ingeniería

1. **La especificación manda:** ningún cambio entra al compilador si contradice
   [language-spec.md](language-spec.md) o [type-system.md](type-system.md). Si
   propones una regla semántica nueva, documéntala primero como ADR en
   [decisions.md](decisions.md) / [pending-decisions.md](pending-decisions.md)
   conforme a [GOVERNANCE.md](../GOVERNANCE.md).
2. **Cero implementaciones ficticias:** nunca uses `todo!()`, valores simulados
   ni borres pruebas existentes para hacer pasar la suite.
3. **Aislamiento estricto de `unsafe`:** las 9 crates del compilador y la CLI
   mantienen `#![forbid(unsafe_code)]`. Solo `crates/pyzen-runtime/src/lib.rs`
   puede contener la frontera `extern "C"` mínima documentada con `// SAFETY:`.
4. **Cero pánicos ante entradas de usuario:** cualquier código fuente (incluso
   truncado, corrupto o adversarialmente anidado) debe producir un `Diagnostic`
   estructurado con `Span` válido, nunca un `panic!`.
5. **Dependencias mínimas:** las crates del frontend, la IR, el runtime y la CLI
   no tienen dependencias externas; solo `pyzen-codegen` depende de Cranelift
   (`0.121.2`) y `object`.

---

## 2. Configurar el entorno de desarrollo

Se requiere Linux `x86-64`, un compilador C (`gcc` o `clang`), `rustup` con la
toolchain fijada en [rust-toolchain.toml](../rust-toolchain.toml) (`1.99.1`) y,
opcionalmente, Node.js (`>= 20`) y Python 3 para las pruebas de la extensión de
VS Code, del instalador de PyCharm y las pruebas diferenciales con CPython.

```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y \
  --profile minimal --default-toolchain 1.99.1 \
  --component rustfmt --component clippy
export PATH="$HOME/.cargo/bin:$PATH"

# Verificar que todo compila y pasa la suite completa:
./scripts/test.sh
```

---

## 3. Cómo añadir una característica al lenguaje (receta paso a paso)

Toda construcción nueva atraviesa el pipeline en orden estricto (consulta la
arquitectura completa en [compiler-architecture.md](compiler-architecture.md)):

1. **Especificación y diagnósticos:**
   - Actualiza [language-spec.md](language-spec.md), [grammar.md](grammar.md) y
     [compatibility.md](compatibility.md).
   - Si introduce un error nuevo, registra su código estable en
     `crates/pyzen-diagnostics/src/code.rs` y documéntalo en
     [diagnostics.md](diagnostics.md).
2. **Lexer y AST (`pyzen-lexer`, `pyzen-ast`, `pyzen-parser`):**
   - Añade tokens o nodos AST con `Span` exacto.
   - Respeta los límites de profundidad sintáctica (64 niveles) y de nodos por
     expresión (512) en `pyzen-parser` para impedir desbordamientos de pila.
3. **Análisis semántico (`pyzen-sema`):**
   - Verifica tipos, ámbitos, visibilidad `_`, asignación definida y rutas de
     retorno, registrando la información resuelta en `SemanticModel`.
4. **IR, verificador y optimizador (`pyzen-ir`):**
   - Traduce el AST tipado a instrucciones CFG monomórficas (`lower.rs`).
   - Actualiza el impresor textual (`printer.rs`), **el verificador interno**
     (`verifier.rs`) y el optimizador conservador (`opt.rs`, clasificando con
     precisión si la instrucción tiene efectos secundarios o posibles trampas).
5. **Generación nativa y runtime (`pyzen-codegen`, `pyzen-runtime`):**
   - Emite Cranelift CLIF en `crates/pyzen-codegen/src/lib.rs` pasando la
     ubicación de código fuente para cualquier posible trampa.
   - Si requiere soporte en tiempo de ejecución, implementa la lógica segura en
     `arena.rs` o `stdlib.rs` (`#![forbid(unsafe_code)]`) y expón únicamente una
     envoltura `extern "C"` delgada en `crates/pyzen-runtime/src/lib.rs`.
6. **Editores (`editors/vscode-pyzen`):**
   - Si añade palabras clave, tipos o funciones incorporadas, actualiza
     `syntaxes/pyzen.tmLanguage.json` y `HELP_ENTRIES` en `src/core.js`.
7. **Pruebas positivas, negativas, diferenciales y de estabilidad:**
   - Añade al menos un ejemplo válido en `examples/valid/` y casos negativos con
     código esperado en `examples/invalid/` + `examples/invalid/cases.toml`.

### Caso frecuente: añadir una función a la biblioteca estándar

1. Declara el builtin y su firma tipada en `crates/pyzen-sema/`.
2. Añade su variante o llamada intrínseca en `pyzen-ir` (verificador + `opt.rs`).
3. Declara y enlaza el símbolo `pyzen_rt_...` en `pyzen-codegen`.
4. Implementa la función en `crates/pyzen-runtime/src/stdlib.rs`, documéntala en
   [stdlib.md](stdlib.md) y añade pruebas `-O0` vs `-O1` en
   `crates/pyzen-codegen/tests/stdlib_execution.rs`.

---

## 4. Cómo ejecutar cada capa de pruebas

### 4.1. Puerta de calidad completa (obligatoria antes de cada PR)

```bash
./scripts/test.sh
```

Ejecuta en secuencia:

- `cargo fmt --all -- --check` (formato estricto).
- `cargo clippy --workspace --all-targets -- -D warnings` (cero advertencias).
- `cargo build --workspace`.
- `cargo test --workspace` (unitarias, harness de ejemplos, ejecución nativa,
  diferencial `-O0` vs `-O1`, diferencial contra CPython, multimódulo y fuzzing
  determinista `stability.rs`).
- Pruebas de la extensión de VS Code (`node --test`).
- Pruebas del instalador TextMate de PyCharm (`install_test.sh`).

### 4.2. Comandos específicos útiles durante el desarrollo

```bash
# Probar una sola crate (por ejemplo el verificador semántico o el optimizador IR)
cargo test -p pyzen-sema
cargo test -p pyzen-ir

# Ejecutar únicamente el fuzzer determinista de estabilidad
cargo test -p pyzen-cli --test stability

# Ejecutar las pruebas diferenciales -O0 vs -O1 y Pyzen vs CPython
cargo test -p pyzen-codegen --test differential_opt
cargo test -p pyzen-codegen --test differential_python

# Probar el empaquetado release (.tar.gz + SHA-256) e instalación limpia aislada
./scripts/test-dist.sh

# Medir tiempos de compilación, ejecución, tamaño de binarios y memoria pico
./scripts/bench.sh
```

---

## 5. Estilo de commits y Pull Requests

- Utiliza **Conventional Commits** (`feat(sema): ...`, `fix(codegen): ...`,
  `docs(manual): ...`, `test(ir): ...`).
- Actualiza siempre [CHANGELOG.md](../CHANGELOG.md) y los manuales afectados en
  el mismo PR.
- Revisa [CODE_OF_CONDUCT.md](../CODE_OF_CONDUCT.md) y
  [SECURITY.md](../SECURITY.md) para reportes de seguridad o de solidez del
  sistema de tipos.
