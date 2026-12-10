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

**Resolución:** no se crea ese ejemplo todavía. Se añadirá cuando las clases
estén especificadas e implementadas.

### C-14 — "Programa mínimo analizable" sin parser

La sección 25 pide un programa mínimo que pueda analizarse sintácticamente, pero
el parser es Fase 4.

**Resolución:** los ejemplos de `examples/valid/` son la base para ese programa.
La prueba de análisis se añadirá con el parser.

## 2. Decisiones pendientes de confirmación

Las siguientes decisiones afectan a la semántica. Se proponen valores por
defecto para poder avanzar en la documentación, pero no se implementarán en el
comprobador de tipos sin confirmación.

### D-01 — Conversiones implícitas

- **Opciones:** (a) ninguna conversión implícita; (b) permitir `int -> float`
  como widening; (c) permitir conversiones al estilo Python.
- **Propuesta:** (a). `int + float` es error; se usa `float(x)`.
- **Impacto:** ergonomía frente a explicitud y precisión.
- **Bloquea:** Fase 5.

### D-02 — Ámbito y acceso a globales

- **Opciones:** (a) ámbito de función, globales no visibles; (b) ámbito de
  función, globales visibles; (c) ámbito de bloque.
- **Propuesta:** (a).
- **Impacto:** similitud con Python y facilidad de análisis.
- **Bloquea:** Fase 5.

### D-03 — Modelo de memoria

- **Opciones:** (a) arena sin liberación; (b) conteo de referencias; (c) GC
  trazador; (d) híbrido.
- **Propuesta:** (a) para 0.1; decidir (b)/(c)/(d) antes de clases y cierres.
- **Impacto:** consumo de memoria y complejidad del runtime.
- **Bloquea:** Fase 8.

### D-04 — Excepciones

- **Opciones:** (a) sin excepciones de usuario en 0.1; (b) excepciones
  básicas; (c) modelo completo.
- **Propuesta:** (a).
- **Impacto:** simplicidad del runtime; `input` en EOF.
- **Bloquea:** Fase 8.

### D-05 — Semántica de enteros

- **Opciones:** (a) `i64` con desbordamiento comprobado; (b) `i64` con
  wrapping; (c) enteros de precisión arbitraria.
- **Propuesta:** (a).
- **Impacto:** rendimiento, tamaño de binario, compatibilidad con Python.
- **Bloquea:** Fase 7.

### D-06 — Mutabilidad de listas

- **Opciones:** (a) inmutables en 0.1; (b) mutables con `append` y asignación
  por índice.
- **Propuesta:** (a).
- **Impacto:** utilidad frente a complejidad del runtime.
- **Bloquea:** Fase 8/11.

### D-07 — Formas de `range`

- **Opciones:** (a) solo `range(stop)`; (b) `range(start, stop)`;
  (c) `range(start, stop, step)`.
- **Propuesta:** (a) en 0.1.
- **Impacto:** expresividad de los bucles.
- **Bloquea:** Fase 11.

### D-08 — Referencias hacia adelante

- **Opciones:** (a) funciones visibles en todo el módulo; (b) solo después de
  su definición.
- **Propuesta:** (a).
- **Impacto:** recursión mutua y diferencia con Python.
- **Bloquea:** Fase 5.

### D-09 — Módulos

- **Opciones:** (a) un archivo en 0.1; (b) módulos desde el inicio.
- **Propuesta:** (a).
- **Impacto:** alcance inicial.
- **Bloquea:** Fase 12.

### D-10 — Idioma de diagnósticos

- **Opciones:** (a) español; (b) inglés; (c) localización desde el inicio.
- **Propuesta:** (a) para 0.1.
- **Impacto:** experiencia de usuario y documentación.
- **Bloquea:** Fase 2/3 (mensajes).

### D-11 — Licencia

- **Opciones:** (a) MIT; (b) Apache-2.0; (c) dual MIT/Apache-2.0.
- **Propuesta:** (a).
- **Impacto:** distribución y contribuciones.
- **Bloquea:** publicación.

### D-12 — Alcance de la primera entrega

- **Opciones:** (a) Fase 0 + Fase 1; (b) además diagnósticos, lexer y parser.
- **Propuesta:** (a), con el modelo de diagnósticos ya incluido.
- **Impacto:** tiempo hasta el primer programa analizable.
- **Bloquea:** nada; se puede ampliar en la siguiente entrega.

## 3. Decisiones que no requieren confirmación

Las siguientes son decisiones estructurales o de implementación y ya están
aplicadas:

- Workspace de Cargo.
- Spans en bytes y columnas en escalares Unicode.
- Sin dependencias externas en las crates fundacionales.
- Toolchain fijada en 1.99.1.
- `unsafe_code = "forbid"`.
- Formato de diagnóstico inspirado en rustc.
- Pruebas unitarias por crate y CI con formato, Clippy, tests y build.

## 4. Cómo resolver una decisión

1. Discutir la opción propuesta y sus consecuencias.
2. Actualizar este documento y el ADR correspondiente.
3. Actualizar la especificación y la gramática si cambia la sintaxis.
4. Añadir ejemplos válidos e inválidos.
5. Implementar con pruebas.
6. Actualizar `compatibility.md` y `CHANGELOG.md`.
