# Sistema de tipos de Pyzen 0.1

**Estado:** implementado en `pyzen-sema`.  
**Documento relacionado:** [language-spec.md](language-spec.md),
[grammar.md](grammar.md).

## 1. Objetivos

El sistema de tipos debe:

1. Detectar incompatibilidades antes de generar código.
2. Impedir que un tipo desconocido se convierta en un valor válido.
3. Impedir cambios arbitrarios del tipo de una variable.
4. Verificar operaciones reales, no solo las anotaciones.
5. Verificar llamadas, argumentos, retornos y rutas de ejecución.
6. Producir diagnósticos con ubicación y código estable.
7. Ser extensible a funciones, clases, opcionales y genéricos en fases
   posteriores.

No se implementará una seguridad estática aparente que solo compare
anotaciones sin comprobar las expresiones.

## 2. Representación de tipos

```rust
// Representación conceptual; la implementación real vive en pyzen-sema.
enum Type {
    Int,
    Float,
    Bool,
    Str,
    None,
    List(Box<Type>),
    Tuple(Vec<Type>),
    Range,
    Error, // tipo interno para recuperación de errores; nunca es válido
}
```

Reglas:

- `Error` es un tipo interno para continuar el análisis tras un error. No se
  puede asignar, imprimir ni usar en código generado.
- No hay tipos inferidos que queden como "desconocidos" al final del análisis.
- La representación debe permitir añadir `Function`, `Class`, `Optional` y
  genéricos sin reescribir el núcleo.

## 3. Igualdad y compatibilidad

La relación de compatibilidad de 0.1 es la igualdad estructural:

```text
T compatible con U  ⇔  T = U
```

No hay subtipos, coerciones ni conversiones implícitas.

Ejemplos:

| Tipo origen | Tipo destino | ¿Compatible? |
| --- | --- | --- |
| `int` | `int` | Sí |
| `int` | `float` | No |
| `float` | `int` | No |
| `bool` | `int` | No |
| `list[int]` | `list[int]` | Sí |
| `list[int]` | `list[float]` | No |
| `tuple[int, str]` | `tuple[int, str]` | Sí |
| `None` | `None` | Sí |
| `None` | `int` | No |

Una variable conserva su tipo durante toda su vida. La única forma de cambiar
el tipo de un valor es aplicar una conversión explícita y asignar el resultado a
otra variable (o a la misma, si el tipo declarado cambia, lo cual exige una
nueva declaración en un ámbito distinto).

## 4. Tipos integrados

### 4.1. `int`

- Representación: entero con signo de 64 bits (`i64`).
- Rango: `-2^63 ..= 2^63 - 1`.
- Literales fuera de rango: error léxico `E0005`.
- Operaciones con desbordamiento: error en tiempo de ejecución `E6002`.
- No hay promoción automática a `float`.

### 4.2. `float`

- Representación: IEEE 754 binario64 (`f64`).
- Se admiten `inf`, `-inf` y `NaN` como resultados de operaciones.
- La división por cero es un error en tiempo de ejecución, no produce `inf`.
- `int(x: float)` trunca hacia cero; si el resultado no cabe en `i64`, o si `x`
  es `NaN` o infinito, se produce `E6002` en tiempo de ejecución.
- No hay promoción automática desde `int`.

### 4.3. `bool`

- Valores: `True`, `False`.
- No es un subtipo de `int`.
- No se admiten operaciones aritméticas con `bool`.
- Las condiciones de `if` y `while` deben ser `bool`.
- `and`, `or` y `not` solo aceptan `bool`.

### 4.4. `str`

- Texto UTF-8 inmutable.
- `len(str)` cuenta escalares Unicode.
- Operadores: `+` (concatenación), `==`, `!=`, `<`, `<=`, `>`, `>=`.
- No se admite indexación, slicing, iteración ni multiplicación por entero.
- La representación incluye puntero y longitud; el runtime gestiona la
  memoria.

### 4.5. `None`

