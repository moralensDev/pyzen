# Gramática formal de Pyzen 0.1

**Estado:** implementada en `pyzen-lexer`, `pyzen-ast` y `pyzen-parser`.  
**Notación:** EBNF. `{ X }` significa cero o más repeticiones; `[ X ]`
significa opcional; `|` separa alternativas.

La gramática describe la sintaxis que el parser deberá aceptar. Las reglas de
tipos y de ámbitos se aplican después, en el análisis semántico. Un programa
sintácticamente válido puede seguir siendo inválido por tipos.

## 1. Programa y bloques

```ebnf
program        = { statement } EOF ;

statement      = simple_stmt | compound_stmt ;

simple_stmt    = import_stmt NEWLINE
               | from_import_stmt NEWLINE
               | assignment NEWLINE
               | expression_stmt NEWLINE
               | return_stmt NEWLINE
               | pass_stmt NEWLINE
               | break_stmt NEWLINE
               | continue_stmt NEWLINE ;

compound_stmt  = if_stmt | while_stmt | for_stmt | funcdef | classdef ;

block          = NEWLINE INDENT { statement } DEDENT ;
```

- `NEWLINE`, `INDENT`, `DEDENT` y `EOF` son tokens sintéticos producidos por el
  lexer.
- Las líneas en blanco y las que solo contienen comentarios no producen tokens;
  no alteran la indentación.
- Un bloque debe contener al menos una instrucción. Para un bloque vacío se usa
  `pass`.

## 2. Instrucciones simples

```ebnf
import_stmt      = "import" dotted_name [ "as" NAME ] ;
from_import_stmt = "from" dotted_name "import"
                   ( import_items | "(" import_items [ "," ] ")" ) ;
import_items     = import_item { "," import_item } ;
import_item      = NAME [ "as" NAME ] ;
dotted_name      = NAME { "." NAME } ;

assignment     = NAME ":" type [ "=" expression ]
               | NAME "=" expression
               | postfix "[" expression "]" "=" expression
               | postfix "." NAME "=" expression ;

expression_stmt = call_or_method ;

return_stmt    = "return" [ expression ] ;
pass_stmt      = "pass" ;
break_stmt     = "break" ;
continue_stmt  = "continue" ;
```

- `import` y `from ... import ...` solo se admiten en el nivel superior del
  módulo (no dentro de bloques indentados; `from m import *`, importaciones
  relativas `.m` e `import a, b` producen `E1007`).
- El destino de una asignación es un nombre simple o una expresión indexada
  `objeto[indice] = valor` (admitida semánticamente sobre `list[T]`). No hay
  asignación a atributos ni a tuplas desempaquetadas; cualquier otro destino
  antes de `=` produce `E1006`.
- Una llamada directa (`fn(...)`) o calificada (`mod.fn(...)`) es la única
  expresión permitida como instrucción. Una expresión sin efectos como `1 + 2`
  no es una instrucción válida.
- `return`, `break` y `continue` se validan semánticamente según el contexto.

## 3. Instrucciones compuestas

```ebnf
if_stmt        = "if" expression ":" block
                 { "elif" expression ":" block }
                 [ "else" ":" block ] ;

while_stmt     = "while" expression ":" block ;

for_stmt       = "for" NAME "in" expression ":" block ;

funcdef        = "def" NAME "(" [ parameters ] ")" "->" type ":" block ;

parameters     = parameter { "," parameter } [ "," ] ;
parameter      = NAME ":" type ;

classdef       = "class" NAME ":" class_block ;
class_block    = NEWLINE INDENT { class_item } DEDENT ;
class_item     = field_decl NEWLINE
               | methoddef
               | pass_stmt NEWLINE ;
field_decl     = NAME ":" type ;
methoddef      = "def" NAME "(" [ method_parameters ] ")" "->" type ":" block ;
method_parameters = [ "self" [ ":" type ] [ "," ] ] parameters ;
```

- `NAME "=" expression` solo es válido si `NAME` ya fue declarado con su tipo;
  la primera asignación exige `NAME ":" type`.
- No hay `else` en `while` ni en `for`.
- No hay valores por defecto, `*args`, `**kwargs`, decoradores ni funciones
  anidadas.
- La flecha `->` y el tipo de retorno son obligatorios.
- `class` solo se permite en el nivel superior del módulo; no hay herencia,
  clases anidadas ni decoradores.
- En un método de instancia, `self` debe ser el primer parámetro. Los campos se
  declaran con tipo obligatorio y se inicializan dentro de `__init__`.

