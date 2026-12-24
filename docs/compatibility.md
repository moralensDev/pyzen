# Guía de compatibilidad con Python

**Estado:** todas las construcciones especificadas de Pyzen 0.1.0 —incluidas la
biblioteca estándar nativa, el sistema de módulos y proyectos y las clases sin
herencia (Fases 0 a 18)— están **implementadas de extremo a extremo** y
verificadas compilando y ejecutando binarios nativos autónomos en Linux
`x86-64`.

## 1. Objetivo de compatibilidad

Pyzen busca compatibilidad **de fuente** para el subconjunto que admite:

- Un programa Pyzen válido debería ser sintácticamente reconocible por un
  lector de Python, salvo por las anotaciones obligatorias y las restricciones
  documentadas.
- No se busca compatibilidad binaria.
- No se busca compatibilidad con el intérprete de Python.
- No se busca ejecutar bibliotecas de Python.
- No se busca que todo programa Python válido sea un programa Pyzen válido.

Pyzen es un lenguaje nuevo, no un modo de Python.

## 2. Leyenda

| Estado | Significado |
| --- | --- |
| **Especificado** | Definido en la especificación; aún no implementado |
| **Implementado** | Existe implementación y pruebas |
| **Excluido** | No se admite en 0.1 |
| **Diferente** | Se admite con semántica distinta de Python |

En Pyzen 0.1.0, **el 100 % de las construcciones especificadas están
implementadas y verificadas en ejecución nativa autónoma**
(`crates/pyzen-codegen/tests/native_execution.rs` y
`crates/pyzen-codegen/tests/differential_python.rs`).

## 3. Construcciones admitidas

| Construcción | Estado | Implementado |
| --- | --- | --- |
| Literales enteros decimales/hex/oct/bin | Especificado | Sí (Ejecutable nativo) |
| Literales flotantes | Especificado | Sí (Ejecutable nativo) |
| Booleanos `True`/`False` | Especificado | Sí (Ejecutable nativo) |
| Cadenas de una línea | Especificado | Sí (Ejecutable nativo) |
| `None` | Especificado | Sí (Ejecutable nativo) |
| Variables con anotación explícita (`x: T = expr`) | Implementado | Sí (Obligatoria en la primera asignación, `E0320`) |
| Variables sin anotación en la primera asignación (`x = expr`) | Excluido | No (Rechazado con `E0320`; solo se deduce en `for v in ...` y `[]` contextual) |
| Asignación y reasignación posterior con tipo fijo | Implementado | Sí (Ejecutable nativo) |
| Operadores `+ - * / // %` | Especificado | Sí (Ejecutable nativo) |
| Comparaciones `== != < <= > >=` | Especificado | Sí (Ejecutable nativo) |
| Operadores `and`, `or`, `not` | Especificado | Sí (Ejecutable nativo) |
| `if` / `elif` / `else` | Especificado | Sí (Ejecutable nativo) |
| `while` | Especificado | Sí (Ejecutable nativo) |
| `for` sobre `range`, listas y tuplas homogéneas | Especificado | Sí (Ejecutable nativo) |
| `break`, `continue`, `pass` | Especificado | Sí (Ejecutable nativo) |
| Funciones con parámetros y retorno tipados | Especificado | Sí (Ejecutable nativo) |
| Lectura segura de variables globales en funciones | Especificado | Sí (Ejecutable nativo) |
| Recursión | Especificado | Sí (Ejecutable nativo) |
| Referencias hacia adelante entre funciones | Especificado | Sí (Ejecutable nativo) |
| Listas homogéneas mutables por índice (`xs[i] = v`) | Especificado | Sí (Ejecutable nativo) |
| Tuplas heterogéneas inmutables | Especificado | Sí (Ejecutable nativo) |
| Cadenas inmutables | Especificado | Sí (Ejecutable nativo) |
| `print`, `eprint`, `len`, `range`, `int`, `float`, `str`, `input` | Especificado | Sí (Ejecutable nativo) |
| Biblioteca estándar Fase 11 (`parse_*`, `ord`/`chr`, `str_*`, `list_*`, `tuple_to_list`, `abs`/`min`/`max`/`sum`/`pow_*`/`sqrt`/`floor`/`ceil`/`round`/`clamp_*`, `assert_true`/`panic`, `*_file`) | Especificado | Sí (Ejecutable nativo, ver [stdlib.md](stdlib.md)) |
| Módulos e importaciones Fase 12 (`import a.b [as c]`, `from a.b import x [as y]`, visibilidad `_`, `[dependencies]`, `pyzen.lock`) | Especificado | Sí (Ejecutable nativo, ver [modules.md](modules.md)) |
| Clases Fase 13 (`class`, campos tipados, `__init__`, métodos, `self`, `obj.campo`, visibilidad `_`) | Especificado | Sí (Ejecutable nativo, sin herencia) |
| Comentarios de línea | Especificado | Sí (Ejecutable nativo) |
| Indentación con espacios o tabuladores | Especificado | Sí (Ejecutable nativo) |
| Continuación implícita dentro de corchetes | Especificado | Sí (Ejecutable nativo) |

