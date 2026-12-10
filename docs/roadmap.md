# Roadmap de Pyzen

**Última actualización:** segunda entrega — Hitos A y B completados (Fases 0 a 5).

## 1. Estado de las fases

| Fase | Contenido | Estado | Depende de |
| --- | --- | --- | --- |
| 0 | Especificación del lenguaje | Completada | — |
| 1 | Workspace de Rust y pruebas | Completada | 0 |
| 2 | Sistema de diagnósticos | Completada para terminal/frontend (JSON/color diferidos a CLI/IDE) | 1 |
| 3 | Lexer | Completada (`pyzen-lexer`) | 1, 2 |
| 4 | Parser y AST | Completada (`pyzen-ast`, `pyzen-parser`) | 2, 3 |
| 5 | Sistema de tipos y análisis semántico | Completada (`pyzen-sema`) | 2, 4 |
| 6 | IR propia | Pendiente | 5 |
| 7 | Backend Cranelift | Pendiente | 6 |
| 8 | Runtime y ejecutables | Pendiente | 7 |
| 9 | Optimizaciones | Pendiente | 8 |
| 10 | CLI y experiencia de desarrollo | Pendiente | 5-8 |
| 11 | Biblioteca estándar | Pendiente | 8, 10 |
| 12 | Módulos y proyectos | Pendiente | 10, 11 |
| 13 | Clases y POO | Pendiente | 12 |
| 14 | Pruebas completas y estabilidad | Pendiente | 1-13 |
| 15 | Integración con VS Code | Pendiente | 10, 14 |
| 16 | Integración con PyCharm | Pendiente | 15 |
| 17 | Instalación y distribución | Pendiente | 8, 10, 15 |
| 18 | Documentación final | Pendiente | 1-17 |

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

## 4. Fases 2 a 5 — Frontend y sistema de tipos

Entregado:

- `pyzen-diagnostics` integrado con lexer, parser y análisis semántico.
- `pyzen-lexer`: tokens, literales en todas las bases, cadenas, comentarios,
  continuación en `()`/`[]` y pila `INDENT`/`DEDENT`.
- `pyzen-ast` y `pyzen-parser`: descenso recursivo, precedencia completa,
  asignación por índice `xs[i] = v` y recuperación de errores sintácticos.
- `pyzen-sema`: representación de tipos, firmas, lectura segura de globales,
  `range` de 1 a 3 argumentos, inferencia local, asignación definida y rutas de
  retorno.
- Harness automático sobre los 28 ejemplos válidos, 64 casos inválidos y 7 de
  runtime.

Mejoras de presentación diferidas a las fases 10 y 15 (CLI y editores):

- Salida JSON para editores / LSP.
- Colores ANSI opcionales.
- Subrayado multilínea extendido.

## 5. Próximos pasos

Orden recomendado:

1. Definir e implementar la IR propia y su verificador (`pyzen-ir`, Fase 6).
2. Implementar el backend Cranelift para primitivos (`pyzen-codegen`, Fase 7).
3. Implementar el runtime mínimo con arena y el enlazado de ejecutables
   (`pyzen-runtime`, Fase 8).
4. Añadir optimizaciones conservadoras sobre la IR (Fase 9).
5. Exponer la CLI `pyzen` (`check`, `build`, `run`, Fase 10).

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
