# Revisión de la Fase 13 — Clases y POO

**Estado:** completada y verificada de extremo a extremo (sin herencia).

## 1. Alcance implementado

1. **AST y Parser (`pyzen-ast`, `pyzen-parser`):**
   - `StmtKind::ClassDef` con `FieldDecl` (campo tipado) y `MethodDef`
     (`self`, parámetros tipados, retorno obligatorio y cuerpo).
   - `AssignTarget::Attr` para `obj.campo = valor` y `TypeExprKind::Qualified`
     para anotaciones como `modelos.Usuario`.
   - Rechazo explícito con `E1007` de herencia/listas de clases base, clases
     anidadas, decoradores y valores por defecto de campos. En el cuerpo de la
     clase solo se admiten campos, métodos y `pass`.

2. **Análisis semántico (`pyzen-sema`):**
   - `ClassId` (nombre + módulo canónico), `Type::Class`, `ClassInfo`,
     `ClassFieldInfo`, `ResolvedConstruction`, `ResolvedMethodCall` y
     `ResolvedFieldAccess`.
   - Registro en tres pasadas: nombres de clase (permite tipos mutuamente
     recursivos), esquema de campos/firmas de métodos, y comprobación de cuerpos.
   - `self` obligatorio como primer parámetro (`E0319`), campos duplicados o en
     conflicto con métodos (`E2002`), campos no inicializados en todas las rutas
     de `__init__` (`E2013`), lectura de un campo antes de asignarse en
     `__init__` (`E2013`), miembros desconocidos (`E0318`) y visibilidad `_`
     (`E2011`).
   - Resolución de construcción `Clase(...)` / `mod.Clase(...)`, métodos de
     instancia y acceso/mutación de campos. Sin herencia el despacho es estático.

3. **IR (`pyzen-ir`):**
   - `IrType::Class(nombre canónico)` y las instrucciones `ObjectNew`,
     `ObjectGet` y `ObjectSet`, verificadas y soportadas por el optimizador
     (las lecturas de campo son puras; las escrituras y asignaciones no se
     eliminan).
   - Cada método se baja a una función IR ordinaria `<Clase>.<metodo>` (y
     `<mod>::<Clase>.<metodo>` entre módulos), registrada antes de bajar cuerpos.

4. **Backend y runtime (`pyzen-codegen`, `pyzen-runtime`):**
   - Objetos como handles de 64 bits sobre la arena: `pyzen_rt_object_new`,
     `pyzen_rt_object_get` y `pyzen_rt_object_set` con diagnósticos `E6004`
     (memoria) y `E6003` (campo fuera de rango).
   - Empaquetado/desempaquetado de campos por tipo (entero, float, bool,
     cadena, lista, tupla, rango y otra clase) reutilizando el ABI existente.

## 2. Decisiones de diseño de 0.1

- Sin herencia, polimorfismo, decoradores, métodos estáticos/de clase ni
  propiedades.
- Una clase con campos debe definir `__init__` y asignar todos los campos en
  todas las rutas. Los campos son privados de facto hasta su inicialización.
- `self` es un parámetro normal de la función IR; su tipo es la propia clase.
- Los objetos son referencias de arena sin liberación hasta el final del
  proceso; las referencias cíclicas son seguras y no requieren recolector.
- Solo se admite acceso a campos y métodos sobre objetos: nada de aritmética,
  comparación, indexación, conversión, impresión ni iteración.

## 3. Verificación

- `cargo fmt --all -- --check`.
- `cargo clippy --workspace --all-targets -- -D warnings`.
- `cargo build --workspace`.
- `cargo test --workspace`: pruebas unitarias, harness de conformidad y
  ejecución nativa de la suite completa.
- Ejemplos nuevos: `examples/valid/classes.pyzen`,
  `examples/valid/classes_composition.pyzen` y 12 casos inválidos de clases en
  `examples/invalid/` (con `cases.toml`).
- Prueba de integración multimódulo: importación de clases, construcción
  cualificada, métodos y visibilidad `_` entre módulos.

## 4. Limitaciones conocidas

- No hay herencia ni protocolos.
- El despacho de métodos es estático.
- La asignación definida de campos solo se analiza dentro de `__init__`; un
  campo asignado en un método auxiliar llamado desde `__init__` no cuenta.
- La arena no libera objetos hasta el final del proceso.
