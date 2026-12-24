# Índice general de documentación — Pyzen 0.1.0

Este índice reúne los **9 documentos oficiales obligatorios** de usuario y
mantenimiento (Fase 18), las especificaciones formales del lenguaje y las
revisiones técnicas de ingeniería de cada fase.

---

## 1. Los 9 manuales y guías oficiales

| # | Documento | Propósito |
| --- | --- | --- |
| 1 | [**Manual del lenguaje**](language-manual.md) | Guía completa de sintaxis, tipos estáticos obligatorios (`E0320`), flujo de control, funciones, colecciones, clases y módulos. |
| 2 | [**Manual del compilador**](compiler-architecture.md) | Fases del compilador, arquitectura de las 10 crates, IR verificada, optimizador `-O0`/`-O1`, Cranelift y runtime de arena. |
| 3 | [**Guía de instalación**](installation.md) | Instalación desde cero (paquete `.tar.gz` con verificación `SHA-256` o desde código fuente), actualización, `pyzen doctor` y desinstalación. |
| 4 | [**Guía de proyectos**](projects-guide.md) | Cómo crear (`pyzen new`), organizar módulos en `src/`, declarar dependencias locales con `pyzen.toml` y `pyzen.lock`, compilar, ejecutar y probar (`pyzen test`). |
| 5 | [**Referencia de la CLI**](cli.md) | Todos los subcomandos de `pyzen`, opciones `-O0`/`-O1`, `--emit-ir`, `--emit-obj`, `--format json`, variables de entorno y códigos de salida `0`/`1`/`2`. |
| 6 | [**Referencia de la biblioteca estándar**](stdlib.md) | Firmas tipadas, comportamiento UTF-8 y códigos de error de ejecución de las 39 funciones nativas. |
| 7 | [**Guía de VS Code**](vscode-guide.md) | Instalación de la extensión, configuración de `pyzen.compilerPath`, diagnósticos multimódulo, comandos y atajos (con referencia complementaria para PyCharm). |
| 8 | [**Guía de contribución**](contributing-guide.md) | Recetas paso a paso para añadir características y funciones nativas, invariantes sin `unsafe` y ejecución de todas las suites de pruebas (también resumida en [../CONTRIBUTING.md](../CONTRIBUTING.md)). |
| 9 | [**Guía de compatibilidad**](compatibility.md) | Construcciones compatibles con Python, restricciones de Pyzen 0.1.0, diferencias semánticas intencionales y suite diferencial contra CPython. |

---

## 2. Especificaciones formales y diseño interno

- [Especificación formal del lenguaje](language-spec.md)
- [Gramática formal EBNF](grammar.md)
- [Sistema de tipos y reglas estáticas](type-system.md)
- [Clases y programación orientada a objetos](classes.md)
- [Sistema de módulos, paquetes y `pyzen.lock`](modules.md)
- [Catálogo de diagnósticos (`E0xxx`–`E7xxx`, `W2xxx`)](diagnostics.md)
- [Modelo de memoria (arena de 64 bits)](memory-model.md)
- [Runtime nativo y ABI](runtime.md)
- [Soporte de editores (arquitectura VS Code y PyCharm)](editor-support.md)
- [Línea base de rendimiento](performance.md)
- [Notas de versión v0.1.0](release-notes-v0.1.0.md)
- [Registro de decisiones de arquitectura (ADRs)](decisions.md) y [decisiones confirmadas](pending-decisions.md)
- [Roadmap completo del proyecto](roadmap.md)
- [Technical Architecture & Language Overview (English)](TECHNICAL_OVERVIEW_EN.md)
- [Estrategia Open Source y difusión técnica](OPEN_SOURCE_STRATEGY_AND_OUTREACH.md)

---

## 3. Revisiones de ingeniería por fase

- [Fase 0 — Especificación](phase-0-review.md)
- [Fases 2 a 5 — Diagnósticos, Lexer, Parser y Tipos](phase-5-review.md)
- [Fase 6 — IR propia verificada y salida JSON](phase-6-review.md)
- [Fase 7 — Backend Cranelift](phase-7-review.md)
- [Fase 8 — Runtime nativo y ejecutables autónomos](phase-8-review.md)
- [Fase 9 — Optimizaciones conservadoras (`-O0` / `-O1`)](phase-9-review.md)
- [Fase 10 — CLI `pyzen` (Hito D)](phase-10-review.md)
- [Fase 11 — Biblioteca estándar nativa](phase-11-review.md)
- [Fase 12 — Sistema de módulos y proyectos](phase-12-review.md)
- [Fase 13 — Clases y POO](phase-13-review.md)
- [Fase 14 — Pruebas completas, fuzzing y estabilidad](phase-14-review.md)
- [Fase 15 — Integración con VS Code](phase-15-review.md)
- [Fase 16 — Integración con PyCharm](phase-16-review.md)
- [Fase 17 — Instalación y distribución (Hito E)](phase-17-review.md)
- [Fase 18 — Documentación final](phase-18-review.md)
