# Especificación del lenguaje Pyzen

**Versión de la especificación:** 0.1.0  
**Estado:** implementada y verificada de extremo a extremo en Linux `x86-64`  
**Extensión de archivos:** `.pyzen`  
**Plataforma objetivo verificada:** Linux x86-64

> Para una introducción guiada paso a paso orientada a usuarios, consulta el
> [Manual del lenguaje](language-manual.md). El estado detallado frente a Python
> se mantiene en [compatibility.md](compatibility.md).

## 1. Objetivo y principios

Pyzen conserva la sintaxis de Python para las construcciones que admite, pero
no es un intérprete de Python ni un superconjunto estricto de Python:

- Es un **subconjunto tipado** de la sintaxis de Python.
- El tipado es **estático y obligatorio**.
- Las anotaciones de tipos son requisitos del compilador, no sugerencias.
- El código se compila a un ejecutable nativo y no requiere Python instalado.
- Los errores de tipos impiden generar el ejecutable.
- No hay conversiones implícitas entre tipos.
- No hay comportamiento indefinido: los errores en tiempo de ejecución se
  detectan y terminan el proceso con un diagnóstico.

### 1.1. Diferencias intencionales con Python

Las más importantes:

| Tema | Python | Pyzen 0.1 |
| --- | --- | --- |
| Anotaciones | Opcionales | Obligatorias en parámetros, retorno y primera asignación de variables (`E0320`) |
| Verificación | Dinámica | Estática, antes de generar código |
| `bool` | Subtipo de `int` | Tipo distinto, sin aritmética |
| Verdad | Cualquier valor puede ser verdadero/falso | Las condiciones deben ser `bool` |
| Conversiones | Implícitas y dinámicas | Explícitas; sin mezcla numérica implícita |
| Enteros | Precisión arbitraria | `i64` con desbordamiento comprobado |
| Excepciones | `try`/`except` | No hay excepciones de usuario en 0.1 |
| Memoria | Recolector de basura | Arena sin liberación hasta el final (0.1) |
| Módulos | Importaciones dinámicas | Grafo estático DAG (`import`, `from ... import ...`, `pyzen.toml`) |

La lista completa está en [compatibility.md](compatibility.md).

## 2. Estructura léxica

### 2.1. Codificación y líneas

- El código fuente es UTF-8.
- Se acepta un BOM UTF-8 al inicio y se ignora.
- Se aceptan finales de línea `LF` y `CRLF`.
- Un `CR` aislado es un error léxico (`E0007`).
- El compilador conserva las posiciones originales en bytes para los
  diagnósticos.

### 2.2. Identificadores

En 0.1, un identificador cumple:

```text
[A-Za-z_][A-Za-z0-9_]*
```

Los identificadores Unicode se posponen. Los identificadores distinguen
mayúsculas y minúsculas.

### 2.3. Palabras clave

Están reservadas las palabras clave duras de Python:

```text
False  None  True  and  as  assert  async  await  break  class
continue  def  del  elif  else  except  finally  for  from  global
if  import  in  is  lambda  nonlocal  not  or  pass  raise  return
try  while  with  yield
```

También se reservan para el futuro:

```text
match  case
```

Una palabra clave no puede usarse como identificador. Las palabras que no se
admiten en 0.1 producen un diagnóstico de sintaxis, no se reinterpretan.

### 2.4. Comentarios

Un comentario comienza con `#` y termina al final de la línea. No hay
comentarios de bloque. Un comentario no afecta a la indentación.

### 2.5. Literales

#### Enteros

Se admiten:

```text
123
0
1_000_000
0xFF
0o755
0b1010
```

El valor debe estar en el rango de `i64`:
`-9_223_372_036_854_775_808 ..= 9_223_372_036_854_775_807`.
Un literal fuera de rango es un error léxico (`E0005`).