- Tipo unitario.
- Único valor: `None`.
- Se usa como tipo de retorno de funciones que no devuelven valor.
- No existe `Optional[T]` en 0.1.
- `None` solo es comparable con `None` mediante `==` y `!=`.
- Cualquier operación aritmética o de indexación sobre `None`, y cualquier
  comparación de `None` con otro tipo, produce `E0311`.
- Una llamada a un nombre que no es función produce `E0308`, aunque su tipo sea
  `None` (sección 6.8).

### 4.6. `list[T]`

- Secuencia homogénea de longitud fija con elementos mutables por índice en 0.1.
- `T` debe ser un tipo válido.
- Operaciones: `len`, indexación con `int` y asignación por índice
  `xs[i] = valor`.
- No hay `append`, `pop`, slicing ni concatenación en 0.1.
- Una lista vacía `[]` requiere un tipo esperado; si no, `E0315`.
- La igualdad estructural no se admite en 0.1 (`E0317`).

### 4.7. `tuple[T1, ..., Tn]`

- Secuencia heterogénea e inmutable.
- `len` e indexación con un literal entero no negativo.
- La indexación con una variable es un error (`E0314`), porque el resultado
  tendría un tipo dependiente del valor.
- La igualdad estructural no se admite en 0.1 (`E0317`).
- `tuple[]` es la tupla vacía.
- Iterar una tupla heterogénea no se admite (`E0313`); solo tuplas homogéneas
  como `tuple[int, int, int]`.

### 4.8. `range`

- Tipo opaco producido por `range(stop: int)`, `range(start: int, stop: int)` o
  `range(start: int, stop: int, step: int)`.
- Iterable en `for`.
- No se puede construir directamente, indexar, comparar ni imprimir en 0.1.
- `len(range)` no se admite en 0.1.

## 5. Entorno de tipos y ámbitos

### 5.1. Estructura

```text
Entorno de módulo
├── variables de módulo: nombre -> tipo
├── funciones de módulo: nombre -> firma
└── builtins: nombre -> firma especial

Entorno de función
├── parámetros: nombre -> tipo
├── variables locales: nombre -> tipo
├── funciones de módulo visibles por nombre
└── builtins visibles por nombre (si no hay sombra)
```

### 5.2. Resolución de nombres

En el nivel superior:

1. Variables y funciones del módulo.
2. Builtins.

Dentro de una función:

1. Parámetros y variables locales (cualquier nombre asignado con `x = ...` o
   `x: T ...` en el cuerpo de la función pertenece al ámbito local completo).
2. Variables del módulo (solo lectura de nombres; se permite mutar elementos si
   la variable es `list[T]`).
3. Funciones del módulo.
4. Builtins.

Si una función lee una variable de módulo (directa o transitivamente a través de
otra función), dicha variable debe estar **definidamente asignada** en el punto
de cualquier llamada de nivel superior a esa función y al final del módulo
(`E2003`).

Una variable de módulo o una función del módulo puede sombrear un builtin en el
ámbito de módulo. Una variable local puede sombrear una función del módulo o un
builtin. Un nombre duplicado en el mismo ámbito es `E2002`.

Los nombres de tipo de las anotaciones se resuelven en un espacio de tipos
separado. Una variable llamada `int` no cambia el significado de `int` en una
anotación, y las variables no pueden usarse como tipos.

### 5.3. Declaración y tipos

- `x: T = e`: declara `x` con tipo `T`; `e` debe tener tipo `T`.
- `x: T`: declara `x` sin inicializar.
- `x = e` como primera aparición: declara `x` con el tipo inferido de `e`.
- `x = e` posterior: `e` debe tener exactamente el tipo de `x`.
- Los parámetros se declaran con su anotación.
- El objetivo de un `for` se declara en el ámbito actual con el tipo de elemento
  del iterable. Si el nombre ya existe como variable en ese ámbito, se trata de
  una asignación y su tipo debe coincidir (`E0301`); si no, se declara. Si el
  nombre es una función del mismo ámbito de módulo, es una definición duplicada
  (`E2002`).

No hay declaraciones de tipo separadas de las variables, ni alias, ni
`typedef`.

## 6. Reglas de expresiones

