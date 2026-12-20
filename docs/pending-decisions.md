# Contradicciones y decisiones pendientes

Este documento registra discrepancias del plan original y decisiones
semánticas que necesitan confirmación antes de implementarse. Ninguna de las
decisiones pendientes bloquea la Fase 1 (workspace y pruebas).

## 1. Contradicciones detectadas

### C-01 — Nombre del archivo de especificación

`PLAN_MAESTRO.md` dice que la especificación está en
`PLAN_MAESTRO_PYZEN.md`, pero el archivo real es `Plan_maestro_Pyzen.md`.

**Resolución:** se leyó `Plan_maestro_Pyzen.md`. En Linux los nombres
distinguen mayúsculas. Se recomienda unificar el nombre en una tarea de
documentación.

### C-02 — Alcance de la primera entrega

`PLAN_MAESTRO.md` ordena: "Comienza exclusivamente con la Fase 0 y la
preparación de la Fase 1" y "No implementes todavía el sistema completo de
tipos ni el backend".

La sección 25 de `Plan_maestro_Pyzen.md` dice que la primera entrega debe
incluir también:

- El sistema de diagnósticos.
- El lexer inicial.
- El parser inicial.
- Pruebas de ambos.
- Un programa mínimo analizable.

**Resolución:** se siguió la instrucción operativa de `PLAN_MAESTRO.md`:
Fase 0 + preparación de la Fase 1. Se incluyó el modelo de diagnósticos como
base transversal y para poder probar el workspace, pero **no** se implementaron
lexer ni parser. Se entregarán en las fases 3 y 4. Esta decisión se puede
revisar si se prefiere el alcance de la sección 25.

### C-03 — "Superset de Python" frente a subconjunto tipado

El objetivo general dice "superset de Python". Sin embargo, Pyzen rechaza
programas Python válidos (por ejemplo, funciones sin anotaciones, `bool` como
`int`, verdad implícita).

**Resolución:** Pyzen es un **subconjunto tipado** de la sintaxis de Python, no
un superconjunto estricto. Se documenta en
[language-spec.md](language-spec.md) y
[compatibility.md](compatibility.md).

### C-04 — Alcance del lenguaje frente al orden del backend

La Fase 0 incluye listas, tuplas, cadenas y `for`. La Fase 7 dice que el backend
debe empezar por funciones numéricas y no intentar listas, clases, excepciones
ni cadenas complejas antes de que los primitivos funcionen.

**Resolución:** la especificación describe el lenguaje 0.1 completo, pero la
implementación avanza por hitos. La matriz de
[compatibility.md](compatibility.md) distingue "especificado" de
"implementado". No se declarará una construcción compatible hasta que exista
implementación y prueba.

### C-05 — Excepciones

La Fase 0 pide definir el comportamiento de las excepciones, pero el alcance
inicial no incluye `try`/`except` y el runtime de la Fase 8 solo menciona
errores de ejecución.

**Resolución propuesta:** no hay excepciones de usuario en 0.1. Los errores de
runtime terminan el proceso. `input` al EOF devuelve `""`. Ver ADR-0011.

### C-06 — Modelo de memoria

La Fase 0 pide definir el modelo de memoria inicial, pero la Fase 8 dice que la
primera versión debe elegir una estrategia concreta y documentarla.

**Resolución propuesta:** arena por proceso en 0.1, sin liberación hasta el
final. Ver ADR-0009 y [memory-model.md](memory-model.md).

### C-07 — `None` como tipo

La lista de tipos iniciales incluye `None`, pero Python usa `NoneType` y los
opcionales son un caso aparte.

**Resolución propuesta:** `None` es un tipo unitario. No hay `Optional[T]` en
0.1. Una variable no puede contener `None` o `int` alternativamente.

### C-08 — Estructura de pruebas

La estructura propuesta tiene `tests/` en la raíz con subdirectorios por
categoría. Cargo no ejecuta automáticamente un `tests/` de la raíz de un
workspace virtual.

**Resolución:** las pruebas unitarias y de integración viven en cada crate
(`crates/<crate>/tests/`). El `tests/` de la raíz se reserva para fixtures y
para un futuro harness de integración del lenguaje. `scripts/test.sh` ejecuta
`cargo test --workspace`.

### C-09 — `pyzen test`

La CLI prevé `pyzen test` para "ejecutar las pruebas del proyecto Pyzen". No
está definido si se refiere a pruebas del compilador, del proyecto del usuario o
a ambas.

**Resolución:** se pospone a la Fase 10/12. No se implementa un comando
ambiguo.

### C-10 — Licencia

El plan exige `LICENSE` pero no especifica la licencia.

**Resolución propuesta:** MIT. Ver ADR-0015.

### C-11 — Idioma de los diagnósticos

La especificación y los ejemplos están en español, pero el código y los
identificadores están en inglés.

