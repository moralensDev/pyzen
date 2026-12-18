# Biblioteca estándar de Pyzen (Fase 11)

**Estado:** implementada y verificada de extremo a extremo en `pyzen-sema`,
`pyzen-ir`, `pyzen-codegen` y `pyzen-runtime` (`libpyzen_runtime.a`), con cero
dependencias de Python.

Todas las funciones de la biblioteca estándar están disponibles en el ámbito
inicial del lenguaje, poseen **firmas estáticamente tipadas** y mantienen la
garantía de cero comportamiento indefinido (reportando diagnósticos de ejecución
`E6001`–`E6007` con archivo, línea y columna exactos cuando falla una
precondición dinámica).

---

## 1. Consola (Entrada y salida estándar)

| Firma | Descripción | Errores de ejecución |
| --- | --- | --- |
| `print(x: int \| float \| bool \| str) -> None` | Escribe `x` seguido de `\n` en `stdout` (`True`/`False` para `bool`, `.0` canónico en `float` entero). | — |
| `eprint(x: int \| float \| bool \| str) -> None` | Escribe `x` seguido de `\n` en `stderr` con el mismo formato canónico de `print`. | — |
| `input() -> str` | Lee una línea UTF-8 desde `stdin` eliminando `\n` o `\r\n` final. Devuelve `""` en EOF. | `E6005` (fallo de E/S), `E6004` (OOM) |

---

## 2. Conversiones, análisis de texto y escalares Unicode

| Firma | Descripción | Errores de ejecución |
| --- | --- | --- |
| `int(x: int \| float) -> int` | Identidad sobre `int`; trunca `float` hacia cero a `i64`. | `E6002` si `x` es `NaN`, `±inf` o excede `i64` |
| `float(x: int \| float) -> float` | Identidad sobre `float`; convierte `int` (`i64`) a `f64` IEEE-754. | — |
| `str(x: int \| float \| bool \| str) -> str` | Convierte valores escalares a su representación textual UTF-8. | `E6004` (OOM) |
| `parse_int(s: str) -> int` | Recorta espacios laterales e interpreta `s` como entero decimal con signo de 64 bits (`i64`). | `E6007` si el formato es inválido o desborda `i64` |
| `parse_float(s: str) -> float` | Recorta espacios laterales e interpreta `s` como número en coma flotante IEEE-754 (`f64`). | `E6007` si el formato no es numérico |
| `ord(c: str) -> int` | Devuelve el punto de código escalar Unicode (`0..=0x10FFFF`) de una cadena de longitud 1. | `E6007` si `len(c) != 1` |
| `chr(codigo: int) -> str` | Construye una cadena UTF-8 de 1 carácter a partir de un escalar Unicode válido. | `E6007` si `codigo` no es un escalar Unicode válido, `E6004` (OOM) |

> **Nota de diseño:** `int("12")` y `float("1.0")` siguen rechazándose en tiempo
> de compilación con `E0307` para distinguir estáticamente las conversiones
> numéricas directas del análisis sintáctico falible de texto (`parse_int`,
> `parse_float`).

---

## 3. Cadenas UTF-8 (`str`)

Todos los índices y longitudes sobre `str` operan en **escalares Unicode** (no
en bytes crudos), garantizando que jamás se corte un carácter UTF-8 multibyte a
la mitad.

| Firma | Descripción | Errores de ejecución |
| --- | --- | --- |
| `len(s: str) -> int` | Número de escalares Unicode en `s`. | — |
| `str_trim(s: str) -> str` | Elimina espacios en blanco Unicode al inicio y al final. | `E6004` (OOM) |
| `str_upper(s: str) -> str` | Convierte `s` a mayúsculas Unicode. | `E6004` (OOM) |
| `str_lower(s: str) -> str` | Convierte `s` a minúsculas Unicode. | `E6004` (OOM) |
| `str_starts_with(s: str, prefijo: str) -> bool` | `True` si `s` comienza con `prefijo`. | — |
| `str_ends_with(s: str, sufijo: str) -> bool` | `True` si `s` termina con `sufijo`. | — |
| `str_contains(s: str, sub: str) -> bool` | `True` si `sub` aparece dentro de `s`. | — |
| `str_find(s: str, sub: str) -> int` | Índice en escalares Unicode de la primera aparición de `sub` en `s`, o `-1` si no aparece. | — |
| `str_replace(s: str, viejo: str, nuevo: str) -> str` | Reemplaza todas las ocurrencias de `viejo` por `nuevo`. | `E6004` (OOM) |
| `str_slice(s: str, inicio: int, fin: int) -> str` | Subcadena en el intervalo semiabierto `[inicio, fin)` de escalares Unicode. | `E6003` si `inicio < 0`, `fin < inicio` o `fin > len(s)` |
| `str_split(s: str, sep: str) -> list[str]` | Divide `s` por el delimitador no vacío `sep`. | `E6007` si `sep == ""`, `E6004` (OOM) |
| `str_join(partes: list[str], sep: str) -> str` | Une los elementos de `partes` intercalando `sep`. | `E6004` (OOM) |

---

## 4. Listas (`list[T]`), Tuplas (`tuple[...]`) y Secuencias (`range`)