Notación: `Γ ⊢ e : T` significa "en el entorno `Γ`, la expresión `e` tiene tipo
`T`".

### 6.1. Literales

```text
Γ ⊢ n : int        si n es un literal entero válido
Γ ⊢ x : float      si x es un literal flotante válido
Γ ⊢ True : bool
Γ ⊢ False : bool
Γ ⊢ "..." : str
Γ ⊢ None : None
```

### 6.2. Nombres

```text
Γ(x) = T
─────────────
Γ ⊢ x : T
```

Si `x` no existe: `E2001`. Si existe pero no está definidamente asignada:
`E2003`.

### 6.3. Paréntesis

```text
Γ ⊢ e : T
─────────────
Γ ⊢ (e) : T
```

### 6.4. Operadores unarios

| Operador | Operando | Resultado | Error |
| --- | --- | --- | --- |
| `+` | `int` | `int` | `E0304` en otro caso |
| `+` | `float` | `float` | `E0304` |
| `-` | `int` | `int` | `E0304` |
| `-` | `float` | `float` | `E0304` |
| `not` | `bool` | `bool` | `E0304` |

Si el operando de `+` o `-` es `None`, el error es `E0311`.

### 6.5. Operadores binarios aritméticos

| Izquierda | Operador | Derecha | Resultado |
| --- | --- | --- | --- |
| `int` | `+`, `-`, `*` | `int` | `int` |
| `float` | `+`, `-`, `*` | `float` | `float` |
| `int` | `/` | `int` | `float` |
| `float` | `/` | `float` | `float` |
| `int` | `//`, `%` | `int` | `int` |
| `float` | `//`, `%` | `float` | `float` |
| `str` | `+` | `str` | `str` |

Cualquier otra combinación produce `E0304`, salvo que algún operando sea
`None`, que produce `E0311`. En particular:

- `int` con `float` no se mezcla.
- `bool` no participa en aritmética.
- `str + int` no se admite.
- `str * int` no se admite.
- `list + list` no se admite.
- `None` con cualquier otro tipo no se admite.

### 6.6. Comparaciones

| Operadores | Tipos admitidos | Resultado |
| --- | --- | --- |
| `==`, `!=` | `int`, `float`, `bool`, `str`, `None` (ambos del mismo tipo) | `bool` |
| `<`, `<=`, `>`, `>=` | `int`, `float`, `str` (ambos del mismo tipo) | `bool` |

Cualquier otra combinación produce `E0304`, `E0311` o `E0317`:

- `int` con `float`: `E0304`.
- `list` con `list`: `E0317`.
- `tuple` con `tuple`: `E0317`.
- `None` con otro tipo: `E0311`.
- `None` con `<`, `<=`, `>` o `>=`, aunque ambos lados sean `None`: `E0311`.
- `bool` con `<`: `E0304`.

### 6.7. Operadores booleanos

```text
Γ ⊢ a : bool     Γ ⊢ b : bool
────────────────────────────────
Γ ⊢ a and b : bool
Γ ⊢ a or b : bool

Γ ⊢ a : bool
─────────────
Γ ⊢ not a : bool
```

`and` y `or` tienen cortocircuito. Un operando que no sea `bool` en `and`,
`or` o `not` produce `E0304`. No hay conversión de verdad: `int`, `str`, `list`,
`tuple`, `range` y `None` no son condiciones válidas.

### 6.8. Llamadas

```text
Γ(f) = (T1, ..., Tn) -> R
Γ ⊢ e1 : T1 ... Γ ⊢ en : Tn
────────────────────────────────
Γ ⊢ f(e1, ..., en) : R
```

Errores:

- `f` no es una función: `E0308`.
- Aridad incorrecta: `E0309`.
- Argumento incompatible: `E0302`.

No hay argumentos por nombre, valores por defecto, `*args` ni `**kwargs`.

### 6.9. Indexación

```text
Γ ⊢ e : list[T]     Γ ⊢ i : int
────────────────────────────────
Γ ⊢ e[i] : T

Γ ⊢ e : tuple[T1, ..., Tn]     i es un literal entero, 0 <= i < n
──────────────────────────────────────────────────────────────────
Γ ⊢ e[i] : Ti
```

