# Revisión de la Fase 18 — Documentación final

**Estado:** completada. Los 9 documentos obligatorios del plan maestro están
redactados, auditados contra la implementación real de Pyzen `0.1.0`, enlazados
desde un índice único (`docs/INDEX.md`) e incluidos dentro del paquete binario
de distribución (`share/pyzen/docs/`).

---

## 1. Cobertura de los 9 documentos obligatorios (§22)

| Documento exigido por el plan | Archivo entregado | Contenido verificado |
| --- | --- | --- |
| 1. Manual del lenguaje | `docs/language-manual.md` (+ especificación formal `docs/language-spec.md`) | Sintaxis, tipos primitivos y compuestos, anotación obligatoria en primera asignación (`E0320`), operadores, flujo de control, funciones, colecciones, clases (`self`, `__init__`, `E2013`), módulos y errores de ejecución `E6001`–`E6007`. |
| 2. Manual del compilador | `docs/compiler-architecture.md` | Pipeline completo de las 10 crates, límites defensivos del parser (64/512), registro en 3 pasadas de clases y DAG multimódulo, verificador de IR, optimizador `-O0`/`-O1`, backend Cranelift, descubrimiento FHS de `libpyzen_runtime.a` y arquitectura de pruebas. |
| 3. Guía de instalación | `docs/installation.md` | Instalación desde cero mediante `.tar.gz` verificado con `SHA-256` (sin requerir Python ni Rust), compilación desde fuente, `PATH`, `pyzen doctor`, actualización atómica, desinstalación y estado honesto de plataformas. |
| 4. Guía de proyectos | `docs/projects-guide.md` | Archivos sueltos frente a proyectos `pyzen.toml`, `pyzen new`, módulos en `src/`, privacidad `_`, dependencias locales con SemVer, bloqueo `pyzen.lock`, pruebas con `pyzen test` y `assert_true`, caché incremental y `pyzen clean`. |
| 5. Referencia de la CLI | `docs/cli.md` | Todos los subcomandos (`--version`, `help`, `new`, `check`, `build`, `run`, `test`, `clean`, `doctor`), banderas, variables de entorno (`PYZEN_CC`, `PYZEN_RUNTIME_LIB`, `NO_COLOR`) y códigos de salida `0`/`1`/`2`. |
| 6. Referencia de la biblioteca estándar | `docs/stdlib.md` | Las 39 funciones tipadas organizadas por categoría (consola, conversiones/Unicode, cadenas UTF-8, listas/tuplas/rangos, matemáticas, aserciones y archivos) con códigos exactos de trampa. |
| 7. Guía de VS Code | `docs/vscode-guide.md` | Instalación desde el paquete (`--install-vscode`) o desde código fuente, ajustes `pyzen.*`, diagnósticos multimódulo en el panel Problems, comandos, navegación, hover, formateo, resolución de problemas y enlace a PyCharm. |
| 8. Guía de contribución | `docs/contributing-guide.md` y `CONTRIBUTING.md` | Reglas de ingeniería (`#![forbid(unsafe_code)]`, cero `todo!()`, ADRs), receta paso a paso para extender el lenguaje o la biblioteca estándar y comandos para ejecutar cada capa de pruebas y benchmarks. |
| 9. Guía de compatibilidad | `docs/compatibility.md` | Tabla actualizada de construcciones admitidas, exclusión explícita de inferencia en primera asignación (`E0320`), diferencias semánticas intencionales con Python, exclusiones de 0.1 y referencia a la suite diferencial `differential_python.rs`. |

---

## 2. Inconsistencias históricas corregidas durante la auditoría

1. **`docs/compatibility.md`:** se corrigió la fila heredada de fases iniciales
   que aún figuraba como «Variables con tipo inferido en la primera asignación:
   Sí», alineándola con la regla real `E0320` de Pyzen 0.1.0, y se actualizaron
   las referencias pendientes a módulos, clases y pruebas diferenciales con
   CPython.
2. **`docs/compiler-architecture.md`:** se actualizó la sección final «Estado
   actual» (que conservaba el resumen preliminar de la Fase 1) y el detalle de
   las 10 crates, la seguridad de ciclos en la arena, el fuzzer y el pipeline de
   CI/Release.
3. **`docs/language-spec.md` y `README.md`:** se alineó la descripción exacta de
   `E6005` (errores de E/S en `stdin` y archivos) frente a `E6007` (errores de
   valor/dominio en funciones como `parse_int`, `ord`, `chr`, `sqrt`,
   `str_split` y `clamp_*`), así como la redimensión de listas mediante
   `list_push` / `list_pop`.
4. **Distribución offline completa (`scripts/package-release.sh` y
   `scripts/test-dist.sh`):** los 9 manuales oficiales y el índice `INDEX.md` se
   empaquetan ahora dentro de `share/pyzen/docs/` en el `.tar.gz`, protegidos
   por `MANIFEST.sha256`.

---

## 3. Confirmación de «Definición de terminado» del proyecto (§24)

Siguiendo únicamente la documentación oficial entregada, un usuario nuevo en
Linux `x86-64` puede:

- [x] **Instalar** el compilador y verificar su integridad `SHA-256` y entorno
  con `pyzen doctor` ([installation.md](installation.md)).
- [x] **Crear** un proyecto nuevo con `pyzen new` y estructurar módulos, clases
  y pruebas ([projects-guide.md](projects-guide.md),
  [language-manual.md](language-manual.md)).
- [x] **Compilar** y optimizar su proyecto a un ejecutable nativo autónomo con
  `pyzen build` ([cli.md](cli.md)).
- [x] **Ejecutar** el binario resultante sin Python ni Rust instalados.
- [x] **Trabajar desde un editor compatible** con resaltado, diagnósticos y
  comandos integrados ([vscode-guide.md](vscode-guide.md)).
