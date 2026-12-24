# Manual del lenguaje Pyzen

**Versión:** 0.1.0  
**Extensión de archivos:** `.pyzen`

Este manual explica de forma práctica y completa la sintaxis, el sistema de
tipos estáticos y las reglas semánticas de **Pyzen 0.1**. Para la gramática
formal EBNF y las reglas de inferencia matemática del verificador, consulta
también [language-spec.md](language-spec.md), [grammar.md](grammar.md) y
[type-system.md](type-system.md).

---

## 1. Filosofía del lenguaje

Pyzen combina tres principios:

1. **Sintaxis familiar de Python:** bloques por indentación, comentarios con
   `#`, `def`, `class`, `if`/`elif`/`else`, `while`, `for`, `import` y
   anotaciones estándar `nombre: Tipo` y `-> Retorno`.
2. **Tipado estático obligatorio y explícito:** toda variable nueva, parámetro,
   retorno y campo de clase declara su tipo explícitamente (`E0320`). No hay
   conversiones implícitas entre tipos ni coerción booleana («truthiness»).
3. **Ejecución nativa autónoma (AOT):** el compilador `pyzen` traduce el código
   directamente a un ejecutable nativo mediante una IR verificada y Cranelift,
   sin requerir Python instalado y sin comportamiento indefinido.

---

## 2. Estructura léxica, comentarios y literales

- **Codificación:** UTF-8 (acepta finales de línea `LF` y `CRLF`).
- **Identificadores:** `[A-Za-z_][A-Za-z0-9_]*` (sensibles a mayúsculas). Un
  prefijo `_` marca un símbolo como privado a su módulo (`E2011`).
- **Comentarios:** comienzan con `#` hasta el final de la línea.
- **Indentación:** define los bloques tras `:`. Dentro de `(...)` y `[...]` se
  permite continuar expresiones en varias líneas sin barras invertidas.

### Literales primitivos

```python
# Enteros con signo de 64 bits (i64): decimal, hex, octal, binario y separadores _
edad: int = 30
mascara: int = 0xFF_00
permisos: int = 0o755
banderas: int = 0b1010

# Coma flotante IEEE 754 de 64 bits (f64)
pi: float = 3.14159
escala: float = 1.5e-3

# Booleanos (no son subtipo de int)
activo: bool = True
terminado: bool = False

# Cadenas UTF-8 inmutables de una línea (escapes: \\, \', \", \n, \t, \r, \0)
saludo: str = "Hola,\nPyzen"

# Ausencia de valor
vacio: None = None
```

---

## 3. Tipos de datos y variables

### 3.1. Catálogo de tipos en Pyzen 0.1

| Tipo | Descripción | Ejemplo |
| --- | --- | --- |
| `int` | Entero con signo de 64 bits (`i64`) con overflow comprobado (`E6002`) | `42`, `-7` |
| `float` | Número en coma flotante IEEE 754 (`f64`) | `2.5`, `1e6` |
| `bool` | Valor lógico estricto (`True` o `False`) | `True` |
| `str` | Cadena UTF-8 inmutable medida en escalares Unicode | `"texto"` |
| `None` | Tipo unitario de funciones sin valor de retorno | `None` |
| `range` | Secuencia aritmética perezosa de enteros | `range(0, 10, 2)` |
| `list[T]` | Lista homogénea mutable de elementos de tipo `T` | `[1, 2, 3]` |
| `tuple[T1, T2, ...]` | Tupla inmutable de aridad fija (incluye `tuple[]` para `()`) | `(1, "ok")` |
| `NombreClase` | Instancia de una clase definida por el usuario (`mod.Clase` entre módulos) | `Usuario("Ana", 30)` |

### 3.2. Declaración obligatoria y reasignación (`E0320`)

En Pyzen **no hay inferencia implícita al crear variables**:

```python
# Correcto: primera asignación con tipo explícito
contador: int = 0
contador = contador + 1   # Reasignación válida: mantiene el tipo int

# Declaración sin inicializar (debe asignarse en todas las rutas antes de leerse)
resultado: str
if contador > 0:
    resultado = "positivo"
else:
    resultado = "cero o negativo"
print(resultado)
```

> **Nota:** escribir `x = 10` por primera vez sin `: int` produce `E0320`. Los
> dos únicos casos donde el tipo se deduce por contexto son la variable de un
> bucle `for k in ...` (donde la sintaxis de Python no admite `: Tipo`) y el
> literal de lista vacía cuando el destino ya declara el tipo
> (`datos: list[int] = []`).

---

## 4. Expresiones y operadores

### 4.1. Operadores aritméticos y de cadenas

| Operador | Tipos admitidos | Resultado | Notas semánticas |
| --- | --- | --- | --- |
| `+` | `(int, int)`, `(float, float)`, `(str, str)` | Mismo tipo | En `str` concatena; en `int` comprueba desbordamiento (`E6002`). |
| `-`, `*` | `(int, int)` o `(float, float)` | Mismo tipo | Sin mezcla implícita `int` + `float`; usa `float(n)` o `int(x)`. |
| `/` | `(int, int)` o `(float, float)` | `float` | División real (`E6001` si el divisor es `0` o `0.0`). |
| `//`, `%` | `(int, int)` o `(float, float)` | Mismo tipo | División entera hacia $-\infty$ y resto con el signo del divisor (igual que Python; `E6001` en cero). |
| `+x`, `-x` | `int` o `float` | Mismo tipo | `-(-9223372036854775807 - 1)` detecta overflow con `E6002`. |

### 4.2. Comparaciones y lógica booleana

- **Igualdad (`==`, `!=`):** entre dos valores del mismo tipo (`int`, `float`,
  `bool`, `str`, `None`, `list[T]`, `tuple[...]`). No se aplica a `range` ni a
  instancias de `class` (`E0317`).
- **Orden (`<`, `<=`, `>`, `>=`):** entre `(int, int)`, `(float, float)` o
  `(str, str)` (orden lexicográfico por punto de código Unicode).
- **Sin encadenamiento:** escribe `0 <= x and x < 10` (no `0 <= x < 10`, `E1003`).
- **Lógica con cortocircuito:** `and`, `or` y `not` exigen operandos `bool` y
  producen `bool`.

---

## 5. Control de flujo

Las condiciones de `if`, `elif` y `while` **deben tener tipo `bool`** (`if n:`
con `n: int` es un error `E0305`; escribe `if n != 0:`).

```python
limite: int = 5
acumulado: int = 0

for i in range(1, limite + 1):
    if i == 3:
        continue
    acumulado = acumulado + i

while acumulado > 10:
    acumulado = acumulado - 2
    if acumulado == 10:
        break
```

`for variable in iterable:` admite:

- `range(stop)`, `range(start, stop)` y `range(start, stop, step)`.
- `list[T]` (iterando elementos de tipo `T`).
- Tuplas homogéneas no vacías `tuple[T, T, ...]`.

---

## 6. Funciones y reglas de ámbito

Toda función se declara en el nivel superior de un módulo con tipos en todos sus
parámetros y tipo de retorno explícito (`-> None` si no devuelve valor):

```python
FACTOR: int = 10

def escalar(base: int, extra: int) -> int:
    return base * FACTOR + extra

def registrar(mensaje: str) -> None:
    print("[LOG] " + mensaje)
```

Reglas clave:

- **Retorno garantizado (`E0304`):** si el retorno no es `None`, todas las rutas
  de ejecución deben terminar en `return expr` (o `panic(...)`).
- **Referencias hacia adelante y recursión:** las funciones de un módulo pueden
  llamarse entre sí con independencia del orden en que aparezcan en el archivo.