El literal positivo debe caber en `i64`; por tanto
`-9223372036854775808` no se puede escribir directamente, porque el literal
`9223372036854775808` no cabe. Se puede construir como
`-9223372036854775807 - 1`.

#### Flotantes

Se admiten formas decimales con punto y/o exponente:

```text
1.0
0.5
.5
1.
1e3
1.5e-3
2E+10
```

El valor se representa como `f64` IEEE 754 binario64. No se admiten `nan` ni
`inf` como literales; pueden aparecer como resultado de operaciones IEEE.

#### Booleanos

`True` y `False`. No son enteros.

#### Cadenas

Se admiten cadenas de una línea con comillas simples o dobles:

```python
"Hola"
'Pyzen'
"línea\nsiguiente"
```

Escapes admitidos:

```text
\\  \'  \"  \n  \t  \r  \0
```

Cualquier otro escape es un error léxico (`E0004`). Las cadenas sin cerrar
producen `E0003`. Las cadenas triples, las cadenas raw, las f-strings y los
bytes se posponen.

Las cadenas son inmutables y se interpretan como texto UTF-8. `len` cuenta
escalares Unicode, no bytes. La indexación y la iteración de cadenas no se
admiten en 0.1; sí la concatenación con `+` y la comparación.

#### `None`

El literal `None` representa el único valor del tipo `None`.

### 2.6. Operadores y delimitadores

```text
+  -  *  /  //  %  ==  !=  <  <=  >  >=
=  :  ,  ->  (  )  [  ]
```

Los operadores `and`, `or` y `not` son palabras clave. No se admiten en 0.1:

```text
**  &  |  ^  ~  <<  >>  :=  @  +=  -=  *=  /=  //=  %=  is  in
```

Tampoco se admiten atributos (`.`) ni slices (`:` dentro de corchetes).

### 2.7. Indentación

La indentación forma parte de la sintaxis. El lexer emite `NEWLINE`, `INDENT`
y `DEDENT`.

Reglas:

1. Al inicio de una línea lógica se mide la indentación.
2. Un tabulador avanza hasta el siguiente múltiplo de 8 columnas.
3. Si la indentación es mayor que la del bloque actual, se emite `INDENT`.
4. Si es igual, no se emite nada.
5. Si es menor, se emiten tantos `DEDENT` como niveles se cierren.
6. Una indentación que no coincide con ningún nivel abierto es un error
   (`E0002`).
7. Mezclar tabuladores y espacios dentro del mismo prefijo de indentación es un
   error (`E0006`), aunque el ancho calculado coincida.
8. Las líneas en blanco y las que solo contienen comentarios no alteran la
   indentación.
9. Al final del archivo se emiten los `DEDENT` pendientes y `EOF`.

Ejemplo válido:

```python
def f(x: int) -> int:
    if x > 0:
        return x
    return 0
```

### 2.8. Continuación de líneas

