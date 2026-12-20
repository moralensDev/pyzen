# Modelo de memoria de Pyzen 0.1

**Estado:** implementado en `pyzen-runtime` (`ADR-0009` y `ADR-0022`).

## 1. Principios

Pyzen no adopta el modelo de propiedad de Rust como sintaxis del lenguaje.
Rust es el lenguaje de implementación del compilador, no el modelo semántico de
Pyzen.

El modelo de 0.1 busca:

1. Corrección antes que rendimiento.
2. Ausencia de comportamiento indefinido.
3. Implementación sencilla y verificable.
4. Una ruta de evolución hacia un modelo con liberación de memoria.

## 2. Estrategia de 0.1: arena por proceso

Cada ejecutable de Pyzen crea una **arena** al inicio y la destruye al
terminar. Las asignaciones de objetos se hacen en la arena y no se liberan
individualmente.

```text
inicio del proceso
    │
    ├── arena de objetos
    │     ├── cadenas
    │     ├── listas
    │     ├── tuplas
    │     └── rangos
    │
    └── pila de valores primitivos
```

Ventajas:

- No hay fugas por errores de conteo de referencias.
- No hay ciclos que romper.
- No hay recolector de basura que detenga el mundo.
- El runtime es pequeño y fácil de probar.
- Los errores de doble liberación y use-after-free son imposibles por diseño.

Limitaciones:

- La memoria no se recupera hasta el final del proceso.
- Un bucle que crea cadenas o listas consume memoria proporcional al número de
  iteraciones.
- No es adecuado para programas de larga duración con mucha asignación.
- No hay un modelo de memoria observable por el usuario (no hay punteros).

Esta limitación es aceptable para la primera versión y está documentada. No se
afirmará que Pyzen tiene gestión de memoria completa hasta que exista un modelo
con liberación y pruebas de estrés.

## 3. Representación de valores

### 3.1. Primitivos

| Tipo | Representación | Tamaño |
| --- | --- | --- |
| `int` | `i64` con signo | 8 bytes |
| `float` | IEEE 754 `f64` | 8 bytes |
| `bool` | `u8` (0 o 1) en memoria; `i8`/`i64` en ABI según contexto | 1 byte lógico |
| `None` | valor unitario sin datos | 0 bytes lógicos |

Los primitivos se pasan por valor. No se asignan en la arena.

### 3.2. `str`

```text
struct PyzenStr {
    ptr: *const u8,
    len: usize,
}
```

- Codificación UTF-8.
- Inmutable.
- `len` es el número de bytes; la longitud lógica (escalares Unicode) se
  calcula cuando se necesita.
- La memoria apunta a la arena.
- La concatenación crea una nueva cadena en la arena.
- No hay indexación ni slicing en 0.1.

### 3.3. `list[T]`

```text
struct PyzenList {
    ptr: *mut T,
    len: usize,
}
```

- Secuencia homogénea de longitud fija con elementos mutables por índice en 0.1
  (`xs[i] = valor`).
- Los elementos se almacenan contiguamente en la arena.
- `T` puede ser un primitivo o un valor con representación propia.
- No hay capacidad separada porque en 0.1 no hay redimensionamiento dinámico
  (`append`/`pop`).
- La lista se asigna en la arena; la mutación por índice sobrescribe la ranura
  `i` en sitio sin realojar memoria.

### 3.4. `tuple[T1, ..., Tn]`

```text
struct PyzenTuple {
    ptr: *const u8,   // bloque con los campos, alineados
    len: usize,
}
```

- Los campos se almacenan en orden, con alineación.
- El tipo de cada campo se conoce en compilación.
- La tupla es inmutable.
- La representación concreta se definirá en la Fase 8 junto con la ABI.

### 3.5. `range`

```text
struct PyzenRange {
    current: i64,
    stop: i64,
}
```

- `range(stop)` produce `0, 1, ..., stop - 1`.
- No hay `step` en 0.1.
- Es un valor pequeño; puede pasarse por valor, pero la IR lo tratará como un
  agregado.

## 4. Asignación y alineación

- La arena asigna bloques con alineación suficiente para el tipo.
- La alineación máxima prevista es la de `u64`/`f64` (8 bytes) en 0.1.
- Las asignaciones fallidas terminan el proceso con `E6004`.
- No se devuelve memoria al sistema hasta el final.
- El compilador no expone direcciones ni punteros al lenguaje.

## 5. Tiempo de vida

- Un valor primitivo vive en la pila o en un registro.
- Un valor compuesto vive en la arena hasta el final del proceso.
- Las variables son referencias lógicas a valores; la reasignación no libera el
  valor anterior.
- No hay destructores ni `Drop` visible para el usuario.
- No hay cierres ni ciclos en 0.1.

## 6. ABI y llamadas

La ABI interna se definirá en la Fase 7/8. Requisitos:

- `int` se pasa como `i64`.
- `float` se pasa como `f64`.
- `bool` se pasa de forma consistente (se documentará si es `i8` o `i64`).
- `str`, `list`, `tuple` y `range` se pasan como agregados o punteros a
  agregados, según decida el backend.
- Las funciones del runtime usan una ABI C estable.
- Las funciones de Pyzen usan una convención interna documentada.

No se mezclarán convenciones sin documentarlo.

## 7. Errores de memoria

En 0.1 no hay operaciones que puedan producir memoria inválida:

- No hay punteros de usuario.
- No hay liberación manual.
- No hay acceso fuera de límites sin comprobación.
- No hay conversiones de tipos que reinterpretan memoria.
- No hay `unsafe` en el compilador.

Los errores de índice se comprueban en tiempo de ejecución (`E6003`).

## 8. Evolución futura

Las clases (Fase 13) ya usan la arena: cada objeto es una referencia a sus
campos y puede haber ciclos entre objetos, que la arena no necesita recolectar
porque no libera memoria hasta el final del proceso. Si se añaden cierres con
captura o se quiere liberar memoria antes del final, la arena sin liberación
dejará de ser suficiente. Opciones:

### 8.1. Conteo de referencias

- Liberación determinista.
- Coste en cada asignación y copia.
- No maneja ciclos por sí solo.
- Adecuado si el lenguaje evita ciclos o los maneja con un colector de ciclos.

### 8.2. Recolección de basura trazadora

- Maneja ciclos.
- Introduce pausas y complejidad.
- Requiere puntos de suspensión y mapas de raíces.
- Más difícil de integrar con Cranelift y con una ABI simple.

### 8.3. Híbrido

- Conteo de referencias para objetos sin ciclos.
- Colector de ciclos o trazador para objetos y cierres.
- Más complejo, pero puede ser el objetivo a largo plazo.

La decisión se tomará con datos de uso y pruebas, no por moda. Hasta entonces,
la arena de 0.1 es la opción más sencilla que permite avanzar sin prometer
seguridad de memoria que no existe.

## 9. Lo que no se afirma

- No se afirma que la memoria se libere durante la ejecución.
- No se afirma que el modelo sea adecuado para servidores de larga duración.
- No se afirma que sea más rápido que otros lenguajes.
- No se afirma que haya un recolector de basura.
- No se afirma que las listas sean mutables.

Estas afirmaciones solo se harán cuando exista implementación y pruebas.
