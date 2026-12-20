# Ejemplos de Pyzen

Estos archivos constituyen la suite de conformidad ejecutable de Pyzen 0.1:

- Los **30 ejemplos válidos** son verificados estáticamente, traducidos a IR y
  compilados a **ejecutables nativos autónomos** que se ejecutan en pruebas de
  integración comprobando su `stdout` exacto.
- Los **77 ejemplos inválidos** son rechazados en compilación verificando su
  código exacto de `invalid/cases.toml`.
- Los **7 ejemplos de runtime** se compilan a ejecutables nativos y se verifica
  que terminan con código `1` y el diagnóstico `E6001`–`E6003` correspondiente.

## Estructura

```text
examples/
├── valid/       Programas que deben ser válidos
├── invalid/     Programas que deben producir errores de compilación
└── runtime/     Programas válidos que deben fallar en ejecución
```

## Ejemplos válidos

| Archivo | Concepto |
| --- | --- |
| `hello_world.pyzen` | `print` y cadena |
| `arithmetic.pyzen` | Aritmética y tipos numéricos |
| `variables.pyzen` | Variables, reasignación y tipos |
| `conditionals.pyzen` | `if` / `elif` / `else` |
| `loops.pyzen` | `while`, `for`, `break`, `continue` |
| `functions.pyzen` | Funciones y referencias hacia adelante |
| `global_read.pyzen` | Lectura de variables globales y sombreado local |
| `factorial.pyzen` | Recursión y retorno |
| `lists.pyzen` | Listas homogéneas mutables por índice |
| `tuples.pyzen` | Tuplas heterogéneas |
| `strings.pyzen` | Cadenas y concatenación |
| `builtins.pyzen` | `input` y `len` |
| `conversions.pyzen` | Conversiones explícitas |
| `comments.pyzen` | Comentarios |
| `definite_assignment.pyzen` | Asignación definida en ramas |
| `empty_collections.pyzen` | Lista vacía con tipo y tupla unitaria |
| `bool_operators.pyzen` | `and`, `or`, `not` |
| `comparisons.pyzen` | Operadores de comparación |
| `unary.pyzen` | Operadores unarios |
| `integer_literals.pyzen` | Literales enteros en varias bases |
| `float_literals.pyzen` | Literales flotantes |
| `none.pyzen` | Tipo y literal `None` |
| `pass.pyzen` | `pass` en bloques vacíos |
| `range_variable.pyzen` | Tipo `range` |
| `tuple_iteration.pyzen` | Iteración de tupla homogénea |
| `empty_tuple.pyzen` | Tupla vacía |
| `inference.pyzen` | Inferencia en la primera asignación |
| `multiline_literals.pyzen` | Continuación implícita en corchetes |
| `classes.pyzen` | Clases, campos tipados, `__init__`, métodos y mutación |
| `classes_composition.pyzen` | Composición de objetos, listas de objetos y clase vacía |

## Ejemplos inválidos

Cada archivo declara en su primera línea el código esperado:

```python
# Esperado: E0301
edad: int = "veinte"
```

El manifiesto `invalid/cases.toml` enumera todos los casos y sus códigos. Un
futuro harness deberá comprobar:

1. Que el compilador rechaza el programa.
2. Que aparece el código esperado.
3. Que la ubicación del diagnóstico es correcta.

### Códigos cubiertos

- Lexer: `E0001`, `E0002`, `E0003`, `E0004`, `E0005`, `E0006`.
- Parser: `E1001`, `E1003`, `E1005`, `E1006`, `E1007`.
- Semántica: `E2001`, `E2002`, `E2003`, `E2004`, `E2005`, `E2006`, `E2007`,
  `E2008`, `E2011`, `E2013`.
- Tipos: `E0301`, `E0302`, `E0303`, `E0304`, `E0305`, `E0306`, `E0307`,
  `E0308`, `E0309`, `E0311`, `E0312`, `E0313`, `E0314`, `E0315`, `E0317`,
  `E0318`, `E0319`.

## Ejemplos de runtime

Son programas válidos que deben fallar durante la ejecución:

| Archivo | Código esperado |
| --- | --- |
| `division_by_zero.pyzen` | `E6001` |
| `modulo_by_zero.pyzen` | `E6001` |
| `float_division_by_zero.pyzen` | `E6001` |
| `integer_overflow.pyzen` | `E6002` |
| `int_float_overflow.pyzen` | `E6002` |
| `index_out_of_bounds.pyzen` | `E6003` |
| `negative_index.pyzen` | `E6003` |

El manifiesto `runtime/cases.toml` enumera los casos.

## Limitaciones

- No hay compilador que los ejecute.
- Algunos códigos dependen de decisiones aún pendientes
  ([pending-decisions.md](../docs/pending-decisions.md)).
- Si una decisión cambia, los ejemplos y manifiestos deben actualizarse.
- No se debe usar un ejemplo para declarar una característica implementada.