## 4. Tipos

```ebnf
type           = "None"
               | "list" "[" type "]"
               | "tuple" "[" [ type { "," type } ] "]"
               | NAME { "." NAME } ;
```

- `int`, `float`, `bool`, `str` y `range` son nombres de tipo integrados.
- `list[T]` exige exactamente un argumento de tipo.
- `tuple[]` es la tupla vacía; `tuple[T]` es una tupla de un elemento;
  `tuple[T1, T2]` es una tupla de dos, etc.
- Un `NAME` que no sea un tipo conocido produce `E0306` en el análisis
  semántico.
- `list` o `tuple` sin argumentos de tipo no son tipos válidos en 0.1.

## 5. Expresiones

```ebnf
expression     = or_expr ;

or_expr        = and_expr { "or" and_expr } ;
and_expr       = not_expr { "and" not_expr } ;
not_expr       = "not" not_expr | comparison ;

comparison     = additive [ comp_op additive ] ;
comp_op        = "==" | "!=" | "<" | "<=" | ">" | ">=" ;

additive       = multiplicative { ( "+" | "-" ) multiplicative } ;
multiplicative = unary { ( "*" | "/" | "//" | "%" ) unary } ;
unary          = ( "+" | "-" ) unary | postfix ;

postfix        = primary { "[" expression "]"
                         | "." NAME [ "(" [ arguments ] ")" ] } ;

primary        = INT
               | FLOAT
               | STRING
               | "True"
               | "False"
               | "None"
               | NAME
               | call
               | "(" ")"
               | "(" expression ")"
               | tuple_display
               | list_display ;

call           = NAME "(" [ arguments ] ")" ;
arguments      = expression { "," expression } [ "," ] ;

list_display   = "[" [ expression { "," expression } [ "," ] ] "]" ;

tuple_display  = "(" expression ","
                 [ expression { "," expression } [ "," ] ] ")" ;
```

Notas:

- Las comparaciones **no se encadenan**. `a < b < c` no se deriva de esta
  gramática y produce un error de sintaxis.
- `(expr)` es una expresión entre paréntesis. `(expr,)` es una tupla de un
  elemento. `(expr, expr)` es una tupla de dos elementos.
- `()` es la tupla vacía.
- No hay operadores `**`, bit a bit, `is`, `in`, `:=`, `@`, ternario, lambda ni
  comprensiones.
- El acceso posfijo `.nombre` y `.nombre(args)` resuelve constantes y funciones
  de módulos importados en la Fase 12 (y métodos/campos de clases a partir de la
  Fase 13). No hay slices `x[a:b]`.
- La indexación se aplica a cualquier `primary`, pero el análisis semántico
  limita los tipos indexables a `list[T]` y `tuple[...]`.

### 5.1. Precedencia

De menor a mayor:

```text
or
and
not
==  !=  <  <=  >  >=
+  -
*  /  //  %
+  -  (unarios)
llamada e indexación
```

La tabla coincide con la sección 5.1 de [language-spec.md](language-spec.md).

## 6. Gramática léxica

### 6.1. Identificadores y palabras clave

```ebnf
letter         = "A".."Z" | "a".."z" ;
digit          = "0".."9" ;
nonzero_digit  = "1".."9" ;

NAME           = ( letter | "_" ) { letter | digit | "_" } ;
```

Las palabras clave se reconocen antes que `NAME`:

```text
False  None  True  and  as  assert  async  await  break  class
continue  def  del  elif  else  except  finally  for  from  global
if  import  in  is  lambda  nonlocal  not  or  pass  raise  return
try  while  with  yield  match  case
```

### 6.2. Literales enteros

```ebnf
INT            = decimal_int | hex_int | oct_int | bin_int ;

decimal_int    = "0" | nonzero_digit { [ "_" ] digit } ;
hex_int        = "0x" hex_digit { [ "_" ] hex_digit } ;
oct_int        = "0o" oct_digit { [ "_" ] oct_digit } ;
bin_int        = "0b" bin_digit { [ "_" ] bin_digit } ;

hex_digit      = digit | "a".."f" | "A".."F" ;
oct_digit      = "0".."7" ;
bin_digit      = "0" | "1" ;
```

Los guiones bajos solo se permiten entre dígitos. Un literal debe caber en
`i64`; si no, es un error léxico (`E0005`).

### 6.3. Literales flotantes

```ebnf
FLOAT          = digits "." [ digits ] [ exponent ]
               | "." digits [ exponent ]
               | digits exponent ;

digits         = digit { [ "_" ] digit } ;
exponent       = ( "e" | "E" ) [ "+" | "-" ] digits ;
```