| Firma | Descripción | Errores de ejecución |
| --- | --- | --- |
| `len(xs: list[T] \| tuple[...]) -> int` | Cantidad de elementos de la lista o tupla. | — |
| `range(stop: int) -> range`<br>`range(start: int, stop: int) -> range`<br>`range(start: int, stop: int, step: int) -> range` | Secuencia aritmética perezosa de enteros en memoria constante. | `E6001` si `step == 0`, `E6002` si la longitud excede `i64` |
| `list_push(xs: list[T], valor: T) -> None` | Añade `valor` al final de la lista mutable `xs`. | `E6004` (OOM) |
| `list_pop(xs: list[T]) -> T` | Extrae y devuelve el último elemento de `xs`. | `E6003` si `xs` está vacía |
| `list_concat(a: list[T], b: list[T]) -> list[T]` | Construye una nueva lista con los elementos de `a` seguidos de los de `b`. | `E6004` (OOM) |
| `list_slice(xs: list[T], inicio: int, fin: int) -> list[T]` | Construye una nueva sublista con los elementos en `[inicio, fin)`. | `E6003` si `inicio < 0`, `fin < inicio` o `fin > len(xs)` |
| `tuple_to_list(t: tuple[T, ...]) -> list[T]` | Copia una tupla homogénea no vacía en una nueva `list[T]` mutable. | `E6004` (OOM) |

---

## 5. Operaciones matemáticas y de utilidad

| Firma | Descripción | Errores de ejecución |
| --- | --- | --- |
| `abs(x: int) -> int`<br>`abs(x: float) -> float` | Valor absoluto (entero comprobado o IEEE-754 `fabs`). | `E6002` en `abs(i64::MIN)` |
| `min(a: int, b: int) -> int`<br>`min(a: float, b: float) -> float` | Mínimo de dos valores del mismo tipo numérico (en `float` propaga `NaN`). | — |
| `max(a: int, b: int) -> int`<br>`max(a: float, b: float) -> float` | Máximo de dos valores del mismo tipo numérico (en `float` propaga `NaN`). | — |
| `sum(xs: list[int]) -> int`<br>`sum(xs: list[float]) -> float` | Suma todos los elementos de una lista numérica. | `E6002` si `sum(list[int])` desborda `i64` |
| `pow_int(base: int, exp: int) -> int` | Exponenciación entera rápida comprobada (`base ** exp` para `exp >= 0`). | `E6007` si `exp < 0`, `E6002` en overflow `i64` |
| `pow_float(base: float, exp: float) -> float` | Exponenciación en coma flotante IEEE-754. | — |
| `sqrt(x: float) -> float` | Raíz cuadrada real para `x >= 0.0`. | `E6007` si `x < 0.0` |
| `floor(x: float) -> int` | Mayor entero menor o igual que `x`. | `E6002` si `x` es `NaN`, `±inf` o excede `i64` |
| `ceil(x: float) -> int` | Menor entero mayor o igual que `x`. | `E6002` si `x` es `NaN`, `±inf` o excede `i64` |
| `round(x: float) -> int` | Redondeo al entero más cercano, empatando al par (*round-half-to-even*, igual que Python 3). | `E6002` si `x` es `NaN`, `±inf` o excede `i64` |
| `clamp_int(valor: int, minimo: int, maximo: int) -> int` | Limita `valor` al intervalo cerrado `[minimo, maximo]`. | `E6007` si `minimo > maximo` |
| `clamp_float(valor: float, minimo: float, maximo: float) -> float` | Limita `valor` al intervalo cerrado `[minimo, maximo]`. | `E6007` si `minimo > maximo` o algún límite es `NaN` |

---

## 6. Manejo de errores e invariantes

| Firma | Descripción | Errores de ejecución |
| --- | --- | --- |
| `assert_true(condicion: bool, mensaje: str) -> None` | Comprueba una invariante dinámica; si `condicion` es `False`, muestra un diagnóstico estructurado con `mensaje` y termina el proceso con código `1`. | `E6006` si `not condicion` |
| `panic(mensaje: str) -> None` | Aborta inmediatamente la ejecución mostrando un diagnóstico estructurado con `mensaje` y ubicación exacta. | `E6006` siempre |

---

## 7. Acceso básico a archivos UTF-8

| Firma | Descripción | Errores de ejecución |
| --- | --- | --- |
| `file_exists(ruta: str) -> bool` | Devuelve `True` si `ruta` existe en el sistema de archivos, `False` si no. | — |
| `read_file(ruta: str) -> str` | Lee el contenido completo de un archivo de texto UTF-8. | `E6005` si falla la lectura o no es UTF-8 válido, `E6004` (OOM) |
| `write_file(ruta: str, contenido: str) -> None` | Crea o sobrescribe `ruta` con `contenido` UTF-8. | `E6005` si falla la escritura |
| `append_file(ruta: str, contenido: str) -> None` | Añade `contenido` UTF-8 al final de `ruta` (creándolo si no existe). | `E6005` si falla la apertura/escritura |

---

## 8. Ejemplo completo

```python
write_file("notas.txt", "10, 20, 30\n")
crudo: str = str_trim(read_file("notas.txt"))
partes: list[str] = str_split(crudo, ",")

numeros: list[int] = []
for p in partes:
    list_push(numeros, parse_int(p))

total: int = sum(numeros)
assert_true(total == 60, "la suma debe ser 60")
print("Promedio: " + str(float(total) / float(len(numeros))))
```