Dentro de paréntesis `(` `)` y corchetes `[` `]` se ignoran los saltos de línea
a efectos de `NEWLINE`. La indentación de esas líneas de continuación tampoco
es significativa: no se emiten `INDENT` ni `DEDENT`. No se admite la
continuación explícita con `\`. Los puntos y coma no se admiten.

## 3. Tipos

### 3.1. Tipos iniciales

```text
int
float
bool
str
None
list[T]
tuple[T1, T2, ...]
range
NombreDeClase
```

Una clase declarada con `class` introduce un tipo nominal propio. Cada clase es
un tipo distinto: dos clases con la misma estructura no son intercambiables.

`range` es un tipo opaco producido por la función incorporada `range`. No se
puede construir directamente ni indexar en 0.1.

`None` es un tipo unitario. No existe `Optional[T]` en 0.1; una variable no
puede contener `None` y un valor de otro tipo a la vez.

No hay tipos de función de primera clase, uniones, intersecciones, alias,
genéricos definidos por el usuario ni herencia entre clases.

### 3.2. Igualdad de tipos

Dos tipos son iguales si tienen la misma estructura:

- `int`, `float`, `bool`, `str`, `None` y `range` son iguales a sí mismos.
- `list[T]` es igual a `list[U]` si `T` es igual a `U`.
- `tuple[T1, ..., Tn]` es igual a `tuple[U1, ..., Un]` si todas las posiciones
  son iguales.
- Dos tipos de clase son iguales solo si identifican la misma clase declarada
  (mismo nombre canónico y mismo módulo de origen).

No hay subtipos en 0.1 (tampoco entre clases: no hay herencia).

### 3.3. Conversiones

No hay conversiones implícitas. En particular:

- `int` no se convierte automáticamente en `float`.
- `float` no se convierte automáticamente en `int`.
- `bool` no se convierte automáticamente en `int`.
- `str` no se convierte automáticamente en ningún otro tipo.

Las conversiones explícitas disponibles son:

```text
int(x: int) -> int          # identidad
int(x: float) -> int        # trunca hacia cero
float(x: int) -> float
float(x: float) -> float    # identidad
str(x: int) -> str
str(x: float) -> str
str(x: bool) -> str
str(x: str) -> str          # identidad
```

No se admiten `int(str)`, `float(str)` ni `bool(x)` en 0.1.

`int(x: float)` trunca hacia cero. Si el valor truncado no cabe en `i64`, o si
`x` es `NaN` o infinito, el proceso termina con `E6002`.

La razón para no permitir `int -> float` implícito es que `f64` no representa
exactamente todos los valores de `i64`; una conversión que puede perder
precisión debe ser visible en el código.

## 4. Variables, ámbitos y asignaciones

### 4.1. Ámbitos

Hay dos ámbitos:

1. **Ámbito de módulo:** variables y funciones definidas en el nivel superior.
2. **Ámbito de función:** parámetros y variables locales de una función.

Reglas:

- El ámbito de una función es **de función completa**, no de bloque, como en
  Python. Una variable asignada dentro de un `if` o un `for` pertenece al
  ámbito actual (módulo o función), no al bloque.
- No hay funciones anidadas en 0.1.
- No hay `global` ni `nonlocal`.
- Una función **puede leer variables del módulo** cuando no están sombreadas
  localmente y han sido definidamente asignadas antes de que la función sea
  llamada en el nivel superior (y al final del módulo).
- Asignar un nombre simple (`x = ...` o `x: T = ...`) dentro de una función
  declara o modifica siempre una **variable local** en el ámbito de esa función
  (no existe `global` en 0.1). Sí se permite mutar por índice elementos de una
  lista de módulo (`lista_global[0] = 1`).
- Las definiciones de funciones del módulo son visibles en todo el módulo,
  incluso antes de su línea de definición. Esto permite referencias hacia
  adelante y no cambia la semántica porque las funciones no son valores.
- Una variable de módulo o una función del módulo puede sombrear un builtin en
  el ámbito de módulo. Una variable local puede sombrear una función del módulo
  o un builtin dentro de su función. Un nombre duplicado en el mismo ámbito es
  un error (`E2002`).
- Los nombres de tipo de las anotaciones son independientes de las variables.
  `int` sigue siendo el tipo integrado aunque exista una variable llamada
  `int`; las variables no pueden usarse como tipos.

### 4.2. Formas de declaración y asignación

```python
# Declaración con tipo e inicialización.
x: int = 1

# Declaración sin inicialización; debe asignarse antes de usarse.
y: int
y = 2

# La primera asignación exige anotación: no hay inferencia implícita.
z: int = 3

# Asignación posterior: el tipo debe coincidir exactamente.
z = 4

