# Roadmap de Pyzen

**Última actualización:** decimoctava entrega — Fases 0 a 18 completadas (Plan Maestro `v0.1.0` completado para Linux `x86-64`).

## 1. Estado de las fases

| Fase | Contenido | Estado | Depende de |
| --- | --- | --- | --- |
| 0 | Especificación del lenguaje | Completada | — |
| 1 | Workspace de Rust y pruebas | Completada | 0 |
| 2 | Sistema de diagnósticos | Completada (`pyzen-diagnostics`: terminal, ANSI y JSON) | 1 |
| 3 | Lexer | Completada (`pyzen-lexer`) | 1, 2 |
| 4 | Parser y AST | Completada (`pyzen-ast`, `pyzen-parser`) | 2, 3 |
| 5 | Sistema de tipos y análisis semántico | Completada (`pyzen-sema`) | 2, 4 |
| 6 | IR propia | Completada (`pyzen-ir`: CFG, impresor y verificador) | 5 |
| 7 | Backend Cranelift | Completada (`pyzen-codegen`: CLIF y emisión `.o`) | 6 |
| 8 | Runtime y ejecutables | Completada (`pyzen-runtime` + enlazador autónomo) | 7 |
| 9 | Optimizaciones | Completada (`pyzen-ir::opt` + niveles `O0`/`O1` en Cranelift) | 8 |
| 10 | CLI y experiencia de desarrollo | Completada (`pyzen-cli`: binario `pyzen` y `docs/cli.md`) | 5-8 |
| 11 | Biblioteca estándar | Completada (39 funciones nativas tipadas y `docs/stdlib.md`) | 8, 10 |
| 12 | Módulos y proyectos | Completada (`import`/`from`, visibilidad `_`, `[dependencies]`, `pyzen.lock` y caché incremental) | 10, 11 |
| 13 | Clases y POO | Completada (`pyzen-sema`, `pyzen-ir`, `pyzen-codegen` y `pyzen-runtime`) | 12 |
| 14 | Pruebas completas y estabilidad | Completada (fuzzing determinista, diferencial con CPython y benchmarks) | 1-13 |
| 15 | Integración con VS Code | Completada (`editors/vscode-pyzen`; LSP pendiente) | 10, 14 |
| 16 | Integración con PyCharm | Parcial (bundle TextMate instalado; verificación visual pendiente) | 15 |
| 17 | Instalación y distribución | Completada en Linux `x86-64` (`.tar.gz`, `SHA-256`, instalador/actualizador, `test-dist.sh` y `release.yml`) | 8, 10, 15 |
| 18 | Documentación final | Completada (9 manuales oficiales, `docs/INDEX.md`, auditoría de coherencia y documentación incluida en el paquete) | 1-17 |

Una fase solo se marca como completada cuando cumple todos sus criterios de
aceptación, tiene pruebas y la documentación está actualizada.

## 2. Fase 0 — Especificación

Entregado:

- `docs/language-spec.md`
- `docs/grammar.md`
- `docs/type-system.md`
- `docs/compatibility.md`
- `docs/memory-model.md`
- `docs/runtime.md`
- `docs/diagnostics.md`
- `docs/compiler-architecture.md`
- `docs/editor-support.md`
- `docs/decisions.md`
- `docs/pending-decisions.md`
- Ejemplos válidos, inválidos y de runtime.

Criterios:

- [x] Especificación escrita.
- [x] Gramática documentada.
- [x] Ejemplos por construcción.
- [x] Restricciones de tipos documentadas.
- [x] Características excluidas identificadas.
- [x] Contradicciones registradas.

## 3. Fase 1 — Workspace

Entregado:

- Workspace de Cargo con `pyzen-source` y `pyzen-diagnostics`.
- Toolchain fijada.
- Perfiles de desarrollo y publicación.
- Lints de workspace.
- Pruebas unitarias y de integración.
- Scripts `build.sh` y `test.sh`.
- CI con formato, Clippy, pruebas y build.

Criterios:

- [x] `cargo build --workspace`.
- [x] `cargo test --workspace`.
- [x] `cargo fmt --all -- --check`.
- [x] `cargo clippy --workspace --all-targets`.
- [x] CI con las mismas comprobaciones.
- [x] Instrucciones de instalación documentadas.

## 4. Fases 2 a 6 — Frontend completo, Diagnósticos JSON e IR verificada

Entregado:

- `pyzen-diagnostics` completada al 100 %: modelo, renderizado en terminal (sin
  y con color ANSI), serialización JSON RFC 8259 e integración en todo el
  compilador.
- `pyzen-lexer`: tokens, literales en todas las bases, cadenas, comentarios,
  continuación en `()`/`[]` y pila `INDENT`/`DEDENT`.
- `pyzen-ast` y `pyzen-parser`: descenso recursivo, precedencia completa,
  asignación por índice `xs[i] = v` y recuperación de errores sintácticos.
- `pyzen-sema`: representación de tipos, firmas, lectura segura de globales,
  `range` de 1 a 3 argumentos, inferencia local, asignación definida y rutas de
  retorno.
- `pyzen-ir`: representación intermedia monomórfica con bloques básicos,
  traducción completa desde el AST tipado, representación textual determinista y
  verificador interno (`E4001`–`E4003`).
- Harness automático sobre los 28 ejemplos válidos, 64 casos inválidos y 7 de
  runtime.

## 5. Evolución posterior a `v0.1.0`

Completadas las Fases 0 a 18 del plan maestro inicial en Linux `x86-64`, las
siguientes líneas de evolución son:

1. Verificación visual manual en la GUI de PyCharm (Fase 16) y runners nativos
   propios para habilitar distribuciones oficiales en Windows `x86-64` y macOS
   `ARM64`.
2. Servidor de lenguaje (LSP) para diagnósticos en tiempo de edición,
   autocompletado y navegación entre módulos.
3. Evolución del modelo de memoria (liberación incremental / conteo de
   referencias o recolector) y nuevas capacidades del lenguaje (`0.2+`).

No se debe empezar el backend antes de que la verificación de tipos y la IR sean
válidas.

## 6. Hitos

### Hito A — Frontend mínimo

- Lexer.
- Parser.
- AST.
- Diagnósticos integrados.
- Programa mínimo analizable.

### Hito B — Tipos

- Tablas de símbolos.
- Comprobación de expresiones, asignaciones, llamadas y retornos.
- Pruebas positivas y negativas.

### Hito C — Primer ejecutable

- IR verificable.
- Backend para `int`, `float`, `bool`.
- Runtime mínimo.
- Programa que imprime un entero y termina con código 0.

### Hito D — Lenguaje utilizable

- Cadenas, listas y tuplas.
- CLI `pyzen`.
- Proyectos de un archivo.
- Documentación de instalación.

### Hito E — Producto

- Módulos.
- Clases.
- Biblioteca estándar.
- VS Code.
- Distribución.

## 7. Riesgos

| Riesgo | Impacto | Mitigación |
| --- | --- | --- |
| Indentación ambigua | Parser incorrecto | Lexer con pila y pruebas |
| UTF-8 y columnas | Diagnósticos mal ubicados | `pyzen-source` probado |
| Semántica de tipos incompleta | Falsa seguridad | Pruebas negativas por regla |
| Backend prematuro | Deuda técnica | Esperar a IR verificada |
| Memoria sin liberación | Consumo alto | Documentar y planificar GC |
| Compatibilidad con Python | Expectativas incorrectas | Documento de diferencias |
| Alcance excesivo | Fases incompletas | Implementar por fases |

## 8. Criterio de terminado del proyecto

El proyecto estará listo para usuarios cuando un usuario nuevo pueda:

1. Instalar el compilador.
2. Crear un proyecto.
3. Compilarlo.
4. Ejecutar el binario resultante.
5. Trabajar con él desde un editor compatible.

Siguiendo únicamente la documentación oficial.