## 4. Diferencias intencionales

| Tema | Python | Pyzen 0.1 | Motivo |
| --- | --- | --- | --- |
| Anotaciones | Opcionales | Obligatorias en parámetros, retornos, campos y primera asignación de variables (`E0320`) | Tipado estático explícito sin ambigüedad |
| Verificación | Dinámica | Estática | Seguridad antes de generar código |
| `bool` | Subtipo de `int` | Tipo distinto | Evitar ambigüedad |
| Condiciones | Verdad implícita | Solo `bool` | Reglas explícitas |
| Conversiones | Implícitas | Explícitas | Evitar pérdida silenciosa |
| `int` | Precisión arbitraria | `i64` | Backend nativo inicial |
| Desbordamiento | No ocurre | Error `E6002` | Sin comportamiento indefinido |
| División `/` | `int/int -> float` | Igual | Compatibilidad de operador |
| División `//` | Hacia abajo | Igual | Compatibilidad |
| Resto `%` | Signo del divisor | Igual | Compatibilidad |
| `None` | `NoneType` | Tipo `None` sin opcionales | Simplificación |
| Listas | Mutables y redimensionables | Mutables por índice (`xs[i] = v`) y redimensionables con `list_push` / `list_pop` | Funciones tipadas en 0.1 |
| Clases | Completas (herencia, decoradores, `@property`, ...) | Clases simples: campos tipados, `__init__`, métodos de instancia y `self` | Primera fase de POO; despacho estático |
| Funciones | Objetos de primera clase | No son valores | Backend inicial |
| Funciones anidadas | Permitidas | No permitidas | Sin cierres |
| Variables globales en funciones | Visibles (lectura sin `global`) | Lectura permitida; escritura crea local | Igual que Python sin `global`, verificando asignación definida |
| Resolución de funciones | En tiempo de ejecución | Todo el módulo | Referencias hacia adelante |
| Cadenas | Indexables e iterables | No indexables ni iterables en 0.1 | UTF-8 y runtime |
| `len(str)` | Code points | Escalares Unicode | Equivalente práctico |
| `print` | Varios argumentos | Un argumento | Simplificación |
| `range` | 1-3 argumentos | 1-3 argumentos (`int`) | Compatible con Python |
| `input` en EOF | `EOFError` | Cadena vacía | Sin excepciones |
| Módulos | Importaciones dinámicas arbitrarias | Grafo estático acíclico (`import` / `from ... import`, visibilidad `_`, `[dependencies]`) | Reproducibilidad AOT y detección de ciclos (`E2010`) |
| Excepciones | `try`/`except` | No hay | Fase posterior |
| Memoria | GC | Arena | Simplicidad |

## 5. Construcciones excluidas en 0.1

No se admiten, aunque existen en Python:

### 5.1. Sintaxis