# Asignación por índice sobre una lista mutable.
xs: list[int] = [10, 20]
xs[0] = 99
```

Reglas:

- `x: T = expr` declara `x` con tipo `T` y comprueba `expr : T`.
- `x: T` declara `x` sin inicializar.
- La primera asignación `x = expr` sin anotación previa es un error
  (`E0320`): toda variable nueva se declara con `x: T = expr`. No hay
  inferencia implícita.
- Las asignaciones posteriores exigen que el tipo de `expr` sea exactamente el
  tipo de `x`.
- La única variable que se infiere es la de un bucle `for variable in ...`,
  porque la sintaxis no admite anotación en el encabezado del bucle.
- No se puede redeclarar una variable en el mismo ámbito (`E2002`).
- El destino de una asignación es un nombre simple, una expresión indexada
  `objeto[indice] = expr` sobre `list[T]` o un campo `objeto.campo = expr`.
  No hay asignación desempaquetada a tuplas en 0.1 (`E1006`).
- Los parámetros son variables locales y pueden reasignarse, pero su tipo no
  cambia.

### 4.3. Asignación definida

Una variable debe estar **definidamente asignada** en todos los caminos antes de
leerse. El análisis es conservador:

- Una asignación dentro de un `if` sin `else` no cuenta como definida después
  del `if`.
- Con `if`/`elif`/`else`, una variable está definida después solo si está
  definida al final de todas las ramas.
- Las asignaciones dentro de `while` o `for` no cuentan como definidas después
  del bucle, porque el cuerpo puede no ejecutarse.
- El objetivo de un `for` no está definido después del bucle.
- Un `return`, `break` o `continue` termina el camino actual.
- Una variable declarada sin inicializar y leída antes de una asignación
  definida produce `E2003`.

Ejemplo inválido:

```python
if True:
    x: int = 1
print(x)  # E2003: x no está definidamente asignada
```

### 4.4. Mutabilidad

- Las variables se pueden reasignar, pero no cambiar de tipo.
- Las cadenas son inmutables.
- Las listas son mutables por índice (`xs[i] = valor`) y redimensionables
  dinámicamente mediante las funciones tipadas `list_push(xs, valor)` y
  `list_pop(xs)` de la biblioteca estándar ([stdlib.md](stdlib.md)).
- Las tuplas son inmutables.
- `range` es inmutable y opaco.

## 5. Expresiones

### 5.1. Precedencia

De menor a mayor:

| Nivel | Operadores | Asociatividad |
| --- | --- | --- |
| 1 | `or` | Izquierda, cortocircuito |
| 2 | `and` | Izquierda, cortocircuito |
| 3 | `not` | Prefijo |
| 4 | `==`, `!=`, `<`, `<=`, `>`, `>=` | No encadenables |
| 5 | `+`, `-` | Izquierda |
| 6 | `*`, `/`, `//`, `%` | Izquierda |
| 7 | `+`, `-` unarios | Prefijo |
| 8 | Llamada, indexación | Izquierda |

Las comparaciones **no se encadenan** en 0.1. `a < b < c` es un error de
sintaxis (`E1003`); debe escribirse `a < b and b < c`, teniendo en cuenta que
`b` se evalúa dos veces.

### 5.2. Operadores numéricos

| Operador | Tipos | Resultado | Semántica |
| --- | --- | --- | --- |
| `+` | `int`, `int` | `int` | Suma con desbordamiento comprobado |
| `+` | `float`, `float` | `float` | Suma IEEE 754 |
| `-` | `int`, `int` | `int` | Resta comprobada |
| `-` | `float`, `float` | `float` | Resta IEEE 754 |
| `*` | `int`, `int` | `int` | Producto comprobado |
| `*` | `float`, `float` | `float` | Producto IEEE 754 |
| `/` | `int`, `int` | `float` | División real; divisor cero es error |
| `/` | `float`, `float` | `float` | División IEEE; divisor cero es error |
| `//` | `int`, `int` | `int` | División entera hacia abajo |
| `//` | `float`, `float` | `float` | División entera hacia abajo |
| `%` | `int`, `int` | `int` | Resto con signo del divisor |
| `%` | `float`, `float` | `float` | Resto con signo del divisor |

