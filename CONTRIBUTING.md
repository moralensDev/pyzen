# Contribuir a Pyzen

## Principios

1. La especificación manda. Si el código y `docs/language-spec.md` discrepan,
   hay que corregir uno de los dos y documentar la decisión.
2. No se implementan funciones ficticias para aparentar que una característica
   funciona.
3. No se eliminan pruebas para ocultar errores.
4. No se declara una fase terminada si no cumple sus criterios de aceptación.
5. Las decisiones semánticas nuevas se proponen en `docs/pending-decisions.md`
   antes de implementarlas.

## Flujo de trabajo

1. Lee la especificación y los documentos relevantes.
2. Inspecciona el código actual antes de modificarlo.
3. Identifica los crates y módulos afectados.
4. Añade o actualiza pruebas junto con el código.
5. Implementa únicamente el alcance de la fase.
6. Ejecuta `./scripts/test.sh`.
7. Actualiza la documentación y el `CHANGELOG.md`.
8. Describe los comandos ejecutados y sus resultados en la revisión.

## Comprobaciones obligatorias

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo build --workspace
```

El script `./scripts/test.sh` ejecuta las cuatro.

## Estilo de código

- Rust idiomático y formateado con `rustfmt`.
- Sin `unsafe` en el compilador. El workspace lo prohíbe con
  `unsafe_code = "forbid"`.
- Evitar `unwrap()` y `expect()` en rutas que procesan entrada no confiable.
- Errores estructurados mediante `Result` y diagnósticos, no pánicos.
- Documentar APIs públicas; el workspace emite avisos por documentación faltante.
- Evitar dependencias innecesarias. Las crates fundacionales no tienen
  dependencias externas.

## Pruebas

- Pruebas unitarias dentro de cada módulo.
- Pruebas de integración en `crates/<crate>/tests/`.
- Pruebas negativas para cada diagnóstico implementado.
- Pruebas de regresión para cada error corregido.
- Los fixtures de integración del lenguaje vivirán en `tests/` y se
  consumirán mediante un harness dedicado en una fase posterior.

## Commits

Se recomienda el formato Conventional Commits:

```text
feat(lexer): reconocer literales enteros
fix(parser): conservar la precedencia de comparaciones
docs(spec): aclarar el alcance de las listas
test(types): añadir caso negativo de retorno incompatible
```

## Licencia

Al contribuir aceptas que tu aportación se distribuya bajo la licencia MIT del
proyecto.