**Resolución propuesta:** mensajes de diagnóstico en español para 0.1; códigos
neutrales. Ver ADR-0014.

### C-12 — Nombre del directorio raíz

La estructura propuesta usa `pyzen/`; el directorio actual es
`pyzen-ecosystem/`.

**Resolución:** se usa el directorio actual. El nombre del repositorio no afecta
al workspace.

### C-13 — Ejemplo de clases en la primera entrega

La estructura propuesta incluye `examples/classes.pyzen`, pero las clases se
posponen a la Fase 13.

**Resolución:** implementado en la Fase 13. Los ejemplos viven en
`examples/valid/classes.pyzen` y `examples/valid/classes_composition.pyzen`.

### C-14 — "Programa mínimo analizable" sin parser

La sección 25 pide un programa mínimo que pueda analizarse sintácticamente, pero
el parser es Fase 4.

**Resolución:** los ejemplos de `examples/valid/` son la base para ese programa.
La prueba de análisis se añadirá con el parser.

## 2. Decisiones semánticas confirmadas

Las siguientes decisiones fueron revisadas y confirmadas antes de implementar
las fases 3, 4 y 5:

### D-01 — Conversiones implícitas

- **Decisión confirmada:** (a) ninguna conversión implícita. `int + float` es
  error (`E0304`); se usa `float(x)`. Ver ADR-0006.

### D-02 — Ámbito y acceso a globales

- **Decisión confirmada:** (b) ámbito de función con **lectura segura de
  variables globales** (de módulo). Asignar `x = ...` dentro de una función
  declara/modifica una variable local; leer un nombre no local resuelve a la
  variable de módulo si está definidamente asignada antes de la llamada en el
  nivel superior. Ver ADR-0010.

### D-03 — Modelo de memoria

- **Decisión confirmada:** (a) arena por proceso en 0.1; las clases (Fase 13)
  también usan la arena. Se revisará con conteo de referencias o GC si se
  añaden cierres o se quiere liberar memoria antes del final. Ver ADR-0009.

### D-04 — Excepciones

- **Decisión confirmada:** (a) sin excepciones de usuario en 0.1; errores de
  runtime terminan el proceso con código 1. Ver ADR-0011.

### D-05 — Semántica de enteros

- **Decisión confirmada:** (a) `i64` con desbordamiento comprobado (`E6002`).
  Ver ADR-0008.

### D-06 — Mutabilidad de listas

- **Decisión confirmada:** mutabilidad en sitio por índice (`xs[i] = valor`) con
  longitud fija en 0.1; redimensionamiento (`append`, `pop`) pospuesto hasta
  introducir sintaxis de métodos. Ver ADR-0016.

### D-07 — Formas de `range`

- **Decisión confirmada:** (c) admitir `range(stop)`, `range(start, stop)` y
  `range(start, stop, step)` con argumentos `int`. Ver ADR-0017.

### D-08 — Referencias hacia adelante

- **Decisión confirmada:** (a) funciones visibles en todo el módulo. Ver
  ADR-0013.

### D-09 — Módulos

- **Decisión confirmada:** (a) un archivo en 0.1 (`import` produce `E1007`).
  Ver ADR-0012.

### D-10 — Idioma de diagnósticos

- **Decisión confirmada:** (a) español para 0.1 con códigos estables neutrales.
  Ver ADR-0014.

### D-11 — Licencia

- **Decisión confirmada:** (a) MIT. Ver ADR-0015.

### D-12 — Alcance y arquitectura de crates

- **Decisión confirmada:** consolidar `types` y `sema` en `pyzen-sema` (y en el
  futuro `codegen` y `linker` en `pyzen-codegen`), usar `unsafe_code = "deny"`
  en el workspace y `#![forbid(unsafe_code)]` en las crates del frontend, y
  completar el frontend completo hasta comprobación de tipos (Fases 2 a 5).
  Ver ADR-0001 y ADR-0005.

## 3. Decisiones que no requieren confirmación

Las siguientes son decisiones estructurales o de implementación y ya están
aplicadas:

- Workspace de Cargo.
- Spans en bytes y columnas en escalares Unicode.
- Sin dependencias externas en las crates fundacionales.
- Toolchain fijada en 1.99.1.
- `unsafe_code = "deny"` en el workspace y `#![forbid(unsafe_code)]` en las
  crates del frontend.
- Formato de diagnóstico inspirado en rustc.
- Pruebas unitarias por crate y CI con formato, Clippy, tests y build.

## 4. Cómo resolver una decisión

1. Discutir la opción propuesta y sus consecuencias.
2. Actualizar este documento y el ADR correspondiente.
3. Actualizar la especificación y la gramática si cambia la sintaxis.
4. Añadir ejemplos válidos e inválidos.
5. Implementar con pruebas.
6. Actualizar `compatibility.md` y `CHANGELOG.md`.