No se mezclan `int` y `float` en una operación. `1 + 2.0` es un error de tipos
(`E0304`); debe escribirse `float(1) + 2.0`.

`/` sobre dos enteros produce `float`. Esto es una regla del operador, no una
conversión implícita del lenguaje.

La división y el resto siguen la convención de Python: `//` redondea hacia
menos infinito y `%` tiene el signo del divisor. El divisor cero produce un
error en tiempo de ejecución (`E6001`).

### 5.3. Cadenas

- `str + str` concatena y produce `str`.
- `str == str`, `str != str`, `str < str`, etc. comparan lexicográficamente por
  escalares Unicode.
- No se admite `str * int`, `%` de formato, indexación, slicing ni iteración.

### 5.4. Booleanos

- `not` requiere `bool` y produce `bool`.
- `and` y `or` requieren `bool` en ambos lados y producen `bool`.
- `and` y `or` evalúan de forma perezosa (cortocircuito).
- No hay verdad implícita: un `int`, `str`, `list` o `None` no se puede usar
  como condición (`E0305`).

### 5.5. Comparaciones

- `==` y `!=` se admiten para `int`, `float`, `bool`, `str` y `None` cuando
  ambos lados tienen el mismo tipo.
- `<`, `<=`, `>`, `>=` se admiten para `int`, `float` y `str` del mismo tipo.
- No se admite comparar tipos distintos, ni siquiera `int` con `float`.
- `None == None` es válido; `None == 1` es un error de tipos.
- La igualdad estructural de listas y tuplas no se admite en 0.1.

### 5.6. Llamadas

```python
sumar(1, 2)
print("hola")
range(10)
```

- Solo se puede llamar a un nombre de función o a un builtin.
- Los argumentos son posicionales y la aridad debe coincidir exactamente.
- No hay argumentos por nombre, valores por defecto, `*args` ni `**kwargs`.
- No hay funciones como valores, lambdas ni cierres.
- Las llamadas pueden anidarse.
- Una llamada puede usarse como expresión o como instrucción.

### 5.7. Indexación

- `list[T][int]` produce `T`.
- El índice es un `int`; se comprueba en tiempo de ejecución.
- Un índice negativo produce `E6003` en 0.1 (no se admite la indexación negativa
  de Python).
- `tuple[T1, ..., Tn][k]` requiere que `k` sea un literal entero no negativo
  conocido en compilación; produce el tipo de la posición `k`.
- La indexación de `str` y `range` no se admite en 0.1.

### 5.8. Listas y tuplas

```python
xs: list[int] = [1, 2, 3]
par: tuple[int, str] = (1, "uno")
vacio: list[int] = []
unitario: tuple[int] = (1,)
```

- Todos los elementos de una lista deben tener el mismo tipo.
- Una lista vacía necesita un tipo esperado por contexto; si no lo hay, es un
  error (`E0315`).
- La sintaxis `(expr)` es una expresión entre paréntesis; `(expr,)` es una
  tupla de un elemento.
- `()` es la tupla vacía de tipo `tuple[]`.
- No hay desempaquetado de tuplas en asignaciones.
- No hay comprensiones de listas ni generadores.

## 6. Instrucciones

### 6.1. Asignación

Descrita en la sección 4.

### 6.2. `if` / `elif` / `else`

```python
if condicion:
    ...
elif otra_condicion:
    ...
else:
    ...
```

- La condición debe ser `bool`.
- Cada bloque debe contener al menos una instrucción; se puede usar `pass`.
- `elif` es equivalente a un `else` que contiene un `if`.
- No hay expresión condicional (`a if c else b`) en 0.1.

### 6.3. `while`

```python
while condicion:
    ...
```

- La condición debe ser `bool`.
- No hay `else` de bucle.
- `break` y `continue` están permitidos dentro del cuerpo.

### 6.4. `for`