- **Variables de módulo:** las funciones pueden **leer** variables globales
  definidamente inicializadas en el módulo (`FACTOR`), pero no reasignarlas
  desde dentro de una función (no existe `global` en 0.1).

---

## 7. Colecciones: listas y tuplas

```python
# Lista homogénea mutable
precios: list[int] = [100, 200, 300]
precios[1] = 250
list_push(precios, 400)
ultimo: int = list_pop(precios)
print(len(precios))

# Tupla heterogénea inmutable
par: tuple[str, int] = ("id_activo", 7)
etiqueta: str = par[0]
codigo: int = par[1]
```

- Indexación en listas (`xs[i]`): `i` debe ser `int` (`0 <= i < len(xs)`); un
  índice negativo o fuera de rango aborta con `E6003` (no hay índices negativos
  implícitos desde el final en 0.1).
- Indexación en tuplas heterogéneas (`par[0]`): exige un literal entero en
  rango para que el compilador conozca el tipo exacto del elemento en tiempo de
  compilación.

---

## 8. Clases y objetos

Pyzen 0.1 soporta clases nominales de nivel superior sin herencia y con
despacho estático (guía detallada en [classes.md](classes.md)):

```python
class Cuenta:
    titular: str
    _saldo: int

    def __init__(self, titular: str, saldo_inicial: int) -> None:
        self.titular = titular
        self._saldo = saldo_inicial

    def depositar(self, monto: int) -> None:
        assert_true(monto > 0, "el monto debe ser positivo")
        self._saldo = self._saldo + monto

    def obtener_saldo(self) -> int:
        return self._saldo


c: Cuenta = Cuenta("Moralens", 500)
c.depositar(250)
print(c.titular + ": " + str(c.obtener_saldo()))
```

- `self` es obligatorio como primer parámetro de todo método (`E0319`) y no
  lleva anotación de tipo.
- Si la clase tiene campos, `__init__(self, ...) -> None` debe inicializar
  **todos** los campos en todas las rutas antes de leerlos o terminar (`E2013`).
- Los objetos tienen semántica de referencia en la arena del runtime.

---

## 9. Módulos y biblioteca estándar

- **Módulos:** `import utilidades`, `import paquete.sub as sub` y
  `from utilidades import calcular` organizan proyectos de varios archivos sobre
  un grafo acíclico (`E2010`), respetando la privacidad de nombres que comienzan
  con `_` (`E2011`). Consulta la [Guía de proyectos](projects-guide.md) y
  [modules.md](modules.md).
- **Biblioteca estándar nativa:** 39 funciones tipadas disponibles sin
  `import` para consola, conversiones, cadenas UTF-8, listas, matemáticas,
  aserciones y archivos. Consulta la
  [Referencia de la biblioteca estándar](stdlib.md).

---

## 10. Diagnósticos en tiempo de ejecución (`E6001`–`E6007`)

Pyzen 0.1 no usa excepciones ocultas ni permite corrupción de memoria. Si falla
una invariante dinámica, el ejecutable imprime un diagnóstico con el archivo,
línea y columna exactos en `stderr` y finaliza con código de salida `1`:

| Código | Causa |
| --- | --- |
| `E6001` | División o resto por cero, o `range(..., 0)` |
| `E6002` | Desbordamiento de entero de 64 bits (`i64`) o conversión `float -> int` fuera de rango |
| `E6003` | Índice fuera de rango o negativo en listas, subcadenas o `list_pop` vacía |
| `E6004` | Fallo de reserva de memoria en la arena del proceso |
| `E6005` | Error de entrada/salida en `input()`, `read_file`, `write_file` o `append_file` |
| `E6006` | Fallo de aserción (`assert_true`) o aborto explícito (`panic`) |
| `E6007` | Argumento con valor inválido (`parse_int`, `parse_float`, `ord`, `chr`, `sqrt(-1.0)`, `str_split(..., "")`, `clamp_*`) |
