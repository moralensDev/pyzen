# Compatibilidad con Python

**Estado:** el análisis léxico, sintáctico, de tipos y la IR (Fases 3-6) están
implementados para todo el lenguaje 0.1, y el backend Cranelift (Fase 7) ya
genera archivos objeto `.o` nativos verificados en CPU para todas las
construcciones numéricas, booleanas y de flujo de control; el runtime de arena
para cadenas/colecciones y el enlazado autónomo llegan en la Fase 8.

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

En esta entrega, todas las construcciones especificadas de 0.1 cuentan con
**verificación estática completa en el frontend** (`Frontend (Fases 3-5)`). Se
marcarán como **Implementado** de extremo a extremo cuando generen y ejecuten
código nativo en las Fases 7-8.

## 3. Construcciones admitidas

| Construcción | Estado | Implementado |
| --- | --- | --- |
| Literales enteros decimales/hex/oct/bin | Especificado | Nativo `.o` (Fase 7) |
| Literales flotantes | Especificado | Nativo `.o` (Fase 7) |
| Booleanos `True`/`False` | Especificado | Nativo `.o` (Fase 7) |
| Cadenas de una línea | Especificado | Frontend + IR (Fases 3-6) |
| `None` | Especificado | Nativo `.o` (Fase 7) |
| Variables con anotación | Especificado | Nativo `.o` (primitivos, Fase 7) |
| Variables con tipo inferido en la primera asignación | Especificado | Nativo `.o` (primitivos, Fase 7) |
| Asignación y reasignación con tipo fijo | Especificado | Nativo `.o` (primitivos, Fase 7) |
| Operadores `+ - * / // %` | Especificado | Nativo `.o` (numéricos, Fase 7) |
| Comparaciones `== != < <= > >=` | Especificado | Nativo `.o` (primitivos, Fase 7) |
| Operadores `and`, `or`, `not` | Especificado | Nativo `.o` (Fase 7) |
| `if` / `elif` / `else` | Especificado | Nativo `.o` (Fase 7) |
| `while` | Especificado | Nativo `.o` (Fase 7) |
| `for` sobre `range`, listas y tuplas homogéneas | Especificado | Frontend + IR (Fases 3-6) |
| `break`, `continue`, `pass` | Especificado | Nativo `.o` (Fase 7) |
| Funciones con parámetros y retorno tipados | Especificado | Nativo `.o` (primitivos, Fase 7) |
| Lectura segura de variables globales en funciones | Especificado | Nativo `.o` (primitivos, Fase 7) |
| Recursión | Especificado | Nativo `.o` (Fase 7) |
| Referencias hacia adelante entre funciones | Especificado | Nativo `.o` (Fase 7) |
| Listas homogéneas mutables por índice (`xs[i] = v`) | Especificado | Frontend + IR (Fases 3-6) |
| Tuplas heterogéneas inmutables | Especificado | Frontend + IR (Fases 3-6) |
| Cadenas inmutables | Especificado | Frontend + IR (Fases 3-6) |
| `print`, `len`, `range`, `int`, `float`, `str`, `input` | Especificado | `print`/`int`/`float` en `.o` (Fase 7); resto en IR (Fase 6) |
| Comentarios de línea | Especificado | Nativo `.o` (Fase 7) |
| Indentación con espacios o tabuladores | Especificado | Nativo `.o` (Fase 7) |
| Continuación implícita dentro de corchetes | Especificado | Nativo `.o` (Fase 7) |

## 4. Diferencias intencionales

| Tema | Python | Pyzen 0.1 | Motivo |
| --- | --- | --- | --- |
| Anotaciones | Opcionales | Obligatorias en funciones | Tipado estático |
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
| Listas | Mutables y redimensionables | Mutables por índice (longitud fija en 0.1) | Arena sin realojamiento |
| Funciones | Objetos de primera clase | No son valores | Backend inicial |
| Funciones anidadas | Permitidas | No permitidas | Sin cierres |
| Variables globales en funciones | Visibles (lectura sin `global`) | Lectura permitida; escritura crea local | Igual que Python sin `global`, verificando asignación definida |
| Resolución de funciones | En tiempo de ejecución | Todo el módulo | Referencias hacia adelante |
| Cadenas | Indexables e iterables | No indexables ni iterables en 0.1 | UTF-8 y runtime |
| `len(str)` | Code points | Escalares Unicode | Equivalente práctico |
| `print` | Varios argumentos | Un argumento | Simplificación |
| `range` | 1-3 argumentos | 1-3 argumentos (`int`) | Compatible con Python |
| `input` en EOF | `EOFError` | Cadena vacía | Sin excepciones |
| Módulos | Importaciones | Un archivo | Fase 12 |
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
- `class`
- `import`, `from ... import ...`
- `pass` sí se admite; `...` (Ellipsis) no
- `;` (punto y coma)
- Continuación con `\`
- Atributos `obj.campo`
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

No hay biblioteca estándar en 0.1 salvo los builtins listados. En particular:

- No hay `math`, `os`, `sys`, `io`, `collections`, `datetime`, `json`, `re`.
- No hay `open`.
- No hay `abs`, `min`, `max`, `sum`, `sorted`, `enumerate`, `zip`, `map`,
  `filter`.
- No hay `Exception` ni jerarquía de errores.
- No hay `__name__`, `__file__` ni `__main__`.
- No hay conversión `bool(x)`; el nombre se reconoce para producir `E0307`.

## 6. Diferencias de ejecución

- El programa es un único archivo.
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

## 7. Pruebas diferenciales

Cuando exista un subconjunto ejecutable, se podrán comparar programas Pyzen y
Python equivalentes bajo las mismas entradas. Las diferencias intencionales de
esta lista deberán documentarse en el propio test.

No se usará una diferencia no documentada para justificar un fallo.

## 8. Actualización de este documento

Cada vez que se implemente una construcción:

1. Se añadirá una prueba positiva.
2. Se añadirá una prueba negativa si corresponde.
3. Se actualizará la columna "Implementado".
4. Se actualizará `CHANGELOG.md`.
5. Si la semántica difiere de Python, se documentará aquí.

No se marcará una característica como compatible solo porque el parser la
acepte. Debe existir implementación y prueba de su comportamiento.