```python
for nombre in iterable:
    ...
```

- El iterable debe ser `range`, `list[T]` o `tuple[...]`.
- El objetivo es un nombre simple; no hay desempaquetado.
- El tipo del objetivo es `int` para `range`, `T` para `list[T]` y el tipo
  correspondiente para una tupla. En una tupla heterogénea, iterar requeriría
  una unión de tipos; por eso **no se admite iterar tuplas heterogéneas** en
  0.1. Se admite iterar `tuple[T, T, ...]` homogéneas.
- No hay `else` de bucle.
- `break` y `continue` están permitidos.

### 6.5. `pass`, `break`, `continue`

- `pass` no hace nada y sirve para bloques vacíos.
- `break` sale del bucle más interno.
- `continue` salta a la siguiente iteración del bucle más interno.
- `break` o `continue` fuera de un bucle producen `E2004` / `E2005`.
- `return` fuera de una función produce `E2006`.

### 6.6. `return`

- En una función con retorno `None`, se permite `return` sin expresión.
- En una función con retorno distinto de `None`, se exige `return expr` con el
  tipo exacto.
- `return expr` en una función `-> None` es un error (`E0303`). Esto incluye
  `return None`; para devolver el valor unitario se usa `return` sin expresión.
- El análisis de rutas exige que todas las rutas de una función no `None`
  terminen en `return`. Si una ruta puede llegar al final del cuerpo, se emite
  `E2007`.
- El análisis es conservador: un `while True` sin `break` no se considera
  automáticamente divergente. Se recomienda escribir un `return` explícito si
  el compilador no puede demostrar la terminación.

### 6.7. Definición de funciones

```python
def nombre(param1: T1, param2: T2) -> R:
    ...
```

- Todos los parámetros llevan anotación de tipo.
- El tipo de retorno es obligatorio; se usa `None` si no se devuelve valor.
- No hay valores por defecto, parámetros por nombre, `*args` ni `**kwargs`.
- No hay sobrecarga: dos funciones con el mismo nombre en el módulo producen
  `E2002`.
- Las funciones se definen solo en el nivel superior.
- Se permite la recursión.
- Se permiten referencias hacia adelante entre funciones del módulo.
- No hay `async`, decoradores, generadores ni `yield`.

### 6.8. Clases

Implementadas en la Fase 13:

```python
class Usuario:
    nombre: str
    edad: int

    def __init__(self, nombre: str, edad: int) -> None:
        self.nombre = nombre
        self.edad = edad

    def cumplir(self) -> None:
        self.edad = self.edad + 1
```

- `class` solo se permite en el nivel superior del módulo. No hay herencia,
  clases anidadas, decoradores, métodos estáticos ni métodos de clase.
- Los campos se declaran `nombre: Tipo`; todos tienen tipo obligatorio y un
  nombre único dentro de la clase.
- Si una clase declara campos, debe definir `__init__` y asignar cada campo en
  todas las rutas de ejecución. `__init__` no puede devolver valor (`-> None`).
- Los métodos de instancia declaran `self` como primer parámetro. La anotación
  de `self` es opcional, pero si aparece debe ser la propia clase (`E0319`).
- `Clase(args...)` construye el objeto y ejecuta `__init__(self, args...)`.
- `obj.campo` lee un campo, `obj.campo = valor` lo escribe y
  `obj.metodo(args...)` llama a un método. El despacho es estático: no hay
  polimorfismo ni métodos virtuales.
- Los objetos son referencias: asignar un objeto a otra variable comparte el
  mismo objeto, no lo copia.
- Un objeto no admite aritmética, comparaciones, indexación, conversión,
  impresión ni iteración; solo acceso a campos y métodos.
- Los miembros con prefijo `_` son privados fuera de su clase (`E2011`).

## 7. Funciones incorporadas

Las firmas se describen de forma informal; `T` representa una restricción
sobre los tipos admitidos, no un genérico definido por el usuario.