Errores:

- Índice no `int`: `E0314`.
- Índice de tupla no literal, negativo o fuera de rango: `E0314`.
- Indexar `str`, `range`, `int`, `float` o `bool`: `E0304`.
- Indexar `None`: `E0311`.
- El límite de una lista se comprueba en tiempo de ejecución (`E6003`).

### 6.10. Listas

```text
Γ ⊢ e1 : T ... Γ ⊢ en : T
──────────────────────────────
Γ ⊢ [e1, ..., en] : list[T]
```

- Todos los elementos deben tener el mismo tipo.
- Si hay un tipo esperado `list[T]`, cada elemento debe ser compatible con `T`.
- `[]` sin tipo esperado: `E0315`.
- `[]` con tipo esperado `list[T]`: `list[T]`.
- Una lista con elementos de tipos distintos: `E0312`.

### 6.11. Tuplas

```text
Γ ⊢ e1 : T1 ... Γ ⊢ en : Tn
──────────────────────────────────────────
Γ ⊢ (e1, ..., en) : tuple[T1, ..., Tn]
```

- La aridad y los tipos deben coincidir con el tipo esperado.
- `()` tiene tipo `tuple[]`.
- `(e,)` tiene tipo `tuple[T]`.
- `(e)` es una expresión entre paréntesis, no una tupla.
- Una tupla incompatible con el contexto: `E0313`.

## 7. Reglas de instrucciones

### 7.1. Asignación y declaración

```text
Γ ⊢ e : T
─────────────────────────
Γ ⊢ x: T = e   (declara x: T)
```

```text
Γ ⊢ e : T
─────────────────────────
Γ ⊢ x = e      (declara x: T si x no existe)
```

```text
Γ(x) = T     Γ ⊢ e : T
─────────────────────────
Γ ⊢ x = e      (asignación posterior)

Γ ⊢ obj : list[T]     Γ ⊢ i : int     Γ ⊢ e : T
───────────────────────────────────────────────
Γ ⊢ obj[i] = e        (asignación por índice)
```

Errores:

- Tipo incompatible en el valor asignado: `E0301`.
- Índice no `int` en asignación indexada: `E0314`.
- Asignación indexada sobre `None`: `E0311`.
- Asignación indexada sobre tipo no mutable por índice (`tuple`, `str`, `int`,
  `range`, etc.): `E0304`.
- Redeclaración en el mismo ámbito: `E2002`.
- Uso antes de asignación definida: `E2003`.

### 7.2. Condicionales

```text
Γ ⊢ c : bool     Γ ⊢ bloque1     Γ ⊢ bloque2
──────────────────────────────────────────────
Γ ⊢ if c: bloque1 [elif ...] [else: bloque2]
```

- La condición debe ser `bool`; si no, `E0305`.
- Los bloques se analizan con el estado de asignación de entrada.
- Las variables declaradas en un bloque pertenecen al ámbito actual (módulo o
  función), pero no están definidamente asignadas después salvo que todas las
  ramas las asignen.

### 7.3. `while`

```text
Γ ⊢ c : bool     Γ ⊢ bloque
──────────────────────────────
Γ ⊢ while c: bloque
```

- La condición debe ser `bool` (`E0305`).
- El cuerpo se analiza al menos una vez para detectar errores.
- Después del bucle se conserva el estado de asignación anterior al bucle
  (análisis conservador).
- `break` y `continue` solo son válidos dentro de un bucle.

### 7.4. `for`

```text
Γ ⊢ iterable : I     I es iterable     Γ[x := elemento(I)] ⊢ bloque
──────────────────────────────────────────────────────────────────────
Γ ⊢ for x in iterable: bloque
```

Iterables admitidos:

| Tipo | Tipo del objetivo |
| --- | --- |
| `range` | `int` |
| `list[T]` | `T` |
| `tuple[T, T, ..., T]` | `T` |

