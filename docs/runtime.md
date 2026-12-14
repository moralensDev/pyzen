# Runtime de Pyzen

**Estado:** implementado en `pyzen-runtime` y enlazado por `pyzen-codegen` (Fase 8).  
**Fase:** 8 (runtime y ejecutables nativos — completada).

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

## 10. Enlazado y dependencias del sistema

El ejecutable se produce en dos pasos (`pyzen_codegen::compile_source_to_executable`):

1. `pyzen-codegen` genera un archivo objeto nativo `.o` con Cranelift que
   incluye el código del módulo (`pyzen_module_init`), los metadatos de fuente en
   `.rodata` para diagnósticos y la función `main` de entrada C.
2. `pyzen_codegen::link_executable` invoca al enlazador del sistema (`cc`,
   configurable con `PYZEN_CC`) combinando el `.o` con `libpyzen_runtime.a`
   (configurable con `PYZEN_RUNTIME_LIB` o localizado automáticamente respecto al
   ejecutable del compilador).

Dependencias externas del binario final en Linux `x86-64`:

- Bibliotecas estándar del sistema operativo: `libc`, `libm`, `libpthread`,
  `libdl` (enlazadas dinámicamente como cualquier binario nativo estándar de
  Linux).
- **Cero dependencia** de Python, `libpython`, Rust o del directorio de trabajo
  del compilador.

## 11. Distribución

El runtime (`libpyzen_runtime.a`) se enlaza **estáticamente** dentro de cada
ejecutable generado (`-Wl,--gc-sections` elimina secciones no usadas).

Plataformas:

1. Linux x86-64 (verificada con los 28 ejemplos válidos y 7 de runtime).
2. Windows x86-64 (planificada en Fase 17).
3. macOS ARM64 (planificada en Fase 17).

## 12. Estado

Implementado y probado en `crates/pyzen-runtime` y
`crates/pyzen-codegen/tests/native_execution.rs`:

- Arena de proceso basada en handles seguros de 64 bits con detección de OOM
  (`E6004`).
- Funciones de impresión (`int`, `float`, `bool`, `str`) y `input()` (`E6005`).
- Cadenas UTF-8, concatenación, longitud en escalares Unicode y comparación.
- Listas mutables por índice (`E6003`), tuplas heterogéneas y `range(1..3 args)`.
- Diagnósticos de ejecución `E6001`–`E6005` renderizados con `pyzen-diagnostics`
  usando metadatos incrustados en `.rodata`.
- Enlazador y generación de ejecutables nativos autónomos verificados fuera del
  directorio del compilador (`/tmp` con entorno vacío).