| Función | Firma | Comportamiento |
| --- | --- | --- |
| `print` | `print(value: T) -> None` con `T ∈ {int, float, bool, str}` | Escribe el valor y `\n` en stdout |
| `len` | `len(value: T) -> int` con `T ∈ {str, list[E], tuple[...]}` | Longitud en escalares o elementos |
| `range` | `range(stop: int) -> range`, `range(start: int, stop: int) -> range`, `range(start: int, stop: int, step: int) -> range` | Secuencia aritmética de enteros (`step != 0`) |
| `int` | `int(x: int) -> int`, `int(x: float) -> int` | Identidad o truncamiento hacia cero |
| `float` | `float(x: int) -> float`, `float(x: float) -> float` | Identidad o conversión |
| `str` | `str(x: T) -> str` con `T ∈ {int, float, bool, str}` | Representación textual |
| `input` | `input() -> str` | Lee una línea de stdin sin el salto final |

`bool` se reconoce como nombre de conversión, pero ninguna llamada está
admitida en 0.1: cualquier `bool(x)` produce `E0307`.

Reglas:

- `print` acepta exactamente un argumento en 0.1. No imprime listas, tuplas ni
  `None`.
- `range` admite 1, 2 o 3 argumentos enteros (`stop`, `start, stop`, o
  `start, stop, step`). En ejecución, `step == 0` produce `E6001`.
- `len` de una cadena cuenta escalares Unicode.
- `input` al llegar a EOF devuelve la cadena vacía. Python lanza `EOFError`; es
  una diferencia documentada.
- Los builtins pueden sombrearse con una variable (de módulo o local) o una
  función del módulo; en ese ámbito el nombre deja de referirse al builtin.
- Además de las funciones incorporadas básicas (`print`, `len`, `range`,
  `input`, `int`, `float`, `str`), la biblioteca estándar nativa de 0.1
  proporciona funciones tipadas de consola, cadenas, listas, matemáticas,
  aserciones y archivos documentadas en [stdlib.md](stdlib.md). No existen aún
  funciones de orden superior como `map`, `filter` o `sorted`.

### 7.1. Formato de `print`

- `int`: representación decimal con signo.
- `float`: representación decimal más corta que round-trips, con `.0` si es
  necesario; `inf`, `-inf` y `NaN` para valores especiales IEEE. Puede diferir
  del formato de Python en casos límite.
- `bool`: `True` o `False`.
- `str`: el contenido, sin comillas.

## 8. Modelo de ejecución

- Un programa puede ser un archivo `.pyzen` independiente o un proyecto
  multimódulo con `pyzen.toml` (véase [modules.md](modules.md)).
- Las instrucciones del nivel superior de cada módulo cargado se ejecutan en
  orden topológico de dependencias antes del módulo de entrada.
- Las definiciones de funciones y clases no ejecutan su cuerpo al declararse.
- No se exige una función `main`.
- No hay `__name__`, `__file__` ni variables especiales de Python.
- No hay argumentos de línea de comandos en 0.1.
- El programa termina con código 0 si llega al final sin errores.
- Un error en tiempo de ejecución escribe un diagnóstico en stderr y termina
  con código 1.
- Un error de compilación termina con código 1 y no genera ejecutable.
- Un error de uso de la CLI termina con código 2 (cuando exista la CLI).

## 9. Errores en tiempo de ejecución

No hay excepciones de usuario en 0.1. Los siguientes casos terminan el proceso:

| Código | Situación |
| --- | --- |
| `E6001` | División o resto por cero |
| `E6002` | Desbordamiento de entero `i64` |
| `E6003` | Índice de lista fuera de rango o negativo |
| `E6004` | Fallo de asignación de memoria |
| `E6005` | Error de entrada/salida al leer `stdin` o al leer/escribir archivos |
| `E6006` | Fallo de aserción (`assert_true`) o aborto explícito (`panic`) |
| `E6007` | Argumento con valor o dominio inválido (`parse_int`, `parse_float`, `ord`, `chr`, `sqrt`, `str_split`, `clamp_*`) |

