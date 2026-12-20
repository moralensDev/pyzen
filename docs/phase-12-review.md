# Revisión de la Fase 12 — Sistema de módulos y proyectos

**Estado:** completada y verificada de extremo a extremo.

## 1. Alcance implementado

1. **Catálogo de diagnósticos (`crates/pyzen-diagnostics/src/code.rs`):**
   - `E2009_MODULE_NOT_FOUND`: módulo `.pyzen` no encontrado en las raíces del proyecto ni en `[dependencies]`.
   - `E2010_CIRCULAR_IMPORT`: ciclo detectado en el grafo de importaciones con reporte exacto de la cadena (`a -> b -> a`).
   - `E2011_PRIVATE_SYMBOL`: intento de importar o acceder desde fuera a un símbolo privado con prefijo `_`.
   - `E2012_DEPENDENCY_ERROR`: versión SemVer inválida, ruta de dependencia local inexistente, discrepancia de versión o ciclo entre paquetes en `pyzen.toml`.

2. **AST y Parser (`crates/pyzen-ast`, `crates/pyzen-parser`):**
   - Nuevos nodos `ImportItem`, `StmtKind::Import`, `StmtKind::FromImport`, `ExprKind::Attr` y `ExprKind::MethodCall`.
   - Soporte de `import a.b [as alias]`, `from a.b import x [as y], z` (incluidas listas entre paréntesis) en el nivel superior del módulo, acceso calificado `mod.CONST` y llamadas calificadas `pkg.mod.fn(...)` tanto en expresiones como en sentencias.
   - Rechazo explícito con `E1007` para `from m import *`, importaciones relativas (`from .m import x`), `import a, b` múltiples en una línea e importaciones anidadas dentro de bloques.

3. **Resolución multimódulo, ciclos y visibilidad (`crates/pyzen-sema`):**
   - `ModuleResolver`, `FileSystemResolver` (con aislamiento de submódulos internos por paquete `<dep>.<submod>`), `InMemoryResolver` y `check_module_graph`.
   - Detección determinista de ciclos por DFS (`E2010`), ordenación topológica de módulos, control de privacidad `_` (`E2011`), detección de colisiones de nombres importados (`E2002`) y resolución estática de llamadas/atributos calificados (`QualifiedSymbol`).

4. **Bajada multimódulo a IR y generación nativa (`crates/pyzen-ir`, `crates/pyzen-codegen`):**
   - `lower_and_optimize_checked_modules` unifica todos los módulos verificados en un único `IrModule` verificado (`pkg.mod::simbolo`), ejecutando los inicializadores de nivel superior en orden topológico estricto.
   - `SourceFile` compuesto con desplazamiento exacto de `Span`s cuando intervienen múltiples módulos, garantizando que los diagnósticos en tiempo de ejecución (`E6001`–`E6007`) muestren el módulo y la línea exacta donde ocurrió el fallo.
   - Mangling ASCII libre de colisiones en `crates/pyzen-codegen/src/abi.rs` (`pyzen_mfn_...`, `pyzen_mglobal_...`) y APIs `compile_modules_to_object_with_opt` / `compile_modules_to_executable_with_opt`.

5. **Proyectos `pyzen.toml`, `[dependencies]`, SemVer, `pyzen.lock` y caché incremental (`crates/pyzen-cli`):**
   - Soporte completo de `[dependencies]` locales (`nombre = "../ruta"` o `nombre = { path = "../ruta", version = "0.1.0" }`), validación SemVer `MAYOR.MENOR.PARCHE` y detección de ciclos entre paquetes (`E2012`).
   - Generación y sincronización determinista de `pyzen.lock` con sumas de verificación `fnv1a64` por paquete.
   - Caché incremental `build/.pyzen-cache` en `pyzen build` sobre todo el grafo transitivo de archivos `.pyzen`, `pyzen.toml`, `pyzen.lock`, `OptLevel` y versión del compilador.
   - Diagnósticos por módulo de origen en `check`, `build`, `run` y `test` en formatos texto, ANSI y JSON RFC 8259.
   - Proyecto multimódulo de ejemplo en `examples/projects/calculadora/`.

## 2. Verificación de criterios de aceptación (`Plan_maestro_Pyzen.md` §16)

- [x] **Los programas con varios módulos compilan y ejecutan (`-O0` y `-O1`):** verificado en `crates/pyzen-cli/tests/multimodule_projects.rs` y `examples/projects/calculadora/`.
- [x] **Las importaciones se resuelven de forma reproducible:** `FileSystemResolver` e `InMemoryResolver` sin rutas implícitas del sistema ni dependencia de Python.
- [x] **Los errores muestran el módulo de origen:** verificado tanto en errores estáticos (`sub_roto.pyzen` en texto y JSON) como en errores de ejecución (`E6001` dentro de `peligro.pyzen`).
- [x] **Los módulos faltantes y dependencias inválidas producen errores claros:** verificado para `E2009` (`examples/invalid/missing_module.pyzen` y tests CLI) y `E2012` (versión incompatible, SemVer inválido y ruta faltante).
- [x] **Existen pruebas para importaciones circulares (`E2010`), símbolos privados (`E2011`), nombres duplicados (`E2002`), dependencias locales, `pyzen.lock` y recompilación incremental:** verificado en `crates/pyzen-sema/src/lib.rs`, `crates/pyzen-cli/src/project.rs` y `crates/pyzen-cli/tests/multimodule_projects.rs`.