Ejemplos válidos: `1.0`, `0.5`, `.5`, `1.`, `1e3`, `1.5e-3`, `2E+10`.

### 6.4. Cadenas

```ebnf
STRING         = "'" { string_item } "'"
               | '"' { string_item } '"' ;

string_item    = ? cualquier escalar Unicode excepto la comilla de cierre,
                   la barra invertida y el salto de línea ?
               | escape ;

escape         = "\\" ( "\\" | "'" | '"' | "n" | "t" | "r" | "0" ) ;
```

Las cadenas no pueden abarcar varias líneas. Los escapes no listados producen
`E0004`. Una cadena sin cerrar produce `E0003`.

### 6.5. Comentarios y espacios

```ebnf
comment        = "#" { ? cualquier escalar Unicode excepto el salto de línea ? } ;
```

Los comentarios y los espacios horizontales se ignoran fuera de la indentación
y de las cadenas.

### 6.6. Tokens sintéticos

El lexer produce:

```text
NEWLINE   fin de una línea lógica
INDENT    aumento de indentación
DEDENT    cierre de un nivel de indentación
EOF       fin de archivo
```

Algoritmo de indentación:

1. Al inicio de una línea lógica, calcular el ancho de la indentación.
2. Un espacio suma 1; un tabulador avanza al siguiente múltiplo de 8.
3. Mezclar tabuladores y espacios en el mismo prefijo es un error (`E0006`).
4. Comparar con la pila de indentaciones:
   - mayor: emitir `INDENT` y apilar;
   - igual: continuar;
   - menor: emitir `DEDENT` hasta coincidir; si no coincide, `E0002`.
5. Al final del archivo, emitir los `DEDENT` pendientes y `EOF`.
6. Las líneas en blanco y las de solo comentarios no modifican la pila.

Los saltos de línea dentro de paréntesis `(` `)` y corchetes `[` `]` no
producen `NEWLINE` ni alteran la pila de indentación: no se emiten `INDENT` ni
`DEDENT`. No se admite la continuación con `\`.

## 7. Ejemplos de derivación

### 7.1. Función y llamada

```python
def sumar(a: int, b: int) -> int:
    return a + b


resultado: int = sumar(10, 20)
print(resultado)
```

Derivación simplificada:

```text
program
├── funcdef
│   ├── "def" NAME("sumar")
│   ├── parameters
│   │   ├── parameter NAME("a") ":" type(NAME("int"))
│   │   └── parameter NAME("b") ":" type(NAME("int"))
│   ├── "->" type(NAME("int"))
│   └── block
│       └── return_stmt expression(additive NAME("a") "+" NAME("b"))
└── simple_stmt
    ├── assignment NAME("resultado") ":" type(NAME("int")) "=" call
    │   └── call NAME("sumar") arguments(INT(10), INT(20))
    └── expression_stmt call NAME("print") arguments(NAME("resultado"))
```

### 7.2. Condicional

```python
if edad < 18:
    print("menor")
elif edad < 65:
    print("adulto")
else:
    print("mayor")
```

La estructura es `if_stmt` con un `block` por rama. Cada bloque termina en
`DEDENT` y la instrucción completa no lleva un `NEWLINE` adicional.

### 7.3. Bucle `for`

```python
for i in range(5):
    print(i)
```

`range(5)` es una `call`; el objetivo `i` es un `NAME` simple.

### 7.4. Listas y tuplas

```python
xs: list[int] = [1, 2, 3]
par: tuple[int, str] = (1, "uno")
uno: tuple[int] = (1,)
```

`[1, 2, 3]` es `list_display`; `(1, "uno")` y `(1,)` son `tuple_display`.

### 7.5. Casos que la gramática rechaza

```python
a < b < c          # comparación encadenada: E1003
x = 1; y = 2       # punto y coma: E1001
def f(x) -> int:   # parámetro sin tipo: E1001/E1005
    return x
from math import * # importación con comodín no admitida: E1007
```

## 8. Relación con la implementación

El parser se implementará en la Fase 4. Antes de esa fase no existe ningún
componente que consuma esta gramática. Los ejemplos de `examples/` se validan
manualmente contra esta gramática y se convertirán en pruebas de aceptación del
parser.

Cualquier cambio en la gramática debe ir acompañado de:

1. Actualización de este documento.
2. Actualización de la especificación del lenguaje.
3. Ejemplos válidos e inválidos.
4. Pruebas del lexer y del parser cuando existan.