- `tuple` heterogénea: `E0313`.
- `tuple[]` no se puede iterar porque no hay tipo de elemento: `E0313`.
- Cualquier otro tipo: `E0316`.
- Si el objetivo ya existe como variable en el ámbito actual, se trata de una
  asignación y su tipo debe coincidir (`E0301`); si no, se declara con el tipo
  del elemento. Si el nombre es una función del mismo ámbito de módulo, es una
  definición duplicada (`E2002`).
- Después del bucle, el objetivo y las variables asignadas en el cuerpo no
  están definidamente asignados.

### 7.5. `return`

En una función `-> R`:

```text
R = None     Γ ⊢ return
────────────────────────
válido

R = None     Γ ⊢ e : T
────────────────────────
E0303 (no se esperaba valor)

R ≠ None     Γ ⊢ e : R
────────────────────────
válido

R ≠ None     Γ ⊢ e : T, T ≠ R
────────────────────────
E0303

R ≠ None     camino sin return
────────────────────────
E2007
```

- `return` sin expresión en una función no `None` es `E0303`.
- `return expr` en una función `None` es `E0303`.
- Una función no `None` debe retornar en todas las rutas; si no, `E2007`.
- El análisis de rutas es conservador (ver sección 8).

### 7.6. `pass`, `break`, `continue`

- `pass` no altera el estado.
- `break` y `continue` solo son válidos dentro de un bucle; si no, `E2004` y
  `E2005`.
- `return` fuera de una función es `E2006`.

## 8. Análisis de flujo

### 8.1. Asignación definida

El análisis mantiene, para cada punto del programa, un mapa:

```text
nombre -> { declarado: bool, tipo: Type, asignado: bool }
```

Operaciones:

- **Declaración:** añade el nombre con `asignado = false` (si no hay valor) o
  `true` (si hay inicializador).
- **Asignación:** exige que el nombre exista y que el tipo coincida; marca
  `asignado = true`.
- **Lectura:** exige `asignado = true`.
- **Secuencia:** el estado de salida de una instrucción es la entrada de la
  siguiente. Si una instrucción no puede continuar (`return`, `break`,
  `continue`), la siguiente es inalcanzable.
- **Unión de caminos:** un nombre está asignado tras un `if` solo si lo está en
  todos los caminos que continúan.

Ejemplo:

```python
x: int
if condicion:
    x = 1
else:
    x = 2
print(x)  # válido: asignado en ambas ramas
```

```python
x: int
if condicion:
    x = 1
print(x)  # E2003: la rama else no asigna x
```

### 8.2. Rutas de retorno

Se calcula `puede_terminar_normalmente` para cada bloque:

- `return` produce `false`.
- `break` y `continue` producen `false` para el camino actual.
- `pass` y una asignación producen `true`.
- Una secuencia termina normalmente si su última instrucción alcanzable puede
  terminar normalmente.
- Un `if` termina normalmente si alguna rama (incluida la ausencia de `else`)
  puede terminar normalmente.
- `while` y `for` se consideran capaces de terminar normalmente, incluso
  `while True`, de forma conservadora.
- Una función no `None` cuyo cuerpo puede terminar normalmente produce
  `E2007`.

### 8.3. Código inalcanzable

El código después de un `return`, `break` o `continue` en el mismo bloque es
inalcanzable. Se emite un aviso `W2001`, no un error, y se sigue analizando
para detectar otros errores.

## 9. Firmas de funciones

Una firma es:

```text
(nombre, [T1, ..., Tn], R)
```

Reglas:

- Todos los parámetros tienen tipo.
- El retorno tiene tipo.
- No hay parámetros repetidos (`E2002`).
- No hay dos funciones con el mismo nombre en el módulo (`E2002`).
- Las funciones son visibles en todo el módulo (referencias hacia adelante).
- No hay sobrecarga.
- No hay funciones anidadas.
- La recursión es válida.

## 10. Builtins y tipos

Las firmas de builtins se comprueban de forma especial porque son polimórficas
de forma limitada:

| Builtin | Regla |
| --- | --- |
| `print` | Acepta `int`, `float`, `bool` o `str`; devuelve `None` |
| `len` | Acepta `str`, `list[T]` o `tuple[...]`; devuelve `int` |
| `range` | Acepta 1, 2 o 3 argumentos `int`; devuelve `range` |
| `int` | Acepta `int` o `float`; devuelve `int` |
| `float` | Acepta `int` o `float`; devuelve `float` |
| `str` | Acepta `int`, `float`, `bool` o `str`; devuelve `str` |
| `input` | No acepta argumentos; devuelve `str` |
| `bool` | Ninguna conversión está admitida; cualquier llamada produce `E0307` |

Errores:

- Para `print`, `len` y `range`, un tipo de argumento no admitido es `E0302`.
- `input` no admite argumentos; cualquier argumento produce `E0309`.
- Aridad incorrecta en un builtin con firma: `E0309`.
- Para `int`, `float` y `str`, una conversión no admitida (por ejemplo
  `int("12")` o `int(True)`) es `E0307`.
- `bool` no tiene firma admitida: cualquier llamada, con cualquier aridad,
  produce `E0307`.

## 11. Diagnósticos de tipos

| Código | Significado |
| --- | --- |
| `E0301` | Tipo incompatible en asignación o declaración |
| `E0302` | Tipo incompatible en argumento |
| `E0303` | Tipo incompatible en retorno |
| `E0304` | Operación no admitida para los tipos dados |
| `E0305` | Condición no booleana |
| `E0306` | Tipo desconocido |
| `E0307` | Conversión no admitida |
| `E0308` | El nombre no es una función |
| `E0309` | Aridad incorrecta |
| `E0311` | Uso no admitido de `None` |
| `E0312` | Elementos de lista de tipos distintos |
| `E0313` | Tupla incompatible o iteración heterogénea |
| `E0314` | Índice no válido |
| `E0315` | No se puede inferir el tipo de una lista vacía |
| `E0316` | Tipo no iterable |
| `E0317` | Comparación no admitida para el tipo |
| `E2001` | Nombre no definido |
| `E2002` | Definición duplicada |
| `E2003` | Variable usada antes de estar asignada |
| `E2004` | `break` fuera de un bucle |
| `E2005` | `continue` fuera de un bucle |
| `E2006` | `return` fuera de una función |
| `E2007` | Ruta sin retorno en función no `None` |
| `W2001` | Código inalcanzable |

El catálogo completo y estable está en [diagnostics.md](diagnostics.md).

## 12. Ejemplos

### 12.1. Válido

```python
def multiplicar(a: int, b: int) -> int:
    return a * b


resultado: int = multiplicar(5, 4)
print(resultado)
```

### 12.2. Argumento incompatible

```python
def multiplicar(a: int, b: int) -> int:
    return a * b


resultado: int = multiplicar("cinco", 4)  # E0302
```

### 12.3. Retorno incompatible

```python
def f() -> int:
    return "no"  # E0303
```

### 12.4. Ruta sin retorno

```python
def f(x: int) -> int:
    if x > 0:
        return x
    # E2007: la ruta x <= 0 no retorna
```

### 12.5. Cambio de tipo

```python
x: int = 1
x = 2.0  # E0301
```

### 12.6. Condición no booleana

```python
x: int = 1
if x:  # E0305
    print(x)
```

### 12.7. Mezcla numérica

```python
x: int = 1
y: float = 2.0
z: float = x + y  # E0304
```

La forma correcta es `float(x) + y`.

## 13. Limitaciones de 0.1

- No hay inferencia en la primera asignación: el tipo es obligatorio (`E0320`).
- No hay inferencia global ni unificación.
- No hay tipos opcionales.
- No hay uniones.
- No hay genéricos de usuario.
- Las clases son nominales y sin herencia: no hay subtipos entre clases.
- No hay métodos estáticos, de clase ni propiedades.
- No hay funciones de primera clase.
- No hay conversiones implícitas.
- No hay `Any`, `Unknown` ni escape de tipos.
- No hay análisis de terminación.
- La igualdad estructural de listas y tuplas no está implementada.

Estas limitaciones son deliberadas y deberán revisarse con pruebas antes de
ampliar el lenguaje.
