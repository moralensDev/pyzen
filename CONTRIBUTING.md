# Contribuir a Pyzen

> Para la guía técnica paso a paso sobre cómo añadir nuevas características
> atravesando todas las crates del compilador (`lexer -> parser -> sema -> ir -> codegen -> runtime`)
> y cómo ejecutar cada nivel de pruebas (unitarias, diferenciales, fuzzing,
> editores y distribución), consulta la
> [**Guía completa de contribución (`docs/contributing-guide.md`)**](docs/contributing-guide.md).

## Principios

1. La especificación manda. Si el código y `docs/language-spec.md` discrepan,
   hay que corregir uno de los dos y documentar la decisión.
2. No se implementan funciones ficticias (`todo!()`) para aparentar que una
   característica funciona.
3. No se eliminan pruebas para ocultar errores.
4. No se declara una fase o entrega terminada si no cumple sus criterios de
   aceptación.
5. Las decisiones semánticas nuevas se registran mediante ADR en
   `docs/decisions.md` / `docs/pending-decisions.md` antes de implementarlas.

## Flujo de trabajo

1. Lee la especificación y los documentos relevantes (`docs/INDEX.md`).
2. Inspecciona el código actual antes de modificarlo.
3. Identifica los crates y módulos afectados.
4. Añade o actualiza pruebas positivas, negativas y diferenciales junto con el
   código.
5. Ejecuta `./scripts/test.sh` y, si tocas empaquetado o enlazado,
   `./scripts/test-dist.sh`.
6. Actualiza la documentación correspondiente y `CHANGELOG.md`.

## Comprobaciones obligatorias (iguales que en GitHub Actions CI)

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo build --workspace
cargo test --workspace
(cd editors/vscode-pyzen && node --test test/core.test.js test/package.test.js test/integration.test.js)
./editors/pycharm-pyzen/test/install_test.sh
./scripts/test-dist.sh
```

El script `./scripts/test.sh` ejecuta automáticamente las seis primeras, y
`./scripts/test-dist.sh` valida el paquete `.tar.gz`, sus sumas `SHA-256` y la
instalación limpia fuera del repositorio.

## Estilo de código

- Rust idiomático y formateado con `rustfmt` (toolchain fijada en
  `rust-toolchain.toml`).
- `#![forbid(unsafe_code)]` en las 9 crates del compilador y la CLI; `unsafe`
  confinado exclusivamente a la frontera FFI `extern "C"` en
  `crates/pyzen-runtime/src/lib.rs` con justificación `// SAFETY:`.
- Prohibido `unwrap()` / `expect()` sobre entradas de usuario no confiables:
  todo fallo debe reportarse mediante `Result` y `pyzen-diagnostics`.
- Documentar APIs públicas (`missing_docs = "warn"`, tratado como error en CI).
- Mantener la política de cero dependencias externas fuera de Cranelift y
  `object` en `pyzen-codegen`.

## Pruebas

- Pruebas unitarias dentro de cada crate.
- Conformidad del lenguaje en `examples/valid/`, `examples/invalid/`
  (`cases.toml` con código y verificación de rangos de etiquetas) y
  `examples/runtime/`.
- Pruebas diferenciales `-O0` vs `-O1` (`differential_opt.rs`) y contra CPython
  (`differential_python.rs`), proyectos multimódulo (`multimodule_projects.rs`)
  y fuzzing determinista de estabilidad (`stability.rs`).

## Commits

Se recomienda el formato Conventional Commits:

```text
feat(sema): comprobar inicialización definida de campos en __init__
fix(codegen): descubrir runtime instalado en <prefijo>/lib/pyzen
docs(manual): documentar reglas de visibilidad entre módulos
test(ir): cubrir plegado de constantes con división por cero
```

## Gobernanza y Comunidad

Consulta también:

- [docs/contributing-guide.md](docs/contributing-guide.md): recetas técnicas
  para extender el compilador y la biblioteca estándar.
- [GOVERNANCE.md](GOVERNANCE.md): reglas innegociables de arquitectura, fases y
  proceso RFC/ADR.
- [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md): estándares de convivencia técnica.
- [SECURITY.md](SECURITY.md): política de seguridad y reporte de fallos de
  solidez (*soundness*).

## Licencia

Al contribuir aceptas que tu aportación se distribuya bajo la licencia MIT del
proyecto.
