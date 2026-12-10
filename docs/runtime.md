# Runtime de Pyzen

**Estado:** especificado; no implementado.  
**Fase prevista:** 8 (runtime y ejecutables nativos).

## 1. Objetivo

El runtime proporciona el soporte mínimo para que un ejecutable Pyzen funcione
sin Python instalado. No es un intérprete: el código de usuario ya está
compilado a código máquina.

## 2. Responsabilidades

1. Inicializar el proceso.
2. Crear y destruir la arena de memoria.
3. Implementar la salida por consola.
4. Implementar la entrada por consola.
5. Implementar operaciones de cadenas.
6. Implementar operaciones de listas y tuplas.
7. Comprobar índices y errores de ejecución.
8. Formatear valores para `print` y `str`.
9. Terminar el proceso con el código adecuado.
10. Proporcionar una ABI estable para el código generado.

## 3. Inicialización

Secuencia prevista:

```text
_start / main del ejecutable
    │
    ├── inicializar arena
    ├── inicializar estado del runtime
    ├── ejecutar código de nivel superior generado
    ├── destruir arena
    └── salir con código 0
```

- No se ejecuta ningún intérprete de Python.
- No se importa la biblioteca estándar de Python.
- No se depende del directorio de trabajo del compilador.
- No se depende de variables de entorno de Python.

## 4. Entrada y salida

### 4.1. `print`

```text
pyzen_print_int(i64)
pyzen_print_float(f64)
pyzen_print_bool(bool)
pyzen_print_str(ptr, len)
pyzen_print_newline()
```

El compilador elige la función según el tipo estático del argumento. `print`
añade un salto de línea.

Formato:

- `int`: decimal con signo.
- `float`: representación decimal más corta que round-trips; `inf`, `-inf`,
  `NaN`.
- `bool`: `True` o `False`.
- `str`: contenido UTF-8 sin comillas.

### 4.2. `input`

```text
pyzen_input() -> PyzenStr
```

- Lee una línea de `stdin`.
- Elimina el salto de línea final (`\n` o `\r\n`).
- Al llegar a EOF devuelve una cadena vacía.
- Un error de E/S produce `E6005`.

No hay `input(prompt)` en 0.1.

### 4.3. stderr

Los errores de runtime se escriben en `stderr` con el formato de diagnóstico:

```text
error[E6001]: división por cero
 --> main.pyzen:7:12
  |
7 |     x: int = a // b
  |                  ^
```

El runtime debe recibir la información de ubicación desde el código generado o
desde una tabla de diagnóstico.

## 5. Cadenas

Operaciones previstas:

```text
pyzen_str_concat(a, b) -> PyzenStr
pyzen_str_eq(a, b) -> bool
pyzen_str_cmp(a, b) -> i32
pyzen_str_len_chars(a) -> i64
pyzen_str_from_int(i64) -> PyzenStr
pyzen_str_from_float(f64) -> PyzenStr
pyzen_str_from_bool(bool) -> PyzenStr
```

Reglas:

- UTF-8 válido.
- Inmutables.
- `len` lógico cuenta escalares Unicode.
- La comparación es lexicográfica por escalares.
- La concatenación asigna en la arena.
- No hay indexación ni slicing en 0.1.

## 6. Listas y tuplas

Operaciones previstas:

```text
pyzen_list_len(list) -> i64
pyzen_list_get(list, index, elem_size) -> ptr
pyzen_tuple_len(tuple) -> i64
pyzen_tuple_get(tuple, index, offset) -> ptr
```

- Los índices se comprueban.
- Un índice negativo o fuera de rango produce `E6003`.
- No hay mutación en 0.1.
- La representación concreta se definirá con la ABI.

## 7. Rangos

```text
pyzen_range_new(stop: i64) -> PyzenRange
pyzen_range_next(range) -> (i64, bool)
```

- `range(stop)` produce `0 .. stop`; si `stop <= 0`, el rango está vacío.
- No hay `step` en 0.1.
- El bucle `for` se traduce a comparaciones y saltos; el runtime solo ayuda a
  construir el rango.

## 8. Errores de ejecución

| Código | Situación | Acción |
| --- | --- | --- |
| `E6001` | División o resto por cero | Diagnóstico y salida 1 |
| `E6002` | Desbordamiento de `i64` | Diagnóstico y salida 1 |
| `E6003` | Índice fuera de rango o negativo | Diagnóstico y salida 1 |
| `E6004` | Fallo de asignación de memoria | Diagnóstico y salida 1 |
| `E6005` | Error de E/S en `input` | Diagnóstico y salida 1 |

La negación unaria de `i64::MIN`, `i64::MIN / -1` y `i64::MIN % -1` también
producen `E6002`, porque el resultado no cabe en `i64`. La conversión
`int(float)` produce `E6002` si el valor truncado no cabe en `i64` o si el
flotante es `NaN` o infinito.

No hay excepciones de usuario en 0.1. No hay `try`/`except`, `raise` ni
`finally`.

## 9. Códigos de salida

| Código | Significado |
| --- | --- |
| `0` | Éxito |
| `1` | Error de compilación o de ejecución |
| `2` | Error de uso de la CLI (cuando exista) |

El runtime no debe ocultar errores ni convertir fallos en éxitos.

## 10. Enlazado

El ejecutable se produce en dos pasos:

1. El backend genera un archivo objeto.
2. El linker combina el objeto con el runtime y las bibliotecas del sistema.

Requisitos:

- El ejecutable funciona fuera del directorio del compilador.
- No requiere Python.
- Las dependencias externas están documentadas.
- Los símbolos del runtime tienen nombres estables.
- El linker detecta símbolos faltantes y produce un error claro.

## 11. Distribución

En 0.1, el runtime se enlaza estáticamente con el ejecutable cuando sea posible.
Si se usa enlazado dinámico, se documentará qué bibliotecas deben distribuirse.

Plataformas:

1. Linux x86-64 (primera).
2. Windows x86-64.
3. macOS ARM64.

No se declarará compatibilidad multiplataforma hasta probar compilador, runtime
y enlazado en cada sistema.

## 12. Estado

No implementado. No existe todavía:

- Arena.
- Funciones de impresión.
- Entrada.
- Cadenas en runtime.
- Listas ni tuplas.
- Enlazador.
- Ejecutables nativos.

Este documento describe el contrato previsto, no una implementación existente.