- `**` (exponenciación)
- Operadores bit a bit `& | ^ ~ << >>`
- `is`, `is not`
- `in`, `not in`
- `:=` (walrus)
- `@` (decoradores y multiplicación de matrices)
- Asignación aumentada `+=`, `-=`, etc.
- Operador ternario `a if c else b`
- `lambda`
- `yield`, `yield from`
- `async`, `await`
- `with`
- `match` / `case`
- `assert`
- `del`
- `global`, `nonlocal`
- `raise`, `try`, `except`, `finally`
- Herencia, clases anidadas, decoradores de clase y métodos estáticos/de clase (las clases simples sí se admiten desde la Fase 13)
- `from m import *`, importaciones relativas (`from .m import x`) e `import` dentro de bloques (`import` y `from ... import` de nivel superior sí se admiten desde Fase 12)
- `pass` sí se admite; `...` (Ellipsis) no
- `;` (punto y coma)
- Continuación con `\`
- Slices `x[a:b]`
- Desempaquetado `a, b = ...`
- Comprensiones de listas, diccionarios y conjuntos
- Generadores
- Decoradores
- F-strings
- Cadenas triples
- Cadenas raw
- Bytes
- Diccionarios
- Conjuntos
- `None` como opcional
- Identificadores Unicode

### 5.2. Biblioteca estándar

La Fase 11 incorpora una biblioteca estándar tipada nativa documentada en
[stdlib.md](stdlib.md) (`eprint`, `parse_int`, `parse_float`, `ord`, `chr`,
`str_*`, `list_*`, `tuple_to_list`, `abs`, `min`, `max`, `sum`, `pow_*`, `sqrt`,
`floor`, `ceil`, `round`, `clamp_*`, `assert_true`, `panic`, `read_file`,
`write_file`, `append_file`, `file_exists`). Todavía no existen en 0.1:

- Módulos de la biblioteca estándar de CPython (`import math`, `os`, `sys`,
  `datetime`, `json`, `re` — Pyzen resuelve módulos propios `.pyzen` y
  dependencias declaradas en `pyzen.toml`, véase [modules.md](modules.md), pero
  no paquetes de Python).
- Funciones de orden superior o iteradores perezosos (`sorted`, `enumerate`,
  `zip`, `map`, `filter`).
- `Exception` ni jerarquía de excepciones capturables (`try`/`except`).
- `__name__`, `__file__` ni `__main__`.
- Conversión `bool(x)` ni `int("12")` / `float("1.0")` (se usan comparaciones
  explícitas y `parse_int` / `parse_float`; `bool(...)` produce `E0307`).

## 6. Diferencias de ejecución

- Un programa puede ser un archivo `.pyzen` suelto o un proyecto multimódulo con
  `pyzen.toml`, compilado siempre a un único binario nativo autónomo.
- No se ejecuta con el intérprete de Python.
- No hay REPL.
- No hay argumentos de línea de comandos en 0.1.
- No hay variables de entorno.
- No hay recolección de basura.
- No hay excepciones de usuario.
- Los errores de runtime terminan el proceso.
- El código de salida es 0 o 1 (2 para errores de uso de la CLI).
- El formato de `float` puede diferir de Python en casos límite.
- `input` al EOF devuelve `""`.
- La impresión de `bool` usa `True`/`False`.
- `None` no se imprime con `print` en 0.1.

## 7. Pruebas diferenciales contra CPython

La suite `crates/pyzen-codegen/tests/differential_python.rs` ejecuta todos los
ejemplos válidos con semántica compartida (29 programas; `empty_tuple.pyzen` se
excluye de forma documentada porque la anotación `tuple[]` es exclusiva de
Pyzen) tanto con el binario nativo generado por `pyzen` como con `python3`,
exigiendo coincidencia exacta de `stdout` y código de salida.

No se usa ninguna diferencia no documentada para justificar un fallo.

## 8. Actualización de este documento

Cada vez que se implemente una construcción:

1. Se añadirá una prueba positiva.
2. Se añadirá una prueba negativa si corresponde.
3. Se actualizará la columna "Implementado".
4. Se actualizará `CHANGELOG.md`.
5. Si la semántica difiere de Python, se documentará aquí.

No se marcará una característica como compatible solo porque el parser la
acepte. Debe existir implementación y prueba de su comportamiento.