El formato previsto es:

```text
error[E6001]: división por cero
 --> main.pyzen:7:12
  |
7 |     x: int = a // b
  |                  ^
```

El runtime no debe depender del directorio de trabajo del compilador ni de una
instalación de Python.

## 10. Memoria

La estrategia de 0.1 es una **arena por proceso**:

- Los valores primitivos se pasan por valor.
- Las cadenas, listas, tuplas y rangos se asignan en una arena.
- La memoria no se libera hasta que el proceso termina.
- Si la arena no puede reservar memoria, el proceso termina con `E6004`.
- Los objetos de una clase se asignan también en la arena: un objeto es una
  referencia a una lista de campos. Puede haber referencias cíclicas entre
  objetos (por ejemplo `self.siguiente = self`), pero como la arena no libera
  memoria hasta el final del proceso no se necesita un recolector de ciclos.
- Los bucles que crean muchas cadenas o listas pueden consumir memoria
  proporcional al número de iteraciones. Es una limitación conocida.

El modelo completo y las alternativas futuras están en
[memory-model.md](memory-model.md).

## 11. Módulos, importaciones y clases

- **Módulos y proyectos** (Fase 12, [modules.md](modules.md)):
  - `import a.b [as alias]` y `from a.b import simbolo [as alias], ...` en el
    nivel superior del archivo (sin `from m import *` ni importaciones relativas).
  - Resolución determinista de rutas sobre `<proyecto>/src/` y dependencias
    locales `[dependencies]` declaradas en `pyzen.toml` con validación SemVer y
    archivo de bloqueo `pyzen.lock`.
  - Detección estática de módulos inexistentes (`E2009`), ciclos de importación
    (`E2010`), privacidad por prefijo `_` (`E2011`) y errores de dependencias
    (`E2012`).
- **Clases y objetos** (Fase 13, [classes.md](classes.md)):
  - `class Nombre:` en el nivel superior con campos tipados, métodos con `self`
    obligatorio (`E0319`) e inicialización definida completa en `__init__`
    (`E2013`), sin herencia en 0.1 y con despacho estático.

## 12. Compatibilidad

Pyzen busca compatibilidad **de fuente** para el subconjunto que admite, no
compatibilidad binaria ni de comportamiento con el intérprete de Python. Las
diferencias intencionales están en [compatibility.md](compatibility.md).

No se declarará compatible una construcción hasta que exista una implementación
y una prueba que lo demuestren.

## 13. Ejemplos

Válido:

```python
def sumar(a: int, b: int) -> int:
    return a + b


resultado: int = sumar(10, 20)
print(resultado)
```

Inválido (argumento de tipo incorrecto):

```python
def multiplicar(a: int, b: int) -> int:
    return a * b


resultado: int = multiplicar("cinco", 4)
```

Inválido (condición no booleana):

```python
x: int = 1
if x:
    print(x)
```

Más ejemplos en [../examples/](../examples/).

## 14. Criterios de aceptación de esta especificación

- [x] Existe una especificación escrita.
- [x] Existe una gramática documentada en [grammar.md](grammar.md).
- [x] Cada construcción admitida tiene al menos un ejemplo en `examples/valid/`.
- [x] Las restricciones de tipos están documentadas en [type-system.md](type-system.md).
- [x] Las características excluidas están identificadas en
  [compatibility.md](compatibility.md).
- [x] No hay contradicciones conocidas entre la gramática y los ejemplos.
- [x] Las contradicciones del plan original están registradas en
  [pending-decisions.md](pending-decisions.md).

Las decisiones semánticas que no estaban fijadas por el plan se proponen en
[decisions.md](decisions.md) y [pending-decisions.md](pending-decisions.md).
